//! Motorola.
//!
//! derived-upstream: PairFree 67877f47, `docs/motorola/PROTOCOL.md` sections 3, 5 and 6, which read Moto Buds 2.001 and name
//! its classes; an owner's report of moto buds 2 (`data/motorola/reports/`) shows its batteries, noise control, game mode, bass
//! and in-ear detection being answered.

use dc_core::Part;

use super::frame::Frame;
use super::words::What;
use super::{Ask, Cell, Heard, level};

const PROFILE: u16 = 0x0000;
const BATTERY: u16 = 0x0005;
const NOISE: u16 = 0x0200;
const PRESET: u16 = 0x0302;
const SPATIAL: u16 = 0x030A;
const GAME: u16 = 0x030E;
const BASS: u16 = 0x031C;
const IN_EAR: u16 = 0x0402;

/// The number of the question whose answer a report repeats.
pub(super) const REPORTS: [(u16, u16); 8] = [
    (0x0009, BATTERY),
    (0x0204, NOISE),
    (0x0308, PRESET),
    (super::motorola_eq::REPORT, super::motorola_eq::READ),
    (0x0310, SPATIAL),
    (0x0312, GAME),
    (0x031E, BASS),
    (0x040D, IN_EAR),
];

pub(super) fn opening() -> Vec<Ask> {
    vec![Ask::read(PROFILE), Ask::read(BATTERY)]
}

/// Noise control has two bytes; here each pair has a number of ours. The app takes any second byte that is not 1 for
/// noise cancelling.
const PAIRS: [[u8; 2]; 4] = [[0, 0], [1, 1], [1, 3], [2, 0]];

pub(super) fn heard(frame: &Frame) -> Vec<Heard> {
    let one = match (frame.command, frame.payload.as_slice()) {
        (BATTERY, [left, right, case, ..]) => {
            return [(Part::Left, left), (Part::Right, right), (Part::Case, case)]
                .map(|(part, raw)| battery(part, *raw))
                .to_vec();
        }
        (NOISE, [0, ..]) => Heard::Setting(What::Noise, 0),
        (NOISE, [1, 1, ..]) => Heard::Setting(What::Noise, 1),
        (NOISE, [1, _, ..]) => Heard::Setting(What::Noise, 2),
        (NOISE, [2, _, ..]) => Heard::Setting(What::Noise, 3),
        // On with head tracking is a third state, which is shown and not set.
        (SPATIAL, [1, 1, ..]) => Heard::Setting(What::SpatialAudio, 2),
        (SPATIAL, [on, _, ..]) => Heard::Setting(What::SpatialAudio, *on),
        (PRESET, [byte, ..]) => Heard::Setting(What::Equalizer, *byte),
        (GAME, [byte, ..]) => Heard::Setting(What::GameMode, *byte),
        (BASS, [byte, ..]) => Heard::Setting(What::Bass, *byte),
        (IN_EAR, [byte, ..]) => Heard::Setting(What::InEar, *byte),
        _ => return Vec::new(),
    };
    vec![one]
}

/// `FF` is one that is not there; else the top bit says that it charges.
const fn battery(part: Part, raw: u8) -> Heard {
    let there = raw != 0xFF;
    Heard::Battery(Cell {
        part,
        level: if there { level(raw & 0x7F) } else { None },
        charging: if there { Some(raw & 0x80 != 0) } else { None },
    })
}

pub(super) fn change(what: What, byte: u8) -> Option<Vec<u8>> {
    match what {
        What::Noise => PAIRS.get(usize::from(byte)).map(|p| p.to_vec()),
        What::SpatialAudio => Some(vec![byte, 0]),
        What::Equalizer
        | What::Cancelling
        | What::Ambient
        | What::Curve
        | What::GameMode
        | What::MovieMode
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
