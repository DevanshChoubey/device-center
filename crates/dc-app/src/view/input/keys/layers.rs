//! Keys that lead to another layer, and keys that are something else while they are held (design/mock/layer-keys.js; scenes `in-layer*` and
//! `in-hold*`). Which layer is on cannot be read, so the page says what a change of such a key can mean.

use dc_api::input_devices::{
    KeyAction, KeyChange, KeyLayers, KeyPosition, KeyRequest, KeyStroke, LayerKey, MouseFunction,
    NoWay, OtherAction, layer_action, layer_key,
};

use super::{ActionChip, KeysView, Told, listed};
use crate::view::input::names::{self, BELOW, Kind};

/// What a held key can be, those of the left side.
const HELD: [u8; 4] = [0x01, 0x02, 0x04, 0x08];

/// One part of the page: a line of its own, what cannot be now, a heading, and what can be chosen.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LayerPart {
    /// Why some of the choices below cannot be used.
    pub busy: Option<String>,
    /// The heading, the line under it, and the value beside it.
    pub row: Option<(&'static str, String, Option<String>)>,
    /// The choices, each with whether it can be used.
    pub chips: Vec<(ActionChip, bool)>,
}

impl LayerPart {
    fn row(title: &'static str, sub: &str, chips: Vec<(ActionChip, bool)>) -> Self {
        Self {
            busy: None,
            row: Some((title, sub.to_owned(), None)),
            chips,
        }
    }
}

/// The layers as they are for one key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Place {
    layers: KeyLayers,
    key: KeyPosition,
    /// The layer it is on, from 0.
    layer: u8,
}

/// A layer as the page counts them.
fn number(layer: u8) -> u16 {
    u16::from(layer).saturating_add(1)
}

/// Whether what the key does now or did before has to do with the layers in a way that can be chosen on "Layers" or "Tap and hold".
pub(super) fn kind_of(does: KeyAction) -> Option<Kind> {
    layer_key(does).map(|key| match key {
        LayerKey::Below
        | LayerKey::Held(_)
        | LayerKey::OnOff(_)
        | LayerKey::ForNext(_)
        | LayerKey::HeldForNext(_) => Kind::Layers,
        LayerKey::TapOrHold { .. } | LayerKey::TapOrLayer { .. } => Kind::TapHold,
    })
}

impl Told<'_> {
    /// Why this key stays as it is: a key of a layer below leads here.
    pub(super) fn way_back_stays(&self, position: KeyPosition) -> Option<String> {
        match self.keys.way_back(position, KeyChange::Off) {
            Err(NoWay::LeadsHere(below)) => {
                let here = self.keys.more.layers?.split(position)?.0;
                let leads = self.does(self.keys.more.layers?.join(below, self.place(position)?));
                let to = leads
                    .and_then(layer_key)
                    .and_then(LayerKey::leads_to)
                    .unwrap_or(here);
                Some(format!(
                    "on layer {} this key leads to layer {}. It must be the same as there, so that there is always a way back",
                    number(below),
                    number(to)
                ))
            }
            Err(NoWay::NoSuchLayer | NoWay::NothingBelow | NoWay::OnlyFirst | NoWay::Taken(_))
            | Ok(()) => None,
        }
    }

    fn place(&self, position: KeyPosition) -> Option<u16> {
        self.keys
            .more
            .layers?
            .split(position)
            .map(|(_, place)| place)
    }

    /// What the person should know before this key is changed.
    pub(super) fn layer_notes(&self, position: KeyPosition) -> Vec<(String, String)> {
        let Some(now) = self
            .does(position)
            .filter(|_| self.keys.more.layers.is_some())
        else {
            return Vec::new();
        };
        let key = layer_key(now);
        let leads = key.and_then(LayerKey::leads_to);
        let elsewhere = now == KeyAction::Other(OtherAction::Layer);
        let mut notes = Vec::new();
        // One that was given its layer here has an original that is no way back.
        if self.did(position).is_none() && (leads.is_some() || elsewhere) {
            let to = leads.map_or_else(
                || "another layer".to_owned(),
                |layer| format!("layer {}", number(layer)),
            );
            notes.push((
                format!("This key leads to {to}."),
                "If no other key does, you can't get there after a change. \u{201c}Put the original back\u{201d} brings it again."
                    .to_owned(),
            ));
        }
        if let Some(LayerKey::OnOff(layer)) = key {
            notes.push((
                format!("Turn layer {} off before you change this key.", number(layer)),
                "Device Center can't see whether it is on. If it stays on, switch the keyboard off or unplug it once.".to_owned(),
            ));
        }
        notes
    }

    /// The parts of "Layers" and of "Tap and hold" for a key.
    pub(super) fn layer_parts(&self, key: KeyPosition) -> [Vec<LayerPart>; 2] {
        let layers = self.keys.more.layers;
        let place = layers.and_then(|layers| {
            let (layer, _) = layers.split(key)?;
            Some(Place { layers, key, layer })
        });
        place.map_or_else(Default::default, |at| {
            [self.on_layers(at), self.on_hold(at)]
        })
    }

    fn chip(&self, at: Place, label: String, key: LayerKey) -> (ActionChip, bool) {
        let change = KeyChange::Function(MouseFunction::Layers(key));
        let on = self.does(at.key) == Some(layer_action(key));
        let pending = !on && self.waits == Some(KeyRequest::One(at.key, change));
        let can = self.enabled && self.keys.way_back(at.key, change).is_ok();
        let chip = ActionChip {
            label,
            change,
            on,
            pending,
        };
        (chip, can)
    }

    /// One chip for each layer above that of the key.
    fn above(&self, at: Place, key: impl Fn(u8) -> LayerKey) -> Vec<(ActionChip, bool)> {
        let all = at.layer.saturating_add(1)..at.layers.count;
        all.map(|layer| self.chip(at, format!("Layer {}", number(layer)), key(layer)))
            .collect()
    }

    /// Where the same key does something of its own.
    fn busy(&self, at: Place) -> Option<String> {
        let all = at.layer.saturating_add(1)..at.layers.count;
        let taken = all.filter(|layer| {
            let held = KeyChange::Function(MouseFunction::Layers(LayerKey::Held(*layer)));
            matches!(self.keys.way_back(at.key, held), Err(NoWay::Taken(_)))
        });
        let taken: Vec<String> = taken.map(|layer| number(layer).to_string()).collect();
        let numbers: Vec<&str> = taken.iter().map(String::as_str).collect();
        let some = format!(
            "layer{} {}",
            if numbers.len() == 1 { "" } else { "s" },
            listed(&numbers)
        );
        (!numbers.is_empty()).then(|| {
            format!(
                "On {some} this key does something of its own, so it could not bring you back from there. Choose \
                 \u{201c}{BELOW}\u{201d} for it on {some} first."
            )
        })
    }

    fn on_layers(&self, at: Place) -> Vec<LayerPart> {
        let mut parts = Vec::new();
        if at.layer > 0 {
            let chip = self.chip(at, BELOW.to_owned(), LayerKey::Below);
            parts.push(LayerPart::row(
                BELOW,
                "This layer changes nothing for this key.",
                vec![chip],
            ));
        }
        let held = self.above(at, LayerKey::Held);
        if !held.is_empty() {
            let part = LayerPart::row(
                "Another layer while it is held",
                "Meanwhile the other keys do what they have on that layer. Let go, and all is as before.",
                held,
            );
            let busy = self.busy(at);
            parts.push(LayerPart { busy, ..part });
        }
        let (sub, on_off) = if at.layer > 0 {
            (
                "Only a key of layer 1 can do this: from there the same key always brings you back.",
                Vec::new(),
            )
        } else {
            (
                "One press turns the layer on, the next one off again. The key is the same on every layer, so there is always a way back. A \
                 keyboard that was unplugged or switched off starts with the layer off, too.",
                self.above(at, LayerKey::OnOff),
            )
        };
        // A keyboard with one layer has nothing to switch.
        if at.layers.count > 1 {
            parts.push(LayerPart::row("A layer on and off", sub, on_off));
        }
        let next = self.above(at, LayerKey::ForNext);
        if !next.is_empty() {
            parts.push(LayerPart::row(
                "Another layer for the next key",
                "Press and let go: the next key does what it has on that layer. After it all is as before.",
                next,
            ));
        }
        let held = HELD.map(|held| {
            let label = KeyStroke::new(held, 0).map_or_else(String::new, names::stroke_name);
            self.chip(at, label, LayerKey::HeldForNext(held))
        });
        parts.push(LayerPart::row(
            "A modifier for the next key",
            "Press and let go: it counts for the next key that you press, and then it is off again.",
            held.to_vec(),
        ));
        parts
    }

    fn on_hold(&self, at: Place) -> Vec<LayerPart> {
        let Some(tap) = self.does(at.key).and_then(tapped) else {
            return vec![LayerPart::row(
                "Choose a key for tapping first",
                "Under Special keys, Letters, digits or F keys. Then it can be something else while it is held.",
                Vec::new(),
            )];
        };
        let types = KeyStroke::new(0, tap).map_or_else(String::new, names::stroke_name);
        let tapped = LayerPart {
            row: Some((
                "Tapped",
                format!(
                    "It goes on typing {types}. To type something else, choose that key first and come back here."
                ),
                Some(types),
            )),
            ..LayerPart::default()
        };
        let held = HELD.map(|held| {
            let label = KeyStroke::new(held, 0).map_or_else(String::new, names::stroke_name);
            self.chip(at, label, LayerKey::TapOrHold { tap, held })
        });
        let held = LayerPart::row(
            "Held, it is",
            "The keyboard decides how long a tap is: as a rule a fifth of a second. On a key you type with, a slow press can then count as held.",
            held.to_vec(),
        );
        let layers = LayerPart {
            busy: self.busy(at),
            row: None,
            chips: self.above(at, |layer| LayerKey::TapOrLayer { tap, layer }),
        };
        let mut parts = vec![tapped, held];
        parts.extend((!layers.chips.is_empty()).then_some(layers));
        parts
    }
}

/// The plain key that a tap types now.
fn tapped(does: KeyAction) -> Option<u8> {
    match does {
        KeyAction::Key(key) if key.modifiers() == 0 => Some(key.usage()),
        KeyAction::Function(MouseFunction::Layers(key)) => key.tap(),
        KeyAction::Key(_)
        | KeyAction::Function(_)
        | KeyAction::Mouse(_)
        | KeyAction::Media(_)
        | KeyAction::Off
        | KeyAction::Other(_) => None,
    }
}

impl KeysView {
    /// What "Layers" or "Tap and hold" has for the chosen key; nothing for another kind.
    #[must_use]
    pub fn layer_parts(&self, kind: Kind) -> &[LayerPart] {
        let [layers, hold] = &self.layer_parts;
        let of = [(Kind::Layers, layers), (Kind::TapHold, hold)];
        let mut of = of.into_iter();
        of.find(|(k, _)| *k == kind).map_or(&[], |(_, parts)| parts)
    }
}
