//! Keys that lead to another layer of a keyboard, and keys that do something else while they are held.
//!
//! A keyboard has the same keys several times, one layer above the other. Of the layers that are on, the highest one that has something of its own for a
//! key decides what that does. A key that switches a layer on must be found again from there: [`KeyLayers::way_back`] is that rule, the same for
//! the page and for the protocol.

use serde::{Deserialize, Serialize};

use crate::input_keys::{KeyAction, KeyChange, KeyPosition, MouseFunction};

/// What a key does with the layers, or by how long it is pressed. Layers are counted from 0, the first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum LayerKey {
    /// What the same key does in the layer below.
    Below,
    /// This layer is on while the key is held.
    Held(u8),
    /// One press switches this layer on, the next one off.
    OnOff(u8),
    /// This layer is on for the next key that is pressed, and then off again. Also called one-shot layer.
    ForNext(u8),
    /// These modifiers, as in [`KeyStroke`](crate::input_keys::KeyStroke), count for the next key that is pressed. Also called one-shot modifier.
    HeldForNext(u8),
    /// A tap types this key, and held it is these modifiers.
    TapOrHold {
        /// The number of the key on the keyboard page of the USB HID usage tables.
        tap: u8,
        /// The modifiers, as in [`KeyStroke`](crate::input_keys::KeyStroke).
        held: u8,
    },
    /// A tap types this key, and while it is held this layer is on.
    TapOrLayer {
        /// As above.
        tap: u8,
        /// The layer.
        layer: u8,
    },
}

impl LayerKey {
    /// The layer it leads to.
    #[must_use]
    pub const fn leads_to(self) -> Option<u8> {
        match self {
            Self::Held(layer) | Self::OnOff(layer) | Self::TapOrLayer { layer, .. } => Some(layer),
            // It goes off by itself, so it needs no way back.
            Self::Below | Self::ForNext(_) | Self::TapOrHold { .. } | Self::HeldForNext(_) => None,
        }
    }

    /// The key that a tap types.
    #[must_use]
    pub const fn tap(self) -> Option<u8> {
        match self {
            Self::TapOrHold { tap, .. } | Self::TapOrLayer { tap, .. } => Some(tap),
            Self::Below
            | Self::Held(_)
            | Self::OnOff(_)
            | Self::ForNext(_)
            | Self::HeldForNext(_) => None,
        }
    }
}

/// Such a key, as something a key does.
#[must_use]
pub const fn does(key: LayerKey) -> KeyAction {
    KeyAction::Function(MouseFunction::Layers(key))
}

/// What `action` has to do with the layers.
#[must_use]
pub const fn of(action: KeyAction) -> Option<LayerKey> {
    if let KeyAction::Function(MouseFunction::Layers(key)) = action {
        Some(key)
    } else {
        None
    }
}

/// The layers of a keyboard, and how its keys are counted through them: all places of the first, then all of the next.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyLayers {
    /// How many there are, as the keyboard says.
    pub count: u8,
    /// How many places one has.
    pub places: u16,
}

/// Why a change of a key would leave no way back, or cannot be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoWay {
    /// The keyboard does not have this layer, or it is not above that of the key.
    NoSuchLayer,
    /// There is no layer below the first.
    NothingBelow,
    /// Only a key of the first layer can switch one on and off.
    OnlyFirst,
    /// The key does something of its own on this layer, where it must be as in the layer below.
    Taken(u8),
    /// On this layer below the same key leads here, and must be found again.
    LeadsHere(u8),
}

impl NoWay {
    /// The same in words.
    #[must_use]
    pub const fn reason(self) -> &'static str {
        match self {
            Self::NoSuchLayer => "this keyboard has no such layer above that of the key",
            Self::NothingBelow => "there is no layer below the first",
            Self::OnlyFirst => {
                "only a key of layer 1 can switch a layer on and off: from there the same key always brings you back"
            }
            Self::Taken(_) => {
                "on a layer above this key does something of its own, so it could not bring you back from there. Make it the same as the layer below there first"
            }
            Self::LeadsHere(_) => {
                "on a layer below this key leads here, and it must stay the same as there, so that there is always a way back"
            }
        }
    }
}

impl KeyLayers {
    /// The layer of a key and its place in that.
    #[must_use]
    pub fn split(self, KeyPosition(position): KeyPosition) -> Option<(u8, u16)> {
        let layer = u8::try_from(position.checked_div(self.places)?).ok()?;
        let place = position.checked_rem(self.places)?;
        (layer < self.count).then_some((layer, place))
    }

    /// The key at `place` of `layer`.
    #[must_use]
    pub fn join(self, layer: u8, place: u16) -> KeyPosition {
        let before = self.places.saturating_mul(layer.into());
        KeyPosition(before.saturating_add(place))
    }

    /// Whether the key at `position` can do this, when every key does what `now` says: with every layer that is switched on there must be a key
    /// that leads away from it again.
    ///
    /// A layer that is on only while a key is held goes off when that is let go: the keyboard remembers in which layer it was pressed. All the same the
    /// key must be as in the layer below there, as the documents of the firmware ask. One that is switched on and off by single
    /// presses is found again only when the key is so in every layer above, whichever of them is on.
    ///
    /// # Errors
    /// Why not.
    pub fn way_back(
        self,
        now: impl Fn(KeyPosition) -> Option<KeyAction>,
        position: KeyPosition,
        to: KeyAction,
    ) -> Result<(), NoWay> {
        let (layer, place) = self.split(position).ok_or(NoWay::NoSuchLayer)?;
        let at = |layer| now(self.join(layer, place)).and_then(of);
        let is_below = |layer: &u8| at(*layer) == Some(LayerKey::Below);
        let wanted = of(to);
        if wanted == Some(LayerKey::Below) {
            return (layer > 0).then_some(()).ok_or(NoWay::NothingBelow);
        }
        // What leads here is found again as long as this key is as below.
        if is_below(&layer)
            && let Some(from) = (0..layer).find(|from| Self::closes(at(*from), layer))
        {
            return Err(NoWay::LeadsHere(from));
        }
        if let Some(LayerKey::ForNext(target)) = wanted
            && (target <= layer || target >= self.count)
        {
            return Err(NoWay::NoSuchLayer);
        }
        let Some(target) = wanted.and_then(LayerKey::leads_to) else {
            return Ok(());
        };
        if target <= layer || target >= self.count {
            return Err(NoWay::NoSuchLayer);
        }
        let on_off = matches!(wanted, Some(LayerKey::OnOff(_)));
        if on_off && layer > 0 {
            return Err(NoWay::OnlyFirst);
        }
        let mut above = if on_off {
            1..self.count
        } else {
            target..target.saturating_add(1)
        };
        above
            .find(|layer| !is_below(layer))
            .map_or(Ok(()), |layer| Err(NoWay::Taken(layer)))
    }

    /// Whether a key that does this below keeps the same key of `layer` as it is.
    fn closes(below: Option<LayerKey>, layer: u8) -> bool {
        match below {
            Some(LayerKey::OnOff(_)) => true,
            Some(LayerKey::Held(to) | LayerKey::TapOrLayer { layer: to, .. }) => to == layer,
            Some(
                LayerKey::Below
                | LayerKey::ForNext(_)
                | LayerKey::TapOrHold { .. }
                | LayerKey::HeldForNext(_),
            )
            | None => false,
        }
    }

    /// Whether the original of the key at `position`, which is `original`, can go back. It always can when it leads somewhere itself, or when
    /// what leads here now did so before, too, as `was` says of every key.
    ///
    /// # Errors
    /// Why not.
    pub fn back(
        self,
        now: impl Fn(KeyPosition) -> Option<KeyAction>,
        was: impl Fn(KeyPosition) -> Option<KeyAction>,
        position: KeyPosition,
        original: KeyAction,
    ) -> Result<(), NoWay> {
        if of(original).is_some_and(|key| key.leads_to().is_some()) {
            return Ok(());
        }
        match self.way_back(now, position, original) {
            Err(NoWay::LeadsHere(from)) => {
                let (layer, place) = self.split(position).ok_or(NoWay::NoSuchLayer)?;
                let before = was(self.join(from, place)).and_then(of);
                Self::closes(before, layer)
                    .then_some(())
                    .ok_or(NoWay::LeadsHere(from))
            }
            // It was so before.
            Err(NoWay::NoSuchLayer | NoWay::NothingBelow | NoWay::OnlyFirst | NoWay::Taken(_))
            | Ok(()) => Ok(()),
        }
    }
}

/// The action a change asks for; `None` for the original.
#[must_use]
pub const fn asked(change: KeyChange) -> Option<KeyAction> {
    match change {
        KeyChange::Key(key) => Some(KeyAction::Key(key)),
        KeyChange::Mouse(button) => Some(KeyAction::Mouse(button)),
        KeyChange::Media(key) => Some(KeyAction::Media(key)),
        KeyChange::Function(function) => Some(KeyAction::Function(function)),
        KeyChange::Off => Some(KeyAction::Off),
        KeyChange::Original => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input_keys::KeyStroke;

    const FOUR: KeyLayers = KeyLayers {
        count: 4,
        places: 10,
    };
    const BELOW: KeyAction = does(LayerKey::Below);

    fn letter() -> KeyAction {
        KeyAction::Key(KeyStroke::new(0, 4).unwrap())
    }

    /// Place 3 of every layer does this.
    fn board(of: [KeyAction; 4]) -> impl Fn(KeyPosition) -> Option<KeyAction> {
        move |position| {
            let (layer, place) = FOUR.split(position)?;
            (place == 3).then(|| of[usize::from(layer)])
        }
    }

    fn at(layer: u8) -> KeyPosition {
        FOUR.join(layer, 3)
    }

    #[test]
    fn a_key_is_counted_through_the_layers() {
        assert_eq!(FOUR.split(KeyPosition(23)), Some((2, 3)));
        assert_eq!(FOUR.split(KeyPosition(40)), None);
        let none = KeyLayers {
            count: 1,
            places: 0,
        };
        assert_eq!(none.split(KeyPosition(0)), None);
    }

    #[test]
    fn a_held_layer_needs_its_own_place_and_a_switched_one_all_above() {
        let free = board([letter(), BELOW, BELOW, BELOW]);
        // As a keyboard with a layer for each system has it: layer 3 has the letter, too.
        let two = board([letter(), BELOW, letter(), BELOW]);
        let tap = LayerKey::TapOrLayer { tap: 4, layer: 1 };
        for key in [LayerKey::Held(1), LayerKey::OnOff(1), tap] {
            assert_eq!(FOUR.way_back(&free, at(0), does(key)), Ok(()));
        }
        assert_eq!(FOUR.way_back(&two, at(0), does(LayerKey::Held(1))), Ok(()));
        assert_eq!(FOUR.way_back(&two, at(0), does(tap)), Ok(()));
        let taken = Err(NoWay::Taken(2));
        assert_eq!(FOUR.way_back(&two, at(0), does(LayerKey::Held(2))), taken);
        for target in 1..4 {
            let key = does(LayerKey::OnOff(target));
            assert_eq!(FOUR.way_back(&two, at(0), key), taken);
        }
        // What was not read is not free.
        let unread = |p| if p == at(1) { None } else { free(p) };
        let key = does(LayerKey::Held(1));
        assert_eq!(FOUR.way_back(unread, at(0), key), Err(NoWay::Taken(1)));
    }

    #[test]
    fn no_layer_is_offered_that_is_not_there_or_not_above() {
        let free = board([letter(), BELOW, BELOW, BELOW]);
        for target in [0, 4, 31, 255] {
            for key in [LayerKey::Held(target), LayerKey::OnOff(target)] {
                let refused = FOUR.way_back(&free, at(0), does(key));
                assert_eq!(refused, Err(NoWay::NoSuchLayer), "{key:?}");
            }
        }
        let held = does(LayerKey::Held(2));
        assert_eq!(FOUR.way_back(&free, at(1), held), Ok(()));
        assert_eq!(FOUR.way_back(&free, at(2), held), Err(NoWay::NoSuchLayer));
        let switched = does(LayerKey::OnOff(3));
        let refused = FOUR.way_back(&free, at(1), switched);
        assert_eq!(refused, Err(NoWay::OnlyFirst));
        assert_eq!(FOUR.way_back(&free, at(0), BELOW), Err(NoWay::NothingBelow));
        assert_eq!(FOUR.way_back(&free, at(3), BELOW), Ok(()));
    }

    #[test]
    fn a_key_above_stays_while_the_one_below_leads_there() {
        let held = board([does(LayerKey::Held(1)), BELOW, BELOW, BELOW]);
        let leads = Err(NoWay::LeadsHere(0));
        for to in [letter(), KeyAction::Off, does(LayerKey::Held(3))] {
            assert_eq!(FOUR.way_back(&held, at(1), to), leads);
        }
        assert_eq!(FOUR.way_back(&held, at(2), letter()), Ok(()));
        let switched = board([does(LayerKey::OnOff(1)), BELOW, BELOW, BELOW]);
        for layer in 1..4 {
            assert_eq!(FOUR.way_back(&switched, at(layer), letter()), leads);
        }
        // One that was something else before is no way back that could be lost.
        let maker = board([does(LayerKey::OnOff(1)), letter(), BELOW, BELOW]);
        assert_eq!(FOUR.way_back(&maker, at(1), KeyAction::Off), Ok(()));
    }

    #[test]
    fn an_original_goes_back_unless_a_new_key_below_needs_the_place() {
        // The maker's own: also with something else above.
        let maker = does(LayerKey::OnOff(2));
        let now = board([letter(), BELOW, letter(), BELOW]);
        let was = board([maker, BELOW, letter(), BELOW]);
        assert_eq!(FOUR.back(&now, &was, at(0), maker), Ok(()));
        // The layer above had a letter, was made as below, and then the first got a key that leads there.
        let now = board([does(LayerKey::Held(1)), BELOW, BELOW, BELOW]);
        let was = board([letter(), letter(), BELOW, BELOW]);
        let refused = FOUR.back(&now, &was, at(1), letter());
        assert_eq!(refused, Err(NoWay::LeadsHere(0)));
        let was = board([does(LayerKey::Held(1)), letter(), BELOW, BELOW]);
        assert_eq!(FOUR.back(&now, &was, at(1), letter()), Ok(()));
    }

    /// Any presses of the keys at one place, with any keys that the rule let through: from every state one key leads back to the first layer.
    #[test]
    fn whatever_is_chosen_the_layer_goes_off_again() {
        let choices = |layer: u8| {
            let mut all = vec![letter(), BELOW];
            for to in 0..5 {
                all.push(does(LayerKey::Held(to)));
                all.push(does(LayerKey::OnOff(to)));
            }
            all.into_iter().map(move |to| (layer, to))
        };
        let start = [letter(), BELOW, BELOW, letter()];
        let steps: Vec<(u8, KeyAction)> = (0..4).flat_map(choices).collect();
        for (one, first) in &steps {
            for (two, second) in &steps {
                let mut keys = start;
                for (layer, to) in [(*one, *first), (*two, *second)] {
                    if FOUR.way_back(board(keys), at(layer), to).is_ok() {
                        keys[usize::from(layer)] = to;
                    }
                }
                // What a press finds with these layers on: the highest that is not as below.
                let found = |on: [bool; 4]| {
                    let mut layers = (0..4).rev().filter(|l| *l == 0 || on[*l]);
                    layers.find_map(|l| (keys[l] != BELOW).then_some(keys[l]))
                };
                for target in 1..4 {
                    let mut on = [true, false, false, false];
                    if found(on) != Some(does(LayerKey::OnOff(u8::try_from(target).unwrap()))) {
                        continue;
                    }
                    // Also while any other layer is on.
                    for others in 0..8 {
                        on = [true, others & 1 != 0, others & 2 != 0, others & 4 != 0];
                        on[target] = true;
                        assert_eq!(found(on), Some(keys[0]), "{keys:?} {on:?}");
                    }
                }
            }
        }
    }
}
