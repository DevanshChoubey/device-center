//! The colour of each key, on keyboards that keep one for every light: which key has which, a change of several at once, and whether the keyboard shows them.
//!
//! Only Keychron and Lemokey keyboards have it here (`via/colours.rs`). The caller writes a [`LightCopy`] of what the keyboard had to the disk before the first
//! change.

use dc_core::ReadError;
use dc_core::input::Colour;
use dc_core::input_keys::KeyPosition;
use serde::{Deserialize, Serialize};

use super::{Exchange, Family, Model, via, wooting};

/// What the keyboard says of its colours.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyColours {
    /// The light of each key that has one.
    pub(super) places: Vec<(u8, u8)>,
    pub(super) had: LightCopy,
    /// As [`KeyColours::most_brightness`].
    most: Option<u8>,
}

/// The same as it goes to the disk: the bytes of every light, and the number of the effect.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LightCopy {
    pub(super) lights: Vec<[u8; 3]>,
    pub(super) effect: u8,
    /// The zone of every light, and the lists of the zones; both empty for a keyboard without them, and in a copy of before 2027-01-01.
    #[serde(default)]
    pub(super) zones: Vec<u8>,
    #[serde(default)]
    pub(super) lists: Vec<[u8; 8]>,
    /// The colours are 16-bit red, green and blue, low byte first, and not a hue, saturation and brightness.
    #[serde(default)]
    pub(super) rgb565: bool,
    /// The brightness of the whole light, where this program changes it.
    #[serde(default)]
    pub(super) brightness: Option<u8>,
    /// The profile these are the lights of, on a keyboard where each one has its own and this program says which: a Wooting.
    #[serde(default)]
    pub(super) profile: Option<u8>,
}

/// Whether the zones of a keyboard are changed from here. Not until the owner says yes: what sets them (`A80D`, `A80F`) was on the
/// never-sent list. They are read as before.
pub const ZONES_ARE_CHANGED: bool = false;

/// The effects that can be given to a zone, by their number and what they do: those of the firmware's list that a person can tell apart by this name.
/// The numbers are those of the keyboards in the list, which all have the same animations (`scripts/keychron-colours.py`).
pub const ZONE_EFFECTS: &[(u8, &str)] = &[
    (1, "One colour"),
    (2, "Breathing"),
    (4, "All colours"),
    (5, "Colours that move"),
    (16, "Heat of typing"),
    (18, "Lights a pressed key"),
    (21, "Splash from a key"),
];

/// What a zone shows: the first effect of its list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ZoneLook {
    /// The number of the effect, as in [`ZONE_EFFECTS`]; 0 for none.
    pub effect: u8,
    /// Its colour, at full brightness.
    pub colour: Colour,
    /// From 0 to 255.
    pub speed: u8,
}

impl LightCopy {
    /// Whether it says nothing of zones.
    #[must_use]
    pub fn has_no_zones(&self) -> bool {
        self.zones.is_empty()
    }

    /// Takes the zones and their lists from `now` into a copy that has none, as one of an older version: before the first change of a
    /// zone. Whether something was added.
    pub fn take_zones_of(&mut self, now: &Self) -> bool {
        if !self.zones.is_empty() || now.zones.is_empty() {
            return false;
        }
        self.zones.clone_from(&now.zones);
        self.lists.clone_from(&now.lists);
        true
    }

    /// The profile these are the lights of ([`KeyColours::profile`]).
    #[must_use]
    pub fn profile(&self) -> Option<u8> {
        self.profile
    }
}

impl KeyColours {
    pub(super) fn of(places: Vec<(u8, u8)>, had: LightCopy) -> Self {
        Self {
            places,
            had,
            most: None,
        }
    }

    pub(super) fn with_most_brightness(self, most: Option<u8>) -> Self {
        Self { most, ..self }
    }

    /// The most that the brightness can be now, where something keeps it under the whole: a Wooting in Tachyon mode.
    #[must_use]
    pub fn most_brightness(&self) -> Option<u8> {
        self.most
    }

    /// The profile these are the lights of, on a keyboard where each one has its own copy ([`has_profiles`]).
    #[must_use]
    pub fn profile(&self) -> Option<u8> {
        self.had.profile
    }

    /// The brightness of the whole light, where this program changes it.
    #[must_use]
    pub fn brightness(&self) -> Option<u8> {
        self.had.brightness
    }

    /// Whether its effect says that these colours are seen. Where it does not, [`Self::are_shown`] says nothing.
    #[must_use]
    pub fn knows_effect(&self) -> bool {
        !self.had.rgb565
    }

    /// Whether the brightness is the one in `copy`.
    #[must_use]
    pub fn has_the_brightness_of(&self, copy: &LightCopy) -> bool {
        copy.brightness.is_none() || self.had.brightness == copy.brightness
    }

    /// The brightness in `copy`.
    #[must_use]
    pub fn brightness_in(copy: &LightCopy) -> Option<u8> {
        copy.brightness
    }

    /// The keys, each with its colour at full brightness: how bright they are is the brightness of the whole light.
    #[must_use]
    pub fn keys(&self) -> Vec<(KeyPosition, Colour)> {
        self.colours_in(&self.had)
    }

    /// The colours that the same keys have in `copy`; empty for one of another keyboard.
    #[must_use]
    pub fn colours_in(&self, copy: &LightCopy) -> Vec<(KeyPosition, Colour)> {
        if copy.lights.len() != self.had.lights.len() {
            return Vec::new();
        }
        let of = |(place, light): &(u8, u8)| {
            let [first, second, _] = *copy.lights.get(usize::from(*light))?;
            let colour = if copy.rgb565 {
                wooting::colours::from_565(u16::from_le_bytes([first, second]))
            } else {
                via::colour_of(first, second)
            };
            Some((KeyPosition::from(*place), colour))
        };
        self.places.iter().filter_map(of).collect()
    }

    /// The zone of each key, from 0; empty for a keyboard without zones.
    #[must_use]
    pub fn zones(&self) -> Vec<(KeyPosition, u8)> {
        self.zones_in(&self.had)
    }

    /// The zone that the same keys have in `copy`.
    #[must_use]
    pub fn zones_in(&self, copy: &LightCopy) -> Vec<(KeyPosition, u8)> {
        let of = |(place, light): &(u8, u8)| {
            let zone = copy.zones.get(usize::from(*light))?;
            Some((KeyPosition::from(*place), *zone))
        };
        self.places.iter().filter_map(of).collect()
    }

    /// What each zone shows, and how many more effects take turns with it in the maker's app; empty for a keyboard without zones.
    #[must_use]
    pub fn looks(&self) -> Vec<(ZoneLook, usize)> {
        let (all, _) = self
            .had
            .lists
            .as_chunks::<{ via::colours::SLOTS as usize }>();
        all.iter()
            .map(|list| {
                let mut set = list.iter().filter(|e| e[0] != 0);
                let [effect, hue, saturation, speed, ..] = set.next().copied().unwrap_or([0; 8]);
                let look = ZoneLook {
                    effect,
                    colour: via::colour_of(hue, saturation),
                    speed,
                };
                (look, set.count())
            })
            .collect()
    }

    /// Whether the keyboard shows the zones: its effect is the one for it.
    #[must_use]
    pub fn are_zones_shown(&self) -> bool {
        !self.had.zones.is_empty() && self.had.effect == via::colours::ZONES_EFFECT
    }

    /// Whether the zones and their lists are as in `copy`.
    #[must_use]
    pub fn has_the_zones_of(&self, copy: &LightCopy) -> bool {
        copy.zones.is_empty() || (self.had.zones == copy.zones && self.had.lists == copy.lists)
    }

    /// Whether the keyboard shows them: its effect is the one for it.
    #[must_use]
    pub fn are_shown(&self) -> bool {
        self.had.effect == via::colours::EFFECT
    }

    /// Whether its effect is the one in `copy`.
    #[must_use]
    pub fn has_the_effect_of(&self, copy: &LightCopy) -> bool {
        self.had.effect == copy.effect
    }

    /// What goes to the disk before the first change.
    #[must_use]
    pub fn copy(&self) -> &LightCopy {
        &self.had
    }
}

/// What is wanted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Wish {
    /// These colours for these keys. The effect stays. A key that gets the colour it has in the copy gets the bytes of then.
    Paint(Vec<(KeyPosition, Colour)>, Option<LightCopy>),
    /// What these keys had in the copy, byte for byte. The effect stays.
    Back(Vec<KeyPosition>, LightCopy),
    /// The effect that shows the colours.
    Show,
    /// The effect that is in the copy.
    EffectBack(LightCopy),
    /// The brightness of the whole light.
    Brightness(u8),
    /// These keys in this zone, from 0.
    Zone(Vec<KeyPosition>, u8),
    /// This zone shows this, and nothing else in turn with it.
    ZoneLook(u8, ZoneLook),
    /// The effect that shows the zones.
    ShowZones,
    /// The zones and their lists as in the copy.
    ZonesBack(LightCopy),
}

/// How a conversation ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum End {
    /// What the keyboard has.
    Read(KeyColours),
    /// It says that it has what was wanted, and it stored it.
    Confirmed(KeyColours),
    /// It says something else for these keys, or for the effect when there is none among them. Nothing was stored.
    Differs(KeyColours, Vec<KeyPosition>),
    /// Nothing was sent, and this is why.
    Refused(&'static str),
    /// Nothing was sent: it could not be read.
    NotRead(ReadError),
    /// Something was sent, and it could not be read afterwards, or did not say that it stored it.
    NotConfirmed(ReadError),
}

/// Talks with one keyboard about them.
pub trait Talk: std::fmt::Debug + Send {
    /// What to do next; `None` when it is over. It ends by itself after a bounded number of exchanges.
    fn next(&mut self) -> Option<Exchange>;

    /// The answer of the last exchange; empty when none came.
    fn answer(&mut self, report: &[u8]);

    /// How it ended.
    fn end(&self) -> End;
}

/// How a light shows `colour`: at full brightness, and in the steps that the keyboard has. `None` for black.
#[must_use]
pub fn shown(colour: Colour) -> Option<Colour> {
    via::nearest_colour(colour)
}

/// How a keyboard with 16-bit colours shows `colour`.
#[must_use]
pub fn shown_in_565(colour: Colour) -> Colour {
    wooting::colours::from_565(wooting::colours::to_565(colour))
}

/// Whether the keyboard with these USB ids has a colour for each key.
#[must_use]
pub fn is_listed(ids: (u16, u16)) -> bool {
    via::colours::lights_of(ids).is_some() || wooting_of(ids).is_some()
}

fn wooting_of((vendor, product): (u16, u16)) -> Option<&'static Model> {
    let mut models = wooting::MODELS.iter();
    // The UwU without RGB has no coloured lights (`OpenMouse` 518e27c7, `src/wooting/index.ts`, `hasRGB: false`).
    models.find(|m| (m.vendor, m.product) == (vendor, product) && m.product & 0xFFF0 != 0x1500)
}

/// The same for one that speaks VIA.
#[must_use]
pub fn has(model: &Model, ids: (u16, u16)) -> bool {
    match model.family {
        Family::Via => via::colours::lights_of(ids).is_some(),
        Family::Wooting => wooting_of(ids).is_some(),
        Family::Razer
        | Family::RongYuan
        | Family::Logitech
        | Family::SteelSeries
        | Family::Corsair
        | Family::CorsairNxp
        | Family::Atk
        | Family::Mchose
        | Family::MchoseHe
        | Family::Asus
        | Family::Lamzu
        | Family::Rapoo
        | Family::Ninjutso
        | Family::Glorious
        | Family::Aula => false,
    }
}

/// Whether each profile of the keyboard has its lights of its own, which [`KeyColours::profile`] then names: a copy is kept of each.
#[must_use]
pub fn has_profiles(model: &Model) -> bool {
    model.family == Family::Wooting
}

fn talk(
    model: &Model,
    ids: (u16, u16),
    wish: Option<Wish>,
    profile: Option<u8>,
) -> Option<Box<dyn Talk>> {
    has(model, ids).then_some(())?;
    match wooting_of(ids) {
        Some(model) => Some(wooting::colours::Colours::begin(model, wish, profile)),
        None => Some(via::colours::Dialog::begin(ids, wish)),
    }
}

/// Asks it for all of them. `None` for one without any.
#[must_use]
pub fn read(model: &Model, ids: (u16, u16)) -> Option<Box<dyn Talk>> {
    talk(model, ids, None, None)
}

/// Reads them, changes what is wanted, reads them again, and has the keyboard store them once, when every light is as it should be. With
/// `profile` nothing is changed when another one is in use by then: the copy that is kept is of that one.
#[must_use]
pub fn change(
    model: &Model,
    ids: (u16, u16),
    wish: Wish,
    profile: Option<u8>,
) -> Option<Box<dyn Talk>> {
    talk(model, ids, Some(wish), profile)
}
