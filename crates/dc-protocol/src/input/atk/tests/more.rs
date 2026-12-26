// The sleep of a radio, heights on a scale, and the colours of the stages.
use super::*;

// `gryzon`, `src/mouse.rs`, `changes_touch_only_their_own_bytes`: the place of the radio. It writes two more, which the mouse does
// not need for it (its commit `6146f2fa`): the time that ATK HUB shows and that of the sensor stay as they are.
#[test]
fn an_a9_ultimate_plus_sleeps_by_the_time_of_its_radio() {
    let ids = (0x373B, 0x1278);
    let mut mouse = First::a9_plus();
    let known = mouse.read(ids);
    let times = [10, 30, 60, 120, 180, 240];
    let limit = limits(&known, InputField::SleepAfter);
    assert_eq!(limit, Some(Limits::Choices(times.into())));
    let setting = InputSetting::SleepAfter(120);
    let after = mouse.change(ids, &known, &setting);
    assert_eq!(value(&after, InputField::SleepAfter), Some(setting));
    assert_eq!(mouse.written, [(0xBB, hex("78 dd"))]);
    // Also where the sensor has a time of its own.
    mouse.memory[0xB5..0xB9].copy_from_slice(&hex("01 54 03 52"));
    mouse.written.clear();
    let known = mouse.read(ids);
    mouse.change(ids, &known, &InputSetting::SleepAfter(10));
    assert_eq!(mouse.written, [(0xBB, hex("0a 4b"))]);
    // The other mouse of that name was not looked at: its time is neither shown nor changed.
    mouse.numbers = [1, 39];
    let known = mouse.read(ids);
    assert_eq!(limits(&known, InputField::SleepAfter), None);
    // Nor is the place of the radio read on any other.
    let mut other = First::r1();
    let mut asked = Vec::new();
    let mut talk = settings::read(listed(CABLE), 0).expect("has settings");
    talk_with(&mut *talk, |frame| {
        asked.push((frame[1], u16::from_be_bytes([frame[3], frame[4]])));
        other.reply(frame)
    });
    assert!(asked.contains(&(READ, 0xB5)) && !asked.contains(&(READ, 0xBB)));
}

#[test]
fn a_sensor_with_a_scale_has_its_heights_in_tenths_of_a_millimetre() {
    let height = |tenths| InputSetting::LiftOff(LiftOff::Height(tenths));
    let scale = Limits::Range {
        min: 7,
        max: 17,
        step: 1,
    };
    let ids = (0x373B, 0x1278);
    let mut first = First::a9_plus();
    let known = first.read(ids);
    // `06 4f`, as this mouse, an A9 Ultimate and an A9 Ultra Max 2.0 had it.
    assert_eq!(value(&known, InputField::LiftOff), Some(height(12)));
    assert_eq!(limits(&known, InputField::LiftOff), Some(scale.clone()));
    for (tenths, bytes) in [(7, "01 54"), (17, "0b 4a")] {
        let after = first.change(ids, &known, &height(tenths));
        assert_eq!(value(&after, InputField::LiftOff), Some(height(tenths)));
        assert_eq!(first.written.pop(), Some((0x0A, hex(bytes))));
    }
    for wrong in [height(6), height(18), InputSetting::LiftOff(LiftOff::High)] {
        assert!(settings::change(listed(ids), 0, &known, &wrong).is_none());
    }
    // The A9 Plus 3.0 (2,34) with level 6, which is written as one less.
    let mut second = Second::nk();
    second.numbers = (2, 34);
    second.config[5] = 5;
    let known = second.read(NK_RECEIVER);
    assert_eq!(value(&known, InputField::LiftOff), Some(height(12)));
    let after = second.change(NK_RECEIVER, &known, &height(17));
    assert_eq!(value(&after, InputField::LiftOff), Some(height(17)));
    assert_eq!(second.config[5], 10);
}

// The sources have two heights for it, or eleven.
#[test]
fn the_heights_of_a_paw3395_ultra_are_not_shown() {
    let mut mouse = First::a9_plus();
    mouse.numbers = [1, 6];
    let known = mouse.read(CABLE);
    assert_eq!(listed_sensor([1, 6]), Sensor::P3395Ultra);
    assert_eq!(limits(&known, InputField::LiftOff), None);
}

fn listed_sensor([cid, mid]: [u8; 2]) -> Sensor {
    let mid = mid.into();
    Identity { cid, mid }.sensor(listed(CABLE))
}

/// `receiver-atk-hub.txt`, "changing dpi4 color": the rows before and after.
const COLOURED: [(usize, &str); 4] = [
    (0x2C, "ff 00 00 56 00 ff 00 56"),
    (0x34, "ff 00 ff 57 5c ff 7c 7e"),
    (0x3C, "ff c3 5c 37 ff ff 00 57"),
    (0x44, "ff 00 ff 57 ff 00 ff 57"),
];

fn coloured(numbers: [u8; 2]) -> First {
    let mut mouse = First::r1();
    mouse.numbers = numbers;
    for (at, row) in COLOURED {
        mouse.memory[at..at + 8].copy_from_slice(&hex(row));
    }
    mouse.before.clone_from(&mouse.memory);
    mouse
}

fn colours(all: &[u32]) -> InputSetting {
    let one = |c: &u32| {
        let [_, r, g, b] = c.to_be_bytes();
        Colour { r, g, b }
    };
    InputSetting::StageColours(all.iter().map(one).collect())
}

#[test]
fn the_colour_of_a_stage_is_written_as_the_makers_app_does_and_keeps_the_one_beside_it() {
    let ids = (0x3554, 0xF58A);
    let mut mouse = coloured([2, 8]);
    let known = mouse.read(ids);
    let before = colours(&[0xFF_0000, 0x00_FF00, 0xFF_00FF, 0x5C_FF7C]);
    assert_eq!(
        value(&known, InputField::StageColours),
        Some(before.clone())
    );
    let setting = colours(&[0xFF_0000, 0x00_FF00, 0xFF_00FF, 0x2B_A644]);
    let after = mouse.change(ids, &known, &setting);
    assert_eq!(value(&after, InputField::StageColours), Some(setting));
    assert_eq!(mouse.written, [(0x34, hex("ff 00 ff 57 2b a6 44 40"))]);
    let back = mouse.read(ids);
    mouse.change(ids, &back, &before);
    assert_eq!(mouse.memory, mouse.before);
    // One for each stage, no more and no fewer.
    for wrong in [colours(&[0xFF_0000; 3]), colours(&[0xFF_0000; 5])] {
        mouse.written.clear();
        mouse.change(ids, &known, &wrong);
        assert_eq!(mouse.written, []);
    }
}

#[test]
fn colours_that_are_not_whole_or_of_a_mouse_without_the_light_are_not_shown() {
    let shown = |mouse: &mut First| {
        let known = mouse.read(CABLE);
        limits(&known, InputField::StageColours).is_some()
    };
    assert!(shown(&mut coloured([2, 8])));
    // The A9 Plus NK: ATK HUB lists no light.
    assert!(!shown(&mut coloured([2, 83])));
    // Its owner saw the light of the A9 Ultimate, and changed its colours.
    assert!(shown(&mut coloured([1, 3])));
    let mut broken = coloured([2, 8]);
    broken.memory[0x37] ^= 1;
    assert!(!shown(&mut broken));
    let mut second = Second::nk();
    let known = second.read(NK_RECEIVER);
    assert_eq!(limits(&known, InputField::StageColours), None);
}

// A program with more rights opens an interface with keys on it for these, so each must say why no keyboard is behind it.
#[test]
fn each_receiver_says_why_it_is_a_mouses_own() {
    let receivers = || MODELS.iter().filter(|m| m.plug == Plug::Receiver);
    for m in receivers() {
        let mut named = RECEIVERS
            .iter()
            .filter(|r| (r.0, r.1) == (m.vendor, m.product));
        let why = named.next().map_or("", |r| r.2);
        assert!(
            why.contains('`') && why.len() > 30,
            "{:04X}: {why}",
            m.product
        );
        assert!(named.next().is_none(), "{:04X} twice", m.product);
        assert!(is_only_for_mice(m));
        // One that nothing is said of is not taken for one.
        let unknown = Model {
            product: 0x1159,
            ..*m
        };
        assert!(!is_only_for_mice(&unknown));
    }
    assert_eq!(RECEIVERS.len(), receivers().count());
}

// `hid-kysona` and `hid-pulsar` read the battery of some of them: then the mouse is asked only who it is.
#[test]
fn where_the_system_reads_the_battery_the_mouse_is_not_asked_for_it() {
    let ask = |ids: (u16, u16), reply: &mut dyn FnMut(&[u8]) -> Vec<u8>| {
        let mut talk = crate::input::ask_without_battery(listed(ids));
        let (mut waiting, mut commands) = (Vec::new(), Vec::new());
        while let Some(next) = talk.next() {
            if let Some(frame) = next.frame {
                commands.push(frame.command().command);
                waiting = reply(frame.bytes());
            }
            if next.read {
                talk.answer(&std::mem::take(&mut waiting));
            }
        }
        (talk.found().remove(0), commands)
    };
    let mut first = First::x1();
    let (found, asked) = ask(RECEIVER, &mut |f| first.reply(f));
    assert_eq!(found.name.as_deref(), Some("ATK X1 PRO MAX"));
    assert_eq!((found.presence, found.percent), (Presence::On, None));
    assert!(!asked.contains(&number(V1, 4)), "{asked:x?}");
    let mut second = Second::nk();
    let (found, asked) = ask(NK_RECEIVER, &mut |f| second.reply(f));
    assert_eq!((found.presence, found.percent), (Presence::On, None));
    let level = [BATTERY_V2, 0x0F].map(|c| number(V2, c));
    assert!(!asked.iter().any(|a| level.contains(a)), "{asked:x?}");
    // One that is off is still off.
    first.online = false;
    let (found, _) = ask(RECEIVER, &mut |f| first.reply(f));
    assert_eq!(found.presence, Presence::Off);
}
