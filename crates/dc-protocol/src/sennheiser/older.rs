// Facts (the service, the vendors, the commands and their values, and which model has which) from the maker's own app, Sennheiser
// Smart Control 4.9.4, as Omega-Destroyer/PairFree (GPL-3.0) read its product files: `docs/sennheiser/PROTOCOL.md` section 4.9 and
// `data/sennheiser/gaia2.json`, commit 67877f47, read 2026-12-29. No code or file taken.

//! The older headphones, such as the HD 450BT: the same frame as the newer ones with version 1, another service, two other vendors,
//! and other numbers for the same settings.
//!
//! They never say which model they are, so the whole Bluetooth name decides ([`model`]). Each request of
//! [`super::messages::Request`] that they know has a row in [`SENT`]; an answer comes back as the message that the newer ones would
//! have sent, with the number of the newer question, so that one session serves both. They send no reports.
//!
//! An answer has the number of the question with bit 15 set, and its payload starts with a status, 0 for success.

use super::frame::Frame;
use super::guard::Refusal;
use super::messages::{Message, PowerOff, Prompts, Request, SoundMode, Switch, decode};
use super::models::{SENNHEISER_MODELS, SennheiserModel};
use crate::model::Uuid128;

/// Their control service.
pub const OLDER_UUID: Uuid128 = Uuid128([
    0xa2, 0x12, 0x9f, 0xf3, 0x08, 0x1b, 0x4c, 0x45, 0x8a, 0xfe, 0x46, 0x9d, 0x9c, 0x48, 0x42, 0xeb,
]);
/// The version of their frames.
const VERSION: u8 = 1;
/// Sennheiser's vendor id on them.
pub const VENDOR: u16 = 0x0494;
/// The vendor id of the maker of their Bluetooth chip, for two commands about a timer.
pub const CHIP_VENDOR: u16 = 0x000A;
const ANSWER: u16 = 0x8000;

/// A command they are sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sent {
    /// The vendor.
    pub vendor: u16,
    /// The command.
    pub command: u16,
    /// The number that the newer headphones have for the same.
    newer: u16,
    /// What it does, in our words.
    pub what: &'static str,
}

const fn row(vendor: u16, command: u16, newer: u16, what: &'static str) -> Sent {
    Sent {
        vendor,
        command,
        newer,
        what,
    }
}

/// Every command they are sent. What each change rests on is in `super::rests_on`, by model.
pub static SENT: &[Sent] = &[
    row(VENDOR, 0x0182, 0x0603, "ask for the battery level"),
    row(VENDOR, 0x0786, 0x0804, "ask for the sound mode"),
    row(VENDOR, 0x0706, 0x0803, "change the sound mode"),
    row(
        VENDOR,
        0x0787,
        0x0806,
        "ask how loud your own voice is on calls",
    ),
    row(
        VENDOR,
        0x0707,
        0x0805,
        "change how loud your own voice is on calls",
    ),
    row(
        VENDOR,
        0x0781,
        0x0802,
        "ask what the device says and plays by itself",
    ),
    row(
        VENDOR,
        0x0701,
        0x0801,
        "change what the device says and plays by itself",
    ),
    row(
        VENDOR,
        0x0684,
        0x080B,
        "ask whether calls are answered by putting them on",
    ),
    row(
        VENDOR,
        0x0604,
        0x080A,
        "change whether calls are answered by putting them on",
    ),
    row(
        VENDOR,
        0x0682,
        0x080D,
        "ask whether playback pauses when they are taken off",
    ),
    row(
        VENDOR,
        0x0602,
        0x080C,
        "change whether playback pauses when they are taken off",
    ),
    row(VENDOR, 0x0184, 0x0800, "ask which codec is in use"),
    row(
        CHIP_VENDOR,
        0x0189,
        0x0601,
        "ask when the device turns itself off",
    ),
    row(
        CHIP_VENDOR,
        0x0109,
        0x0600,
        "change when the device turns itself off",
    ),
];

/// The older model with this Bluetooth name.
#[must_use]
pub fn model(name: &str) -> Option<&'static SennheiserModel> {
    SENNHEISER_MODELS
        .iter()
        .find(|m| m.is_older() && m.name.eq_ignore_ascii_case(name.trim()))
}

/// Whether a device has their control service.
#[must_use]
pub fn is_older(uuids: &[Uuid128]) -> bool {
    uuids.contains(&OLDER_UUID)
}

/// The payload of a request, if they know it.
fn payload(request: Request) -> Option<Vec<u8>> {
    Some(match request {
        Request::Battery
        | Request::SoundMode
        | Request::Sidetone
        | Request::Prompts
        | Request::Codec
        | Request::Switch(Switch::AutoAnswer | Switch::SmartPause) => Vec::new(),
        // The first timer.
        Request::PowerOff => vec![0],
        Request::SetSoundMode(mode @ (SoundMode::Equalizer | SoundMode::SpeechClarity)) => {
            vec![0, mode.raw()]
        }
        Request::SetSidetone(level @ 0..=2) => vec![level],
        Request::SetPrompts(prompts @ (Prompts::Off | Prompts::Tones | Prompts::Voice)) => {
            vec![prompts.raw()]
        }
        Request::SetSwitch(Switch::AutoAnswer | Switch::SmartPause, on) => vec![u8::from(on)],
        Request::SetPowerOff(
            after @ (PowerOff::Never
            | PowerOff::Minutes15
            | PowerOff::Minutes30
            | PowerOff::Minutes60),
        ) => {
            let [high, low] = after.seconds();
            vec![0, high, low]
        }
        Request::ModelId
        | Request::Subscribe(_)
        | Request::Charging
        | Request::NoiseCancelling
        | Request::SetNoiseCancelling(_)
        | Request::Modes
        | Request::SetAdaptive(_)
        | Request::SetAntiWind(_)
        | Request::Switch(_)
        | Request::SetSwitch(..)
        | Request::Dial(_)
        | Request::SetDial(..)
        | Request::SetSidetone(_)
        | Request::SetSoundMode(_)
        | Request::Equalizer
        | Request::SetBand { .. }
        | Request::EqConfig
        | Request::TapSensitivity
        | Request::SetTapSensitivity(_)
        | Request::Press(_)
        | Request::SetPress(..)
        | Request::Pick(_)
        | Request::SetPick(..)
        | Request::PairedCount
        | Request::Paired(_) => return None,
    })
}

/// The bytes of a request to the older headphones: the only way to build any.
///
/// # Errors
/// [`Refusal`] for a request they do not know.
pub fn encode(request: Request) -> Result<Vec<u8>, Refusal> {
    let newer = request.command();
    let refused = Refusal::NotListed(newer);
    let row = SENT.iter().find(|s| s.newer == newer);
    let (Some(row), Some(payload)) = (row, payload(request)) else {
        return Err(refused);
    };
    crate::gaia::assemble_version(VERSION, row.vendor, row.command, &payload)
        .ok_or(Refusal::Payload(newer))
}

/// What a frame says, and the number of the newer question it is about. `None` for one this app did not ask for.
#[must_use]
pub fn answer(frame: &Frame) -> Option<(Message, u16)> {
    let command = frame.command & !ANSWER;
    let row = SENT
        .iter()
        .find(|s| s.vendor == frame.vendor && s.command == command)?;
    if frame.command & ANSWER == 0 {
        return None;
    }
    let [status, value @ ..] = frame.payload.as_slice() else {
        return None;
    };
    if *status != 0 {
        return Some((Message::Failed(row.newer), row.newer));
    }
    // The app reads two bytes of battery and uses the first on headphones.
    let value = match (row.newer, value) {
        (0x0603, [level, _]) => &[*level][..],
        (_, value) => value,
    };
    let newer = Frame {
        vendor: super::frame::VENDOR,
        command: row.newer | 0x0100,
        payload: value.to_vec(),
    };
    Some((decode(&newer), row.newer))
}

#[cfg(test)]
mod tests {
    use super::super::messages::{Level, Origin};
    use super::*;

    fn frame(vendor: u16, command: u16, payload: &[u8]) -> Frame {
        Frame {
            vendor,
            command,
            payload: payload.to_vec(),
        }
    }

    // derived-doc: PairFree 67877f4, docs/sennheiser/PROTOCOL.md L49 and L54 (the frame and the service), data/sennheiser/gaia2.json L557-L690
    // (HD 450BT) and L1074-L1240 (IE 80S BT): the commands and the values, typed out here.
    #[test]
    fn the_requests_are_those_of_the_product_files() {
        for (request, bytes) in [
            (Request::Battery, &[0xFF, 1, 0, 0, 4, 0x94, 1, 0x82][..]),
            (
                Request::SetSoundMode(SoundMode::SpeechClarity),
                &[0xFF, 1, 0, 2, 4, 0x94, 7, 6, 0, 2],
            ),
            (Request::SetSidetone(2), &[0xFF, 1, 0, 1, 4, 0x94, 7, 7, 2]),
            (
                Request::SetPrompts(Prompts::Tones),
                &[0xFF, 1, 0, 1, 4, 0x94, 7, 1, 1],
            ),
            (
                Request::SetSwitch(Switch::SmartPause, false),
                &[0xFF, 1, 0, 1, 4, 0x94, 6, 2, 0],
            ),
            (
                Request::SetPowerOff(PowerOff::Minutes60),
                &[0xFF, 1, 0, 3, 0, 0x0A, 1, 9, 0, 0x0E, 0x10],
            ),
        ] {
            assert_eq!(encode(request).as_deref(), Ok(bytes), "{request:?}");
        }
        assert_eq!(
            Uuid128::parse("a2129ff3-081b-4c45-8afe-469d9c4842eb"),
            Some(OLDER_UUID)
        );
    }

    #[test]
    fn what_they_do_not_know_is_never_built() {
        for request in [
            Request::ModelId,
            Request::SetNoiseCancelling(true),
            Request::SetSidetone(3),
            Request::SetSoundMode(SoundMode::Personal),
            Request::SetBand { band: 0, gain: 0 },
            Request::SetSwitch(Switch::BassBoost, true),
        ] {
            assert!(encode(request).is_err(), "{request:?}");
        }
    }

    // The same files: the answers and their first byte.
    #[test]
    fn an_answer_is_read_as_the_newer_message() {
        let read = |vendor, command, payload: &[u8]| answer(&frame(vendor, command, payload));
        assert_eq!(
            read(VENDOR, 0x8182, &[0, 85]),
            Some((
                Message::Battery(Origin::Answer, vec![Level::Percent(85)]),
                0x0603
            ))
        );
        assert_eq!(
            read(VENDOR, 0x8182, &[0, 85, 85]),
            read(VENDOR, 0x8182, &[0, 85])
        );
        assert_eq!(
            read(VENDOR, 0x8786, &[0, 0, 2]),
            Some((
                Message::SoundMode(Origin::Answer, Ok(SoundMode::SpeechClarity)),
                0x0804
            ))
        );
        assert_eq!(
            read(CHIP_VENDOR, 0x8189, &[0, 0, 7, 8]),
            Some((Message::PowerOff(Ok(PowerOff::Minutes30)), 0x0601))
        );
        assert_eq!(
            read(VENDOR, 0x8707, &[0]),
            Some((Message::Acknowledged(0x0805), 0x0805))
        );
        assert_eq!(
            read(VENDOR, 0x8707, &[1]),
            Some((Message::Failed(0x0805), 0x0805))
        );
        for (vendor, command, payload) in [
            (VENDOR, 0x0182, &[0, 85][..]),
            (VENDOR, 0x8280, &[0, 0, 1]),
            (CHIP_VENDOR, 0x8182, &[0, 85]),
            (super::super::frame::VENDOR, 0x0703, &[85]),
            (VENDOR, 0x8182, &[]),
        ] {
            assert_eq!(read(vendor, command, payload), None);
        }
    }

    #[test]
    fn the_name_decides_and_no_model_id_does() {
        assert_eq!(model("HD 450BT").map(|m| m.name), Some("HD 450BT"));
        assert_eq!(model("hd 450bt ").map(|m| m.name), Some("HD 450BT"));
        assert_eq!(model("HD 450BT of Alice"), None);
        assert_eq!(model("Momentum 4 Wireless"), None);
        for m in SENNHEISER_MODELS.iter().filter(|m| m.is_older()) {
            assert!(!matches!(
                super::super::models::model_id(m.id.as_bytes()),
                super::super::models::ModelId::Known(_)
            ));
        }
        // Power off, `000A 0204`, is on no list.
        assert!(!SENT.iter().any(|s| s.command == 0x0204));
    }
}
