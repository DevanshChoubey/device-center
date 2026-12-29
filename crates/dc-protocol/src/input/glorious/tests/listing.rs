use super::*;
use crate::input::{Channel, sends_keys_too, through_helper};

#[test]
fn the_listed_ids_are_these_and_their_interface_has_no_keys() {
    let ids: Vec<u16> = MODELS.iter().map(|m| m.product).collect();
    assert_eq!(ids, [O3, D3, AIR]);
    for m in MODELS {
        assert_eq!((m.vendor, m.interface), (0x3794, 0), "{}", m.name);
        assert_eq!(m.usage, (0xFF00, 1));
        assert_eq!(m.channel, Channel::Numbered(&[(3, 63)]));
        assert!(!sends_keys_too(m) && !through_helper(m), "{}", m.name);
    }
}

// Mice and the receiver while their firmware is replaced, the wired Model O 3, and an older one that speaks something else.
#[test]
fn no_other_device_of_this_maker_is_taken_for_one_of_these_mice() {
    for product in [0xA301, 0xA313, 0xA323, 0xA310, 0xA000] {
        assert!(find(0x3794, product).is_none(), "{product:04x}");
    }
}

#[test]
fn only_a_question_and_a_change_in_its_own_form_may_be_sent() {
    let takes = |text: &str| {
        let mut report = bytes(text);
        report.resize(64, 0);
        Frame::new(Family::Glorious, report).is_ok()
    };
    for good in [
        "03 bb 82 00",
        "03 bb 99 01 01",
        "03 aa 80 00",
        "03 bb 8f 01 05",
        "03 bb 0d 02 03 e8",
        "03 bb 0e 02 1f 40",
        "03 bb 09 01 01",
        "03 bb 15 01 00",
        "03 bb 04 08 00 36 ee 80 00 00 ea 60",
        "03 bb 04 08 00 00 00 00 00 00 ea 60",
        "03 bb 0f 09 05 65 90 01 02 03 04 05 06",
    ] {
        assert!(takes(good), "{good}");
    }
    for wrong in [
        "03 bb 82 00 01", // more than said
        "03 bb 99 01 02",
        "03 aa 82 00",
        "03 bb 8f 01 06",
        "03 bb 0d 02 07 d0", // 2000 Hz by the cable, and a rate that is none
        "03 bb 0e 02 03 e9",
        "03 bb 09 01 02", // a height, a switch, and times that are none
        "03 bb 15 01 02",
        "03 bb 04 08 00 00 00 01 00 00 ea 60",
        "03 bb 04 08 00 37 d8 e0 00 00 ea 60",
        "03 bb 04 04 00 00 ea 60",
        "03 bb 0f 09 05 00 00 01 02 03 04 05 06", // no resolution, one too high, and one between two steps
        "03 bb 0f 09 05 65 c2 01 02 03 04 05 06",
        "03 bb 0f 09 05 01 91 01 02 03 04 05 06",
        "03 bb 0f 09 06 01 90 01 02 03 04 05 06",
        "04 bb 82 00",
    ] {
        assert!(!takes(wrong), "{wrong}");
    }
}

#[test]
fn nothing_that_is_never_sent_can_be_built() {
    for target in [0xAA, 0xBB, 0x00] {
        for number in 0..=u8::MAX {
            let command = u16::from_be_bytes([target, number]);
            let known = SENT.iter().any(|s| s.command == command);
            for data in [&[][..], &[0], &[1], &[0, 0], &[0; 8]] {
                let mut report = vec![3, target, number, u8::try_from(data.len()).unwrap()];
                report.extend(data);
                report.resize(64, 0);
                let taken = Frame::new(Family::Glorious, report).is_ok();
                assert!(known || !taken, "{command:04x}");
            }
        }
    }
    for n in NEVER_SENT {
        assert!(SENT.iter().all(|s| s.command != n.command), "{}", n.name);
    }
}
