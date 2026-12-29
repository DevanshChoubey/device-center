//! Every report here is synthetic, laid out as `docs/research/input/logitech.md` describes (derived-doc,
//! 2026-12-23: Solaar e7304c4c, Linux 204d9a62). None was captured from a device.

use proptest::prelude::*;

use super::wire::{LONG_LENGTH, command_of, command_of_feature, long};
use super::*;
use crate::input::Frame;
use crate::input::{Family, ask, find, guard};

/// A device as the fake answers for it.
#[derive(Debug, Clone)]
struct Device {
    slot: u8,
    name: Vec<u8>,
    kind: u8,
    /// Feature id and the three first bytes of its battery answer.
    battery: Option<(u16, [u8; 3])>,
    /// The flags of feature 1004's capabilities.
    flags: u8,
}

fn mouse(slot: u8) -> Device {
    Device {
        slot,
        name: b"MX Master 3".to_vec(),
        kind: 3,
        battery: Some((BATTERY_STATUS, [70, 50, 0])),
        flags: 2,
    }
}

fn answer_of(device: u8, index: u8, byte: u8, params: &[u8]) -> Vec<u8> {
    let mut report = vec![0x11, device, index, byte];
    report.extend(params.iter().take(16));
    report.resize(LONG_LENGTH, 0);
    report
}

fn error10(device: u8, index: u8, byte: u8, code: u8) -> Vec<u8> {
    vec![0x10, device, 0x8F, index, byte, code, 0]
}

/// Feature indices of the fake: name at 3, battery at 8.
#[expect(clippy::many_single_char_names, reason = "the bytes of a report")]
fn reply(devices: &[Device], question: &[u8]) -> Vec<u8> {
    let &[_, slot, index, byte, a, b, c] = question else {
        panic!("not a short report");
    };
    let Some(d) = devices.iter().find(|d| d.slot == slot) else {
        return error10(slot, index, byte, UNKNOWN_DEVICE);
    };
    let number = byte >> 4;
    let params = match (index, number) {
        (ROOT, 1) => vec![4, 5, c],
        (ROOT, 0) => {
            let feature = u16::from_be_bytes([a, b]);
            match (feature, d.battery) {
                (DEVICE_NAME, _) => vec![3],
                (f, Some((has, _))) if f == has => vec![8],
                _ => vec![0],
            }
        }
        (3, 0) => vec![u8::try_from(d.name.len()).unwrap()],
        (3, 1) => d.name[usize::from(a)..].to_vec(),
        (3, 2) => vec![d.kind],
        (8, 0) if d.battery.is_some_and(|b| b.0 == UNIFIED_BATTERY) => vec![0x0F, d.flags],
        (8, _) => d.battery.unwrap().1.to_vec(),
        _ => panic!("asked what was not looked up"),
    };
    answer_of(slot, index, byte, &params)
}

fn model(product: u16) -> &'static Model {
    find(VENDOR, product).unwrap()
}

/// Runs a whole conversation; `answer` gets each question and says what is read, one report per read.
fn run(
    product: u16,
    mut answer: impl FnMut(&[u8]) -> Vec<Vec<u8>>,
) -> (Vec<Found>, Vec<u8>, Vec<Vec<u8>>) {
    let mut talk = ask(model(product));
    let mut queue = VecDeque::new();
    let mut sent = Vec::new();
    let mut exchanges: u32 = 0;
    while let Some(next) = talk.next() {
        exchanges = exchanges.saturating_add(1);
        assert!(exchanges < 200, "never ends");
        if let Some(frame) = next.frame {
            assert!(guard::allowed(Family::Logitech, frame.bytes()));
            sent.push(frame.bytes().to_vec());
            queue = answer(frame.bytes()).into();
        }
        talk.answer(&queue.pop_front().unwrap_or_default());
    }
    (talk.found(), talk.unheard(), sent)
}

fn with(devices: &[Device]) -> (Vec<Found>, Vec<u8>, Vec<Vec<u8>>) {
    run(0xC548, |q| vec![reply(devices, q)])
}

#[test]
fn a_receiver_with_none_names_nothing() {
    let (found, unheard, sent) = with(&[]);
    assert_eq!((found, unheard), (Vec::new(), Vec::new()));
    // One ping for each slot.
    assert_eq!(sent.len(), 6);
}

#[test]
fn several_devices_keep_their_slots() {
    let mut keys = mouse(4);
    keys.name = b"Logitech MX Keys S with a long name".to_vec();
    keys.kind = 0;
    keys.battery = Some((UNIFIED_BATTERY, [95, 8, 1]));
    let (found, unheard, _) = with(&[mouse(2), keys]);
    assert_eq!(unheard, Vec::<u8>::new());
    let seen: Vec<_> = found
        .iter()
        .map(|f| (f.slot, f.kind, f.name.as_deref(), f.percent, f.charging))
        .collect();
    assert_eq!(
        seen,
        [
            (
                2,
                Kind::Mouse,
                Some("Logitech MX Master 3"),
                Some(70),
                Some(false)
            ),
            (
                4,
                Kind::Keyboard,
                Some("Logitech MX Keys S with a long name"),
                Some(95),
                Some(true)
            ),
        ]
    );
}

#[test]
fn a_cabled_device_may_answer_as_index_0() {
    let (found, _, sent) = run(0xC082, |q| {
        let mut r = reply(&[mouse(DIRECT)], q);
        r[1] = 0;
        vec![r]
    });
    assert!(sent.iter().all(|s| s[1] == DIRECT));
    assert_eq!((found[0].slot, found[0].percent), (0, Some(70)));
}

#[test]
fn a_level_that_is_not_known_is_never_zero() {
    for (battery, flags, percent, charging) in [
        // Level 0 while it charges.
        ((BATTERY_STATUS, [0, 0, 1]), 2, None, Some(true)),
        // Full: said so, without a number of our own.
        ((BATTERY_STATUS, [0, 0, 3]), 2, None, Some(false)),
        ((BATTERY_STATUS, [200, 0, 5]), 2, None, None),
        // Levels only: the percentage means nothing.
        ((UNIFIED_BATTERY, [50, 4, 0]), 1, None, None),
        // A charging state the sources disagree on.
        ((UNIFIED_BATTERY, [50, 4, 2]), 2, Some(50), None),
        ((UNIFIED_BATTERY, [0, 8, 3]), 2, None, Some(false)),
    ] {
        let mut device = mouse(1);
        (device.battery, device.flags) = (Some(battery), flags);
        let (found, _, _) = with(&[device]);
        assert_eq!(found[0].presence, Presence::On);
        assert_eq!(
            (found[0].percent, found[0].charging),
            (percent, charging),
            "{battery:?}"
        );
    }
}

#[test]
fn another_programs_answers_are_not_taken() {
    let devices = [mouse(1)];
    let (found, _, _) = run(0xC548, |q| {
        let right = reply(&devices, q);
        let mut other_software = right.clone();
        other_software[3] = (other_software[3] & 0xF0) | 0x01;
        let mut other_slot = right.clone();
        other_slot[1] = 5;
        let mut other_feature = right.clone();
        other_feature[2] ^= 0x10;
        let mut other_function = right.clone();
        other_function[3] ^= 0x70;
        let other_error = error10(q[1], q[2], (q[3] & 0xF0) | 0x0B, RESOURCE_ERROR);
        let mut cut = right.clone();
        cut.pop();
        vec![
            other_software,
            other_slot,
            other_feature,
            other_function,
            other_error,
            cut,
            right,
        ]
    });
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].percent, Some(70));
}

#[test]
fn a_ping_that_gives_another_mark_back_is_not_ours() {
    let (found, unheard, _) = run(0xC548, |q| {
        let mut r = reply(&[mouse(1)], q);
        if q[2] == ROOT && q[3] >> 4 == 1 {
            r[6] ^= 1;
        }
        vec![r]
    });
    // The five empty slots are refused by the receiver, the first one is not heard.
    assert_eq!((found, unheard), (Vec::new(), vec![1]));
}

#[test]
fn a_device_that_is_asleep_is_off_and_asked_once() {
    for code in [CONNECT_FAILED, RESOURCE_ERROR] {
        let (found, _, sent) = run(0xC548, |q| {
            let code = if q[1] == 3 { code } else { UNKNOWN_DEVICE };
            vec![error10(q[1], q[2], q[3], code)]
        });
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].slot, found[0].presence), (3, Presence::Off));
        assert_eq!(found[0].percent, None);
        assert_eq!(sent.iter().filter(|s| s[1] == 3).count(), 1);
    }
}

#[test]
fn a_device_that_falls_asleep_on_the_way_is_off() {
    for after in 1..8 {
        let mut asked = 0;
        let (found, unheard, sent) = run(0xC548, |q| {
            if q[1] != 1 {
                return vec![error10(q[1], q[2], q[3], UNKNOWN_DEVICE)];
            }
            asked += 1;
            if asked > after {
                vec![error10(1, q[2], q[3], RESOURCE_ERROR)]
            } else {
                vec![reply(&[mouse(1)], q)]
            }
        });
        if after < sent.iter().filter(|s| s[1] == 1).count() {
            assert_eq!(found[0].presence, Presence::Off);
            assert_eq!(found[0].percent, None);
        }
        assert_eq!(unheard, Vec::<u8>::new());
    }
}

#[test]
fn silence_says_nothing_of_a_slot() {
    let (found, unheard, sent) = run(0xC548, |_| Vec::new());
    assert_eq!(found, Vec::new());
    assert_eq!(unheard, [1, 2, 3, 4, 5, 6]);
    assert_eq!(sent.len(), 6, "nothing is asked twice");
    // Silent after the ping: no level, and not listed as on.
    let (found, unheard, _) = run(0xC082, |q| {
        if q[2] == ROOT && q[3] >> 4 == 1 {
            vec![reply(&[mouse(DIRECT)], q)]
        } else {
            Vec::new()
        }
    });
    assert_eq!((found, unheard), (Vec::new(), vec![0]));
}

#[test]
fn what_is_not_asked_yet_is_unheard() {
    let talk = ask(model(0xC548));
    assert_eq!(talk.unheard(), [1, 2, 3, 4, 5, 6]);
}

#[test]
fn an_old_device_is_there_without_a_level() {
    let (found, _, sent) = run(0xC52B, |q| {
        let code = if q[1] == 1 {
            INVALID_SUB_ID
        } else {
            UNKNOWN_DEVICE
        };
        vec![error10(q[1], q[2], q[3], code)]
    });
    assert_eq!((found[0].presence, found[0].percent), (Presence::On, None));
    assert_eq!(found[0].name, None);
    assert_eq!(sent.len(), 6);
}

#[test]
fn a_refused_name_still_reads_the_battery() {
    let (found, _, _) = run(0xC548, |q| {
        if q[2] == 3 {
            vec![answer_of(q[1], 0xFF, q[2], &[q[3], 8])]
        } else {
            vec![reply(&[mouse(1)], q)]
        }
    });
    assert_eq!(
        (found[0].name.as_deref(), found[0].percent),
        (None, Some(70))
    );
    assert_eq!(found[0].kind, Kind::Other);
}

#[test]
fn a_refused_battery_is_no_level() {
    let (found, _, _) = run(0xC548, |q| {
        if q[2] == 8 {
            vec![answer_of(q[1], 0xFF, q[2], &[q[3], 6])]
        } else {
            vec![reply(&[mouse(1)], q)]
        }
    });
    assert_eq!((found[0].presence, found[0].percent), (Presence::On, None));
}

#[test]
fn an_index_no_device_has_is_not_asked() {
    for index in [0x40, 0x80, 0x82, 0xFF] {
        let (_, _, sent) = run(0xC548, |q| {
            if q[2] == ROOT && q[3] >> 4 == 0 {
                vec![answer_of(q[1], ROOT, q[3], &[index])]
            } else {
                vec![reply(&[mouse(1)], q)]
            }
        });
        assert!(sent.iter().all(|s| s[2] == ROOT));
    }
}

#[test]
fn a_name_with_bad_bytes_is_cleaned() {
    let raw = b"  MX\x1b[31m \xff\xfe Keys\xe2\x80\xae\r\n  S \x00 hidden";
    assert_eq!(clean(raw).as_deref(), Some("MX[31m Keys S"));
    assert_eq!(clean(b"\x00abc"), None);
    assert_eq!(clean(b" \x07\xff "), None);
}

#[test]
fn a_name_is_never_longer_than_is_asked_for() {
    let mut device = mouse(1);
    device.name = vec![b'a'; 200];
    let (found, _, sent) = with(&[device]);
    assert_eq!(
        found[0].name.as_ref().unwrap().len(),
        "Logitech ".len() + 64
    );
    assert_eq!(
        sent.iter().filter(|s| s[2] == 3 && s[3] >> 4 == 1).count(),
        4
    );
}

#[test]
fn no_register_and_no_other_function_can_be_built() {
    for never in NEVER_SENT {
        assert!(
            SENT.iter().all(|s| s.command != never.command),
            "{}",
            never.name
        );
    }
    for sub_id in [0x80, 0x81, 0x82, 0x83] {
        for device in [1, DIRECT] {
            assert_eq!(command_of(&short(device, sub_id, 0, [0; 3])), None);
        }
    }
    // Reports no feature has: a value where a read has none, another feature looked up, no such slot.
    for report in [
        short(1, 8, 4, [1, 0, 0]),
        short(1, 8, 0, [1, 0, 0]),
        short(1, 8, 1, [0, 1, 1]),
        short(1, ROOT, 0, [0x18, 0x14, 0]),
        short(1, ROOT, 2, [0; 3]),
        short(7, 8, 0, [0; 3]),
    ] {
        assert_eq!(command_of(&report), None, "{report:?}");
    }
    // These bytes are a report to one feature alone, 40A3: what F1 to F12 do for the first computer.
    let report = short(1, 8, 1, [0, 1, 0]);
    for feature in 0..=u16::MAX {
        let sent = command_of_feature(feature, &report).is_some();
        assert_eq!(sent, feature == 0x40A3, "{feature:#06x}");
    }
}

#[test]
fn a_report_to_a_feature_is_checked_for_that_feature() {
    // The bytes that set the wheel mode are no report to a battery or a name.
    let wheel = short(1, 8, 1, [2, 0, 0]);
    assert!(Frame::logitech(0x2110, wheel.clone()).is_ok());
    // (To the lights they are a read: what zone 2 is. To onboard profiles they let the computer decide.)
    assert!(Frame::logitech(0x8100, wheel.clone()).is_ok());
    for feature in [0x0005, 0x1000, 0x1004, 0x2201, 0x8060, 0x1814] {
        assert!(
            Frame::logitech(feature, wheel.clone()).is_err(),
            "{feature:#06x}"
        );
    }
    // Without the feature only the root can be asked.
    assert!(Frame::new(Family::Logitech, wheel).is_err());
    for (feature, report) in [
        // Values outside their limits.
        (0x2110, short(1, 8, 1, [3, 0, 0])),
        (0x2110, short(1, 8, 1, [2, 10, 0])),
        (0x2201, short(1, 8, 3, [0; 3])),
        (0x2201, short(1, 8, 3, [0, 0xE0, 0x32])),
        (0x2201, short(1, 8, 3, [1, 3, 0x20])),
        (0x8060, short(1, 8, 2, [9, 0, 0])),
        // What sets a rate elsewhere.
        (0x8060, short(1, 8, 3, [0; 3])),
        (0x8061, short(1, 8, 3, [7, 0, 0])),
        // Onboard profiles: a mode there is none of, a profile that is none of its own, the list of profiles, a
        // factory's, a part of one, another length.
        (0x8100, short(1, 8, 1, [3, 0, 0])),
        (0x8100, short(1, 8, 1, [0; 3])),
        (0x8100, short(1, 8, 3, [1, 1, 0])),
        (0x8100, short(1, 8, 3, [0, 0, 0])),
        (0x8100, short(1, 8, 3, [0, 6, 0])),
        (0x8100, short(1, 8, 0xC, [5, 0, 0])),
        (0x8100, long(1, 8, 6, &[0, 0, 0, 0, 0, 255])),
        (0x8100, long(1, 8, 6, &[1, 1, 0, 0, 0, 255])),
        (0x8100, long(1, 8, 6, &[0, 6, 0, 0, 0, 255])),
        (0x8100, long(1, 8, 6, &[0, 1, 0, 16, 0, 255])),
        (0x8100, long(1, 8, 6, &[0, 1, 0, 0, 0, 16])),
        (0x8100, long(1, 8, 5, &[0, 6, 0, 0])),
        (0x8100, long(1, 8, 5, &[0, 1, 0, 241])),
        // A light stored on the device, and an effect whose parameters are not built here.
        (
            0x8070,
            long(1, 8, 3, &[0, 1, 9, 9, 9, 0, 0, 0, 0, 0, 0, 0, 1]),
        ),
        (
            0x8070,
            long(1, 8, 3, &[0, 4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]),
        ),
        (
            0x8070,
            long(1, 8, 3, &[0, 0, 9, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]),
        ),
    ] {
        assert!(
            Frame::logitech(feature, report.clone()).is_err(),
            "{report:?}"
        );
    }
}

proptest! {
    #[test]
    fn any_reports_end_the_conversation_without_a_wrong_level(
        reports in prop::collection::vec(prop::collection::vec(any::<u8>(), 0..24), 0..40),
    ) {
        let mut at = 0;
        let (found, _, _) = run(0xC548, |_| {
            at = usize::wrapping_add(at, 1);
            vec![reports.get(at.checked_rem(reports.len()).unwrap_or(0)).cloned().unwrap_or_default()]
        });
        prop_assert!(found.iter().all(|f| f.percent != Some(0)));
    }

    // Reports that look like ours, so that every step is reached.
    #[test]
    fn any_parameters_give_no_wrong_value(
        params in prop::collection::vec(prop::collection::vec(any::<u8>(), 0..16), 1..20),
    ) {
        let mut at = 0;
        let (found, _, _) = run(0xC548, |q| {
            at = usize::wrapping_add(at, 1);
            let mut p = params.iter().cycle().nth(at).cloned().unwrap_or_default();
            p.resize(16, 0);
            if q[2] == ROOT && q[3] >> 4 == 1 {
                p[2] = q[6];
            }
            vec![answer_of(q[1], q[2], q[3], &p)]
        });
        prop_assert!(found.iter().all(|f| f.percent.is_none_or(|v| (1..=100).contains(&v))));
        let clean_names = found.iter().filter_map(|f| f.name.as_ref()).all(|n| {
            n.chars().all(|c| !c.is_control()) && n.chars().count() <= 200
        });
        prop_assert!(clean_names);
    }

    #[test]
    fn any_bytes_make_a_clean_name(bytes in prop::collection::vec(any::<u8>(), 0..80)) {
        if let Some(name) = clean(&bytes) {
            prop_assert!(!name.is_empty());
            let clean = name.chars().all(|c| !c.is_control() && c != char::REPLACEMENT_CHARACTER);
            prop_assert!(clean);
        }
    }

    #[test]
    fn any_report_is_read_without_a_panic(
        report in prop::collection::vec(any::<u8>(), 0..24),
        device in any::<u8>(), index in any::<u8>(), byte in any::<u8>(),
    ) {
        let _ = read(&report, device, index, byte);
        let _ = command_of(&report);
    }
}

// derived-upstream: Blue-Sky-Bandit/mousey 19c6dbe4, STATUS.md lines 184 to 187 (G502 HERO), and elberacasa/omalogi d722f076,
// docs/hardware-tests.md lines 151 to 156 (G502 X): what is asked is on the second interface. Of C092 and C332 two that do not come from each
// other say it: pwr-Solaar/Solaar e7304c4c, lib/logitech_receiver/descriptors.py L424 and L429, and CalcProgrammer1/OpenRGB 04aeccb4,
// Controllers/LogitechController/LogitechControllerDetect.cpp L1543 and L1753. All four have only a cable.
#[test]
fn a_mouse_that_has_only_a_cable_is_asked_on_its_second_interface_and_not_for_a_battery() {
    for product in [0xC08B, 0xC099, 0xC092, 0xC332] {
        let model = find(0x046D, product).unwrap();
        assert_eq!((model.interface, model.usage), (1, (0xFF00, 1)));
        assert!(!crate::input::has_battery(model));
        let mut talk = Battery::new(model);
        let mut asked = Vec::new();
        let mut last = Vec::new();
        while let Some(next) = talk.next() {
            if let Some(frame) = next.frame {
                last = frame.bytes().to_vec();
                if last[2] == ROOT && last[3] >> 4 == 0 {
                    asked.push(u16::from_be_bytes([last[4], last[5]]));
                }
            }
            // It speaks HID++ 2.0, and has none of the features that are looked up.
            let mut answer = vec![0x11, last[1], last[2], last[3], 0, 0, 0];
            if last[3] >> 4 == 1 {
                (answer[4], answer[6]) = (4, last[6]);
            }
            answer.resize(20, 0);
            talk.answer(&answer);
        }
        assert_eq!(asked, [DEVICE_NAME], "a battery was looked for");
        assert_eq!(talk.found()[0].presence, Presence::On);
    }
    assert!(crate::input::has_battery(find(0x046D, 0xC08D).unwrap()));
}

/// The question that `long`, a report to a device on Bluetooth, asks.
fn asked_by(long: &[u8]) -> Vec<u8> {
    assert_eq!((long[0], long[1], long.len()), (0x11, DIRECT, LONG_LENGTH));
    assert!(long[7..].iter().all(|b| *b == 0));
    [&[0x10], &long[1..7]].concat()
}

// Bluetooth has the long report only (derived-upstream: OpenLogi 7e4aa67d crates/openlogi-hid/src/transport.rs
// L250-L257; fwupd f35a5096 plugins/logitech-hidpp/README.md L142-L144).
#[test]
fn a_device_on_bluetooth_is_asked_in_long_reports() {
    let mut device = mouse(DIRECT);
    device.battery = Some((UNIFIED_BATTERY, [25, 4, 0]));
    let (found, unheard, sent) = run(0xB034, |q| vec![reply(&[device.clone()], &asked_by(q))]);
    assert_eq!(unheard, Vec::<u8>::new());
    assert_eq!(sent.first().map(Vec::len), Some(LONG_LENGTH));
    let [one] = &found[..] else {
        panic!("{found:?}");
    };
    assert_eq!(
        (one.slot, one.kind, one.percent),
        (0, Kind::Mouse, Some(25))
    );
    assert_eq!(one.name.as_deref(), Some("Logitech MX Master 3"));
}

#[test]
fn a_device_on_bluetooth_that_does_not_answer_says_nothing() {
    let (found, unheard, sent) = run(0xB378, |_| Vec::new());
    assert_eq!((found, unheard), (Vec::new(), vec![0]));
    assert_eq!(sent.len(), 1);
}

#[test]
fn a_long_form_must_be_one_of_ours_and_say_nothing_more() {
    let ping = |device: u8| long(device, ROOT, 1, &[0, 0, MARK.wrapping_add(device)]);
    let command = command_of_feature(ROOT_FEATURE, &short(DIRECT, ROOT, 1, [0, 0, 0x4F]));
    assert!(command.is_some());
    assert_eq!(command_of_feature(ROOT_FEATURE, &ping(DIRECT)), command);
    // Behind a receiver the short form is the only one.
    assert_eq!(command_of_feature(ROOT_FEATURE, &ping(1)), None);
    let mut more = ping(DIRECT);
    more[12] = 1;
    assert_eq!(command_of_feature(ROOT_FEATURE, &more), None);
    // Change host, reset, firmware, and what the buttons do: their features cannot be looked up in either form.
    for feature in [0x1814_u16, 0x1802, 0x00D0, 0x0003, 0x1B04] {
        let [high, low] = feature.to_be_bytes();
        let look_up = long(DIRECT, ROOT, 0, &[high, low, 0]);
        assert_eq!(command_of(&look_up), None, "{feature:04x}");
    }
}

#[test]
fn every_device_on_bluetooth_has_a_kind_and_a_collection_of_its_own() {
    let mut count = 0_u32;
    for m in MODELS.iter().filter(|m| m.plug == Plug::Bluetooth) {
        count = count.saturating_add(1);
        assert_ne!(m.kind, Kind::Other, "{}", m.name);
        assert_eq!(m.usage, (0xFF43, 0x0202), "{}", m.name);
        assert_eq!(m.product >> 12, 0xB, "{}", m.name);
        // A K380 on classic Bluetooth ends the link when it is asked (`docs/input-id-audit.md`).
        assert!(![0xB342, 0xB362].contains(&m.product), "{}", m.name);
    }
    assert_eq!(count, 45);
}
