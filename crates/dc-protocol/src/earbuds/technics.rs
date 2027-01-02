//! Technics.
//!
//! derived-upstream: PairFree 67877f47, `docs/technics/PROTOCOL.md` and `data/technics/`, which read Technics Audio Connect
//! 5.0.1 and name its classes; and benk7557/technics-az100-windows-app fe4ce85, `docs/PROTOCOL.md`, which recorded that app
//! with a real `EAH-AZ100E` and changed noise control, adaptive noise cancelling, the ambient style and the delay on it,
//! reading each back.

use dc_core::Part;

use super::frame::Frame;
use super::models::{Body, Model};
use super::words::{Side, What};
use super::{Ask, Cell, Heard, level};

/// The model id. Nothing else is asked before it is known.
pub(super) const MODEL: u16 = 0x0000;
const CASE: u16 = 0x0040;
const LEADER: u16 = 0x0CD4;
const BATTERY: u16 = 0x0CD6;
/// The equalizer bank; its payload is the number of the module, 0.
const EQUALIZER: u16 = 0x0901;

pub(super) fn bank() -> Ask {
    Ask {
        command: EQUALIZER,
        payload: vec![0, 0],
    }
}

pub(super) fn batteries(model: &Model) -> Vec<Ask> {
    let battery = |role| Ask {
        command: BATTERY,
        payload: vec![role],
    };
    match model.body {
        Body::Earbuds => vec![Ask::read(LEADER), battery(0), battery(1), Ask::read(CASE)],
        Body::EarbudsOnly => vec![Ask::read(LEADER), battery(0), battery(1)],
        Body::Headphones | Body::OneLevel => vec![battery(0)],
    }
}

pub(super) fn heard(model: &Model, frame: &Frame) -> Vec<Heard> {
    if frame.command == EQUALIZER {
        return match frame.payload.as_slice() {
            [0, 0, 0, bank, ..] => vec![Heard::Setting(What::Equalizer, *bank)],
            [0, 0, _, ..] => vec![Heard::Refused],
            _ => Vec::new(),
        };
    }
    let body = match frame.payload.as_slice() {
        [0, body @ ..] => body,
        [_, ..] => return vec![Heard::Refused],
        [] => return Vec::new(),
    };
    let one = match (frame.command, body) {
        (MODEL, [low, high, ..]) => {
            Heard::Model(format!("{:04X}", u16::from_le_bytes([*low, *high])))
        }
        (LEADER, [0, ..]) => Heard::Leader(Side::Left),
        (LEADER, [1, ..]) => Heard::Leader(Side::Right),
        (BATTERY, [role @ (0 | 1), raw, ..]) => match model.body {
            Body::Headphones | Body::OneLevel => cell(Part::Single, *raw),
            Body::Earbuds | Body::EarbudsOnly => Heard::Role {
                leads: *role == 0,
                level: level(*raw),
            },
        },
        (CASE, [raw, ..]) => cell(Part::Case, *raw),
        (0x000A, [mode, _, _]) => Heard::Setting(What::Noise, *mode),
        (0x0021, [style, _]) => Heard::Setting(What::Ambient, *style),
        (0x0067, [on, ..]) => Heard::Setting(What::AdaptiveCancelling, *on),
        (0x003A, [delay, ..]) => Heard::Setting(What::Delay, *delay),
        (0x0006, [0, _, ..]) => Heard::Setting(What::AutoOff, 0),
        (0x0006, [1, minutes, ..]) => Heard::Setting(What::AutoOff, *minutes),
        _ => return Vec::new(),
    };
    vec![one]
}

const fn cell(part: Part, raw: u8) -> Heard {
    Heard::Battery(Cell {
        part,
        level: level(raw),
        charging: None,
    })
}

pub(super) fn change(what: What, byte: u8, last: Option<&[u8]>) -> Option<Vec<u8>> {
    match what {
        // The strength of noise cancelling and of the outside sound go back as they were told.
        What::Noise => match last? {
            [0, _, cancelling @ 1..=100, ambient @ 1..=100] => {
                Some(vec![byte, *cancelling, *ambient])
            }
            _ => None,
        },
        // The app sends the style twice; the second one is for the music.
        What::Ambient => Some(vec![byte, byte]),
        What::Equalizer => Some(vec![0, 0, byte]),
        // The app sends five minutes with "off".
        What::AutoOff if byte == 0 => Some(vec![0, 5]),
        What::AutoOff => Some(vec![1, byte]),
        What::Cancelling
        | What::Curve
        | What::GameMode
        | What::MovieMode
        | What::SpatialAudio
        | What::DynamicEq
        | What::Bass
        | What::TwoDevices
        | What::InEar
        | What::Touch
        | What::Microphone
        | What::Connection
        | What::TakenOut
        | What::AdaptiveCancelling
        | What::Delay
        | What::WindNoise
        | What::AdaptiveSound
        | What::Loudness
        | What::BassLevel
        | What::Sharing
        | What::Alerts
        | What::AlertBaby
        | What::AlertDog
        | What::AlertSiren
        | What::OneEarbud
        | What::CaseTones
        | What::VoiceAware
        | What::Prompts
        | What::CallNoise
        | What::Mistouch
        | What::HoldVolume
        | What::SwapSides
        | What::DropAlert
        | What::OneEarStereo
        | What::ButtonSounds
        | What::BusyLight
        | What::RefuseCalls
        | What::MuteReminder
        | What::LiftToMute
        | What::Key(_) => Some(vec![byte]),
    }
}
