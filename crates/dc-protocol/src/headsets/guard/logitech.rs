//! What a Logitech headset with HID++ 2.0 takes beside what [`super::Request`] asks of it: its lights, and on a G933 and G935 the
//! equalizer.
//!
//! [`encode`] is the only way to a [`Frame`] for these, and checks the finished bytes. A feature is looked for only on a model that
//! offers what it is for, and used at the place that this very headset names.
//!
//! No equalizer for the others: on a real PRO X Wireless a changed one was stored and not heard, and the maker's app counts it among
//! the features of the G933 and G935 alone (csmarvz/g-lite c73c221, `docs/research/app-review.md` L15 and
//! `docs/research/app-device-detail.md` L421-L450).

use super::{Feature, Frame, Refusal, SOFTWARE_ID};
use crate::headsets::models::{Extra, Family, Model};
use crate::wire::{Basis, Source};

/// Feature: the equalizer.
pub const EQUALIZER: u16 = 0x8310;
/// Feature: lights with effects.
pub const LIGHTS: u16 = 0x8070;

/// The bands of the equalizer that is known.
pub const BANDS: usize = 10;
/// The largest gain, in decibels.
const MOST: i8 = 12;
/// Most zones and effects that are asked for.
pub const ZONES: u8 = 2;
/// The same for the effects of a zone.
pub const EFFECTS: u8 = 8;
/// One turn of all colours takes this long, in milliseconds, as a real G933 had it (`ashkitten/g933-utils` cb79d38, `notes.txt`, `[04 ex]`).
const TURN: u16 = 5000;

/// What can be asked. Nothing else makes a frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ask {
    /// At which place the headset has [`EQUALIZER`] or [`LIGHTS`].
    Find(u16),
    /// How many bands, and their range.
    BandInfo,
    /// The frequencies from this band on, seven at most.
    Frequencies(u8),
    /// The stored gains.
    Gains,
    /// Stores these gains, in decibels.
    SetGains([i8; BANDS]),
    /// How many zones, and whether one can say what it shows.
    LightInfo,
    /// Where a zone is, and how many effects it has.
    Zone(u8),
    /// Which effect a zone has at a place.
    Effect(u8, u8),
    /// What a zone shows now.
    Shown(u8),
    /// Shows this in a zone, and keeps it.
    Show(u8, Show),
}

/// What a zone can show. The number is the place of the effect in that zone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Show {
    /// Nothing.
    Dark(u8),
    /// One colour.
    Colour(u8, [u8; 3]),
    /// All colours, one after the other.
    Cycle(u8),
}

/// A command we send.
#[derive(Debug, Clone, Copy)]
pub struct Sent {
    /// Its feature.
    pub feature: u16,
    /// The function of the feature.
    pub function: u8,
    /// What it is.
    pub name: &'static str,
    /// What it rests on.
    pub basis: Basis,
}

macro_rules! paper {
    ($feature:literal, $function:literal, $name:literal, $file:literal) => {
        Sent {
            feature: $feature,
            function: $function,
            name: $name,
            basis: Basis::Official {
                app: "Logitech's own papers on the features of HID++ 2.0",
                place: $file,
                read_in: Source::Command {
                    name: $name,
                    id: $feature,
                    url: concat!(
                        "https://github.com/mevdschee/logirgb/blob/210216ec4097dd56aa88ed3858d6c562789af846/research/drive-download.zip#",
                        $file
                    ),
                    date: "2026-12-28",
                },
            },
        }
    };
}

/// Every command, but for the search for a feature, which every such headset is asked.
#[rustfmt::skip]
pub static SENT: &[Sent] = &[
    paper!(0x8310, 0x0, "equalizer, bands and range", "x8310_audioeq_v2.pdf"),
    paper!(0x8310, 0x1, "equalizer, frequencies", "x8310_audioeq_v2.pdf"),
    paper!(0x8310, 0x2, "equalizer, gains", "x8310_audioeq_v2.pdf"),
    // Stored, as the maker's app was recorded to do with a real G933: `ashkitten/g933-utils` cb79d38, `logitechgaming_set_eq_fps.pcapng`.
    paper!(0x8310, 0x3, "equalizer, set the gains", "x8310_audioeq_v2.pdf"),
    paper!(0x8070, 0x0, "lights, zones", "x8070_colorledeffect_v7.pdf"),
    paper!(0x8070, 0x1, "lights, one zone", "x8070_colorledeffect_v7.pdf"),
    paper!(0x8070, 0x2, "lights, one effect", "x8070_colorledeffect_v7.pdf"),
    paper!(0x8070, 0xE, "lights, what is shown", "x8070_colorledeffect_v7.pdf"),
    paper!(0x8070, 0x3, "lights, show", "x8070_colorledeffect_v7.pdf"),
];

/// Whether `model` offers something that needs the feature.
#[must_use]
pub fn needs(model: &Model, feature: u16) -> bool {
    let has = |what| model.extra(what).is_some();
    let lights = has(Extra::LogoLight) || has(Extra::SideLight);
    (feature == EQUALIZER && has(Extra::Band(0))) || (feature == LIGHTS && lights)
}

/// The feature, its function and the parameters.
fn parts(ask: Ask) -> (u16, u8, Vec<u8>) {
    match ask {
        Ask::Find(id) => (0, 0, id.to_be_bytes().to_vec()),
        Ask::BandInfo => (EQUALIZER, 0, vec![]),
        Ask::Frequencies(from) => (EQUALIZER, 1, vec![from]),
        // The stored ones: a G733 and a PRO X refuse the question for the others.
        Ask::Gains => (EQUALIZER, 2, vec![0]),
        Ask::SetGains(gains) => {
            let raw = gains.map(i8::cast_unsigned);
            (EQUALIZER, 3, [&[2][..], &raw].concat())
        }
        Ask::LightInfo => (LIGHTS, 0, vec![]),
        Ask::Zone(zone) => (LIGHTS, 1, vec![zone]),
        Ask::Effect(zone, place) => (LIGHTS, 2, vec![zone, place]),
        Ask::Shown(zone) => (LIGHTS, 0xE, vec![zone, 0]),
        Ask::Show(zone, show) => {
            let (place, about) = match show {
                Show::Dark(place) => (place, [0; 10]),
                Show::Colour(place, [red, green, blue]) => {
                    (place, [red, green, blue, 0, 0, 0, 0, 0, 0, 0])
                }
                Show::Cycle(place) => {
                    let [high, low] = TURN.to_be_bytes();
                    (place, [0, 0, 0, 0, 0, high, low, 100, 0, 0])
                }
            };
            // 1: now, and after the headset was switched off.
            (LIGHTS, 3, [&[zone, place][..], &about, &[1]].concat())
        }
    }
}

/// The function of a question, for its answer.
#[must_use]
pub fn function_of(ask: Ask) -> u8 {
    parts(ask).1
}

/// Whether the parameters are ones we send.
fn fits(feature: u16, function: u8, rest: &[u8]) -> bool {
    match (feature, function, rest) {
        (EQUALIZER | LIGHTS, 0, []) | (EQUALIZER, 1, [0 | 7]) | (EQUALIZER, 2, [0]) => true,
        (EQUALIZER, 3, [2, gains @ ..]) => {
            gains.len() == BANDS
                && gains
                    .iter()
                    .all(|g| (-MOST..=MOST).contains(&g.cast_signed()))
        }
        (LIGHTS, 1, [zone]) | (LIGHTS, 0xE, [zone, 0]) => *zone < ZONES,
        (LIGHTS, 2, [zone, place]) => *zone < ZONES && *place < EFFECTS,
        (LIGHTS, 3, [zone, place, _, _, _, 0, 0, _, _, _, 0, 0, 1]) => {
            *zone < ZONES && *place < EFFECTS
        }
        _ => false,
    }
}

/// Makes the report for `ask`; `feature` is where this headset said that it has the feature.
///
/// # Errors
/// [`Refusal`] for a model that does not offer it, and for a value that is not on the list.
pub fn encode(model: &Model, ask: Ask, feature: Option<Feature>) -> Result<Frame, Refusal> {
    let (id, function, rest) = parts(ask);
    let command = (u32::from(id) << 8) | u32::from(function);
    let (index, wanted) = if let Ask::Find(wanted) = ask {
        (0, wanted)
    } else {
        let found = feature.filter(|f| f.id == id && f.index != 0);
        (
            found.ok_or(Refusal::NotOnModel(super::NO_QUESTION))?.index,
            id,
        )
    };
    if model.family != Family::HidPp || !needs(model, wanted) {
        return Err(Refusal::NotOnModel(super::NO_QUESTION));
    }
    let known = SENT
        .iter()
        .any(|s| s.feature == id && s.function == function);
    if index != 0 && !known {
        return Err(Refusal::NotListed(command));
    }
    if index != 0 && !fits(id, function, &rest) {
        return Err(Refusal::Value(command));
    }
    let head = [0x11, 0xFF, index, (function << 4) | SOFTWARE_ID];
    Ok(Frame {
        bytes: [&head[..], &rest].concat(),
    })
}

/// The colours that are offered for a light, by the number of the value.
pub const COLOURS: [(u8, [u8; 3]); 8] = [
    (1, [255, 255, 255]),
    (2, [255, 0, 0]),
    (3, [255, 96, 0]),
    (4, [255, 220, 0]),
    (5, [0, 255, 0]),
    (6, [0, 255, 255]),
    (7, [0, 0, 255]),
    (8, [160, 0, 255]),
];
/// The value for all colours one after the other.
pub const CYCLE: u8 = 9;
/// The value of a colour that is not offered.
pub const OTHER_COLOUR: u8 = 254;
/// The value of an effect that is not offered.
pub const OTHER_EFFECT: u8 = 255;

/// A zone of lights, as the headset describes it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Zone {
    /// Its number.
    pub number: u8,
    /// The places of the effects: nothing, one colour, all colours.
    pub places: [Option<u8>; 3],
}

impl Zone {
    /// Notes the answer to [`Ask::Effect`].
    pub fn note(&mut self, answer: &[u8]) {
        let [zone, place, high, low, ..] = answer else {
            return;
        };
        let slot = match u16::from_be_bytes([*high, *low]) {
            0 => 0,
            1 => 1,
            3 => 2,
            _ => return,
        };
        if *zone == self.number
            && let Some(known @ None) = self.places.get_mut(slot)
        {
            *known = Some(*place);
        }
    }

    /// What to show for a value.
    #[must_use]
    pub fn show(&self, value: u8) -> Option<Show> {
        let [dark, one, all] = self.places;
        if value == 0 {
            return dark.map(Show::Dark);
        }
        if value == CYCLE {
            return all.map(Show::Cycle);
        }
        let (_, colour) = COLOURS.iter().find(|(v, _)| *v == value)?;
        one.map(|place| Show::Colour(place, *colour))
    }

    /// The value of what the zone says it shows ([`Ask::Shown`]). `None` for another answer.
    #[must_use]
    pub fn value(&self, answer: &[u8]) -> Option<u8> {
        let [zone, place, red, green, blue, ..] = answer else {
            return None;
        };
        if *zone != self.number {
            return None;
        }
        let here = Some(*place);
        let [dark, one, all] = self.places;
        Some(if here == dark {
            0
        } else if here == all {
            CYCLE
        } else if here == one {
            let same = COLOURS.iter().find(|(_, c)| *c == [*red, *green, *blue]);
            same.map_or(OTHER_COLOUR, |(value, _)| *value)
        } else {
            OTHER_EFFECT
        })
    }
}

/// Where a zone is ([`Ask::Zone`]), and how many effects it has. `None` for a place that is not offered.
#[must_use]
pub fn place_of(answer: &[u8]) -> Option<(Extra, u8)> {
    match answer {
        // 1 is the main zone: the strips of these headsets. The high byte is FF on a G733.
        [_, 0 | 0xFF, 1, effects, ..] => Some((Extra::SideLight, *effects)),
        [_, 0 | 0xFF, 2, effects, ..] => Some((Extra::LogoLight, *effects)),
        _ => None,
    }
}

/// How many zones there are ([`Ask::LightInfo`]), when a zone can also say what it shows.
#[must_use]
pub fn zones(answer: &[u8]) -> Option<u8> {
    match answer {
        [count, _, _, _, more, ..] if more & 1 == 1 => Some((*count).min(ZONES)),
        _ => None,
    }
}

/// Whether the equalizer is the known one: ten bands up to 12 dB.
#[must_use]
pub fn is_known(answer: &[u8]) -> bool {
    let most = MOST.cast_unsigned();
    let least = (-MOST).cast_unsigned();
    matches!(answer, [10, range, _, low, high, ..]
        if *range == most && [0, least].contains(low) && [0, most].contains(high))
}

/// The gains in decibels. `None` when one is out of range.
#[must_use]
pub fn gains(answer: &[u8]) -> Option<[i8; BANDS]> {
    let raw: [u8; BANDS] = answer.get(..BANDS)?.try_into().ok()?;
    let gains = raw.map(u8::cast_signed);
    gains
        .iter()
        .all(|g| (-MOST..=MOST).contains(g))
        .then_some(gains)
}

#[cfg(test)]
mod tests;
