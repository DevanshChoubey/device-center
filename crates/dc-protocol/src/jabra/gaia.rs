// Facts (the features, the commands and their values, the frame) from the vendor's own app, Jabra Sound+ 5.22.0, as Omega-Destroyer/PairFree
// (GPL-3.0) read its plugins: `docs/jabra/PROTOCOL.md`, "GAIA devices" (L135-L168) and L222-L226, and `data/jabra/research/gaia_commands.json`,
// commit 67877f47, read 2026-12-29; the equalizer from "GAIA EQ" there (L155-L161). PairFree tried them on no real pair. No code or file taken.

//! The Jabra earbuds with Qualcomm's frames ([`crate::gaia`]) and Jabra's own commands: the Elite 2, 3, 3 Active, 4, 4 Active and 5 and the
//! Connect 5t.
//!
//! A command is a feature, a kind of frame and an operation in one number. The earbuds say which features they have, and nothing else is asked.
//! An answer comes back as the [`Answer`] that the other models would have given, so that one session serves both. An answer has no number of
//! its own: it is told by its feature and operation.
//!
//! The equalizer is Qualcomm's own part, with another vendor id. The earbuds say how far each band goes, and no gain beyond that is built.

use super::bands::COUNT;
use super::extra::{Extra, Unknown};
use super::guard::Refusal;
use super::messages::{Answer, Battery, HearThroughLevel, Request, Switch, Value};
pub use crate::gaia::{Decoder, Frame};
use crate::model::Uuid128;
use crate::wire::{Basis, Source};

/// Jabra's vendor id.
pub const VENDOR: u16 = 0x0067;
/// Qualcomm's vendor id, for the bands of the equalizer.
const QUALCOMM: u16 = 0x001D;
/// The service of Qualcomm's frames. The vendor's app opens it where the earbuds list it, and else the serial port.
pub const GAIA_UUID: Uuid128 = crate::model::OPPO_SHARED_UUID;

const FEATURES: u8 = 1;
const REGISTER: u8 = 2;
const SIDETONE: u8 = 3;
const HEAR_THROUGH: u8 = 4;
const BATTERY: u8 = 5;
const HIGHEST_GAINS: u8 = 7;
const SOUND_MODES: u8 = 10;
const WORN: u8 = 16;
/// The equalizer, of Qualcomm's own features.
const MUSIC: u8 = 5;
/// The first and the last band this app asks for.
const RANGE: [u8; 2] = [0, 4];

/// The features whose reports are asked for, where the earbuds have them.
pub const REPORTS: [u8; 5] = [BATTERY, SOUND_MODES, HEAR_THROUGH, SIDETONE, WORN];

/// The kinds of frame, as they stand in a command.
const REPORT: u16 = 1;
const REPLY: u16 = 2;
const REFUSED: u16 = 3;

const ON: u8 = 1;
const OFF: u8 = 2;
/// The value of a switch that the earbuds do not have.
const NOT_THERE: u8 = 0;
/// The highest `HearThrough` level that this app has steps for; the vendor's app takes a level from it.
const LEVELS: u8 = HearThroughLevel::MAX;
/// What the button goes through: all three modes, `HearThrough` and off, `HearThrough` and noise cancelling.
const BUTTON: [&[u8]; 3] = [&[2, 1, 0], &[2, 0], &[2, 1]];

/// A command they are sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sent {
    /// Whose command it is.
    pub vendor: u16,
    /// The feature.
    pub feature: u8,
    /// The operation.
    pub operation: u8,
    /// What it does, in our words.
    pub what: &'static str,
    /// The page of the source.
    url: &'static str,
}

impl Sent {
    /// Its number, as it goes over the air.
    #[must_use]
    pub const fn command(&self) -> u16 {
        packed(self.feature, 0, self.operation)
    }
}

macro_rules! row {
    ($feature:expr, $operation:literal, $line:literal, $what:literal) => {
        Sent {
            vendor: VENDOR,
            feature: $feature,
            operation: $operation,
            what: $what,
            url: concat!(
                "https://github.com/Omega-Destroyer/PairFree/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/data/jabra/research/gaia_commands.json#L",
                $line
            ),
        }
    };
}

/// The same of Qualcomm's part, which the text names and the table of Jabra's own commands does not have.
macro_rules! music {
    ($operation:literal, $what:literal) => {
        Sent {
            vendor: QUALCOMM,
            feature: MUSIC,
            operation: $operation,
            what: $what,
            url: "https://github.com/Omega-Destroyer/PairFree/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/docs/jabra/PROTOCOL.md#L157",
        }
    };
}

/// Every command they are sent. Closed on purpose: what a press does (feature 13 and 9), the level of noise cancelling (12) and of the own voice
/// (3, operation 3), whose stronger end nobody names, and the reminder while muted (16, operation 10), for which the vendor's app itself sends
/// another command.
#[rustfmt::skip]
pub static SENT: &[Sent] = &[
    row!(FEATURES, 1, "419", "ask which features there are"),
    row!(REGISTER, 1, "177", "ask to be told about changes of a feature"),
    row!(BATTERY, 1, "11", "ask for the battery levels"),
    row!(SOUND_MODES, 4, "334", "ask for the noise mode"),
    row!(SOUND_MODES, 5, "338", "change the noise mode"),
    row!(SOUND_MODES, 6, "342", "ask what the button goes through"),
    row!(SOUND_MODES, 7, "346", "change what the button goes through"),
    row!(HEAR_THROUGH, 1, "60", "ask whether HearThrough is on"),
    row!(HEAR_THROUGH, 2, "64", "change whether HearThrough is on"),
    row!(HEAR_THROUGH, 3, "76", "ask for the HearThrough level"),
    row!(HEAR_THROUGH, 4, "80", "change the HearThrough level"),
    row!(HEAR_THROUGH, 5, "68", "ask what the music does during HearThrough"),
    row!(HEAR_THROUGH, 6, "72", "change what the music does during HearThrough"),
    row!(HEAR_THROUGH, 7, "84", "ask for the highest HearThrough level"),
    row!(SIDETONE, 1, "285", "ask whether you hear your own voice in calls"),
    row!(SIDETONE, 2, "289", "change whether you hear your own voice in calls"),
    row!(WORN, 1, "109", "ask for in-ear detection"),
    row!(WORN, 2, "113", "change in-ear detection"),
    row!(WORN, 3, "117", "ask whether an earbud put in answers a call"),
    row!(WORN, 4, "121", "change whether an earbud put in answers a call"),
    row!(WORN, 5, "125", "ask whether an earbud taken out mutes"),
    row!(WORN, 6, "129", "change whether an earbud taken out mutes"),
    row!(WORN, 7, "133", "ask whether the music pauses when an earbud is taken out"),
    row!(WORN, 8, "137", "change whether the music pauses when an earbud is taken out"),
    row!(HIGHEST_GAINS, 2, "227", "ask how far each band of the equalizer goes"),
    music!(5, "ask for the bands of the equalizer"),
    music!(6, "change the gains of the equalizer"),
];

/// The number of a command, as it goes over the air.
const fn packed(feature: u8, kind: u16, operation: u8) -> u16 {
    ((feature as u16) << 9) | (kind << 7) | operation as u16
}

/// The feature and the operations that ask for a setting and change it.
const fn of_extra(extra: Extra) -> Option<(u8, u8, u8)> {
    Some(match extra {
        Extra::NoiseModes => (SOUND_MODES, 4, 5),
        Extra::ButtonModes => (SOUND_MODES, 6, 7),
        Extra::HearThroughAlone => (HEAR_THROUGH, 1, 2),
        Extra::HearThroughMusic => (HEAR_THROUGH, 5, 6),
        Extra::OwnVoice => (SIDETONE, 1, 2),
        Extra::AnswerByWearing => (WORN, 3, 4),
        Extra::MuteByTakingOut => (WORN, 5, 6),
        Extra::OneEarbudHearThrough
        | Extra::Sidetone
        | Extra::CallSound
        | Extra::CallVolume
        | Extra::MuteReminder
        | Extra::SleepTimer
        | Extra::Announcements
        | Extra::OlderNoiseControl
        | Extra::NoiseCancelling
        | Extra::NoiseCancellingLevel
        | Extra::OlderHearThrough
        | Extra::SixHearThroughLevels
        | Extra::SevenHearThroughLevels
        | Extra::PauseWhenApart
        | Extra::VoicePrompts
        | Extra::SmallSidetone
        | Extra::LongSleepTimer
        | Extra::CallerName
        | Extra::Vibration
        | Extra::ButtonSounds
        | Extra::BusyLight
        | Extra::Ringtone => return None,
    })
}

const fn of_switch(switch: Switch) -> Option<(u8, u8, u8)> {
    match switch {
        Switch::InEarDetection => Some((WORN, 1, 2)),
        Switch::AutoPause => Some((WORN, 7, 8)),
        Switch::ReduceWind => None,
    }
}

const fn on_off(on: bool) -> u8 {
    if on { ON } else { OFF }
}

/// The value at `place`, as the earbuds report it.
fn value_of(extra: Extra, place: u8) -> Option<Vec<u8>> {
    if place >= extra.places() || of_extra(extra).is_none() {
        return None;
    }
    Some(if extra == Extra::ButtonModes {
        BUTTON.get(usize::from(place))?.to_vec()
    } else if extra == Extra::NoiseModes {
        vec![place]
    } else if extra == Extra::HearThroughMusic {
        // 1 mixes the music in, 2 does not.
        vec![place.checked_add(1)?]
    } else {
        vec![on_off(place == 1)]
    })
}

/// The feature, the operation and the payload of a request, if they know it.
fn parts(request: Request) -> Option<(u8, u8, Vec<u8>)> {
    // The vendor's app puts a byte of 0 into the questions of this one feature.
    let ask = |feature, operation| {
        let payload = if feature == HEAR_THROUGH {
            vec![0]
        } else {
            Vec::new()
        };
        (feature, operation, payload)
    };
    Some(match request {
        Request::Features => ask(FEATURES, 1),
        Request::Reports(feature) if REPORTS.contains(&feature) => (REGISTER, 1, vec![feature]),
        Request::Battery => ask(BATTERY, 1),
        Request::Level => ask(HEAR_THROUGH, 3),
        Request::HighestLevel => ask(HEAR_THROUGH, 7),
        Request::HighestGains => ask(HIGHEST_GAINS, 2),
        Request::Equalizer => (MUSIC, 5, RANGE.to_vec()),
        Request::SetGains(bands, gains) if bands.fits(gains) => {
            let gains = gains.into_iter().flat_map(i16::to_be_bytes);
            (MUSIC, 6, RANGE.into_iter().chain(gains).collect())
        }
        // 0 is the strongest.
        Request::SetLevel(level) => (HEAR_THROUGH, 4, vec![LEVELS.checked_sub(level.get())?]),
        Request::Switch(switch) => {
            let (feature, get, _) = of_switch(switch)?;
            ask(feature, get)
        }
        Request::SetSwitch(switch, on) => {
            let (feature, _, set) = of_switch(switch)?;
            (feature, set, vec![on_off(on)])
        }
        Request::Extra(extra) => {
            let (feature, get, _) = of_extra(extra)?;
            ask(feature, get)
        }
        Request::SetExtra { extra, place, .. } => {
            let (feature, _, set) = of_extra(extra)?;
            (feature, set, value_of(extra, place)?)
        }
        Request::Reports(_)
        | Request::SetGains(..)
        | Request::ProductId
        | Request::Firmware
        | Request::Subscribe
        | Request::Mode
        | Request::SetMode(_)
        | Request::EqualizerOn
        | Request::SetEqualizer(_)
        | Request::SetCurve(_) => return None,
    })
}

/// Whose command a request is.
const fn vendor(request: Request) -> u16 {
    if matches!(request, Request::Equalizer | Request::SetGains(..)) {
        QUALCOMM
    } else {
        VENDOR
    }
}

/// The feature a request needs, of those the earbuds list; `None` for one that these earbuds are never sent. They list Jabra's own, so
/// the bands need the one that says how far they go.
#[must_use]
pub fn feature(request: Request) -> Option<u8> {
    let (feature, _, _) = parts(request)?;
    Some(if vendor(request) == QUALCOMM {
        HIGHEST_GAINS
    } else {
        feature
    })
}

/// The entry of the list a request has.
fn listed(request: Request) -> Option<&'static Sent> {
    let (feature, operation, _) = parts(request)?;
    let own = (vendor(request), feature, operation);
    SENT.iter()
        .find(|s| (s.vendor, s.feature, s.operation) == own)
}

/// The bytes of a request to these earbuds: the only way to build any.
///
/// # Errors
/// [`Refusal`] for a request they do not know.
pub fn encode(request: Request) -> Result<Vec<u8>, Refusal> {
    let (feature, operation, payload) = parts(request).ok_or(Refusal::NotListed(0, 0))?;
    let refused = Refusal::NotListed(feature, operation);
    if listed(request).is_none() {
        return Err(refused);
    }
    crate::gaia::assemble(vendor(request), packed(feature, 0, operation), &payload).ok_or(refused)
}

/// The command of a request, and what it rests on: the vendor's own app.
#[must_use]
pub fn rests_on(change: Request) -> Option<(u16, Basis)> {
    let row = listed(change)?;
    let id = row.command();
    Some((
        id,
        Basis::Official {
            app: "Jabra Sound+ 5.22.0",
            place: "its plugins for Qualcomm's frames (V3...Plugin), the command and the values of its enumeration",
            read_in: Source::Command {
                name: row.what,
                id,
                url: row.url,
                date: "2026-12-29",
            },
        },
    ))
}

/// Whether a frame is a report of a change, and of which feature.
#[must_use]
pub fn report(frame: &Frame) -> Option<u8> {
    let kind = (frame.command >> 7) & 3;
    let feature = u8::try_from(frame.command >> 9).ok()?;
    (frame.vendor == VENDOR && kind == REPORT && REPORTS.contains(&feature)).then_some(feature)
}

/// Whether a report of this feature is about the batteries.
#[must_use]
pub const fn is_battery(feature: u8) -> bool {
    feature == BATTERY
}

/// What `frame` says to `request`.
#[must_use]
pub fn answer(request: Request, frame: &Frame) -> Answer {
    let Some((feature, operation, _)) = parts(request) else {
        return Answer::Unrelated;
    };
    let is =
        |kind| frame.vendor == vendor(request) && frame.command == packed(feature, kind, operation);
    if is(REFUSED) {
        return Answer::Refused(frame.payload.first().copied().unwrap_or_default());
    }
    if !is(REPLY) {
        return Answer::Unrelated;
    }
    match request {
        Request::SetSwitch(..)
        | Request::SetExtra { .. }
        | Request::SetLevel(_)
        | Request::SetGains(..)
        | Request::Reports(_) => Answer::Acknowledged,
        Request::Features
        | Request::Battery
        | Request::Level
        | Request::HighestLevel
        | Request::HighestGains
        | Request::Switch(_)
        | Request::Extra(_)
        | Request::ProductId
        | Request::Firmware
        | Request::Subscribe
        | Request::Mode
        | Request::SetMode(_)
        | Request::Equalizer
        | Request::EqualizerOn
        | Request::SetEqualizer(_)
        | Request::SetCurve(_) => Answer::Value(value(request, &frame.payload)),
    }
}

fn value(request: Request, payload: &[u8]) -> Value {
    match (request, payload) {
        // Whether more follow, then each feature with its version. What would follow is not asked for, so it is not offered.
        (Request::Features, [_, rest @ ..]) if rest.len().is_multiple_of(2) => {
            Value::Features(rest.iter().copied().step_by(2).collect())
        }
        (Request::Battery, [left, right, rest @ ..]) if rest.len() <= 1 => {
            Value::Battery(Battery {
                holder: *left,
                other: Some(*right),
                // Another value says that the case is not there.
                case: rest.first().copied().filter(|level| *level <= 100),
            })
        }
        (Request::HighestLevel, [highest]) => Value::HighestLevel(*highest),
        (Request::HighestGains, [first, last, gains @ ..]) if [*first, *last] == RANGE => gains
            .try_into()
            .map_or(Value::OtherCurve, Value::HighestGains),
        (Request::Equalizer, [first, last, bands @ ..]) if [*first, *last] == RANGE => {
            gains(bands).unwrap_or(Value::OtherCurve)
        }
        // Another number of bands, or none.
        (Request::HighestGains | Request::Equalizer, [_, _, ..]) => Value::OtherCurve,
        (Request::Level, [level]) => Value::Level(
            LEVELS
                .checked_sub(*level)
                .and_then(HearThroughLevel::new)
                .ok_or(*level),
        ),
        (Request::Switch(_), [NOT_THERE]) => Value::Missing,
        (Request::Switch(switch), [value]) => Value::Switch(
            switch,
            match *value {
                ON => Ok(true),
                OFF => Ok(false),
                other => Err(other),
            },
        ),
        (Request::Extra(extra), [NOT_THERE]) if !matches!(extra, Extra::NoiseModes) => {
            Value::Missing
        }
        (Request::Extra(extra), _) => Value::Extra {
            extra,
            place: place_of(extra, payload),
            last: None,
        },
        (
            Request::Features
            | Request::Battery
            | Request::HighestLevel
            | Request::HighestGains
            | Request::SetGains(..)
            | Request::Level
            | Request::Switch(_)
            | Request::Reports(_)
            | Request::ProductId
            | Request::Firmware
            | Request::Subscribe
            | Request::Mode
            | Request::SetMode(_)
            | Request::SetLevel(_)
            | Request::SetSwitch(..)
            | Request::SetExtra { .. }
            | Request::Equalizer
            | Request::EqualizerOn
            | Request::SetEqualizer(_)
            | Request::SetCurve(_),
            _,
        ) => Value::Malformed(payload.len()),
    }
}

/// The bands of the equalizer: seven bytes for each, the centre in hertz, the width, the kind of filter and the gain.
fn gains(bands: &[u8]) -> Option<Value> {
    let (bands, []) = bands.as_chunks::<7>() else {
        return None;
    };
    let bands: &[[u8; 7]; COUNT] = bands.try_into().ok()?;
    let hertz = bands.map(|[c1, c0, ..]| u16::from_be_bytes([c1, c0]));
    let gains = bands.map(|[.., g1, g0]| i16::from_be_bytes([g1, g0]));
    Some(Value::Gains(hertz, gains))
}

/// The place of a value the earbuds report. The modes of the button can come in any order.
fn place_of(extra: Extra, payload: &[u8]) -> Result<u8, Unknown> {
    let sorted = |modes: &[u8]| {
        let mut modes = modes.to_vec();
        modes.sort_unstable();
        modes
    };
    let reported = sorted(payload);
    (0..extra.places())
        .find(|place| value_of(extra, *place).is_some_and(|value| sorted(&value) == reported))
        .ok_or(match payload {
            [value] => Unknown::Value(*value),
            _ => Unknown::Length(payload.len()),
        })
}

/// Whether this app has steps for a `HearThrough` with this highest level.
#[must_use]
pub const fn levels_known(highest: u8) -> bool {
    highest == LEVELS
}

#[cfg(test)]
mod tests;
