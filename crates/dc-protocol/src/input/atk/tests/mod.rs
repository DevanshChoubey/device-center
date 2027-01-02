// Fictional devices with the bytes that real ones gave. Where they are from is beside each: `derived-upstream`, read
// 2026-12-26 at the commits in `docs/input-id-audit.md`. None of them names a serial number or a radio address.
use dc_core::ReadError;
use dc_core::input::{
    Colour, Dpi, DpiStages, InputField, InputSetting, LiftOff, Light, LightEffect, LightZone,
    Limits,
};

use super::*;
use crate::input::guard::{self, Frame};
use crate::input::settings::{self, Dialog, Settings};
use crate::input::{Conversation, Found, Presence, find};

mod keys;
mod more;
mod mouse;
mod sensor;
mod sent;
mod series;

use mouse::*;

// The questions the maker's app sent to the R1 Pro (`receiver-atk-hub.txt`, 58805 ms on), and those of `hw-re-docs` to
// the R1 NK (`captures/vxe-r1-nk/receiver.json`).
#[test]
fn a_question_is_the_bytes_that_were_recorded() {
    let ends = |start: &str, sum: u8| {
        let mut report = hex(start);
        report.resize(16, 0);
        report.push(sum);
        report
    };
    let read = |address, length| talk::Ask::Read { address, length };
    for (ask, report) in [
        (talk::Ask::Online, ends("08 03", 0x4A)),
        (talk::Ask::Battery, ends("08 04", 0x49)),
        (talk::Ask::Identity, ends("08 10", 0x3D)),
        (talk::Ask::Profile, ends("08 0e", 0x3F)),
        (read(0x60, 8), ends("08 08 00 00 60 08", 0xDD)),
        (read(0x16A, 10), ends("08 08 00 01 6a 0a", 0xD0)),
        (read(0x4C, 8), ends("08 08 00 00 4c 08", 0xF1)),
    ] {
        assert_eq!(ask.bytes(), report);
    }
    let behind = true;
    for (ask, start) in [
        (talk::Ask::IdentityAt { behind }, "08 cb 72 08 00 01 4a 06"),
        (talk::Ask::Link, "08 f7 72 03 00 00 81 01"),
        (talk::Ask::BatteryAt { behind }, "08 7d 72 02 00 01 07 01"),
        (talk::Ask::Charging { behind }, "08 85 72 02 00 01 0f 01"),
        (talk::Ask::Config { behind }, "08 a0 72 13 00 01 09 11"),
        (
            talk::Ask::Memory {
                behind,
                address: 0x15,
            },
            "08 c0 72 0a 00 01 17 0d 15 00 0a",
        ),
    ] {
        let mut report = hex(start);
        report.resize(64, 0);
        assert_eq!(ask.bytes(), report);
    }
}

// `hw-re-docs`, PROTOCOL.md, "Writing (0x02)": stage 1 to 800, green, made active, by cable.
#[test]
fn a_change_of_the_second_protocol_is_the_bytes_that_were_recorded() {
    let stage = [1, 0x20, 3, 0x20, 3, 0, 0xFF, 0, 0, 1];
    let behind = false;
    let mut report = hex("08 d1 72 0c 00 00 02 0a 01 20 03 20 03 00 ff 00 00 01");
    report.resize(64, 0);
    assert_eq!(talk::Ask::SetStage { behind, stage }.bytes(), report);
}

#[test]
fn a_mouse_says_its_name_and_battery_by_cable_and_receiver() {
    for ids in [CABLE, RECEIVER] {
        let mut mouse = First::x1();
        let found = battery_of(ids, |f| mouse.reply(f));
        assert_eq!(found.name.as_deref(), Some("ATK X1 PRO MAX"), "{ids:?}");
        assert_eq!(found.presence, Presence::On);
        assert_eq!((found.percent, found.charging), (Some(20), Some(false)));
    }
    for ids in [NK_CABLE, NK_RECEIVER] {
        let mut mouse = Second::nk();
        let found = battery_of(ids, |f| mouse.reply(f));
        assert_eq!(found.name.as_deref(), Some("VXE R1 NK"));
        assert_eq!((found.percent, found.charging), (Some(87), Some(false)));
    }
}

#[test]
fn a_switched_off_mouse_behind_a_receiver_is_off_and_an_unplugged_one_is_silent() {
    let mut mouse = First::x1();
    mouse.online = false;
    let found = battery_of(RECEIVER, |f| mouse.reply(f));
    assert_eq!((found.presence, found.percent), (Presence::Off, None));
    let mut mouse = Second::nk();
    mouse.online = false;
    let found = battery_of(NK_RECEIVER, |f| mouse.reply(f));
    assert_eq!((found.presence, found.percent), (Presence::Off, None));
    // By cable, or a receiver that is gone: nothing answers, and nothing is made up.
    for ids in [CABLE, RECEIVER, NK_CABLE, NK_RECEIVER] {
        let found = battery_of(ids, |_| Vec::new());
        assert_eq!(found.presence, Presence::NoAnswer);
        assert_eq!((found.percent, found.name), (None, None));
    }
}

#[test]
fn a_sleeping_mouse_has_no_battery_level_of_before() {
    // The receiver still says that it is there, and its battery from what it saw last.
    let mut mouse = Second::nk();
    mouse.asleep = true;
    let found = battery_of(NK_RECEIVER, |f| mouse.reply(f));
    assert_eq!((found.presence, found.percent), (Presence::NoAnswer, None));
    // It woke for the first question only.
    let mut mouse = Second::nk();
    let found = battery_of(NK_RECEIVER, |f| {
        mouse.asleep = f[6] != IDENTITY_V2;
        mouse.reply(f)
    });
    assert_eq!((found.presence, found.percent), (Presence::NoAnswer, None));
    // A receiver of the first protocol answers with 0 and 0, or refuses.
    let zero = |f: &[u8]| match f[1] {
        ONLINE => v1(ONLINE, 0, &[1]),
        command => v1(command, 0, &[0, 0]),
    };
    assert_eq!(battery_of(RECEIVER, zero).presence, Presence::NoAnswer);
    let refuses = |f: &[u8]| {
        let mut report = v1(f[1], 0, &[1]);
        if f[1] != ONLINE {
            report[2] = 1;
            report[16] = report[16].wrapping_sub(1);
        }
        report
    };
    assert_eq!(battery_of(RECEIVER, refuses).presence, Presence::NoAnswer);
}

#[test]
fn a_wrong_answer_is_no_answer() {
    let mut bad = v1(IDENTITY_V1, 0, &[2, 39]);
    bad[16] ^= 1;
    let short = v1(IDENTITY_V1, 0, &[2, 39])[..16].to_vec();
    for reply in [
        bad,
        short,
        v1(BATTERY_V1, 0, &[50, 0]),
        v2(IDENTITY_V2, 6, &[0, 2, 39]),
        // Another maker's device with the same ids, that sends back what it gets.
        talk::Ask::Identity.bytes(),
    ] {
        let found = battery_of(CABLE, |_| reply.clone());
        assert_eq!(found.presence, Presence::NoAnswer, "{reply:02x?}");
        let mut talk = settings::read(listed(CABLE), 0).expect("has settings");
        let settings = talk_with(talk.as_mut(), |_| reply.clone());
        assert_eq!(settings.offers.len(), 0, "{reply:02x?}");
    }
    // The second protocol: an event, a refusal, an answer to something else.
    let mut event = v2(IDENTITY_V2, 6, &[0, 2, 8, 0, 0, 0]);
    event[2] = 0x73;
    let mut refused = event.clone();
    refused[2] = 0xFF;
    for reply in [event, refused, v2(CONFIG, 17, &[0; 17]), vec![0; 64]] {
        let found = battery_of(NK_CABLE, |_| reply.clone());
        assert_eq!(found.presence, Presence::NoAnswer, "{reply:02x?}");
    }
}

#[test]
fn a_level_is_a_percentage_from_1_to_100_or_none() {
    for (raw, percent) in [(0, None), (1, Some(1)), (100, Some(100)), (101, None)] {
        let mut mouse = First::x1();
        let found = battery_of(CABLE, |f| match f[1] {
            BATTERY_V1 => v1(BATTERY_V1, 0, &[raw, 1]),
            _ => mouse.reply(f),
        });
        assert_eq!((found.presence, found.percent), (Presence::On, percent));
        assert_eq!(found.charging, Some(true));
    }
}

#[test]
fn a_real_r1_pro_is_read_as_its_app_showed_it() {
    let mut mouse = First::r1();
    let known = mouse.read((0x3554, 0xF58A));
    let fields: Vec<_> = known.offers.iter().map(|o| o.field).collect();
    let wanted = [
        InputField::Profile,
        InputField::DpiStages,
        InputField::PollingRate,
        InputField::LiftOff,
        InputField::SleepAfter,
        InputField::Debounce,
        InputField::StraightLines,
        InputField::MotionSync,
        InputField::RippleControl,
        InputField::SensorMode,
        InputField::Light(LightZone::Stages),
        InputField::Brightness(LightZone::Stages),
    ];
    assert_eq!(fields, wanted);
    for setting in [
        stages(&[400, 800, 3200, 1200], 3),
        InputSetting::PollingRate(1000),
        InputSetting::LiftOff(LiftOff::Low),
        InputSetting::SleepAfter(60),
        InputSetting::Debounce(4),
        InputSetting::StraightLines(false),
        InputSetting::MotionSync(false),
        InputSetting::RippleControl(false),
        light(LightEffect::Off, None),
        InputSetting::Brightness(LightZone::Stages, 50),
    ] {
        assert_eq!(value(&known, setting.field()), Some(setting));
    }
    // This model offers a separate profile switch to keep changes after power-off.
    assert!(
        known
            .offers
            .iter()
            .all(|o| !o.kept && o.read_only.is_none())
    );
    assert_eq!(known.not_tried.len(), 0);
    // The receiver does 1000 Hz at most.
    assert_eq!(
        limits(&known, InputField::PollingRate),
        Some(Limits::Choices(vec![125, 250, 500, 1000]))
    );
    assert_eq!(mouse.written.len(), 0);
}

// The maker's app wrote whole rows (`receiver-atk-hub.txt`); the bytes of each setting in them are these.
#[test]
fn a_change_writes_the_bytes_of_its_setting_and_is_read_back() {
    let ids = (0x3554, 0xF58A);
    for (setting, written) in [
        // "changing active dpi4 value to 1500"
        (
            stages(&[400, 800, 3200, 1500], 3),
            vec![(0x18, "1d 1d 00 1b")],
        ),
        // "switching dpi to another one already on the mouse"
        (stages(&[400, 800, 3200, 1200], 1), vec![(0x04, "01 54")]),
        // "changing polling rate to 500"
        (InputSetting::PollingRate(500), vec![(0x00, "02 53")]),
        // "changing LOD to 2mm"
        (InputSetting::LiftOff(LiftOff::High), vec![(0x0A, "02 53")]),
        // "debounce to 20ms"
        (InputSetting::Debounce(20), vec![(0xA9, "14 41")]),
        // "changing sleep timer to 30min"
        (InputSetting::SleepAfter(1800), vec![(0xAD, "b4 a1")]),
        (InputSetting::StraightLines(true), vec![(0xAF, "01 54")]),
        // "enablign movement sync", "enabling ripple contrl"
        (InputSetting::MotionSync(true), vec![(0xAB, "01 54")]),
        (InputSetting::RippleControl(true), vec![(0xB1, "01 54")]),
        // How many stages there are goes together with the one in use.
        (stages(&[400, 800], 0), vec![(0x02, "02 53 00 55")]),
        (
            stages(&[400, 800, 3200, 1200, 1600], 4),
            vec![(0x1C, "1f 1f 00 17"), (0x02, "05 50 04 51")],
        ),
    ] {
        let mut mouse = First::r1();
        let known = mouse.read(ids);
        let after = mouse.change(ids, &known, &setting);
        assert_eq!(after.values, [(setting.field(), Ok(setting.clone()))]);
        let written: Vec<_> = written.iter().map(|w| (w.0, hex(w.1))).collect();
        assert_eq!(mouse.written, written, "{setting:?}");
        // What it was before can be put back.
        let old = value(&known, setting.field()).unwrap();
        let known = mouse.read(ids);
        let back = mouse.change(ids, &known, &old);
        assert_eq!(value(&back, setting.field()), Some(old), "{setting:?}");
    }
}

#[test]
fn a_change_the_mouse_does_not_take_is_not_shown_as_done_and_not_sent_twice() {
    let mut mouse = First::x1();
    let known = mouse.read(CABLE);
    mouse.stubborn = true;
    let after = mouse.change(CABLE, &known, &InputSetting::PollingRate(500));
    let old = InputSetting::PollingRate(8000);
    assert_eq!(after.values, [(InputField::PollingRate, Ok(old))]);
    assert_eq!(mouse.written.len(), 1);
    // It goes to sleep right after the change: nothing says that it was taken.
    let mut mouse = First::x1();
    let setting = InputSetting::PollingRate(500);
    let mut talk = settings::change(listed(CABLE), 0, &known, &setting).expect("offered");
    let after = talk_with(talk.as_mut(), |f| {
        if mouse.written.is_empty() {
            mouse.reply(f)
        } else {
            Vec::new()
        }
    });
    assert_eq!(
        after.values,
        [(InputField::PollingRate, Err(ReadError::NoReply))]
    );
    assert_eq!(mouse.written.len(), 1);
}

// `atk-control`, `set_active_stage`: "Some 0xFF05 firmware applies the active-stage byte just after the write reply".
#[test]
fn a_mouse_that_says_the_old_value_for_a_moment_is_asked_again() {
    let mut mouse = First::x1();
    let known = mouse.read(CABLE);
    mouse.late = 5;
    let setting = InputSetting::PollingRate(500);
    let after = mouse.change(CABLE, &known, &setting);
    assert_eq!(after.values, [(InputField::PollingRate, Ok(setting))]);
    assert_eq!(mouse.written.len(), 1);
}

#[test]
fn a_link_is_offered_no_more_than_it_is_listed_with_unless_it_is_in_use() {
    let most = |ids, rate: &str| {
        let mut mouse = First::x1();
        mouse.memory[..2].copy_from_slice(&hex(rate));
        match limits(&mouse.read(ids), InputField::PollingRate) {
            Some(Limits::Choices(all)) => all.last().copied(),
            other => panic!("{other:?}"),
        }
    };
    assert_eq!(most(CABLE, "01 54"), Some(1000));
    assert_eq!(most(CABLE, "40 15"), Some(8000));
    assert_eq!(most(RECEIVER, "01 54"), Some(8000));
    assert_eq!(most((0x3554, 0xF505), "01 54"), Some(4000));
}

#[test]
fn an_unlisted_mouse_has_no_settings_and_nothing_is_written() {
    let mut mouse = First::x1();
    mouse.numbers = [2, 250];
    assert_eq!(mouse.read(RECEIVER), Settings::default());
    // Its battery is still shown, without a name.
    let found = battery_of(RECEIVER, |f| mouse.reply(f));
    assert_eq!((found.name, found.percent), (None, Some(20)));
    // Another mouse came under the same receiver: it gets no write that was meant for the other one.
    let known = First::x1().read(RECEIVER);
    let setting = InputSetting::PollingRate(500);
    for numbers in [[2, 250], [2, 8], [1, 53]] {
        mouse.numbers = numbers;
        // The offers of the R1 Pro are others: it has two heights.
        let setting = if numbers == [2, 8] {
            InputSetting::LiftOff(LiftOff::High)
        } else {
            setting.clone()
        };
        let mut other = First::x1();
        other.numbers = numbers;
        if numbers == [1, 53] {
            other.memory[..2].copy_from_slice(&hex("ff ff"));
        }
        let after = other.change(RECEIVER, &known, &setting);
        assert_eq!(after.values.len(), 0);
        assert_eq!(other.written.len(), 0, "{numbers:?}");
    }
}

#[test]
fn the_same_numbers_are_the_same_mouse_behind_a_receiver_of_either_vendor() {
    // `atk-control`, `docs/PROTOCOL.md`: an R1 SE+ (2,31) behind 373B:1085; the others of its series have vendor 3554.
    for ids in [(0x373B, 0x1085), (0x3554, 0xF58E)] {
        let mut mouse = First::with([2, 31], &R1_PRO);
        let found = battery_of(ids, |f| mouse.reply(f));
        assert_eq!(found.name.as_deref(), Some("VXE R1 SE+"));
    }
    // And in the other protocol they are another one.
    let mut mouse = Second::nk();
    let found = battery_of(NK_CABLE, |f| mouse.reply(f));
    assert_eq!(found.name.as_deref(), Some("VXE R1 NK"));
}

#[test]
fn a_mouse_nobody_tried_says_so_and_one_that_was_tried_does_not() {
    let not_tried = |numbers| First::with(numbers, &R1_PRO).read(CABLE).not_tried;
    let known = First::with([2, 36], &R1_PRO).read(CABLE);
    assert_eq!(not_tried([2, 36]).len(), known.offers.len());
    assert_eq!(not_tried([2, 54]), []);
    // An owner of an R1 SE+ changed its rate and its stages.
    let left = not_tried([2, 31]);
    assert!(left.contains(&InputField::SleepAfter) && left.contains(&InputField::Debounce));
    assert!(!left.contains(&InputField::PollingRate) && !left.contains(&InputField::DpiStages));
}

#[test]
fn an_a9_ultimate_is_said_to_forget_a_change() {
    let mut mouse = First::a9_plus();
    assert!(mouse.read(CABLE).offers.iter().all(|o| o.kept));
    mouse.numbers = [1, 3];
    let known = mouse.read(CABLE);
    assert!(!known.offers.is_empty() && known.offers.iter().all(|o| !o.kept));
}

#[test]
fn a_real_a9_ultimate_plus_has_its_stages_in_the_wide_table() {
    let mut mouse = First::a9_plus();
    let known = mouse.read((0x373B, 0x1278));
    assert_eq!(
        value(&known, InputField::DpiStages),
        Some(stages(&[400, 800, 1600, 3200], 2))
    );
    // `0a 4b` at BB, ten seconds, which is when it was seen to be gone; the minute at AD does nothing.
    assert_eq!(
        value(&known, InputField::SleepAfter),
        Some(InputSetting::SleepAfter(10))
    );
    // Its maker lists no light, so there is none, and no colours.
    assert_eq!(limits(&known, InputField::Light(LightZone::Stages)), None);
    assert_eq!(limits(&known, InputField::StageColours), None);
    // As `gryzon` wrote it: `src/mouse.rs`, `changes_touch_only_their_own_bytes`.
    let setting = stages(&[400, 800, 1650, 3200], 2);
    let after = mouse.change((0x373B, 0x1278), &known, &setting);
    assert_eq!(value(&after, InputField::DpiStages), Some(setting));
    assert_eq!(mouse.written, [(0x1B0C, hex("71 06 71 06 00 67"))]);
}

#[test]
fn the_sensor_gets_the_same_time_where_it_has_one_of_its_own() {
    let mut mouse = First::r1();
    mouse.memory[0xB5..0xBB].copy_from_slice(&hex("01 54 0c 49 01 54"));
    let known = mouse.read(CABLE);
    let setting = InputSetting::SleepAfter(120);
    let after = mouse.change(CABLE, &known, &setting);
    assert_eq!(value(&after, InputField::SleepAfter), Some(setting));
    assert_eq!(
        mouse.written,
        [(0xAD, hex("0c 49")), (0xB5, hex("01 54 0c 49"))]
    );
    // How it samples stays as it was.
    assert_eq!(mouse.memory[0xB9..0xBB], hex("01 54"));
}

// Off is what the maker's app sent (`receiver-atk-hub.txt` and `docs/vxe-r1-pro-testing.md`, "DPI lighting").
#[test]
fn a_light_is_written_as_a_whole_row_and_keeps_the_rest() {
    let ids = (0x3554, 0xF58A);
    let on = "02 53 80 d5 05 50 01 54";
    for (before, setting, row) in [
        (on, light(LightEffect::Off, None), "00 00 80 d5 05 50 00 55"),
        (
            on,
            light(LightEffect::Static, None),
            "01 54 80 d5 05 50 01 54",
        ),
        (
            on,
            light(LightEffect::Breathing, Some(0)),
            "02 53 80 d5 01 54 01 54",
        ),
        (
            on,
            InputSetting::Brightness(LightZone::Stages, 100),
            "02 53 ff 56 05 50 01 54",
        ),
        // Switched off, it has no brightness: it gets the middle one.
        (
            "00 00 00 00 05 50 00 55",
            light(LightEffect::Breathing, None),
            "02 53 80 d5 05 50 01 54",
        ),
    ] {
        let mut mouse = First::r1();
        mouse.memory[0x4C..0x54].copy_from_slice(&hex(before));
        let known = mouse.read(ids);
        let mut talk = settings::change(listed(ids), 0, &known, &setting).expect("offered");
        let after = talk_with(talk.as_mut(), |f| mouse.reply(f));
        assert_eq!(mouse.written, [(0x4C, hex(row))], "{setting:?}");
        let taken = talk.taken_as().unwrap_or(setting);
        assert_eq!(value(&after, taken.field()), Some(taken));
    }
}

#[test]
fn a_light_whose_bytes_say_two_things_is_not_shown() {
    // An R1 Pro Max can say "off" for a light that breathes (`OpenMouse`, `decodeR1DpiLighting`).
    let mut mouse = First::with([2, 27], &R1_PRO);
    let zone = InputField::Light(LightZone::Stages);
    assert_eq!(limits(&mouse.read(CABLE), zone), None);
    // One that the maker's app hides it for, and nobody saw.
    let mut mouse = First::with([2, 83], &R1_PRO);
    assert_eq!(limits(&mouse.read(CABLE), zone), None);
    let mut mouse = First::r1();
    mouse.memory[0x4C..0x54].fill(0xFF);
    assert_eq!(limits(&mouse.read(CABLE), zone), None);
}

#[test]
fn a_setting_whose_check_byte_is_wrong_is_not_there() {
    for (at, field) in [
        (0x01, InputField::PollingRate),
        (0x03, InputField::DpiStages),
        (0x0F, InputField::DpiStages),
        (0x0B, InputField::LiftOff),
        (0xAA, InputField::Debounce),
        (0xAE, InputField::SleepAfter),
        (0xB0, InputField::StraightLines),
        (0xAC, InputField::MotionSync),
        (0xB2, InputField::RippleControl),
    ] {
        let mut mouse = First::r1();
        mouse.memory[at] ^= 1;
        let known = mouse.read(CABLE);
        assert_eq!(limits(&known, field), None, "{at:#x}");
        assert!(known.offers.len() >= 6, "{at:#x}");
    }
}

#[test]
fn a_resolution_is_written_as_the_sources_write_it() {
    use super::dpi::{decode, encode};
    let both = |v| Dpi { x: v, y: v };
    for (sensor, dpi, bytes) in [
        // The X1 Pro Max and the R1 Pro, from their recordings.
        (Sensor::P3950, 800, "0f 0f 00 37"),
        (Sensor::P3950, 1200, "17 17 00 27"),
        (Sensor::P3395, 1500, "1d 1d 00 1b"),
        // An A9 Ultimate: `atk-control`, `docs/PROTOCOL.md`, "Newer 0xFF02 identities".
        (Sensor::Ultra, 400, "27 27 00 07"),
        (Sensor::Ultra, 1600, "9f 9f 00 17"),
        (Sensor::Ultra, 3200, "3f 3f 44 93"),
        // An R1 SE+: `OpenMouse`, `docs/atk-testing.md`, "Verified VXE R1 SE+".
        (Sensor::Se, 800, "12 12 00 31"),
        (Sensor::Se, 1600, "25 25 00 0b"),
        (Sensor::Se, 3200, "4b 4b 00 bf"),
    ] {
        assert_eq!(decode(sensor, &hex(bytes)), Some(both(dpi)), "{bytes}");
        assert_eq!(encode(sensor, both(dpi)), Some(hex(bytes)), "{bytes}");
    }
    // Everything that is offered comes back as it was.
    for sensor in [
        Sensor::P3395,
        Sensor::P3395Ultra,
        Sensor::P3950,
        Sensor::Ultra,
        Sensor::P3955,
        Sensor::Core26k,
        Sensor::Se,
    ] {
        for used in [800, 810, 10_100] {
            let Some(Limits::Dpi { min, max, step, .. }) =
                dpi::limits(sensor, false, &[both(used)], (1, 8))
            else {
                continue;
            };
            for v in (min..=max).step_by(step.into()) {
                let two = Dpi { x: v, y: min };
                let bytes = encode(sensor, two).unwrap_or_else(|| panic!("{sensor:?} {v}"));
                assert_eq!(decode(sensor, &bytes), Some(two), "{sensor:?} {v}");
            }
        }
    }
    // What nothing settles is not read; nor a code the sensor does not have, or a bit nobody knows.
    for sensor in [Sensor::P3311, Sensor::P3315, Sensor::Unknown] {
        assert_eq!(decode(sensor, &hex("0f 0f 00 37")), None);
        assert_eq!(encode(sensor, both(800)), None);
        assert_eq!(dpi::place(sensor), None);
    }
    assert_eq!(decode(Sensor::Se, &hex("07 07 00 47")), None);
    assert_eq!(decode(Sensor::P3395, &hex("0f 0f 22 15")), None);
}

#[test]
fn stages_that_fit_no_range_are_not_offered() {
    let two = |x, y| [Dpi { x, y }, Dpi { x: 800, y: 800 }];
    assert!(dpi::limits(Sensor::Ultra, false, &two(810, 800), (1, 8)).is_some());
    assert!(dpi::limits(Sensor::Ultra, false, &two(810, 12_050), (1, 8)).is_none());
    assert!(dpi::limits(Sensor::P3395, false, &two(50, 800), (1, 8)).is_none());
}

#[test]
fn a_real_r1_nk_is_read_as_its_owner_had_it() {
    for ids in [NK_CABLE, NK_RECEIVER] {
        let known = Second::nk().read(ids);
        let four = DpiStages {
            stages: [(400, 400), (800, 800), (1600, 1600), (3150, 3200)]
                .map(|(x, y)| Dpi { x, y })
                .to_vec(),
            active: 2,
        };
        let expected = [
            InputSetting::DpiStages(four),
            InputSetting::PollingRate(500),
            InputSetting::LiftOff(LiftOff::High),
            InputSetting::SleepAfter(300),
            InputSetting::Debounce(4),
            InputSetting::StraightLines(false),
            InputSetting::MotionSync(true),
            InputSetting::RippleControl(false),
        ];
        let expected = expected.map(|s| (s.field(), Ok(s)));
        assert_eq!(known.values, expected);
        assert_eq!(known.not_tried.len(), 0);
        // Its debounce time cannot be 0 (`noZeroKeyDebounce` in the maker's app).
        assert_eq!(
            limits(&known, InputField::Debounce),
            Some(Limits::Choices(vec![1, 2, 4, 8, 15, 20]))
        );
    }
}

#[test]
fn the_second_protocol_has_a_command_for_each_setting() {
    let now = [400, 800, 1600, 3150];
    for (setting, written) in [
        (InputSetting::PollingRate(1000), vec!["01 01 00"]),
        // The byte before the height goes back as it was read.
        (InputSetting::LiftOff(LiftOff::Low), vec!["03 02 07 00"]),
        (InputSetting::SleepAfter(1800), vec!["15 02 08 07"]),
        (InputSetting::Debounce(8), vec!["16 01 08"]),
        (InputSetting::StraightLines(true), vec!["0b 01 01"]),
        (InputSetting::MotionSync(false), vec!["0d 01 00"]),
        (InputSetting::RippleControl(true), vec!["0c 01 01"]),
        // Each stage with its colour, the one in use last.
        (
            stages(&[now[0], 850, now[2], now[3]], 0),
            vec![
                "02 0a 03 4e 0c 4e 0c ff 00 ff 00 00",
                "02 0a 01 52 03 52 03 00 ff 00 00 00",
                "02 0a 00 90 01 90 01 00 00 ff 00 01",
            ],
        ),
        // `hw-re-docs`, FEATURES.md, "Add or delete stage".
        (
            stages(&[now[0], now[1], now[2]], 2),
            vec!["02 0a 03 00 00 00 00 00 00 00 00 00"],
        ),
    ] {
        let mut mouse = Second::nk();
        mouse.config[3] = 7;
        let known = mouse.read(NK_RECEIVER);
        let after = mouse.change(NK_RECEIVER, &known, &setting);
        let written: Vec<_> = written
            .into_iter()
            .map(|w| {
                let mut w = hex(w);
                w.resize(12, 0);
                w
            })
            .collect();
        assert_eq!(mouse.written, written, "{setting:?}");
        assert_eq!(after.values, [(setting.field(), Ok(setting))]);
    }
}

#[test]
fn stages_of_the_second_protocol_come_and_go_only_where_that_was_seen() {
    let mut mouse = Second::nk();
    let known = mouse.read(NK_RECEIVER);
    let five = stages(&[400, 800, 1600, 3150, 5000], 4);
    let after = mouse.change(NK_RECEIVER, &known, &five);
    assert_eq!(value(&after, InputField::DpiStages), Some(five.clone()));
    // An A9 Plus NK (2,13).
    mouse = Second::nk();
    mouse.numbers = (2, 13);
    let known = mouse.read(NK_RECEIVER);
    for other in [five, stages(&[400, 800], 0)] {
        assert!(settings::change(listed(NK_RECEIVER), 0, &known, &other).is_none());
    }
    let same = stages(&[400, 800, 1600, 3200], 2);
    assert!(settings::change(listed(NK_RECEIVER), 0, &known, &same).is_some());
}

#[test]
fn a_late_answer_about_another_place_is_not_taken() {
    let ask = talk::Ask::Memory {
        behind: true,
        address: 11,
    };
    let mut pending = talk::Pending::new(ask);
    pending.next().expect("asks");
    let late = v2(MEMORY, 13, &hex("01 00 0a 02 08 90 01 90 01 00 00 ff 00"));
    assert!(matches!(pending.answer(&late), talk::Heard::NotYet));
    let right = v2(MEMORY, 13, &hex("0b 00 0a 20 03 20 03 00 ff 00 00 40 06"));
    assert!(matches!(pending.answer(&right), talk::Heard::Value(v) if v.len() == 10));
}

// A button that is always refused must not be there, so the offer says that the number of stages stays.
#[test]
fn where_stages_cannot_come_and_go_the_offer_takes_no_other_number_of_them() {
    let number = |numbers: (u8, u32)| {
        let mut mouse = Second::nk();
        mouse.numbers = numbers;
        let known = mouse.read(NK_RECEIVER);
        let offer = known
            .offers
            .iter()
            .find(|o| o.field == InputField::DpiStages);
        let offer = offer.expect("has stages").clone();
        move |n: usize| offer.takes(&stages(&vec![800; n], 0))
    };
    let all = number((2, 8));
    assert!(all(4) && all(3) && all(5));
    let fixed = number((2, 6));
    assert!(fixed(4));
    assert!(!fixed(3) && !fixed(5));
}
