use dc_core::ReadError;
use dc_core::input::{LiftOff, Limits, Offer, SensorAngle, SensorMode};

use super::*;

fn offer(settings: &Settings, field: InputField) -> &Offer {
    settings.offers.iter().find(|o| o.field == field).unwrap()
}

fn l7() -> Hub {
    Hub::new(L7_CABLE, L7_BLOCK)
}

#[test]
fn the_settings_of_an_l7_pro_plus_are_read() {
    let settings = read_all(model(0x3837, 0x4015), &mut l7());
    let expected = [
        one_each(&[800], 0),
        InputSetting::PollingRate(1000),
        InputSetting::LiftOff(LiftOff::Low),
        InputSetting::SleepAfter(120),
        InputSetting::Debounce(0),
        InputSetting::StraightLines(false),
        // Byte 17 is 81.
        InputSetting::MotionSync(false),
        InputSetting::RippleControl(false),
        InputSetting::SensorAngle(SensorAngle(0)),
        InputSetting::SensorMode(SensorMode::Esports),
    ];
    let all: Vec<_> = settings
        .values
        .iter()
        .map(|(_, v)| v.clone().unwrap())
        .collect();
    assert_eq!(all, expected);
    // Nobody was seen to change these on this model.
    let not_tried = [
        InputField::SleepAfter,
        InputField::StraightLines,
        InputField::RippleControl,
        InputField::SensorAngle,
        InputField::SensorMode,
    ];
    assert_eq!(settings.not_tried, not_tried);
}

/// derived-upstream: `OpenMouse-Project/mouse-protocol` ef29e64d, `docs/mchose-protocol.md` L437-L469 and `src/mchose/index.test.ts` L324-L341: the mode is
/// the seventh field (1 to 3) and comes back in the upper two bits of byte 17 (0, 2, 3); the angle is the ninth, after a 1, and comes back in byte
/// 49. Both were changed and put back on a real A7 V2 Ultra+.
#[test]
fn the_sensor_is_turned_and_works_harder_and_the_rest_stays() {
    let mouse = model(0x3837, 0x4021);
    let ultra = [0x37, 0x38, 0x21, 0x40, 0, 0, 0, 0, 9, 60, 0];
    let known = read_all(mouse, &mut Hub::new(ultra, L7_BLOCK));
    for field in [InputField::SensorAngle, InputField::SensorMode] {
        assert!(!known.not_tried.contains(&field));
    }
    let mode = |mode| InputSetting::SensorMode(mode);
    let angle = |degrees| InputSetting::SensorAngle(SensorAngle(degrees));
    let height = L7_BLOCK[17] & 3;
    let low = L7_BLOCK[17] & 0x3F;
    for (wanted, fields, byte, turned) in [
        (mode(SensorMode::Performance), [1, 0, 0], low, 0),
        (mode(SensorMode::Ultra), [3, 0, 0], low | 0xC0, 0),
        (angle(-15), [0, 1, 0xF1], L7_BLOCK[17], 0xF1),
        (angle(30), [0, 1, 30], L7_BLOCK[17], 30),
        (angle(-30), [0, 1, 0xE2], L7_BLOCK[17], 0xE2),
    ] {
        let mut device = Hub::new(ultra, L7_BLOCK);
        let (after, writes) = make(mouse, &mut device, &wanted);
        assert_eq!(after.values, [(wanted.field(), Ok(wanted))]);
        let sent = [&[0x42, height, 0, 0, 0, 0, 0][..], &fields].concat();
        assert_eq!(writes, [plain(0x11, &sent)]);
        let mut expected = L7_BLOCK;
        (expected[17], expected[49]) = (byte, turned);
        assert_eq!(device.next, expected);
    }
    for refused in [angle(31), angle(-31), angle(i8::MIN)] {
        assert!(change(mouse, 0, &known, &refused).is_none());
    }
}

#[test]
fn a_number_that_the_makers_app_does_not_have_is_shown_and_stays() {
    let mouse = model(0x3837, 0x4021);
    let ultra = [0x37, 0x38, 0x21, 0x40, 0, 0, 0, 0, 9, 60, 0];
    let mut block = L7_BLOCK;
    (block[17], block[49]) = (block[17] & 0x3F | 0x40, 0x8F);
    let known = read_all(mouse, &mut Hub::new(ultra, block));
    let why = |settings: &Settings, field| offer(settings, field).read_only.clone().unwrap();
    assert!(why(&known, InputField::SensorAngle).contains("-113\u{b0}"));
    assert!(why(&known, InputField::SensorMode).contains("number 1"));
    // Also not when it was another number while the page was read.
    let before = read_all(mouse, &mut Hub::new(ultra, L7_BLOCK));
    for wanted in [
        InputSetting::SensorAngle(SensorAngle(0)),
        InputSetting::SensorMode(SensorMode::Ultra),
    ] {
        assert!(change(mouse, 0, &known, &wanted).is_none());
        let mut device = Hub::new(ultra, block);
        let _ = run(change(mouse, 0, &before, &wanted).unwrap(), &mut device);
        assert_eq!(device.next, block);
    }
    // Other things have commands of their own there, or leave these two alone.
    assert!(offer(&known, InputField::StraightLines).read_only.is_none());

    // A V3 mouse gets the whole block back, so nothing in that is changed.
    let mouse = model(0x3837, 0x4027);
    for (at, byte) in [(5, 0x43), (6, 31)] {
        let mut v3 = Modern::new();
        v3.settings[at] = byte;
        let known = read_all(mouse, &mut v3);
        for offer in &known.offers {
            let stages = offer.field == InputField::DpiStages;
            assert_eq!(offer.read_only.is_none(), stages, "{offer:?}");
        }
        let sleep = InputSetting::SleepAfter(60);
        assert!(change(mouse, 0, &known, &sleep).is_none());
        let before = read_all(mouse, &mut Modern::new());
        let start = v3.settings.clone();
        let _ = run(change(mouse, 0, &before, &sleep).unwrap(), &mut v3);
        assert_eq!(v3.settings, start);
    }
}

/// Each report is the one the maker's app was seen to send.
#[test]
fn a_change_is_the_command_the_makers_app_sends() {
    let cable = model(0x3837, 0x4015);
    let one = |mouse, device: &mut Hub, wanted: InputSetting| {
        let (after, writes) = make(mouse, device, &wanted);
        assert_eq!(after.values, [(wanted.field(), Ok(wanted))]);
        assert_eq!(writes.len(), 1);
        writes[0].clone()
    };
    // L7 Pro+: 08, 12, 14 and 02 of the captures.
    let rate = one(cable, &mut l7(), InputSetting::PollingRate(2000));
    assert_eq!(rate, plain(0x11, &[0x41, 3, 0]));
    let lift = one(cable, &mut l7(), InputSetting::LiftOff(LiftOff::High));
    assert_eq!(lift, plain(0x11, &[0x42, 2]));
    let delay = one(cable, &mut l7(), InputSetting::Debounce(1));
    assert_eq!(delay, plain(0x11, &[0x43, 1]));
    let dpi = one(cable, &mut l7(), one_each(&[400], 0));
    let table = [0x90, 1, 0x20, 3, 0x40, 6, 0x80, 0x0c, 0, 0x19, 0x90, 0x65];
    let body = [&[0x40, 0, 0, 0][..], &table, &[1, 0xFF], &table].concat();
    assert_eq!(dpi, plain(0x12, &body));
    // The same on the receiver: 17 to 20.
    let receiver = model(0x5253, 0x1020);
    let mut behind = Hub::new(L7_RECEIVER, L7_BLOCK);
    let rate = one(receiver, &mut behind, InputSetting::PollingRate(8000));
    assert_eq!(rate, plain(0x11, &[0x41, 0, 5]));
    // L7 Pro: 10.15 and 10.17.
    let pro = || Hub::new([0x53, 0x52, 0xB0, 0, 0, 0, 0, 0, 9, 60, 0], L7_BLOCK);
    let on = one(receiver, &mut pro(), InputSetting::StraightLines(true));
    assert_eq!(on, plain(0x11, &[0x42, 1, 0, 1]));
    let mut mouse = pro();
    mouse.next[17] |= 8;
    let off = one(receiver, &mut mouse, InputSetting::StraightLines(false));
    assert_eq!(off, plain(0x11, &[0x42, 1, 0, 2]));
    for (on, byte) in [(true, 1), (false, 2)] {
        let mut mouse = pro();
        mouse.next[17] |= if on { 0 } else { 0x14 };
        let ripple = one(receiver, &mut mouse, InputSetting::RippleControl(on));
        assert_eq!(ripple, plain(0x11, &[0x42, 1, byte]));
        let sync = one(receiver, &mut mouse, InputSetting::MotionSync(on));
        assert_eq!(sync, plain(0x11, &[0x42, 1, 0, 0, byte]));
    }
    let sleep = one(receiver, &mut pro(), InputSetting::SleepAfter(180));
    assert_eq!(sleep, plain(0x11, &[0x0A, 1, 3]));
    let never = one(receiver, &mut pro(), InputSetting::SleepAfter(0));
    assert_eq!(never, plain(0x11, &[0x0A, 0, 0]));
}

#[test]
fn a_change_leaves_every_other_byte_alone() {
    let mouse = model(0x3837, 0x4150);
    let all = [
        (InputSetting::PollingRate(125), vec![]),
        (InputSetting::PollingRate(4000), vec![1]),
        (InputSetting::LiftOff(LiftOff::Low), vec![17]),
        (InputSetting::SleepAfter(600), vec![19]),
        (InputSetting::Debounce(3), vec![18]),
        (InputSetting::StraightLines(false), vec![17]),
    ];
    for (wanted, places) in all {
        let mut k7 = Hub::new(K7_RECEIVER, K7_BLOCK);
        let _ = make(mouse, &mut k7, &wanted);
        let differ: Vec<usize> = (0..63).filter(|i| k7.next[*i] != K7_BLOCK[*i]).collect();
        assert_eq!(differ, places, "{wanted:?}");
        // Ripple and motion sync, which are in the same byte.
        assert_eq!(k7.next[17] & 0x14, K7_BLOCK[17] & 0x14, "{wanted:?}");
    }
}

#[test]
fn stages_that_are_not_used_and_the_other_link_stay() {
    let mut k7 = Hub::new(K7_RECEIVER, K7_BLOCK);
    let (after, _) = make(
        model(0x3837, 0x1001),
        &mut k7,
        &one_each(&[500, 1000, 1500, 2000], 3),
    );
    assert_eq!(after.values[0].1, Ok(one_each(&[500, 1000, 1500, 2000], 3)));
    // Five and six; the cable's stage was the third.
    assert_eq!(k7.next[12..16], K7_BLOCK[12..16]);
    assert_eq!((k7.next[1], k7.next[2]), (0x22, 0x23));
    // With two left, the cable has the last of them.
    let _ = make(model(0x3837, 0x1001), &mut k7, &one_each(&[500, 1000], 0));
    assert_eq!((k7.next[1], k7.next[2]), (0x21, 0x20));
}

#[test]
fn the_two_directions_can_differ() {
    let stage = Dpi { x: 800, y: 1200 };
    let wanted = InputSetting::DpiStages(DpiStages {
        stages: vec![stage],
        active: 0,
    });
    let (after, _) = make(model(0x3837, 0x4015), &mut l7(), &wanted);
    assert_eq!(after.values[0].1, Ok(wanted));
}

#[test]
fn a_mouse_that_is_slow_is_asked_again_and_one_that_refuses_is_not_done() {
    let mouse = model(0x3837, 0x4015);
    let wanted = InputSetting::Debounce(8);
    let mut slow = l7();
    slow.late = 3;
    let (after, writes) = make(mouse, &mut slow, &wanted);
    assert_eq!(after.values[0].1, Ok(wanted.clone()));
    assert_eq!(writes.len(), 1);
    let mut stubborn = l7();
    stubborn.late = 200;
    let (after, writes) = make(mouse, &mut stubborn, &wanted);
    assert_eq!(after.values[0].1, Ok(InputSetting::Debounce(0)));
    assert_eq!(writes.len(), 1);
}

/// One that is gone after it was written to.
struct Gone(Hub, bool);

impl Device for Gone {
    fn hear(&mut self, report: &[u8]) {
        self.0.hear(report);
        self.1 |= self.0.asked == hub::DEBOUNCE;
    }
    fn say(&mut self) -> Vec<u8> {
        if self.1 { Vec::new() } else { self.0.say() }
    }
}

#[test]
fn a_mouse_that_is_gone_after_a_change_has_not_confirmed_it() {
    let mouse = model(0x3837, 0x4015);
    let wanted = InputSetting::Debounce(8);
    let (after, _) = make(mouse, &mut Gone(l7(), false), &wanted);
    let expected = [(InputField::Debounce, Err(ReadError::NoReply))];
    assert_eq!(after.values, expected);
}

#[test]
fn a_mouse_that_is_off_is_not_written_to() {
    let receiver = model(0x5253, 0x1020);
    let known = read_all(receiver, &mut Hub::new(L7_RECEIVER, L7_BLOCK));
    let mut unlinked = L7_RECEIVER;
    unlinked[8] = 1;
    let mut off = Hub::new(unlinked, L7_BLOCK);
    let dialog = change(receiver, 0, &known, &InputSetting::Debounce(5)).unwrap();
    let (after, sent) = run(dialog, &mut off);
    assert!(after.values.is_empty() && after.offers.is_empty());
    assert_eq!(sent, [hub::report(hub::BATTERY, &[])]);
    // The one that is there now has no such height.
    let mut other = Hub::new([0x53, 0x52, 0x10, 0, 0, 0, 0, 0, 9, 60, 0], L7_BLOCK);
    let dialog = change(receiver, 0, &known, &InputSetting::LiftOff(LiftOff::High)).unwrap();
    let (_, sent) = run(dialog, &mut other);
    assert_eq!(sent.len(), 2);
}

#[test]
fn a_model_has_only_what_a_source_says_of_it() {
    // An A7 has no highest resolution in any source, and nobody says how it counts the height.
    let a7 = [0x53, 0x52, 0x70, 0, 0, 0, 0, 0, 9, 60, 0];
    let settings = read_all(model(0x5253, 0x1021), &mut Hub::new(a7, L7_BLOCK));
    assert!(offer(&settings, InputField::DpiStages).read_only.is_some());
    assert!(
        settings
            .offers
            .iter()
            .all(|o| o.field != InputField::LiftOff)
    );
    let rates = Limits::Choices(vec![125, 500, 1000]);
    assert_eq!(offer(&settings, InputField::PollingRate).limits, rates);
    // One whose settings no source describes says its battery only.
    let ax5 = [0x37, 0x38, 0x10, 0x40, 0, 0, 0, 0, 9, 60, 0];
    let settings = read_all(model(0x5253, 0x1020), &mut Hub::new(ax5, L7_BLOCK));
    assert_eq!(settings.offers, []);
    assert!(read(model(0x3837, 0x4010), 0).is_none());
}

#[test]
fn a_stage_that_is_not_used_is_not_the_one_in_use() {
    // An A7 V2 was seen on a stage beyond those that are used.
    let mut block = L7_BLOCK;
    block[1] = 0x21;
    let settings = read_all(model(0x3837, 0x4015), &mut Hub::new(L7_CABLE, block));
    assert_eq!(settings.values[0].1, Err(ReadError::NotReported));
    assert_eq!(
        value(&settings, InputField::PollingRate),
        InputSetting::PollingRate(1000)
    );
}

fn g3_v2() -> G3 {
    G3 {
        block: G3_CONFIG,
        asked: 0,
        own: false,
    }
}

#[test]
fn a_g3_v2_changes_one_byte_and_keeps_the_rest() {
    let mouse = model(0x3837, 0x418C);
    let known = read_all(mouse, &mut g3_v2());
    let stages = one_each(&[400, 800, 1600, 3200, 6400, 12000], 2);
    assert_eq!(value(&known, InputField::DpiStages), stages);
    assert_eq!(
        value(&known, InputField::PollingRate),
        InputSetting::PollingRate(250)
    );
    assert_eq!(
        value(&known, InputField::Debounce),
        InputSetting::Debounce(10)
    );
    // Two projects count its height from different numbers.
    assert!(known.offers.iter().all(|o| o.field != InputField::LiftOff));
    assert_eq!(known.not_tried, []);
    let all = [
        (InputSetting::SleepAfter(900), 52, 15),
        (InputSetting::PollingRate(1000), 10, 4),
        (InputSetting::Debounce(4), 51, 4),
        (InputSetting::StraightLines(false), 50, 0),
        (InputSetting::ScrollReversed(true), 48, 1),
    ];
    for (wanted, at, byte) in all {
        let mut g3 = g3_v2();
        let (after, writes) = make(mouse, &mut g3, &wanted);
        assert_eq!(after.values, [(wanted.field(), Ok(wanted))]);
        let mut expected = G3_CONFIG;
        expected[at] = byte;
        assert_eq!(writes[0][11..], expected[10..]);
        assert_eq!(
            writes[0][..11],
            [0, 0x55, 0x0F, 0xAE, 0x0A, 0x30, 1, 1, 1, 0, 0]
        );
    }
    // Of the A7e no source has the limits.
    for product in [0x4012, 0x4013] {
        assert!(read(model(0x3837, product), 0).is_none());
    }
    // Its receiver keeps a configuration of its own: it is not asked, and the page says why.
    let receiver = model(0x3837, 0x4245);
    let (settings, sent) = run(read(receiver, 0).unwrap(), &mut g3_v2());
    assert_eq!((settings, sent), (Settings::default(), Vec::new()));
    assert!(super::super::left_out(receiver).is_some());
}

#[test]
fn a_v3_mouse_behind_a_receiver_has_only_what_all_of_them_have() {
    let known = read_all(model(0x3837, 0x1018), &mut Modern::new());
    let stages = one_each(&[400, 800, 1600, 3200, 6400, 50000], 1);
    assert_eq!(value(&known, InputField::DpiStages), stages);
    assert!(offer(&known, InputField::DpiStages).read_only.is_some());
    assert_eq!(
        value(&known, InputField::PollingRate),
        InputSetting::PollingRate(2000)
    );
    assert_eq!(
        value(&known, InputField::SleepAfter),
        InputSetting::SleepAfter(180)
    );
    assert_eq!(
        value(&known, InputField::Debounce),
        InputSetting::Debounce(8)
    );
    assert!(known.offers.iter().all(|o| o.field != InputField::LiftOff));
    // Nobody is known to have changed anything on one.
    let changeable = known.offers.iter().filter(|o| o.read_only.is_none());
    assert_eq!(known.not_tried.len(), changeable.count());
}

#[test]
fn a_v3_change_keeps_the_bytes_nobody_knows() {
    let mouse = model(0x3837, 0x4027);
    let all = [
        (InputSetting::PollingRate(8000), vec![(1, 0x61)]),
        (InputSetting::PollingRate(125), vec![(1, 0x01)]),
        (InputSetting::LiftOff(LiftOff::Low), vec![(5, 0x01)]),
        (InputSetting::StraightLines(true), vec![(5, 0x49)]),
        (InputSetting::MotionSync(true), vec![(5, 0x51)]),
        (InputSetting::RippleControl(true), vec![(5, 0x45)]),
        (InputSetting::SensorAngle(SensorAngle(-30)), vec![(6, 0xE2)]),
        (
            InputSetting::SensorMode(SensorMode::Performance),
            vec![(5, 0x40)],
        ),
        (InputSetting::SensorMode(SensorMode::Ultra), vec![(5, 0x42)]),
        (InputSetting::SleepAfter(0), vec![(3, 0), (4, 1)]),
        (InputSetting::Debounce(2), vec![(7, 2), (8, 2)]),
    ];
    for (wanted, places) in all {
        let mut v3 = Modern::new();
        let (after, writes) = make(mouse, &mut v3, &wanted);
        assert_eq!(after.values, [(wanted.field(), Ok(wanted))]);
        assert_eq!(writes.len(), 1);
        let mut expected = V3_SETTINGS;
        for (at, byte) in places {
            expected[at] = byte;
        }
        assert_eq!(v3.settings, expected);
    }
    let mut v3 = Modern::new();
    let wanted = one_each(&[400, 900], 0);
    let (after, writes) = make(mouse, &mut v3, &wanted);
    assert_eq!(after.values, [(InputField::DpiStages, Ok(wanted))]);
    // Profile, across, not separate, two, the first; then all six.
    assert_eq!(writes[0][8..17], [0, 0, 0, 2, 0, 0x90, 1, 0x84, 3]);
    assert_eq!(v3.dpi[9..], V3_DPI[9..]);
}

#[test]
fn a_v3_mouse_with_two_of_something_is_not_made_even() {
    let mouse = model(0x3837, 0x4027);
    let mut uneven = Modern::new();
    uneven.settings[8] = 3;
    uneven.dpi[4] = 1;
    let known = read_all(mouse, &mut uneven);
    for field in [InputField::Debounce, InputField::DpiStages] {
        assert!(offer(&known, field).read_only.is_some(), "{field:?}");
    }
    assert!(change(mouse, 0, &known, &InputSetting::Debounce(3)).is_none());
}

#[test]
fn a_v3_mouse_that_gives_fewer_settings_is_not_written_to() {
    let mouse = model(0x3837, 0x4027);
    let mut short = Modern::new();
    short.settings.truncate(9);
    assert_eq!(read_all(mouse, &mut short).offers, []);
}

#[test]
fn an_a5_pro_has_the_rates_of_its_receiver() {
    let receiver = model(0x2023, 0xF015);
    let known = read_all(receiver, &mut First::new());
    let rates = Limits::Choices(vec![125, 250, 500, 1000, 2000, 4000]);
    assert_eq!(offer(&known, InputField::PollingRate).limits, rates);
    assert_eq!(
        value(&known, InputField::DpiStages),
        one_each(&[800, 1600], 1)
    );
    assert_eq!(
        value(&known, InputField::SleepAfter),
        InputSetting::SleepAfter(900)
    );
    assert_eq!(
        value(&known, InputField::Debounce),
        InputSetting::Debounce(4)
    );
    // How high an A5 Pro goes no source says.
    assert!(offer(&known, InputField::DpiStages).read_only.is_some());
    // A rate that was never set is 0, not 0 Hz.
    let mut new = First::new();
    new.put(a5::RATE, vec![0]);
    let known = read_all(receiver, &mut new);
    let rate = known
        .values
        .iter()
        .find(|(f, _)| *f == InputField::PollingRate);
    assert_eq!(rate.unwrap().1, Err(ReadError::NotReported));
}

#[test]
fn an_a5_change_is_one_command() {
    let max = model(0x2023, 0xF019);
    let all = [
        (
            InputSetting::PollingRate(500),
            a5::report(a5::SET_RATE, &[2]),
        ),
        (
            InputSetting::SleepAfter(600),
            a5::report(a5::SET_SLEEP, &[2, 0x58]),
        ),
        (
            InputSetting::Debounce(9),
            a5::report(a5::SET_DEBOUNCE, &[1, 9]),
        ),
        (
            InputSetting::LiftOff(LiftOff::High),
            a5::report(a5::SET_LIFT, &[2]),
        ),
        (
            InputSetting::StraightLines(true),
            a5::report(a5::SET_STRAIGHT, &[1]),
        ),
    ];
    for (wanted, report) in all {
        let (after, writes) = make(max, &mut First::new(), &wanted);
        assert_eq!(after.values, [(wanted.field(), Ok(wanted))]);
        assert_eq!(writes, [report]);
    }
    let wanted = one_each(&[400, 800, 26000], 2);
    let (after, writes) = make(max, &mut First::new(), &wanted);
    assert_eq!(after.values, [(InputField::DpiStages, Ok(wanted))]);
    assert_eq!(writes[0][..12], [0, 0, 2, 14, 1, 1, 1, 3, 1, 0x90, 1, 0x90]);
    assert_eq!(writes[1][..8], [0, 0, 2, 2, 1, 2, 1, 3]);
}
