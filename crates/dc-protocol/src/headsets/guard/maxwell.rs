//! What an Audeze Maxwell's dongle may be sent: a list of its own, beside [`super::SENT`], because its
//! frames are of another kind (Airoha's RACE packets in HID report 6).
//!
//! [`encode`] is the only way to a [`Frame`] for it, and checks the finished bytes against [`SENT`] and
//! [`NEVER_SENT`]. The sources are in `docs/headset-id-audit.md`, "Audeze Maxwell".

use super::{Frame, Refusal};
use crate::headsets::models::{Extra, Family, Model};
use crate::wire::{Basis, Source};

/// The report the requests go out in.
pub const REPORT: u8 = 0x06;
/// The route byte: on to the headset.
const HEADSET: u8 = 0x80;
/// The route byte: the dongle itself.
const DONGLE: u8 = 0x00;

/// The RACE commands: read and write a setting, read and write a parameter, the battery.
const SET_KEY: u16 = 0x0900;
const GET_KEY: u16 = 0x0901;
const SET_PARAMETER: u16 = 0x2C82;
const GET_PARAMETER: u16 = 0x2C83;
const BATTERY: u16 = 0x0CD6;

/// Setting keys.
pub(crate) const KEY_PRESET: u8 = 0x00;
pub(crate) const KEY_PROMPTS: u8 = 0x20;
pub(crate) const KEY_NOISE_FILTER: u8 = 0x24;
pub(crate) const KEY_LIMITER: u8 = 0x28;
pub(crate) const KEY_SIDETONE_LEVEL: u8 = 0x2C;
/// Parameters.
pub(crate) const PARAM_POWER_OFF: u8 = 0x01;
pub(crate) const PARAM_SIDETONE_ON: u8 = 0x07;

/// The loudest voice prompts; 0 is off. Another project's code goes up to 100, the maker's app does not.
pub const PROMPTS_MAX: u8 = 15;
/// The loudest sidetone level.
pub const SIDETONE_MAX: u8 = 31;
/// The equalizer presets, by their number minus 1, as the maker's app names them.
pub const PRESETS: [&str; 10] = [
    "Audeze",
    "Treble Boost",
    "Bass Boost",
    "Immersive",
    "Competition",
    "Footsteps",
    "Preset 1",
    "Preset 2",
    "Preset 3",
    "Preset 4",
];
/// The power-off times the maker's app offers, in minutes; 0 is never. Its 360 is left out: it does not
/// fit the byte the app keeps minutes in.
pub const MINUTES: &[u8] = &[0, 5, 10, 15, 30, 45, 60, 90, 120, 240];

/// What can be asked. Nothing else makes a frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ask {
    /// The headset's battery level.
    Battery,
    /// The same question to the dongle itself: any answer shows that the dongle is working.
    Dongle,
    /// The sidetone level.
    SidetoneLevel,
    /// Whether sidetone is on.
    SidetoneOn,
    /// The power-off timer.
    PowerOff,
    /// The equalizer preset.
    Preset,
    /// Whether the volume limiter is on. It is never written.
    Limiter,
    /// The noise filter of the microphone.
    NoiseFilter,
    /// How loud the spoken messages are.
    Prompts,
    /// Sets the sidetone level, 1 to [`SIDETONE_MAX`].
    SetSidetoneLevel(u8),
    /// Switches sidetone. The headset toggles on any write, so write it only when it differs.
    SetSidetoneOn(bool),
    /// Sets the power-off timer, in minutes; 0 is never.
    SetPowerOff(u8),
    /// Selects the equalizer preset, 1 to 10.
    SetPreset(u8),
    /// Sets the noise filter: 0 off, 1 low, 2 high.
    SetNoiseFilter(u8),
    /// Sets the loudness of the spoken messages, 0 (off) to [`PROMPTS_MAX`].
    SetPrompts(u8),
}

impl Ask {
    /// The route it goes out on; its reply has the same.
    #[must_use]
    pub const fn route(self) -> u8 {
        match self {
            Self::Dongle => DONGLE,
            Self::Battery
            | Self::SidetoneLevel
            | Self::SidetoneOn
            | Self::PowerOff
            | Self::Preset
            | Self::Limiter
            | Self::SetSidetoneLevel(_)
            | Self::SetSidetoneOn(_)
            | Self::SetPowerOff(_)
            | Self::NoiseFilter
            | Self::Prompts
            | Self::SetPrompts(_)
            | Self::SetPreset(_)
            | Self::SetNoiseFilter(_) => HEADSET,
        }
    }
}

/// What a command's value may be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Values {
    /// It takes none.
    None,
    /// One byte of this range.
    Range(u8, u8),
    /// The timer: whether on, and the seconds, both as two bytes, the whole twice.
    Timer,
}

/// A command we send.
#[derive(Debug, Clone, Copy)]
pub struct Sent {
    /// The RACE command id.
    pub command: u16,
    /// The route it is sent on.
    pub route: u8,
    /// The setting key or parameter (0 for the battery).
    pub key: u8,
    /// What it does.
    pub name: &'static str,
    /// The value it takes.
    pub values: Values,
    /// What it rests on.
    pub basis: Basis,
}

/// `aravance/audezectl` f6dc2c5, Apache-2.0: a published reading of Audeze's Android app
/// (com.audeze.penrose 1.0.119) by class, checked on a Maxwell `3329:4B19`, firmware 1.0.1.51.
macro_rules! audezectl {
    ($name:literal, $id:expr, $line:literal) => {
        Source::Command {
            name: $name,
            id: $id,
            url: concat!(
                "https://github.com/aravance/audezectl/blob/f6dc2c57416c084963f0b02c781454aafd487ae0/docs/PROTOCOL.md?plain=1#",
                $line
            ),
            date: "2026-12-25",
        }
    };
}

/// A command the maker's app has, read at `class`.
const fn app(class: &'static str, read_in: Source) -> Basis {
    Basis::Official {
        app: "Audeze Android app com.audeze.penrose 1.0.119",
        place: class,
        read_in,
    }
}

const fn sent(
    (command, route, key): (u16, u8, u8),
    name: &'static str,
    values: Values,
    basis: Basis,
) -> Sent {
    Sent {
        command,
        route,
        key,
        name,
        values,
        basis,
    }
}

/// The dongle's own answer to the battery question, with an error status, as two programs saw it.
const ALIVE: Basis = Basis::Separate([
    Source::Command {
        name: "liveness request",
        id: BATTERY,
        url: "https://github.com/GregDuhamel/HeadsetBatteryIndicator/blob/eab31d68a5585d9f0a70725c4a843d4f58657183/src/maxwell/frame.rs#L21-L29",
        date: "2026-12-25",
    },
    Source::Command {
        name: "battery error on route 0",
        id: BATTERY,
        url: "https://github.com/junaydirfan/audezeforlinux/blob/e158a4e8ea85eeb07d0f3acd55885340eb81c80e/docs/PROTOCOL.md?plain=1#L102",
        date: "2026-12-25",
    },
]);

/// The noise filter is not in the Android app. Its values are from the maker's program for computers, and were changed and read
/// back on a real Maxwell 2 (audezeforlinux e158a4e) and a first one (audezectl f6dc2c5, `docs/PROTOCOL.md` L26, L203).
const fn filter(command: u16) -> Basis {
    Basis::Official {
        app: "Audeze HQ 1.2.48",
        place: "noise filter, setting 0x24",
        read_in: Source::Command {
            name: "noise filter",
            id: command,
            url: "https://github.com/junaydirfan/audezeforlinux/blob/e158a4e8ea85eeb07d0f3acd55885340eb81c80e/docs/PROTOCOL.md?plain=1#L136",
            date: "2026-12-26",
        },
    }
}

/// Every command we send to a Maxwell.
pub static SENT: &[Sent] = &[
    sent(
        (BATTERY, HEADSET, 0),
        "battery",
        Values::None,
        app(
            "RaceId RACE_BLUETOOTH_TWS_GET_BATTERY",
            audezectl!("battery level", BATTERY, "L162"),
        ),
    ),
    sent((BATTERY, DONGLE, 0), "dongle", Values::None, ALIVE),
    sent(
        (GET_KEY, HEADSET, KEY_SIDETONE_LEVEL),
        "sidetone level",
        Values::None,
        app(
            "RaceId RACE_HOSTAUDIO_MMI_GET_ENUM, sidetone level key 0x2C",
            audezectl!("sidetone level", GET_KEY, "L207"),
        ),
    ),
    sent(
        (GET_PARAMETER, HEADSET, PARAM_SIDETONE_ON),
        "sidetone on",
        Values::None,
        app(
            "Airoha MmiStageSetSidetoneState",
            audezectl!("sidetone on/off", GET_PARAMETER, "L211"),
        ),
    ),
    sent(
        (GET_PARAMETER, HEADSET, PARAM_POWER_OFF),
        "power-off timer",
        Values::None,
        app(
            "setAutoShutDown, SettingsFragment",
            audezectl!("auto power-off", GET_PARAMETER, "L209"),
        ),
    ),
    sent(
        (GET_KEY, HEADSET, KEY_PRESET),
        "equalizer preset",
        Values::None,
        app(
            "EqualizerViewModel",
            audezectl!("EQ preset", GET_KEY, "L200"),
        ),
    ),
    sent(
        (GET_KEY, HEADSET, KEY_LIMITER),
        "volume limiter",
        Values::None,
        app(
            "getInEuropeState",
            audezectl!("volume limiter", GET_KEY, "L205"),
        ),
    ),
    sent(
        (SET_KEY, HEADSET, KEY_SIDETONE_LEVEL),
        "sidetone level",
        Values::Range(1, SIDETONE_MAX),
        app(
            "AirohaHeadsetControlsManagerImpl, sidetone level key 0x2C",
            audezectl!("sidetone level", SET_KEY, "L207"),
        ),
    ),
    sent(
        (SET_PARAMETER, HEADSET, PARAM_SIDETONE_ON),
        "sidetone on",
        Values::Range(0, 1),
        app(
            "Airoha MmiStageSetSidetoneState",
            audezectl!("sidetone on/off", SET_PARAMETER, "L211"),
        ),
    ),
    sent(
        (SET_PARAMETER, HEADSET, PARAM_POWER_OFF),
        "power-off timer",
        Values::Timer,
        app(
            "setAutoShutDown, SettingsFragment",
            audezectl!("auto power-off", SET_PARAMETER, "L209"),
        ),
    ),
    sent(
        (SET_KEY, HEADSET, KEY_PRESET),
        "equalizer preset",
        Values::Range(1, 10),
        app(
            "EqualizerViewModel",
            audezectl!("EQ preset", SET_KEY, "L200"),
        ),
    ),
    sent(
        (GET_KEY, HEADSET, KEY_PROMPTS),
        "loudness of the voice prompts",
        Values::None,
        app(
            "fragment_settings.xml, voice prompt level",
            audezectl!("voice prompt level", GET_KEY, "L201"),
        ),
    ),
    sent(
        (SET_KEY, HEADSET, KEY_PROMPTS),
        "loudness of the voice prompts",
        Values::Range(0, PROMPTS_MAX),
        app(
            "fragment_settings.xml, voice prompt level",
            audezectl!("voice prompt level", SET_KEY, "L201"),
        ),
    ),
    sent(
        (GET_KEY, HEADSET, KEY_NOISE_FILTER),
        "noise filter",
        Values::None,
        filter(GET_KEY),
    ),
    sent(
        (SET_KEY, HEADSET, KEY_NOISE_FILTER),
        "noise filter",
        Values::Range(0, 2),
        filter(SET_KEY),
    ),
];

/// Whether `model` has what `ask` is about: a Maxwell 2 has no limiter to read, and its timer is not changed.
fn has(model: &Model, ask: Ask) -> bool {
    match ask {
        Ask::Limiter => model.limiter,
        Ask::PowerOff | Ask::SetPowerOff(_) => model.power_off.is_change(),
        Ask::NoiseFilter | Ask::SetNoiseFilter(_) => model.extra(Extra::NoiseFilter).is_some(),
        Ask::Prompts | Ask::SetPrompts(_) => model.extra(Extra::VoicePrompts).is_some(),
        Ask::Battery
        | Ask::Dongle
        | Ask::SidetoneLevel
        | Ask::SidetoneOn
        | Ask::Preset
        | Ask::SetSidetoneLevel(_)
        | Ask::SetSidetoneOn(_)
        | Ask::SetPreset(_) => true,
    }
}

/// A command that must never be sent; `key` is `None` for every key of the command.
#[derive(Debug, Clone, Copy)]
pub struct NeverSent {
    /// The RACE command id.
    pub command: u16,
    /// The setting key or parameter.
    pub key: Option<u8>,
    /// Why not.
    pub why: &'static str,
}

const fn never(command: u16, key: Option<u8>, why: &'static str) -> NeverSent {
    NeverSent { command, key, why }
}

/// Commands we know and must never send. Many are from audezectl f6dc2c5, `docs/PROTOCOL.md` L150-L174.
pub static NEVER_SENT: &[NeverSent] = &[
    never(0x0402, None, "it writes the flash memory"),
    never(0x0404, None, "it erases the flash memory"),
    never(0x1680, None, "raw access to the memory"),
    never(0x1681, None, "raw access to the memory"),
    never(SET_KEY, Some(KEY_LIMITER), "it can raise the volume limit"),
    never(SET_KEY, Some(0x25), "it moves the balance of the earcups"),
    never(SET_KEY, Some(0x29), "it changes the gain of one side"),
    never(SET_KEY, Some(0x2A), "it changes the gain of the other side"),
    never(0x1101, None, "key injection: it can reset to factory"),
    never(0x1C00, None, "firmware update family"),
    never(0x1C01, None, "firmware update family"),
    never(0x1C02, None, "firmware update family"),
    never(0x1C03, None, "firmware update family"),
    never(0x1C04, None, "firmware update family"),
    never(0x1C05, None, "firmware update family"),
    never(0x1C06, None, "firmware update family"),
    never(0x1C07, None, "firmware update family"),
    never(0x1C08, None, "firmware update family"),
    never(0x1C09, None, "firmware update family"),
    never(0x1C0A, None, "firmware update family"),
    never(0x0A01, None, "it writes the headset's stored data"),
    never(0x0A03, None, "it works on the headset's stored data"),
    never(0x0A0D, None, "it writes the headset's stored data"),
    never(0x0E03, None, "it loads equalizer coefficients"),
    never(0x030E, None, "it loads equalizer coefficients"),
];

/// Makes the report for `ask`, without padding.
fn build(ask: Ask) -> Option<Vec<u8>> {
    let (command, route, key, value): (u16, u8, u8, Vec<u8>) = match ask {
        Ask::Battery => (BATTERY, HEADSET, 0, vec![]),
        Ask::Dongle => (BATTERY, DONGLE, 0, vec![]),
        Ask::SidetoneLevel => (GET_KEY, HEADSET, KEY_SIDETONE_LEVEL, vec![]),
        Ask::SidetoneOn => (GET_PARAMETER, HEADSET, PARAM_SIDETONE_ON, vec![]),
        Ask::PowerOff => (GET_PARAMETER, HEADSET, PARAM_POWER_OFF, vec![]),
        Ask::Preset => (GET_KEY, HEADSET, KEY_PRESET, vec![]),
        Ask::Limiter => (GET_KEY, HEADSET, KEY_LIMITER, vec![]),
        Ask::SetSidetoneLevel(level) => (SET_KEY, HEADSET, KEY_SIDETONE_LEVEL, vec![level]),
        Ask::SetSidetoneOn(on) => (
            SET_PARAMETER,
            HEADSET,
            PARAM_SIDETONE_ON,
            vec![u8::from(on)],
        ),
        Ask::SetPowerOff(minutes) => (SET_PARAMETER, HEADSET, PARAM_POWER_OFF, timer(minutes)?),
        Ask::SetPreset(number) => (SET_KEY, HEADSET, KEY_PRESET, vec![number]),
        Ask::NoiseFilter => (GET_KEY, HEADSET, KEY_NOISE_FILTER, vec![]),
        Ask::SetNoiseFilter(level) => (SET_KEY, HEADSET, KEY_NOISE_FILTER, vec![level]),
        Ask::Prompts => (GET_KEY, HEADSET, KEY_PROMPTS, vec![]),
        Ask::SetPrompts(level) => (SET_KEY, HEADSET, KEY_PROMPTS, vec![level]),
    };
    let [low, high] = command.to_le_bytes();
    // The battery question has one byte of 0 after the command; the others the key and a 0.
    let mut body = vec![low, high, key];
    if command != BATTERY {
        body.push(0);
    }
    body.extend(value);
    let length = u8::try_from(body.len()).ok()?;
    let mut out = vec![REPORT, length.checked_add(4)?, route, 0x05, 0x5A, length, 0];
    out.extend(body);
    Some(out)
}

/// The value of the timer: on or off, the seconds, and both again.
fn timer(minutes: u8) -> Option<Vec<u8>> {
    let [low, high] = u16::from(minutes).checked_mul(60)?.to_le_bytes();
    let half = [u8::from(minutes > 0), 0, low, high];
    Some([half, half].concat())
}

/// Whether the finished bytes are a listed command with a listed value.
fn check(bytes: &[u8]) -> Result<(), Refusal> {
    let [REPORT, fragment, route, 0x05, 0x5A, length, 0, body @ ..] = bytes else {
        return Err(Refusal::NotListed(u32::MAX));
    };
    let [low, high, key, rest @ ..] = body else {
        return Err(Refusal::NotListed(u32::MAX));
    };
    let command = u16::from_le_bytes([*low, *high]);
    if usize::from(*length) != body.len() || usize::from(*fragment) != body.len().saturating_add(4)
    {
        return Err(Refusal::NotListed(u32::from(command)));
    }
    let denied = |n: &&NeverSent| n.command == command && n.key.is_none_or(|k| k == *key);
    if let Some(n) = NEVER_SENT.iter().find(denied) {
        return Err(Refusal::NeverSent(n.why));
    }
    let listed = |s: &&Sent| s.command == command && s.route == *route && s.key == *key;
    let sent = SENT
        .iter()
        .find(listed)
        .ok_or(Refusal::NotListed(u32::from(command)))?;
    let value = match (command, rest) {
        (BATTERY, []) => &[][..],
        (_, [0, value @ ..]) => value,
        _ => return Err(Refusal::Value(u32::from(command))),
    };
    let fits = match sent.values {
        Values::None => value.is_empty(),
        Values::Range(low, high) => matches!(value, [v] if (low..=high).contains(v)),
        Values::Timer => MINUTES.iter().any(|m| timer(*m).as_deref() == Some(value)),
    };
    fits.then_some(()).ok_or(Refusal::Value(u32::from(command)))
}

/// Makes the report for `ask` to a Maxwell's dongle.
///
/// # Errors
/// [`Refusal`] for another model, or a value that is not on the list.
pub fn encode(model: &Model, ask: Ask) -> Result<Frame, Refusal> {
    if model.family != Family::AudezeMaxwell {
        return Err(Refusal::NotOnModel("it is not an Audeze Maxwell"));
    }
    if !has(model, ask) {
        return Err(Refusal::NotOnModel("this model does not have it here"));
    }
    let bytes = build(ask).ok_or(Refusal::Value(u32::MAX))?;
    check(&bytes)?;
    Ok(Frame { bytes })
}

#[cfg(test)]
mod tests;
