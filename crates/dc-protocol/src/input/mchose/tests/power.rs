use super::super::super::Presence;
use super::*;

#[test]
fn an_l7_pro_plus_says_its_battery_by_cable_and_by_receiver() {
    let cable = power(model(0x3837, 0x4015), &mut Hub::new(L7_CABLE, L7_BLOCK));
    assert_eq!(cable.presence, Presence::On);
    assert_eq!((cable.percent, cable.charging), (Some(57), Some(true)));
    assert_eq!(cable.name, None);
    let receiver = power(model(0x5253, 0x1020), &mut Hub::new(L7_RECEIVER, L7_BLOCK));
    let said = (receiver.percent, receiver.charging);
    assert_eq!(said, (Some(100), Some(false)));
    assert_eq!(receiver.name.as_deref(), Some("MCHOSE L7 Pro+"));
    let k7 = power(model(0x3837, 0x1001), &mut Hub::new(K7_RECEIVER, K7_BLOCK));
    assert_eq!(
        (k7.percent, k7.name.as_deref()),
        (Some(28), Some("MCHOSE K7 Ultra"))
    );
}

/// A receiver repeats the last level of a mouse it does not reach (`HifumiDaisuki01/MchoseBatteryTray` `1e20f9b6`,
/// `PROTOCOL.md`: the link is bit 3; `ackd7/MCHOSE-A7V2UltraPlus-Battery` `cb5077d8` `src/hid/battery.rs` 342). Bit 4 says
/// nothing.
#[test]
fn a_mouse_that_is_off_or_asleep_has_no_battery() {
    let v2 = |flags: u8| [0x37, 0x38, 0x19, 0x40, 4, 2, 44, 5, flags, 80, 0];
    for flags in [0x01, 0x11, 0x00, 0x0E, 0x0F] {
        let found = power(model(0x3837, 0x100B), &mut Hub::new(v2(flags), L7_BLOCK));
        let said = (found.presence, found.percent, found.name);
        assert_eq!(said, (Presence::Off, None, None), "{flags:02x}");
    }
    let on = power(model(0x3837, 0x100B), &mut Hub::new(v2(0x09), L7_BLOCK));
    assert_eq!((on.presence, on.percent), (Presence::On, Some(80)));
}

#[test]
fn what_is_no_answer_is_no_battery() {
    let mut strange = L7_RECEIVER;
    strange[0] = 0x34;
    let mut full = L7_RECEIVER;
    full[9] = 101;
    let question = hub::report(hub::BATTERY, &[]);
    // Zeros with the right number, the question itself, silence, a short one, the answer to something else, another maker.
    let answers = [
        [&[0x11, 0xF9][..], &[0; 19]].concat(),
        question,
        Vec::new(),
        vec![0x11],
        hub_reply(hub::CONFIG, &L7_BLOCK),
        hub_reply(hub::BATTERY, &strange),
    ];
    for answer in answers {
        let found = power(model(0x5253, 0x1020), &mut Always(answer));
        assert_eq!((found.presence, found.percent), (Presence::NoAnswer, None));
    }
    // It is there, and what it says of the battery is no percentage.
    let found = power(model(0x5253, 0x1020), &mut Hub::new(full, L7_BLOCK));
    assert_eq!((found.presence, found.percent), (Presence::On, None));
}

struct Dongle(u8, u8);

impl Device for Dongle {
    fn hear(&mut self, report: &[u8]) {
        self.1 = report[2];
    }
    fn say(&mut self) -> Vec<u8> {
        let level = if self.1 == 0xED { self.0 } else { 73 };
        let mut report = vec![0, 0xAA, self.1, 0, 0, 0, 0, 0, 0, level, 0];
        report.resize(65, 0);
        report
    }
}

#[test]
fn a_g3_receiver_is_asked_whether_the_mouse_is_there() {
    let receiver = model(0x3837, 0x4245);
    let on = power(receiver, &mut Dongle(1, 0));
    assert_eq!((on.percent, on.charging), (Some(73), Some(false)));
    let off = power(receiver, &mut Dongle(0, 0));
    assert_eq!((off.presence, off.percent), (Presence::Off, None));
    let neither = power(receiver, &mut Dongle(0xFF, 0));
    assert_eq!(neither.presence, Presence::NoAnswer);
}

#[test]
fn a_report_the_mouse_sends_by_itself_is_passed_over() {
    let mut g3 = G3 {
        block: G3_CONFIG,
        asked: 0,
        own: false,
    };
    for product in [0x418C, 0x4012, 0x4013] {
        let found = power(model(0x3837, product), &mut g3);
        assert_eq!((found.percent, found.charging), (Some(88), Some(true)));
    }
}

#[test]
fn a_v3_mouse_says_its_battery_and_not_its_model() {
    // Observed: `4d 01 01 10 00 09 ... 53 00 08 e4 d8`, a K7 V2 Ultra+ (`mitsimi/mchose-tray` `f76a748b` `PROTOCOL.md`).
    let mut seen = vec![
        0x4d, 1, 1, 0x10, 0, 9, 0, 0, 0x37, 0x38, 0x26, 0x40, 4, 0, 0, 0, 0, 0x10, 2, 0, 0x53, 0,
        8, 0xe4, 0xd8,
    ];
    seen.resize(64, 0);
    let receiver = model(0x3837, 0x1014);
    let found = power(receiver, &mut Always(seen.clone()));
    assert_eq!((found.percent, found.charging), (Some(83), Some(false)));
    // It gives the number of the A5 V3 Ultra+.
    assert_eq!(found.name, None);
    let mut off = Modern::new();
    off.info[10] = 0;
    let off = power(receiver, &mut off);
    assert_eq!((off.presence, off.percent), (Presence::Off, None));
    seen[24] ^= 1;
    // Out of reach: decided 2026-12-26 by the coordinator; before that it was "no answer".
    let away = power(receiver, &mut Always(v3::report(v3::INFO, &[0xFF])));
    assert_eq!((away.presence, away.percent), (Presence::Off, None));
    // A wrong checksum, a refusal, silence.
    let mut refused = vec![0x4d, 1, 0, 0, 0, 0, 0, 0xff];
    refused.resize(64, 0);
    for answer in [seen, refused, Vec::new()] {
        let found = power(receiver, &mut Always(answer));
        assert_eq!((found.presence, found.percent), (Presence::NoAnswer, None));
    }
}

#[test]
fn an_a5_says_which_one_it_is_behind_a_receiver() {
    let found = power(model(0x2023, 0xF015), &mut First::new());
    assert_eq!((found.percent, found.charging), (Some(73), Some(false)));
    assert_eq!(found.name.as_deref(), Some("MCHOSE A5 Pro"));
    // A receiver that repeats the question, and one that says nothing.
    let question = a5::report(a5::FIRMWARE, &[]);
    for answer in [question, vec![0; 64], Vec::new()] {
        let found = power(model(0x2023, 0xF015), &mut Always(answer));
        assert_eq!((found.presence, found.percent), (Presence::NoAnswer, None));
    }
}

/// A receiver that does not reach its V3 mouse says one byte, FF: `OpenMouse` `da38edb5`, `src/mchose/v3.ts` 770-782.
#[test]
fn a_v3_mouse_out_of_reach_is_off_and_never_written_to() {
    let away = v3::report(v3::INFO, &v3::AWAY);
    let receiver = model(0x3837, 0x1018);
    let mut battery = ask(receiver);
    battery.next().unwrap();
    battery.answer(&away);
    assert_eq!(battery.found()[0].presence, Presence::Off);
    assert_eq!(battery.found()[0].percent, None);
    // By cable nothing is out of reach.
    let mut battery = ask(model(0x3837, 0x4033));
    battery.next().unwrap();
    battery.answer(&away);
    assert_eq!(battery.found()[0].presence, Presence::NoAnswer);
    let (settings, sent) = run(read(receiver, 0).unwrap(), &mut Always(away));
    assert_eq!(settings.offers, []);
    assert_eq!(sent, [v3::report(v3::INFO, &[])]);
}

#[test]
fn a_report_of_one_protocol_is_none_of_another() {
    let all = [
        (0x4019, hub::report(hub::BATTERY, &[])),
        (0x418C, g3::question(g3::BATTERY)),
        (0x4033, v3::report(v3::INFO, &[])),
        (0xF017, a5::report(a5::BATTERY, &[])),
    ];
    for (product, _) in &all {
        let vendor = if *product == 0xF017 { 0x2023 } else { 0x3837 };
        for (other, report) in &all {
            let speaks = super::super::speaks(model(vendor, *product), report);
            assert_eq!(speaks, other == product, "{product:04x} {other:04x}");
            // And no question is its own answer.
            assert!(!super::super::is_answer(report, report));
        }
    }
}
