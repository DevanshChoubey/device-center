//! The bytes of an L7 Pro+ are of OpenMouse-Project/mouse-protocol `da38edb5` `captures/mchose-l7-pro-plus/`,
//! those of a G3 V2 of alexfrih/mchose-linux `9d6ee203` `src/g3.rs`; the others are made up after the same.

use dc_core::input::{Dpi, DpiStages, InputField, InputSetting, LiftOff};

use super::super::guard::{Frame, never_sent, sent};
use super::super::settings::{Dialog, Settings, change, read};
use super::super::{Conversation, Family, Found, Model, Presence, ask, find, models};
use super::{g3, hub, v3};

/// The configuration of the L7 Pro+ on its receiver.
const HUB_BLOCK: [u8; 63] = [
    0x00, 0x20, 0x20, 0x00, 0x20, 0x03, 0x20, 0x03, 0x40, 0x06, 0x80, 0x0c, 0x00, 0x19, 0x90, 0x65,
    0x01, 0x81, 0x00, 0x02, 0x00, 0x00, 0x00, 0x00, 0x10, 0x00, 0x00, 0x00, 0x20, 0x00, 0x00, 0x00,
    0x30, 0x00, 0x00, 0x00, 0x40, 0x00, 0x00, 0x00, 0x50, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x80, 0x20, 0x03, 0x20, 0x03, 0x40, 0x06, 0x80, 0x0c, 0x00, 0x19, 0x90, 0x65,
];
/// Its battery answer by cable and by receiver: ids, firmware 5.32.5.0, flags, level, charging.
const BY_CABLE: [u8; 11] = [
    0x37, 0x38, 0x15, 0x40, 0x20, 0x05, 0x05, 0x00, 0x00, 0x39, 0x01,
];
const BY_RECEIVER: [u8; 11] = [
    0x37, 0x38, 0x15, 0x40, 0x20, 0x05, 0x05, 0x00, 0x09, 0x64, 0x00,
];

/// The configuration answer of a wired G3 V2.
const G3_CONFIG: [u8; 64] = [
    0xaa, 0x0e, 0xa5, 0xf5, 0x2e, 0x01, 0x01, 0x01, 0x00, 0x00, 0x02, 0x06, 0x03, 0x90, 0x01, 0x20,
    0x03, 0x40, 0x06, 0x80, 0x0c, 0x00, 0x19, 0xe0, 0x2e, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0xff, 0x01, 0x0a, 0x03, 0xff, 0x64, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
];

fn hub_reply(command: u16, data: &[u8]) -> Vec<u8> {
    let mut report = hub::question(command);
    for (at, byte) in report.iter_mut().skip(2).enumerate() {
        *byte = !data.get(at).copied().unwrap_or(0);
    }
    report
}

fn g3_reply(body: &[u8]) -> Vec<u8> {
    let mut report = vec![0];
    report.extend_from_slice(body);
    report.resize(65, 0);
    report
}

fn model(vendor: u16, product: u16) -> &'static Model {
    find(vendor, product).unwrap()
}

/// Answers each report that is read with what `device` says to the last one sent.
fn talk(talk: &mut dyn Conversation, mut device: impl FnMut(&[u8]) -> Vec<u8>) -> Found {
    let mut last = Vec::new();
    while let Some(next) = talk.next() {
        if let Some(frame) = next.frame {
            last = frame.bytes().to_vec();
        }
        if next.read {
            talk.answer(&device(&last));
        }
    }
    talk.found().remove(0)
}

/// The same for a dialog; the reports that were sent are returned too.
fn dialog(
    mut dialog: Box<dyn Dialog>,
    mut device: impl FnMut(&[u8]) -> Vec<u8>,
) -> (Settings, Vec<Vec<u8>>) {
    let mut sent = Vec::new();
    while let Some(next) = dialog.next() {
        if let Some(frame) = next.frame {
            sent.push(frame.bytes().to_vec());
            if !next.read {
                device(frame.bytes());
            }
        }
        if next.read {
            dialog.answer(&device(sent.last().unwrap()));
        }
    }
    (dialog.settings(), sent)
}

/// An L7 Pro+ that keeps what is written to it.
fn l7(flags: [u8; 11]) -> impl FnMut(&[u8]) -> Vec<u8> {
    let mut block = HUB_BLOCK;
    move |last: &[u8]| {
        if last == hub::question(hub::BATTERY) {
            hub_reply(hub::BATTERY, &flags)
        } else if last == hub::question(hub::CONFIG) {
            hub_reply(hub::CONFIG, &block)
        } else {
            let plain: Vec<u8> = last.iter().skip(2).map(|b| !b).collect();
            block = plain.try_into().unwrap();
            Vec::new()
        }
    }
}

fn value(settings: &Settings, field: InputField) -> InputSetting {
    let found = settings.values.iter().find(|(f, _)| *f == field);
    found.unwrap().1.clone().unwrap()
}

#[test]
fn every_command_rests_on_an_official_reading() {
    for s in super::SENT {
        let basis = super::basis(s.command).unwrap();
        assert_eq!(basis.lacks(s.command), None, "{}", s.name);
    }
    assert!(super::basis(0x1152).is_none());
    for n in never_sent(Family::Mchose) {
        assert!(sent(Family::Mchose).iter().all(|s| s.command != n.command));
    }
}

#[test]
fn a_question_is_the_bytes_the_sources_give() {
    let battery = hub::question(hub::BATTERY);
    assert_eq!(battery[..3], [0x11, 0xF9, 0xFF]);
    assert_eq!(battery.len(), 21);
    assert_eq!(hub::question(hub::CONFIG)[..2], [0x12, 0x98]);
    assert_eq!(hub::question(hub::CONFIG).len(), 65);
    let g3 = g3::question(g3::BATTERY);
    assert_eq!(g3[..7], [0, 0x55, 0x30, 0xA5, 0x0B, 0x2E, 0x01]);
    assert_eq!(v3::question()[..10], [0x4D, 1, 1, 0, 0, 9, 0, 0, 8, 0]);
}

#[test]
fn no_report_but_our_own_becomes_a_frame() {
    let ok = |bytes: Vec<u8>| Frame::new(Family::Mchose, bytes).is_ok();
    assert!(ok(hub::write(&HUB_BLOCK)));
    let mut empty = HUB_BLOCK;
    empty[16] = 0;
    assert!(!ok(hub::write(&empty)));
    // The button assignment, the profile switch and a question with something in it.
    for (number, command) in [(0x12, 0x52), (0x11, 0x58), (0x11, 0x02)] {
        let mut report = hub::question(hub::BATTERY);
        (report[0], report[1]) = (number, !command);
        assert!(!ok(report));
    }
    let mut report = hub::question(hub::BATTERY);
    report[5] = 0;
    assert!(!ok(report));
    let mut block = G3_CONFIG;
    block[11] = 9;
    assert!(!ok(g3::write(&block)));
    assert!(ok(g3::write(&G3_CONFIG)));
}

#[test]
fn an_l7_pro_plus_says_its_battery_by_cable_and_by_receiver() {
    let cable = talk(ask(model(0x3837, 0x4015)).as_mut(), l7(BY_CABLE));
    assert_eq!(cable.presence, Presence::On);
    assert_eq!((cable.percent, cable.charging), (Some(57), Some(true)));
    assert_eq!(cable.name, None);
    let receiver = talk(ask(model(0x5253, 0x1020)).as_mut(), l7(BY_RECEIVER));
    assert_eq!(
        (receiver.percent, receiver.charging),
        (Some(100), Some(false))
    );
    assert_eq!(receiver.name.as_deref(), Some("L7 Pro+"));
}

#[test]
fn a_mouse_that_is_off_or_asleep_has_no_battery() {
    let receiver = model(0x5253, 0x1020);
    let mut unlinked = BY_RECEIVER;
    unlinked[8] = 0;
    let off = talk(ask(receiver).as_mut(), l7(unlinked));
    assert_eq!((off.presence, off.percent), (Presence::Off, None));
    // Nothing but zeros, silence, and the answer of somebody else's device.
    let mut strange = BY_RECEIVER;
    strange[0] = 0x34;
    let answers = [
        vec![0x11; 1],
        vec![0; 21],
        Vec::new(),
        hub_reply(hub::BATTERY, &strange),
    ];
    for answer in answers {
        let found = talk(ask(receiver).as_mut(), |_| answer.clone());
        assert_eq!((found.presence, found.percent), (Presence::NoAnswer, None));
    }
    let (settings, sent) = dialog(read(receiver, 0).unwrap(), l7(unlinked));
    assert!(settings.offers.is_empty());
    assert_eq!(sent, [hub::question(hub::BATTERY)]);
}

#[test]
fn the_settings_of_an_l7_pro_plus_are_read() {
    let (settings, _) = dialog(read(model(0x3837, 0x4015), 0).unwrap(), l7(BY_CABLE));
    let stages = DpiStages {
        stages: vec![Dpi { x: 800, y: 800 }],
        active: 0,
    };
    assert_eq!(
        value(&settings, InputField::DpiStages),
        InputSetting::DpiStages(stages)
    );
    assert_eq!(
        value(&settings, InputField::PollingRate),
        InputSetting::PollingRate(1000)
    );
    assert_eq!(
        value(&settings, InputField::SleepAfter),
        InputSetting::SleepAfter(120)
    );
    assert_eq!(
        value(&settings, InputField::Debounce),
        InputSetting::Debounce(0)
    );
    assert!(settings.not_tried.is_empty());
}

#[test]
fn a_change_writes_back_everything_else_and_is_read_again() {
    let mouse = model(0x3837, 0x4015);
    let (known, _) = dialog(read(mouse, 0).unwrap(), l7(BY_CABLE));
    let wanted = InputSetting::PollingRate(8000);
    let (after, sent) = dialog(change(mouse, 0, &known, &wanted).unwrap(), l7(BY_CABLE));
    assert_eq!(after.values, [(InputField::PollingRate, Ok(wanted))]);
    let mut block = HUB_BLOCK;
    block[1] = 0x50;
    assert_eq!(sent[2], hub::write(&block));
    assert_eq!(sent.len(), 4);
}

#[test]
fn an_ultra_shows_its_resolutions_and_nobody_is_said_to_have_tried_a_v2() {
    let mut a7 = BY_CABLE;
    (a7[2], a7[3]) = (0x19, 0x40);
    let (settings, _) = dialog(read(model(0x3837, 0x4019), 0).unwrap(), l7(a7));
    assert!(settings.offers[0].read_only.is_some());
    assert!(settings.not_tried.contains(&InputField::PollingRate));
    assert!(!settings.not_tried.contains(&InputField::DpiStages));
}

#[test]
fn a_g3_receiver_is_asked_whether_the_mouse_is_there() {
    let receiver = model(0x3837, 0x4245);
    let device = |online: u8| {
        move |last: &[u8]| {
            if last == g3::question(g3::LINK) {
                g3_reply(&[0xAA, 0xED, 0, 0, 0, 0, 0, 0, online])
            } else {
                g3_reply(&[0xAA, 0x30, 0, 0, 0, 0, 0, 0, 73, 0])
            }
        }
    };
    let on = talk(ask(receiver).as_mut(), device(1));
    assert_eq!((on.percent, on.charging), (Some(73), Some(false)));
    let off = talk(ask(receiver).as_mut(), device(0));
    assert_eq!((off.presence, off.percent), (Presence::Off, None));
    // It keeps a configuration of its own, which is not the mouse's.
    assert!(read(receiver, 0).is_none());
}

#[test]
fn a_report_the_mouse_sends_by_itself_is_passed_over() {
    let mut first = true;
    let found = talk(ask(model(0x3837, 0x418C)).as_mut(), |_| {
        if std::mem::take(&mut first) {
            g3_reply(&[0xAA, 0xFA, 1])
        } else {
            g3_reply(&[0xAA, 0x30, 0, 0, 0, 0, 0, 0, 88, 1])
        }
    });
    assert_eq!((found.percent, found.charging), (Some(88), Some(true)));
}

#[test]
fn a_g3_change_keeps_every_other_byte() {
    let mouse = model(0x3837, 0x418C);
    let mut block = G3_CONFIG;
    let mut device = move |last: &[u8]| {
        if last != g3::question(g3::CONFIG) {
            block = last[1..].try_into().unwrap();
            (block[0], block[1]) = (0xAA, 0x0E);
        }
        g3_reply(&block)
    };
    let (known, _) = dialog(read(mouse, 0).unwrap(), &mut device);
    // By cable it says nothing of the lift-off height, so it has none here.
    assert!(!known.offers.iter().any(|o| o.field == InputField::LiftOff));
    assert!(known.not_tried.is_empty());
    let wanted = InputSetting::SleepAfter(900);
    let (after, sent) = dialog(change(mouse, 0, &known, &wanted).unwrap(), &mut device);
    assert_eq!(after.values, [(InputField::SleepAfter, Ok(wanted))]);
    assert_eq!(
        sent[1][11..],
        G3_CONFIG[10..]
            .iter()
            .enumerate()
            .map(|(i, b)| if i == 42 { 15 } else { *b })
            .collect::<Vec<_>>()
    );
    let other = InputSetting::LiftOff(LiftOff::Low);
    assert!(change(mouse, 0, &known, &other).is_none());
}

#[test]
fn a_v3_answer_needs_its_checksum_and_a_mouse_on_the_air() {
    let receiver = model(0x3837, 0x1014);
    let reply = |status: u8, check: u8| {
        let mut report = vec![0x4D, 1, 1, 14, 0, 9, 0, 0];
        report.extend([0x37, 0x38, 0x26, 0x40, 3, 0, 0, 0, 0, 0, status, 0, 64, 0]);
        let sum = report[2..].iter().fold(0, |a, b| a ^ b);
        report.push(sum ^ check);
        report.resize(64, 0);
        report
    };
    let on = talk(ask(receiver).as_mut(), |_| reply(1, 0));
    assert_eq!(on.percent, Some(64));
    let off = talk(ask(receiver).as_mut(), |_| reply(0, 0));
    assert_eq!(off.presence, Presence::Off);
    for wrong in [reply(1, 1), vec![0x4D, 0xFF], vec![0x4D, 1, 0, 0, 0, 0]] {
        let found = talk(ask(receiver).as_mut(), |_| wrong.clone());
        assert_eq!(found.presence, Presence::NoAnswer);
    }
    assert!(read(receiver, 0).is_none());
}

#[test]
fn no_apple_device_and_no_unlisted_one_is_taken_for_a_mouse() {
    // MCHOSE keyboards are said to use Apple's vendor id.
    assert!(models().all(|m| m.family != Family::Mchose || m.vendor != 0x05AC));
    for product in [0x024F, 0x0250, 0x4015, 0x1020, 0x418C] {
        assert!(find(0x05AC, product).is_none_or(|m| m.family != Family::Mchose));
    }
    // Another product of the same vendor id, and the dock, which has another protocol.
    assert!(find(0x3837, 0x9999).is_none());
    assert!(find(0x3837, 0x1012).is_none());
    assert!(find(0x5253, 0x9999).is_none());
}
