//! Tests against frames of real devices (`captures/*.txt`, which say where they come from and what
//! was left out): our encoder must build the requests a device accepted, and our decoder must read
//! what they sent.

use super::frame::{Decoder, encode};
use super::messages::{
    AncModes, AncState, AncStatus, Battery, Level, Message, MessageError, RefusedBecause, Request,
    decode, request_frame,
};

const NOISE_CONTROL: &str = include_str!("captures/noise_control.txt");
const BATTERY: &str = include_str!("captures/battery.txt");

fn bytes(line: &str) -> Vec<u8> {
    line.split_whitespace()
        .map(|b| u8::from_str_radix(b, 16).unwrap())
        .collect()
}

fn lines(capture: &str, start: &str) -> Vec<Vec<u8>> {
    capture
        .lines()
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| line.strip_prefix(start))
        .map(bytes)
        .collect()
}

fn read(bytes: &[u8]) -> Result<Message, MessageError> {
    decode(&Decoder::new().push(bytes).remove(0).unwrap())
}

const WORN: AncStatus = AncStatus {
    version: 1,
    ui_toggles: AncModes(0xe8),
    settable: AncModes(0xe8),
    state: AncState::Off,
};

// observed: Pixel Buds Pro 2, release_5.203 (captures/noise_control.txt)
#[test]
fn our_requests_are_the_ones_a_device_answered() {
    let set = |target| Request::SetAnc { last: WORN, target };
    let ours: Vec<Vec<u8>> = [
        Request::GetAnc,
        set(AncState::NoiseCancelling),
        set(AncState::Adaptive),
    ]
    .iter()
    .map(|r| encode(&request_frame(r).unwrap()).unwrap())
    .collect();
    assert_eq!(ours, lines(NOISE_CONTROL, "> "));
}

// observed: the same file; the meaning of each frame is what the notes of the capture say
#[test]
fn what_the_devices_answered_is_read() {
    let in_the_case = AncStatus {
        settable: AncModes(0),
        ..WORN
    };
    let cancelling = AncStatus {
        state: AncState::NoiseCancelling,
        ..WORN
    };
    let read: Vec<Message> = lines(NOISE_CONTROL, "< ")
        .iter()
        .map(|b| read(b).unwrap())
        .collect();
    assert_eq!(
        read,
        [
            Message::Anc(in_the_case),
            Message::SetAccepted(AncState::NoiseCancelling),
            Message::Anc(cancelling),
            Message::SetAccepted(AncState::Adaptive),
            Message::SetRefused(RefusedBecause::NotAllowedNow),
            Message::SetRefused(RefusedBecause::NotSupported),
        ]
    );
}

// observed: captures/battery.txt. The two messages of the Redmi Buds 5 are not true, and neither of
// them may become a level.
#[test]
fn battery_messages_of_real_devices() {
    let pct = |percent| Level::Percent {
        percent,
        charging: false,
    };
    let read: Vec<_> = lines(BATTERY, "").iter().map(|b| read(b)).collect();
    assert_eq!(
        read,
        [
            Ok(Message::Battery(Battery::Buds {
                left: pct(50),
                right: pct(60),
                case: pct(100),
            })),
            Err(MessageError::BadLength {
                what: "battery",
                len: 2
            }),
            Ok(Message::Battery(Battery::Single(Level::Invalid {
                raw: 0xfe
            }))),
        ]
    );
}
