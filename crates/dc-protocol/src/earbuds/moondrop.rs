//! Moondrop.
//!
//! What real earbuds did, by projects that do not build on each other (`docs/earbuds-id-audit.md`, "Moondrop"): the
//! Space Travel 2 (herikk04/moondrop-pc `4198d9a`, guwen777/Mooncontroller `681c2bb`, `PairFree` 67877f47 issue 316), the
//! first Space Travel (shitodcy/moondrop-space-travel-linux `2e1c917`), EDGE, EVO 2, Pudding and MIRAGE
//! (ARelaxedScholar/jericho-falls `ab7bd18`, huime180/MiuixMoondrop `7ef7b02`).

use dc_core::Part;

use super::frame::Frame;
use super::models::{Body, Model};
use super::words::What;
use super::{Ask, Cell, Heard, level, text};

/// Which version of the frames is spoken; the makers' app asks it first, of another vendor.
pub(super) const HELLO: u16 = 0x0300;
const VERSION: u16 = 0x0005;
const BATTERY: u16 = 0x1A01;
const NOISE: u16 = 0x1003;
const PRESET: u16 = 0x0A02;

/// The number of the question whose answer a report repeats.
pub(super) const REPORTS: [(u16, u16); 3] = [(0x1A81, BATTERY), (0x1081, NOISE), (0x0A81, PRESET)];

pub(super) fn opening(model: &Model) -> Vec<Ask> {
    // 0 is a headband, 1 and 2 the earbuds, 3 the case.
    let parts = match model.body {
        Body::Earbuds => vec![1, 2, 3],
        Body::EarbudsOnly => vec![1, 2],
        Body::Headphones | Body::OneLevel => vec![0],
    };
    let battery = Ask {
        command: BATTERY,
        payload: parts,
    };
    vec![Ask::read(HELLO), Ask::read(VERSION), battery]
}

pub(super) fn heard(frame: &Frame) -> Vec<Heard> {
    let body = frame.payload.as_slice();
    match frame.command {
        VERSION => text(body)
            .map(|version| Heard::Firmware {
                code: None,
                version,
            })
            .into_iter()
            .collect(),
        BATTERY => body
            .as_chunks::<2>()
            .0
            .iter()
            .filter_map(|[part, raw]| {
                let part = match part {
                    0 => Part::Single,
                    1 => Part::Left,
                    2 => Part::Right,
                    3 => Part::Case,
                    _ => return None,
                };
                Some(Heard::Battery(Cell {
                    part,
                    level: level(*raw),
                    charging: None,
                }))
            })
            .collect(),
        NOISE => setting(What::Noise, body),
        PRESET => setting(What::Equalizer, body),
        _ => Vec::new(),
    }
}

fn setting(what: What, body: &[u8]) -> Vec<Heard> {
    let byte = body.first().copied();
    byte.map(|b| Heard::Setting(what, b)).into_iter().collect()
}

pub(super) fn change(what: What, byte: u8) -> Option<Vec<u8>> {
    match what {
        // Told as 0, 1, 2, and set as 1, 2, 4.
        What::Noise => Some(vec![1_u8.checked_shl(u32::from(byte))?]),
        What::Equalizer
        | What::Cancelling
        | What::Ambient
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
        | What::AutoOff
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
