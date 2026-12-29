//! Replies of the Logitech PRO X 2 LIGHTSPEED: HID++ 2.0 in shape, in frames of report `51`; and of the later headsets, whose frames
//! start with `50 23` instead ([`super::guard::addressed`]).
//!
//! A frame is the report id, a length that counts all that follows it, a byte that is 0 when the message fits one frame,
//! and the message. The dongle answers for itself; the headset sits behind the feature [`BRIDGE`] of the dongle, whose
//! event carries the headset's answer. Facts: `docs/headset-id-audit.md`, "Logitech PRO X 2".

use super::guard::SOFTWARE_ID;
use super::hidpp::Reply;
use super::{BatteryReport, Invalid, percent};

/// The index of the bridge on the dongle. A dongle that has it elsewhere is asked nothing else.
pub const BRIDGE: u8 = 3;

/// The message of a frame that holds all of it.
fn message(bytes: &[u8]) -> Option<&[u8]> {
    // The later headsets have an address after the report.
    let ([0x51, length, 0, rest @ ..] | [0x50, 0x23, length, 0, rest @ ..]) = bytes else {
        return None;
    };
    rest.get(..usize::from(*length).checked_sub(1)?)
}

/// Matches `bytes` to the question `function` for the dongle's own feature at `index`.
#[must_use]
pub fn dongle(index: u8, function: u8, bytes: &[u8]) -> Reply<'_> {
    let asked = (function << 4) | SOFTWARE_ID;
    match message(bytes) {
        Some([0xFF, i, f, code, ..]) if (*i, *f) == (index, asked) => Reply::Error(*code),
        Some([i, f, parameters @ ..]) if (*i, *f) == (index, asked) => Reply::Answer(parameters),
        _ => Reply::Other,
    }
}

/// The same for the headset's feature at `index`. The dongle's word that it passed the question on is no answer; its
/// refusal is an error.
#[must_use]
pub fn headset(index: u8, function: u8, bytes: &[u8]) -> Reply<'_> {
    const PASS_ON: u8 = 0x10 | SOFTWARE_ID;
    let asked = (function << 4) | SOFTWARE_ID;
    let said = match message(bytes) {
        Some([0xFF, BRIDGE, PASS_ON, code, ..]) => return Reply::Error(*code),
        // An event of the bridge: a length of 12 bits, and from which device behind it: 0, the headset.
        Some([BRIDGE, 0x10, high @ 0..=0x0F, low, 0, said @ ..]) => {
            let length = usize::from(u16::from_be_bytes([*high, *low]));
            length.checked_sub(1).and_then(|n| said.get(..n))
        }
        _ => None,
    };
    match said {
        Some([0xFF, i, f, code, ..]) if (*i, *f) == (index, asked) => Reply::Error(*code),
        Some([i, f, parameters @ ..]) if (*i, *f) == (index, asked) => Reply::Answer(parameters),
        _ => Reply::Other,
    }
}

/// Whether a headset is connected, from what the bridge says of itself. The inner `None`: a number no source explains.
#[must_use]
pub fn connected(parameters: &[u8]) -> Option<bool> {
    match parameters {
        [_, _, 0, 0, ..] => Some(false),
        [_, _, 0, 1, ..] => Some(true),
        _ => None,
    }
}

/// Reads the battery.
///
/// # Errors
/// [`Invalid`] for a level above 100.
pub fn battery(parameters: &[u8]) -> Result<BatteryReport, Invalid> {
    let [level, _again, state, ..] = parameters else {
        return Ok(BatteryReport::NotReported);
    };
    let charging = match state {
        0 | 3 => Some(false),
        1 | 2 => Some(true),
        // The sources name no other.
        _ => None,
    };
    percent(*level).map(|charge| BatteryReport::Level { charge, charging })
}

/// The first versions of the sidetone and of the timer that have another layout.
pub const OTHER_SIDETONE: u8 = 2;
/// The same for the power-off timer.
pub const OTHER_TIMER: u8 = 3;

/// The sidetone level: how many microphones, the number of the first, its level. `None` for another layout.
#[must_use]
pub fn sidetone(parameters: &[u8]) -> Option<u8> {
    match parameters {
        [1, 1, level, ..] => Some(*level),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::super::Charge;
    use super::*;

    fn frame(message: &[u8]) -> Vec<u8> {
        let length = u8::try_from(message.len().saturating_add(1)).unwrap();
        let mut bytes = [&[0x51, length, 0][..], message].concat();
        bytes.resize(64, 0);
        bytes
    }

    const fn level(raw: u8, charging: Option<bool>) -> BatteryReport {
        BatteryReport::Level {
            charge: Charge::Percent(raw),
            charging,
        }
    }

    // observed: Logitech PRO X 2 LIGHTSPEED (046D:0AF7), firmware 0.02, Windows 11 build 26200, 2026-12-11:
    // csmarvz/g-lite 584433c, docs/reports/prox2-0af7-20261211-0039.txt L43 (bridge) and L57-L59 (battery, timer,
    // sidetone). The frames around them are laid out as docs/research/prox2.md L16-L29 describes.
    #[test]
    fn a_real_pro_x_2_says_its_battery_and_settings() {
        let on = frame(&[3, 0x0D, 0x03, 0x7A, 0, 1, 1]);
        assert_eq!(dongle(3, 0, &on), Reply::Answer(&[0x03, 0x7A, 0, 1, 1]));
        assert_eq!(connected(&[0x03, 0x7A, 0, 1, 1]), Some(true));

        let said = frame(&[3, 0x10, 0, 6, 0, 4, 0x0D, 0x3B, 0x3B, 0]);
        assert_eq!(headset(4, 0, &said), Reply::Answer(&[0x3B, 0x3B, 0]));
        assert_eq!(battery(&[0x3B, 0x3B, 0]), Ok(level(59, Some(false))));
        assert_eq!(sidetone(&[1, 1, 0]), Some(0));
    }

    // derived-upstream: torvalds/linux 204d9a62 drivers/hid/hid-logitech-headset.c L29-L36 and L172-L183: the length 0B, the
    // tag 04 at byte 8, the level at byte 10 and the state at byte 12 are this frame. The software id is that driver's.
    #[test]
    fn the_answer_to_the_kernels_question_is_not_ours() {
        let mut bytes = frame(&[3, 0x10, 0, 6, 0, 4, 0x0A, 80, 80, 2]);
        assert_eq!((bytes[1], bytes[8], bytes[10], bytes[12]), (0x0B, 4, 80, 2));
        assert_eq!(headset(4, 0, &bytes), Reply::Other);
        bytes[9] = 0x0D;
        assert_eq!(headset(4, 0, &bytes), Reply::Answer(&[80, 80, 2]));
        assert_eq!(battery(&[80, 80, 2]), Ok(level(80, Some(true))));
    }

    // derived-upstream: HeadsetControl 580e62d logitech_centurion_protocol.hpp L299-L308 (03 e8 00 00 01 while it is off)
    // and L310-L331; Solaar e7304c4 centurion.py L212-L230 (3: full).
    #[test]
    fn off_full_and_what_nobody_names() {
        assert_eq!(connected(&[3, 0xE8, 0, 0, 1]), Some(false));
        assert_eq!(connected(&[3, 0xE8, 1, 0, 1]), None);
        assert_eq!(connected(&[3, 0xE8, 0]), None);
        assert_eq!(battery(&[100, 100, 3]), Ok(level(100, Some(false))));
        assert_eq!(battery(&[50, 50, 9]), Ok(level(50, None)));
        assert!(battery(&[101, 101, 0]).is_err());
        assert_eq!(battery(&[50, 50]), Ok(BatteryReport::NotReported));
        assert_eq!(sidetone(&[1, 1, 0xFF, 4]), Some(0xFF));
        assert_eq!(sidetone(&[2, 1, 4]), None);
    }

    // observed: G522 LIGHTSPEED (046D:0B18), G325 LIGHTSPEED (046D:0B21, firmware 1.0.2177), PRO X 3 LIGHTSPEED (046D:0B45, firmware
    // 1.0.2843), ASTRO A20 X (046D:0B35): their answers in HeadsetControl 17fc34f `tests/test_protocols.cpp`, L2058 (47 %), L2374 (44 %),
    // L1990 and L2079 (78 %), and L2051-L2052 (off, on).
    #[test]
    fn the_later_headsets_answer_with_an_address() {
        let later = |message: &[u8]| {
            let length = u8::try_from(message.len().saturating_add(1)).unwrap();
            let mut bytes = [&[0x50, 0x23, length, 0][..], message].concat();
            bytes.resize(64, 0);
            bytes
        };
        for (said, percent) in [
            ([0x2F, 0x32, 0], 47),
            ([0x2C, 0x28, 0], 44),
            ([0x4E, 0x50, 0], 78),
        ] {
            let bytes = later(&[&[3, 0x10, 0, 6, 0, 5, 0x0D][..], &said].concat());
            assert_eq!(headset(5, 0, &bytes), Reply::Answer(&said));
            assert_eq!(battery(&said), Ok(level(percent, Some(false))));
        }
        assert_eq!(connected(&[3, 0xE8, 0, 0, 1]), Some(false));
        assert_eq!(connected(&[3, 0xE8, 0, 1, 1]), Some(true));
        assert_eq!(headset(5, 0, &later(&[3, 0x11])), Reply::Other);
        assert_eq!(dongle(3, 0, &later(&[3, 0, 0, 1])), Reply::Other);
        // Another address.
        let mut other = later(&[3, 0x0D, 3, 0xE8, 0, 1, 1]);
        assert_eq!(dongle(3, 0, &other), Reply::Answer(&[3, 0xE8, 0, 1, 1]));
        other[1] = 0x24;
        assert_eq!(dongle(3, 0, &other), Reply::Other);
    }

    // derived-upstream: csmarvz/g-lite 584433c docs/research/prox2.md L25-L29.
    #[test]
    fn errors_and_everything_else_are_told_apart() {
        // The headset refuses; the dongle does.
        let refused = frame(&[3, 0x10, 0, 5, 0, 0xFF, 4, 0x0D, 1]);
        assert_eq!(headset(4, 0, &refused), Reply::Error(1));
        assert_eq!(headset(4, 0, &frame(&[0xFF, 3, 0x1D, 9])), Reply::Error(9));
        assert_eq!(dongle(0, 0, &frame(&[0xFF, 0, 0x0D, 2])), Reply::Error(2));
        for other in [
            // It was passed on; the headset came on; another device, feature or function; a notification.
            frame(&[3, 0x1D]),
            frame(&[3, 0, 0, 1]),
            frame(&[3, 0x10, 0x10, 6, 0, 4, 0x0D, 1, 1, 0]),
            frame(&[3, 0x10, 0, 6, 0, 5, 0x0D, 1, 1, 0]),
            frame(&[3, 0x10, 0, 6, 0, 4, 0x1D, 1, 1, 0]),
            frame(&[3, 0x10, 0, 6, 0xFF, 4, 0x0D, 1, 1, 0]),
            // Longer than the frame, no length, a part of several.
            vec![0x51, 60, 0, 3, 0x10, 0, 6, 0, 4, 0x0D],
            vec![0x51, 0, 0, 3, 0x10],
            vec![0x51, 11, 1, 3, 0x10, 0, 6, 0, 4, 0x0D, 1, 1, 0],
            vec![0x11, 0xFF, 4, 0x0D, 1],
            Vec::new(),
        ] {
            assert_eq!(headset(4, 0, &other), Reply::Other, "{other:02x?}");
        }
    }
}
