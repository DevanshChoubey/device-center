//! The page, sidebar row and Home card of a headset with a USB dongle (gap G152).
//!
//! derived-doc: every expected text is the mock's, scene by scene (design/mock/brands/headsets.js,
//! approved 2026-12-22), and so are the values. What a model offers comes from dc-api, by asking it for
//! a dongle that answers nothing. Not tested on hardware.

#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::panic,
    clippy::arithmetic_side_effects,
    clippy::too_many_lines,
    reason = "test support: a scene that cannot be built must stop the test; the table is the mock's"
)]

mod rig;

use std::sync::Arc;
use std::time::{Duration, Instant};

use dc_api::ApiError;
use dc_api::headsets::{
    Balance, Extra, HeadsetOpened, HeadsetSetting, HeadsetSnapshot, HeadsetState, HeadsetTrial,
    HeadsetTrialView, Headsets, LEVEL_WHILE_CHARGING,
};
use dc_api::input_devices::{Because, TrialStage};
use dc_api::peripherals::{Charge, Level, PeripheralBattery};
use dc_api::testing::ReplayOptions;
use dc_app::headsets::{HeadsetHub, HeadsetTrials};
use dc_app::route::{Route, SubPage};
use dc_app::view::headset::{Ask, page as page_of_settings};
use dc_app::view::kit::{Page, Row};
use dc_core::{
    Clock, DeviceId, Freshness, LinkState, Percent, ReadError, Reading, Timestamp, WriteState,
};
use rig::{Rig, Screen, ThemeMode};

const NOVA: &str = "1038 227e";
const NOVA_OLD: &str = "1038 2202";
const G733: &str = "046d 0ab5";
const PRO_X: &str = "046d 0aba";
const VOID: &str = "1b1c 0a51";
const CLOUD: &str = "03f0 02cc";
const ALPHA: &str = "03f0 098d";

/// A time on the day of the rig's session.
fn at(rfc3339: &str) -> Timestamp {
    let t: jiff::Timestamp = rfc3339.parse().unwrap();
    Timestamp::from_millis(t.as_millisecond())
}

fn now() -> Timestamp {
    at("2026-11-25T14:32:00Z")
}

fn read<T>(value: T) -> Reading<T> {
    Reading::Value {
        value,
        freshness: Freshness::Snapshot { read_at: now() },
    }
}

fn percent(value: u8) -> Charge {
    Charge::Percent(Percent::new(value).unwrap())
}

/// A headset of this model that is on, with nothing read but that.
fn model(ids: &str) -> HeadsetSnapshot {
    let service = Headsets::replay(
        &format!("dongle {ids}\n"),
        [0; 32],
        Clock::fixed(now()),
        Arc::new(|| {}),
    )
    .unwrap();
    service.listed().wait().unwrap();
    let mut s = service.snapshots().remove(0);
    s.state = HeadsetState::On;
    s.peripheral.link = LinkState::Connected { since: now() };
    s
}

fn charged(mut s: HeadsetSnapshot, charge: Charge, charging: bool) -> HeadsetSnapshot {
    s.peripheral.batteries[0].reading = read(PeripheralBattery {
        charge,
        charging: Some(charging),
    });
    s
}

fn nova() -> HeadsetSnapshot {
    let mut s = charged(model(NOVA), percent(80), false);
    s.sidetone = read(WriteState::Confirmed(1));
    s.balance = read(Balance {
        game: 100,
        chat: 60,
    });
    s.power_off = read(WriteState::Confirmed(30));
    // Microphone, light, Bluetooth, calls, and the three equalizers in tenths of a decibel from -12.
    let own = [150, 140, 120, 120, 105, 120, 120, 130, 140, 120];
    for (at, extra) in s.extras.iter_mut().enumerate() {
        let gain = own.get(at.wrapping_sub(4)).copied().unwrap_or(120);
        let value = [7, 3, 0, 0].get(at).copied().unwrap_or(gain);
        extra.reading = read(WriteState::Confirmed(value));
        extra.hertz = extra.offer.what.band().map(hertz);
    }
    s.told[0].reading = read(0);
    s
}

/// The frequencies of ten bands, as a real Nova 7P Gen 2 has them.
fn hertz(band: u8) -> u16 {
    [32, 64, 125, 250, 500, 1000, 2000, 4000, 8000, 16_000][usize::from(band)]
}

fn g733(level: Level) -> HeadsetSnapshot {
    let mut s = charged(model(G733), Charge::Level(level), false);
    s.sidetone = read(WriteState::Confirmed(30));
    s.power_off = read(WriteState::Confirmed(30));
    for (extra, value) in s.extras.iter_mut().zip([7, 1]) {
        extra.reading = read(WriteState::Confirmed(value));
    }
    s
}

/// A Nova Pro Wireless as in the mock: on this preset, whose bands are heard only on "Custom" (4).
fn nova_pro(preset: u8) -> HeadsetSnapshot {
    let mut s = charged(model("1038 12e0"), Charge::Level(Level::High), false);
    s.sidetone = read(WriteState::Confirmed(1));
    s.power_off = read(WriteState::Confirmed(30));
    let values = [
        8, 10, preset, 26, 24, 20, 20, 17, 20, 20, 22, 24, 20, 1, 0, 2, 100, 40, 0, 8, 2, 0,
    ];
    assert_eq!(s.extras.len(), values.len());
    for (extra, value) in s.extras.iter_mut().zip(values) {
        extra.reading = read(WriteState::Confirmed(value));
        extra.hertz = extra.offer.what.band().map(|n| match n {
            0 => 31,
            1 => 62,
            n => hertz(n),
        });
    }
    for (told, value) in s.told.iter_mut().zip([2, 5, 0, 8]) {
        told.reading = read(value);
    }
    s
}

/// A Nova Pro Omni as in the mock, `headset-nova-omni`.
fn nova_omni() -> HeadsetSnapshot {
    let mut s = charged(model("1038 2290"), percent(87), false);
    s.power_off = read(WriteState::Confirmed(10));
    let values = [2, 2, 5, 10, 1, 0, 10, 5, 1];
    assert_eq!(s.extras.len(), values.len());
    for (extra, value) in s.extras.iter_mut().zip(values) {
        extra.reading = read(WriteState::Confirmed(value));
    }
    for (told, value) in s.told.iter_mut().zip([0, 64]) {
        told.reading = read(value);
    }
    s
}

/// An Arctis Nova 4 as in the mock, `send-bands`.
#[cfg(feature = "snapshots")]
fn nova_four() -> HeadsetSnapshot {
    HeadsetSnapshot {
        balance: read(Balance {
            game: 100,
            chat: 100,
        }),
        ..charged(model("1038 12f2"), Charge::Level(Level::Normal), false)
    }
}

// derived-doc: GG 123 packet 84 and single press change 527, cited in the fixture.
const BUTTONS: &str =
    include_str!("../../dc-api/src/headsets/tests/fixtures/gamebuds_buttons_derived.txt");

/// The mock's battery, noise control and dongle, with the same buttons as the fixture.
fn game_buds() -> HeadsetSnapshot {
    let shown = BUTTONS
        .replace("1038 2317", "1038 230a")
        .replace("03 03 3d 64 0a 02 00", "03 03 50 4e 06 02 02");
    let service = Headsets::replay(&shown, [0; 32], Clock::fixed(now()), Arc::new(|| {})).unwrap();
    service.listed().wait().unwrap();
    let s = service.snapshots().remove(0);
    let values = [2, 2, 6, 1, 73, 182, 205, 181];
    assert_eq!(s.extras.len(), values.len());
    for (extra, value) in s.extras.iter().zip(values) {
        assert_eq!(extra.reading, read(WriteState::Confirmed(value)));
    }
    s
}

/// A G933 as in the mock.
fn g933() -> HeadsetSnapshot {
    let mut s = charged(model("046d 0a5b"), Charge::Level(Level::High), false);
    s.sidetone = read(WriteState::Confirmed(30));
    s.power_off = read(WriteState::Confirmed(30));
    let values = [12, 12, 13, 14, 16, 17, 16, 16, 14, 13, 7, 9];
    assert_eq!(s.extras.len(), values.len());
    for (extra, value) in s.extras.iter_mut().zip(values) {
        extra.reading = read(WriteState::Confirmed(value));
        extra.hertz = extra.offer.what.band().map(hertz);
    }
    s
}

fn cloud(sidetone: Reading<WriteState<u8>>) -> HeadsetSnapshot {
    let mut s = charged(model(CLOUD), percent(97), false);
    // One that did not answer for its sidetone says it only when it changes.
    s.sidetone_said_on_change = sidetone == Reading::Error(ReadError::NotReported);
    s.sidetone = sidetone;
    s.power_off = read(WriteState::Confirmed(20));
    s
}

/// The same headset, away since 14:29.
fn away(mut s: HeadsetSnapshot, state: HeadsetState) -> HeadsetSnapshot {
    let since = at("2026-11-25T14:29:00Z");
    s.state = state;
    s.peripheral = s.peripheral.gone(since);
    s.sidetone = s.sidetone.make_stale(since);
    s.power_off = s.power_off.make_stale(since);
    s.balance = s.balance.make_stale(since);
    for extra in &mut s.extras {
        extra.reading = extra.reading.clone().make_stale(since);
    }
    for told in &mut s.told {
        told.reading = told.reading.clone().make_stale(since);
    }
    s
}

/// A Nova 7 Gen 2 of which nothing was read, because of `error`.
fn unread(state: HeadsetState, battery: ReadError, error: &ReadError) -> HeadsetSnapshot {
    let mut s = nova();
    s.state = state;
    s.peripheral.link = LinkState::NotConnected { last_seen: None };
    s.peripheral.batteries[0].reading = Reading::Error(battery);
    s.sidetone = Reading::Error(error.clone());
    s.power_off = Reading::Error(error.clone());
    s.balance = Reading::Error(error.clone());
    for extra in &mut s.extras {
        extra.reading = Reading::Error(error.clone());
        extra.hertz = None;
    }
    for told in &mut s.told {
        told.reading = Reading::Error(error.clone());
    }
    s
}

fn pending(from: u8, requested: u8) -> Reading<WriteState<u8>> {
    read(WriteState::Pending {
        requested,
        last_confirmed: from,
        since: now(),
    })
}

fn failed(from: u8, requested: u8) -> Reading<WriteState<u8>> {
    read(WriteState::NotConfirmed {
        requested,
        last_confirmed: from,
    })
}

const SCENES: [&str; 24] = [
    "headset",
    "headset-charging",
    "headset-side-wait",
    "headset-side-failed",
    "headset-timer-wait",
    "headset-timer-failed",
    "headset-reading",
    "headset-off",
    "headset-off-new",
    "headset-noanswer",
    "headset-failed",
    "headset-unplugged",
    "headset-noaccess",
    "headset-noaccess-battery",
    "headset-steps",
    "headset-logitech",
    "headset-logitech-low",
    "headset-logitech-charging",
    "headset-logitech-wait",
    "headset-prox",
    "headset-corsair",
    "headset-hyperx",
    "headset-alpha",
    "headset-hyperx-unsaid",
];

/// The headset of a scene of the mock.
fn scene(name: &str) -> HeadsetSnapshot {
    let not_connected = ReadError::NotConnected;
    match name {
        "headset" => nova(),
        "headset-charging" => charged(nova(), percent(80), true),
        "headset-side-wait" => HeadsetSnapshot {
            sidetone: pending(1, 3),
            ..nova()
        },
        "headset-side-failed" => HeadsetSnapshot {
            sidetone: failed(1, 3),
            ..nova()
        },
        "headset-timer-wait" => HeadsetSnapshot {
            power_off: pending(30, 60),
            ..nova()
        },
        "headset-timer-failed" => HeadsetSnapshot {
            power_off: failed(30, 60),
            ..nova()
        },
        "headset-reading" => unread(
            HeadsetState::NotReadYet,
            ReadError::NotReadYet,
            &ReadError::NotReadYet,
        ),
        "headset-off" => away(nova(), HeadsetState::Off),
        "headset-off-new" => unread(HeadsetState::Off, not_connected.clone(), &not_connected),
        "headset-noanswer" => unread(HeadsetState::NoAnswer, ReadError::NoReply, &not_connected),
        "headset-failed" => unread(
            HeadsetState::Failed(
                "the system could not reach the headset's dongle: input/output error".to_owned(),
            ),
            not_connected.clone(),
            &not_connected,
        ),
        "headset-unplugged" => away(nova(), HeadsetState::Unplugged),
        "headset-noaccess" => unread(
            HeadsetState::NoAccess,
            not_connected.clone(),
            &not_connected,
        ),
        "headset-noaccess-battery" => HeadsetSnapshot {
            state: HeadsetState::NoAccess,
            ..charged(model(VOID), percent(62), false)
        },
        "headset-steps" => HeadsetSnapshot {
            balance: read(Balance {
                game: 100,
                chat: 100,
            }),
            ..charged(model(NOVA_OLD), Charge::Level(Level::Normal), false)
        },
        "headset-logitech" => g733(Level::High),
        "headset-logitech-low" => g733(Level::Low),
        "headset-logitech-charging" => {
            let mut s = g733(Level::High);
            s.peripheral.batteries[0].reading = Reading::Unsupported {
                reason: LEVEL_WHILE_CHARGING.to_owned(),
            };
            s
        }
        "headset-logitech-wait" => HeadsetSnapshot {
            sidetone: pending(30, 60),
            ..g733(Level::High)
        },
        "headset-prox" => HeadsetSnapshot {
            sidetone: read(WriteState::Confirmed(30)),
            power_off: read(WriteState::Confirmed(30)),
            ..charged(model(PRO_X), Charge::Level(Level::High), false)
        },
        "headset-corsair" => charged(model(VOID), percent(62), false),
        "headset-hyperx" => cloud(read(WriteState::Confirmed(1))),
        "headset-alpha" => {
            let mut s = charged(model(ALPHA), percent(54), false);
            s.power_off = read(WriteState::Confirmed(20));
            s.extras[0].reading = read(WriteState::Confirmed(1));
            s
        }
        "headset-hyperx-unsaid" => cloud(Reading::Error(ReadError::NotReported)),
        other => panic!("{other} is no scene"),
    }
}

/// The app at 14:32 with the page of this headset open.
fn page_of(headset: HeadsetSnapshot, theme: ThemeMode) -> Rig {
    let mut rig = Rig::new("xm4_mock_base_derived.txt", ReplayOptions::default(), theme);
    rig.at("14:32:00");
    let id = headset.peripheral.id;
    rig.use_headsets(HeadsetHub::showing(vec![headset]));
    rig.go(Route::Device(id));
    rig
}

/// The page of a scene in a window that is tall enough for all of it.
fn page(name: &str) -> Rig {
    tall(scene(name), ThemeMode::Dark)
}

fn tall(headset: HeadsetSnapshot, theme: ThemeMode) -> Rig {
    let id = headset.peripheral.id;
    let mut rig = page_of(scene("headset"), theme);
    rig.resize(1140.0, 1500.0, 1.0);
    rig.use_headsets(HeadsetHub::showing(vec![headset]));
    rig.go(Route::Device(id));
    rig
}

fn painted(rig: &Rig) -> Vec<String> {
    rig.painted_texts().into_iter().map(|t| t.0).collect()
}

/// The page paints each of these texts, in any order.
fn shows(name: &str, rig: &Rig, texts: &[&str]) {
    let shown = painted(rig);
    for text in texts {
        assert!(
            shown.iter().any(|t| t == text),
            "{name}: {text}: {shown:#?}"
        );
    }
}

const CONFIRMED: &str =
    "Every setting shows what the headset last confirmed. It is read once a minute.";
/// The same where a group says that it is read at another time.
const CONFIRMED_ELSE: &str =
    "Every setting shows what the headset last confirmed. Everything else is read once a minute.";

#[test]
fn every_scene_says_what_the_mock_says() {
    let nova = "SteelSeries Arctis Nova 7 Gen 2";
    let wait = "Waiting for SteelSeries Arctis Nova 7 Gen 2 to confirm\u{2026}";
    let no = "What is known about changing it on this model is contradictory, so Device Center does \
              not try.";
    let table: [(&str, &[&str]); 24] = [
        (
            "headset",
            &[
                nova,
                "Headset with a USB dongle",
                "On \u{b7} read 14:32",
                "80",
                "Headset",
                "Microphone",
                "Hear your own voice",
                "Also called sidetone or microphone monitoring",
                "Off",
                "Low",
                "Medium",
                "High",
                "Game and chat",
                "Balance",
                "Turn the dial on the headset to change it",
                "Game 100% \u{b7} Chat 60%",
                "Power",
                "Turn off when not used",
                "Minutes until an unused headset switches itself off",
                "Never",
                "90",
            ],
        ),
        ("headset-charging", &["80", "Headset \u{b7} charging"]),
        ("headset-side-wait", &[wait]),
        (
            "headset-side-failed",
            &["SteelSeries Arctis Nova 7 Gen 2 did not confirm the change. Still Low."],
        ),
        ("headset-timer-wait", &["On \u{b7} read 14:32"]),
        ("headset-timer-failed", &["On \u{b7} read 14:32"]),
        (
            "headset-reading",
            &[
                "Reading\u{2026}",
                "Headset \u{b7} not read yet",
                "Hear your own voice",
                "Changes are off until the headset answers.",
            ],
        ),
        (
            "headset-off",
            &[
                "Off \u{b7} last read 14:29",
                "80",
                "Game 100% \u{b7} Chat 60%",
            ],
        ),
        (
            "headset-off-new",
            &[
                "Off \u{b7} nothing read yet",
                "Headset \u{b7} not connected",
                "Settings",
                "Not read",
                "Changes are off while the headset is off.",
            ],
        ),
        (
            "headset-noanswer",
            &[
                "No answer",
                "Headset \u{b7} no answer",
                "Not read",
                "Changes are off until the headset answers.",
            ],
        ),
        (
            "headset-failed",
            &[
                "Not readable",
                "Headset \u{b7} not read",
                "Not read",
                "Changes are off until the headset answers.",
            ],
        ),
        (
            "headset-unplugged",
            &["Dongle unplugged \u{b7} last read 14:29", "80"],
        ),
        (
            "headset-noaccess",
            &[
                "No access to the dongle",
                "Headset \u{b7} no access",
                "Not read",
            ],
        ),
        (
            "headset-noaccess-battery",
            &["No access to the dongle", "62", "Headset", "Settings"],
        ),
        (
            "headset-steps",
            &[
                "SteelSeries Arctis Nova 7 or 7X",
                "Normal",
                "Headset \u{b7} battery",
                "Game 100% \u{b7} Chat 100%",
                // It can be sent values since 2026-12-26 (the owner: "Build all three"); design/mock/try-it.js, `headPage`.
                "This headset never says what it is set to. Choose a value and send it. Device Center can't check whether \
                 the headset took it, and shows no value as the one it has.",
                "Hear your own voice",
                "Turn off when not used",
                "There is no old value to put back, because the headset does not tell it. Changes are sent only while \
                 the headset is on.",
            ],
        ),
        (
            "headset-logitech",
            &["Logitech G733", "High", "30 of 100", CONFIRMED_ELSE],
        ),
        (
            "headset-logitech-low",
            &["Low", "Headset \u{b7} battery", CONFIRMED_ELSE],
        ),
        (
            "headset-logitech-charging",
            &[
                "Headset \u{b7} charging, level not reported while charging",
                "On \u{b7} read 14:32",
                "30 of 100",
            ],
        ),
        (
            "headset-logitech-wait",
            &[
                "Waiting for Logitech G733 to confirm 60 of 100\u{2026}",
                "30 of 100",
            ],
        ),
        (
            "headset-prox",
            &[
                "Logitech PRO X Wireless",
                "30 of 100",
                "Turn off when not used",
                "Never",
                CONFIRMED,
            ],
        ),
        (
            "headset-corsair",
            &[
                "Corsair Void Elite Wireless",
                "62",
                "Settings",
                no,
                "How to change it on this model is not known.",
                "Device Center only reads the battery of this model.",
            ],
        ),
        (
            "headset-hyperx",
            &[
                "HyperX Cloud III S Wireless",
                "97",
                "On",
                "Turn off when not used",
                "10",
                "20",
                "30",
                CONFIRMED,
            ],
        ),
        (
            "headset-alpha",
            &[
                "HyperX Cloud Alpha Wireless",
                "54",
                "What is known about changing it on this model is contradictory, so Device Center does not try.",
                "Voice prompts",
                "Read when the headset is switched on, and after a change.",
                "Never",
                CONFIRMED_ELSE,
            ],
        ),
        (
            "headset-hyperx-unsaid",
            &[
                "Hear your own voice: the headset says it only after a change. No option is selected.",
                CONFIRMED,
            ],
        ),
    ];
    assert_eq!(table.map(|(name, _)| name), SCENES);
    for (name, texts) in table {
        let rig = page(name);
        shows(name, &rig, texts);
        // It is no Bluetooth device.
        for text in [
            "Connect",
            "Disconnect",
            "Forget This Device\u{2026}",
            "About",
        ] {
            assert!(!painted(&rig).iter().any(|t| t == text), "{name}: {text}");
        }
        assert!(!painted(&rig).iter().any(|t| t.contains("live")), "{name}");
    }
}

// The banners of the scenes, sentence by sentence.
#[test]
fn a_headset_that_cannot_be_read_says_why_and_what_to_do() {
    let (denied, rule) = if cfg!(windows) {
        (
            "Windows does not let Device Center open this headset's dongle. Unplug the dongle and \
             plug it in again.",
            "close the maker's own program: it may keep the dongle for itself.",
        )
    } else {
        (
            "Linux does not let Device Center open this headset's dongle. Unplug the dongle and \
             plug it in again.",
            "install the rule file that comes with Device Center, 60-device-center-headsets.rules.",
        )
    };
    for (name, sentences) in [
        (
            "headset-off",
            [
                "The headset is off or out of reach. Values below are from 14:29.",
                "Switch it on; this page fills in when it answers.",
            ],
        ),
        (
            "headset-off-new",
            [
                "The headset is off or out of reach. Switch it on;",
                "this page fills in when it answers.",
            ],
        ),
        (
            "headset-noanswer",
            [
                "The headset does not answer. It may be switched off.",
                "Its dongle is plugged in.",
            ],
        ),
        (
            "headset-failed",
            [
                "Device Center could not read this headset. The system could not reach the headset's \
                 dongle: input/output error.",
                "It is tried again every minute.",
            ],
        ),
        (
            "headset-unplugged",
            [
                "The dongle is unplugged. Values below are from 14:29.",
                "Plug it in again.",
            ],
        ),
        ("headset-noaccess", [denied, rule]),
        (
            "headset-noaccess-battery",
            [rule, "The battery above is Linux's own reading."],
        ),
    ] {
        let rig = page(name);
        let shown = painted(&rig).join("\n");
        for text in sentences {
            assert!(shown.contains(text), "{name}: {text}: {shown}");
        }
    }
    for name in ["headset", "headset-reading", "headset-logitech-charging"] {
        let shown = painted(&page(name)).join("\n");
        assert!(!shown.contains("The headset"), "{name}: {shown}");
    }
}

/// The one option of a setting that is selected.
fn selected(rig: &Rig, setting: &str, options: &[&str]) -> Vec<String> {
    options
        .iter()
        .filter(|o| rig.selected(&format!("{setting}: {o}")) == Some(true))
        .map(|&o| o.to_owned())
        .collect()
}

const VOICE: &str = "Hear your own voice";
const LEVELS: [&str; 4] = ["Off", "Low", "Medium", "High"];
const TIMER: &str = "Turn off when not used";
const TIMES: [&str; 10] = ["Never", "1", "5", "10", "15", "30", "45", "60", "75", "90"];

// Rule A5: only what the headset confirmed is selected, and one change waits at a time.
#[test]
fn a_change_that_waits_or_failed_keeps_the_confirmed_value() {
    for (name, off) in [
        ("headset", false),
        ("headset-side-wait", true),
        ("headset-side-failed", false),
        ("headset-timer-wait", true),
        ("headset-timer-failed", false),
        ("headset-off", true),
        ("headset-unplugged", true),
    ] {
        let rig = page(name);
        assert_eq!(selected(&rig, VOICE, &LEVELS), ["Low"], "{name}");
        assert_eq!(rig.disabled("Hear your own voice: High"), off, "{name}");
        assert_eq!(selected(&rig, TIMER, &TIMES), ["30"], "{name}");
        assert_eq!(rig.disabled("Turn off when not used: 60"), off, "{name}");
        assert_eq!(rig.has("Try again"), name.ends_with("failed"), "{name}");
        if name == "headset-timer-failed" {
            shows(
                name,
                &rig,
                &[
                    "SteelSeries Arctis Nova 7 Gen 2 did not confirm the change. Still 30 minutes.",
                    CONFIRMED_ELSE,
                ],
            );
        }
        if name == "headset-off" {
            shows(
                name,
                &rig,
                &["Values from 14:29. Changes are off while the headset is off."],
            );
        }
        if name == "headset-unplugged" {
            shows(
                name,
                &rig,
                &["Values from 14:29. Changes are off until the dongle is plugged in."],
            );
        }
    }
    let rig = page("headset-hyperx-unsaid");
    assert_eq!(selected(&rig, VOICE, &["Off", "On"]), [""; 0]);
    assert!(!rig.disabled("Hear your own voice: On"));
    let rig = page("headset-hyperx");
    assert_eq!(selected(&rig, VOICE, &["Off", "On"]), ["On"]);
    // The sources send two different values for "never" to a Cloud III S, so it is not offered.
    assert!(!painted(&rig).iter().any(|t| t == "Never"));
    let rig = page("headset-alpha");
    assert_eq!(selected(&rig, TIMER, &["Never", "10", "20", "30"]), ["20"]);
    assert!(
        page("headset-logitech-wait").sliders()[0].1,
        "the slider is off"
    );
}

// Decision of the approval: a low word has the warning colour of the Batteries page, `--red-text`.
#[test]
fn a_low_word_is_red_and_an_old_one_is_not() {
    for (theme, red) in [
        (ThemeMode::Dark, egui::Color32::from_rgb(0xff, 0x5a, 0x50)),
        (ThemeMode::Light, egui::Color32::from_rgb(0xc6, 0x2d, 0x24)),
    ] {
        let ink = |s: HeadsetSnapshot, word: &str| {
            page_of(s, theme)
                .painted_texts()
                .into_iter()
                .filter(|(t, _, at)| t == word && at.x > 280.0)
                .map(|(_, ink, _)| ink)
                .next()
                .unwrap()
        };
        assert_eq!(ink(g733(Level::Low), "Low"), red);
        assert_eq!(ink(g733(Level::Critical), "Critical"), red);
        assert_ne!(ink(g733(Level::High), "High"), red);
        assert_ne!(ink(away(g733(Level::Low), HeadsetState::Off), "Low"), red);
    }
}

/// The app at 14:32 with these headsets, on this page.
fn listed(headsets: Vec<HeadsetSnapshot>) -> Rig {
    let mut rig = page("headset");
    rig.use_headsets(HeadsetHub::showing(headsets));
    rig.show(Screen::Home);
    rig
}

/// Another headset of the same list.
fn numbered(mut s: HeadsetSnapshot, id: u8) -> HeadsetSnapshot {
    s.peripheral.id = DeviceId::from_bytes([id; 16]);
    s
}

#[test]
fn headsets_are_in_the_sidebar_and_on_home_like_the_other_devices() {
    let mut rig = listed(vec![
        numbered(scene("headset"), 1),
        numbered(scene("headset-logitech-low"), 2),
        numbered(scene("headset-logitech-charging"), 3),
        numbered(scene("headset-unplugged"), 4),
        numbered(scene("headset-noaccess-battery"), 5),
    ]);
    // The XM4 and four headsets; the unplugged one is not connected.
    assert!(rig.has("5 connected \u{b7} 1 not connected"));
    for row in [
        "SteelSeries Arctis Nova 7 Gen 2, 80%",
        "Logitech G733, Low",
        "Logitech G733, \u{2014}",
        "Corsair Void Elite Wireless, 62%",
        "SteelSeries Arctis Nova 7 Gen 2, Dongle unplugged",
    ] {
        assert!(rig.has(row), "{row}");
    }
    // Every card's small battery has its own name.
    for battery in [
        "Battery 72%",
        "Battery 80%",
        "Battery: low",
        "Battery not reported",
        "Battery 62%",
    ] {
        assert_eq!(rig.count(battery), 1, "{battery}");
    }
    shows(
        "home",
        &rig,
        &["On", "No access to the dongle", "Dongle unplugged"],
    );
    assert!(
        !painted(&rig).iter().any(|t| t == "Connect"),
        "nothing to connect"
    );
    rig.click("Corsair Void Elite Wireless card");
    assert_eq!(rig.route(), Route::Device(DeviceId::from_bytes([5; 16])));
    // One that is not listed any more has no page.
    rig.use_headsets(HeadsetHub::default());
    rig.advance_ms(100);
    assert_eq!(rig.route(), Route::Home);
}

// Scenes `headset-home-low` and `headset-home-failed`, and what is no entry.
#[test]
fn a_low_headset_and_a_failed_change_need_attention() {
    let nova = "SteelSeries Arctis Nova 7 Gen 2";
    let not = format!("{nova} did not confirm a change");
    let entry = |title: &str, sub: &str| vec![title.to_owned(), sub.to_owned()];
    let rows = |s: HeadsetSnapshot| -> Vec<String> {
        let mut rig = listed(vec![s]);
        assert!(
            !painted(&rig).iter().any(|t| t == "Needs attention"),
            "not on Home"
        );
        let name = rig.bell_name();
        rig.open_notices();
        let shown = painted(&rig);
        let Some(from) = shown.iter().position(|t| t == "Needs attention") else {
            assert!(!shown.iter().any(|t| t.contains("is low")));
            assert_eq!(name, "Notifications");
            return Vec::new();
        };
        // The bell counts the same rows, in its name and on its badge.
        assert_eq!(name, "Notifications: 1 needs attention");
        assert!(shown[..from].iter().any(|t| t == "1"), "{shown:?}");
        // "Clear all" is painted beside the title.
        let rows = shown[from + 1..].iter().filter(|t| *t != "Clear all");
        rows.take(2).cloned().collect()
    };
    let read = "Read at 14:32";
    assert_eq!(
        rows(scene("headset-logitech-low")),
        entry("Logitech G733 battery is low", read)
    );
    assert_eq!(
        rows(g733(Level::Critical)),
        entry("Logitech G733 battery is critical", read)
    );
    assert_eq!(
        rows(charged(self::nova(), percent(15), false)),
        entry(&format!("{nova} battery is low (15%)"), read)
    );
    assert_eq!(
        rows(scene("headset-side-failed")),
        entry(&not, "Hear your own voice: still Low")
    );
    assert_eq!(
        rows(scene("headset-timer-failed")),
        entry(&not, "Turn off when not used: still 30 minutes")
    );
    for s in [
        scene("headset"),
        charged(self::nova(), percent(16), false),
        g733(Level::Normal),
        away(g733(Level::Low), HeadsetState::Off),
        away(scene("headset-side-failed"), HeadsetState::Unplugged),
        scene("headset-side-wait"),
    ] {
        assert_eq!(rows(s), [""; 0]);
    }
    let mut rig = listed(vec![scene("headset-logitech-low")]);
    let id = the_id(&rig);
    rig.open_notices();
    rig.click("Logitech G733 battery is low");
    assert_eq!(rig.route(), Route::Device(id));
}

/// derived-upstream: the frames of docs/headset-id-audit.md, "Frames": 80 %, game 100, chat 60;
/// sidetone 1; 30 minutes.
const READ: &str = "dongle 1038 227e
out 00 b0
in b0 03 50 03 64 3c 00 00 00 00
out 00 20
in 20 07 01 00
out 00 a0
in a0 1e 03 00
out 00 32 00
out 00 32 01
out 00 32 02
";
/// The question whether it is on, before and after a change.
const IS_ON: &str = "out 00 b0\nin b0 03 50 03 64 3c 00\n";

/// The page of a headset that is played from `recording`.
fn played(recording: &str) -> Rig {
    let mut rig = page("headset");
    let service =
        Headsets::replay(recording, [0; 32], Clock::fixed(now()), Arc::new(|| {})).unwrap();
    service.listed().wait().unwrap();
    let id = service.snapshots()[0].peripheral.id;
    rig.use_headsets(HeadsetHub::on(service));
    rig.go(Route::Device(id));
    rig
}

/// Draws frames until the headset answered the change.
fn answered(rig: &mut Rig, id: DeviceId) {
    let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while matches!(
        rig.core().headsets.ask(id),
        dc_app::view::headset::Ask::Waiting(_)
    ) {
        assert!(std::time::Instant::now() < until, "no answer");
        std::thread::sleep(std::time::Duration::from_millis(5));
        rig.step();
    }
}

fn the_id(rig: &Rig) -> DeviceId {
    rig.core().headsets.list()[0].peripheral.id
}

#[test]
fn a_click_changes_the_headset_and_its_answer_moves_the_choice() {
    let change = format!("{IS_ON}out 00 39 03\n{IS_ON}out 00 20\nin 20 07 03 00\nout 00 09\n");
    let mut rig = played(&format!("{READ}{change}"));
    assert_eq!(selected(&rig, VOICE, &LEVELS), ["Low"]);
    rig.click("Hear your own voice: High");
    let id = the_id(&rig);
    answered(&mut rig, id);
    assert_eq!(selected(&rig, VOICE, &LEVELS), ["High"]);
    assert!(!rig.has("Try again"));
}

// The open point of docs/headset-id-audit.md: a Nova 7 Gen 2 that takes the timer and never says it.
#[test]
fn a_timer_whose_read_back_stays_silent_ends_as_not_confirmed() {
    let change = format!("{IS_ON}out 00 a3 3c\n{IS_ON}out 00 a0\n");
    let mut rig = played(&format!("{READ}{change}"));
    // The row is below the first screenful.
    rig.resize(1140.0, 1400.0, 1.0);
    rig.click("Turn off when not used: 60");
    let id = the_id(&rig);
    answered(&mut rig, id);
    assert_eq!(selected(&rig, TIMER, &TIMES), ["30"]);
    shows(
        "timer",
        &rig,
        &["SteelSeries Arctis Nova 7 Gen 2 did not confirm the change. Still 30 minutes."],
    );
}

// A slider asks once, for the value it is let go at. Without a service the request is refused.
#[test]
fn a_slider_asks_once_when_it_is_let_go() {
    let mut rig = page("headset-logitech");
    let id = the_id(&rig);
    let held = rig.drag_nth_slider_to_max(0);
    assert_eq!(
        rig.core().headsets.ask(id),
        dc_app::view::headset::Ask::Nothing
    );
    rig.release_at(held);
    let dc_app::view::headset::Ask::Ended(setting, Err(_)) = rig.core().headsets.ask(id) else {
        panic!("nothing was asked");
    };
    assert_eq!(setting, HeadsetSetting::Sidetone(100));
    shows(
        "slider",
        &rig,
        &[
            "The device is not connected; connect it and try again.",
            "30 of 100",
        ],
    );
}

/// The service on an Arctis 7+, which never says what it is set to and can keep it.
fn arctis_seven_plus(more: &str) -> Rig {
    let is_on = "out 00 b0\nin b0 03 02 03 64 64\n";
    played(&format!("dongle 1038 220e\n{is_on}{is_on}{more}"))
}

/// Draws frames until `text` is there.
fn until_shown(rig: &mut Rig, text: &str) {
    let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while !painted(rig).iter().any(|t| t.contains(text)) {
        assert!(std::time::Instant::now() < until, "{:#?}", painted(rig));
        std::thread::sleep(std::time::Duration::from_millis(5));
        rig.step();
    }
}

#[test]
fn what_is_sent_to_a_headset_is_said_with_its_time_and_never_marked() {
    let is_on = "out 00 b0\nin b0 03 02 03 64 64\n";
    let mut rig = arctis_seven_plus(&format!("out 00 39 02\n{is_on}out 00 09\n"));
    // High enough for its ten bands, which stand above the button.
    rig.resize(1140.0, 2300.0, 1.0);
    let has = |rig: &Rig, text: &str| painted(rig).iter().any(|t| t.contains(text));
    assert!(!has(&rig, "Keep in the headset"));
    rig.click("Hear your own voice: Medium");
    rig.click("Send Hear your own voice");
    until_shown(
        &mut rig,
        ": sidetone medium. The headset does not say whether it took it.",
    );
    assert_eq!(selected(&rig, VOICE, &LEVELS), Vec::<String>::new());
    // Keeping asks first.
    rig.click("Keep\u{2026}");
    assert!(has(&rig, "Keep what the headset has now?"));
    rig.click("Cancel");
    assert!(!has(&rig, "Keep what the headset has now?"));
    rig.click("Keep\u{2026}");
    rig.click("Keep");
    until_shown(&mut rig, "The headset does not say whether it kept them.");
}

// design/mock/try-it.js, `send-bands*`.
#[test]
fn ten_bands_go_out_together_with_the_button_and_not_while_a_slider_moves() {
    let mut rig = arctis_seven_plus("out 00 33 30 18 18 18 18 18 18 18 18 18\n");
    rig.resize(1140.0, 2100.0, 1.0);
    let start = [
        "Equalizer in the headset",
        "Ten bands, sent together",
        "They start at 0 dB here. That is not what the headset has: it can't tell. Sending replaces the equalizer it has now.",
        "31 Hz",
        "16 kHz",
        "0 dB",
    ];
    shows("send-bands", &rig, &start);
    let id = the_id(&rig);
    let held = rig.drag_nth_slider_to_max(0);
    rig.release_at(held);
    shows("send-bands-chosen", &rig, &["+12 dB", "0 dB"]);
    assert_eq!(rig.core().headsets.send_state(id).waits, None);
    assert!(!painted(&rig).iter().any(|t| t.contains("Sent at")));
    rig.click("Send the ten bands");
    until_shown(
        &mut rig,
        ": +12, 0, 0, 0, 0, 0, 0, 0, 0, 0 dB. The headset does not say whether it took them.",
    );
    // The sliders stay where they are.
    shows("send-bands-sent", &rig, &["+12 dB"]);
}

#[test]
fn a_headset_whose_bands_are_not_known_for_certain_has_no_sliders() {
    let mut rig = page("headset-steps");
    rig.resize(1140.0, 2100.0, 1.0);
    assert!(!painted(&rig).iter().any(|t| t.contains("bands")));
}

/// Every scene against `tests/snapshots/<scene>_<theme>.png`, and Home with headsets.
#[cfg(feature = "snapshots")]
#[test]
fn every_scene_matches_its_snapshot() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (theme, mode) in [("dark", ThemeMode::Dark), ("light", ThemeMode::Light)] {
        for name in SCENES {
            // The timer is below the fold of the mock's window.
            let mut rig = if name.starts_with("headset-timer") {
                tall(scene(name), mode)
            } else {
                page_of(scene(name), mode)
            };
            rig.snapshot(&format!("{}_{theme}", name.replace('-', "_")));
            results.extend(rig.take_snapshot_results());
        }
        let mut rig = page_of(scene("headset"), mode);
        rig.use_headsets(HeadsetHub::showing(vec![
            numbered(scene("headset"), 1),
            numbered(scene("headset-logitech-low"), 2),
            numbered(scene("headset-unplugged"), 3),
        ]));
        rig.show(Screen::Home);
        rig.snapshot(&format!("headset_home_{theme}"));
        results.extend(rig.take_snapshot_results());
        for (name, shown) in [
            ("low", "headset-logitech-low"),
            ("failed", "headset-side-failed"),
        ] {
            let mut rig = page_of(scene(shown), mode);
            rig.show(Screen::Home);
            rig.snapshot(&format!("headset_home_{name}_{theme}"));
            results.extend(rig.take_snapshot_results());
        }
    }
}

// design/mock/brands/headsets.js, `headset-nova-pro`, `headset-nova-pro-preset` and `headset-g933`.
#[test]
fn the_further_settings_have_the_rows_of_their_mocks() {
    let mut rig = tall(nova_pro(4), ThemeMode::Dark);
    rig.resize(1140.0, 3600.0, 1.0);
    shows(
        "headset-nova-pro",
        &rig,
        &[
            "Microphone level",
            "8 of 10",
            "Light of the muted microphone",
            "Overwatch 2",
            "Line-out",
            "Speakers, or a mix for a stream",
            "Computer",
            "Screen of the base",
            "Goes dark after",
            "Battery in the base",
            "Full",
            "Set on the headset",
            "Noise cancelling",
            "Equalizer in the headset",
            "31 Hz",
            "+3 dB",
            "-1.5 dB",
            "Read when the headset is switched on, and after a change.",
        ],
    );
    let texts = painted(&rig);
    assert!(texts.iter().any(|t| t.starts_with(CONFIRMED_ELSE)));
    assert_eq!(rig.selected("Equalizer: Custom"), Some(true));
    let locked = "Only while the equalizer is on Custom.";
    let has = |rig: &Rig, text: &str| painted(rig).iter().any(|t| t == text);
    assert!(!has(&rig, locked));
    let mut rig = tall(nova_pro(1), ThemeMode::Dark);
    rig.resize(1140.0, 3600.0, 1.0);
    assert!(has(&rig, locked));

    let mut rig = tall(g933(), ThemeMode::Dark);
    rig.resize(1140.0, 2400.0, 1.0);
    shows(
        "headset-g933",
        &rig,
        &[
            "Lights",
            "Strips",
            "Logo",
            "All colours in turn",
            "+5 dB",
            "16 kHz",
        ],
    );
    assert_eq!(rig.selected("Strips: Blue"), Some(true));
}

/// A Nova 5 as in the mock, `headset-nova5`.
fn nova_five() -> HeadsetSnapshot {
    let mut s = charged(model("1038 2232"), percent(76), false);
    s.sidetone = read(WriteState::Confirmed(2));
    s.power_off = read(WriteState::Confirmed(30));
    let bands = [10, 13, 18, 13, 15, 28, 32, 13, 20, 20];
    let values = [15, 4].into_iter().chain(bands).chain([20; 10]);
    assert_eq!(s.extras.len(), 22);
    for (extra, value) in s.extras.iter_mut().zip(values) {
        extra.reading = read(WriteState::Confirmed(value));
        extra.hertz = extra.offer.what.band().map(hertz);
    }
    s
}

// design/mock/brands/headsets.js, `headset-nova5`: one source alone says how its Bluetooth equalizer is changed.
#[test]
fn the_bluetooth_equalizer_of_a_nova_5_is_only_shown() {
    let mut rig = tall(nova_five(), ThemeMode::Dark);
    rig.resize(1140.0, 3000.0, 1.0);
    shows(
        "headset-nova5",
        &rig,
        &[
            "Equalizer for Bluetooth",
            "+6 dB",
            "Read when the headset is switched on. It is only shown on this headset, because one source alone says how it is changed.",
            "Every setting shows what the headset last confirmed. It is asked for them when it is switched on and after a change, and once a minute only for its battery and the balance, because asking often can make it crackle.",
        ],
    );
    let s = nova_five();
    let now = dc_app::view::time::Now {
        at: now(),
        tz: jiff::tz::TimeZone::UTC,
    };
    let of = |s: &HeadsetSnapshot, ask: Ask<'_>, title: &str| {
        let Page::Groups { groups, .. } = page_of_settings(s, ask, &now) else {
            panic!("no groups");
        };
        groups.into_iter().find(|g| g.title == title).unwrap()
    };
    let bluetooth = of(&s, Ask::Nothing, "Equalizer for Bluetooth").rows;
    assert_eq!(bluetooth.len(), 10);
    assert!(bluetooth.iter().all(|r| matches!(r, Row::Value(_))));

    // A change moved more bands, and after that the headset did not say what it has: the page says so in place of the bands.
    let mut s = nova_five();
    for extra in &mut s.extras {
        extra.reading = Reading::Error(ReadError::NotReadYet);
    }
    let answer = Err(ApiError::ChangedMore { put_back: false });
    let ask = Ask::Ended(HeadsetSetting::Extra(Extra::Band(3), 0), &answer);
    let rows = of(&s, ask, "Equalizer in the headset").rows;
    let [Row::Value(row)] = &rows[..] else {
        panic!("{rows:?}");
    };
    assert_eq!(
        row.sub.as_deref(),
        Some("The headset changed more than was asked. The old equalizer could not be put back.")
    );
}

// An earlier band waited to be stored when this change failed.
#[test]
fn a_failed_change_says_that_an_earlier_one_may_be_lost_only_when_one_waited() {
    let failed = "SteelSeries Arctis Nova 7 Gen 2 did not confirm the change. Still Low.";
    let earlier = "An earlier change may be lost when the headset is switched off.";
    let mut s = scene("headset-side-failed");
    s.may_lose = true;
    let rig = tall(s, ThemeMode::Dark);
    shows("waited", &rig, &[&format!("{failed} {earlier}")]);
    let rig = tall(scene("headset-side-failed"), ThemeMode::Dark);
    shows("nothing waited", &rig, &[failed]);
    assert!(!painted(&rig).iter().any(|t| t.contains("earlier")));
}

/// A Nova Elite as in the mock, `headset-nova-elite`: the page of an Omni, and one row more that is sent.
fn nova_elite() -> HeadsetSnapshot {
    let omni = nova_omni();
    HeadsetSnapshot {
        extras: omni.extras.clone(),
        told: omni.told.clone(),
        power_off: omni.power_off.clone(),
        ..charged(model("1038 2244"), percent(87), false)
    }
}

#[test]
fn a_nova_elite_has_a_row_for_the_microphone_in_its_ear_cup() {
    const TITLE: &str = "Hear your own voice, ear cup microphone";
    let mut rig = tall(nova_elite(), ThemeMode::Dark);
    rig.resize(1140.0, 3000.0, 1.0);
    let sub = "This headset has one at the arm and one in the ear cup";
    shows(
        "headset-nova-elite",
        &rig,
        &[TITLE, sub, "Hear your own voice"],
    );
    for value in ["Off", "Low", "Medium", "High"] {
        assert_eq!(rig.selected(&format!("{TITLE}: {value}")), Some(false));
    }
    let mut omni = tall(nova_omni(), ThemeMode::Dark);
    omni.resize(1140.0, 3000.0, 1.0);
    assert!(!painted(&omni).iter().any(|t| t == TITLE));
}

// design/mock/brands/headsets.js and try-it.js, `headset-nova-omni` and `headset-gamebuds`.
#[test]
fn a_headset_that_says_most_has_the_rest_below_to_be_sent() {
    let below = [
        "This headset does not say everything it is set to. Choose a value and send it. Device Center can't check whether the \
         headset took it, and shows no value as the one it has.",
        "Hear your own voice",
        "Microphone level",
    ];
    let mut rig = tall(nova_omni(), ThemeMode::Dark);
    rig.resize(1140.0, 3000.0, 1.0);
    let own = [
        "87",
        "Noise cancelling level",
        "Ambient sound level",
        "Only while ambient sound is on.",
        "5 of 10",
        "Game sound during a call",
        "Screen of the base",
        "64 %",
        "Noise filter",
        "Speakers, or a mix for a stream",
    ];
    shows("headset-nova-omni", &rig, &[&own[..], &below].concat());
    assert_eq!(rig.selected("Noise cancelling level: Medium"), Some(true));
    // What it does not say is never marked, and stands there once.
    for value in ["Off", "Low", "Medium", "High"] {
        let name = format!("Hear your own voice: {value}");
        assert_eq!(rig.selected(&name), Some(false), "{name}");
    }
    let count = |rig: &Rig, text: &str| painted(rig).iter().filter(|t| *t == text).count();
    assert_eq!(count(&rig, "Hear your own voice"), 1);
    // Its page is read, so nothing says that a change could not be checked.
    assert!(
        !painted(&rig)
            .iter()
            .any(|t| t.contains("could not be checked"))
    );

    let mut rig = tall(game_buds(), ThemeMode::Dark);
    rig.resize(1140.0, 2400.0, 1.0);
    let own = [
        "80",
        "78",
        "Left",
        "Right",
        "In-ear detection",
        "Over Bluetooth, what plays is paused when you take an earbud out",
    ];
    shows("headset-gamebuds", &rig, &[&own[..], &below].concat());
    assert_eq!(rig.selected("Ambient sound level: Medium"), Some(true));
    // It has no level of its case.
    assert!(!painted(&rig).iter().any(|t| t.contains("case")));
}

// design/mock/brands/headsets.js, headset-gamebuds. The replay checks the whole outgoing table.
#[test]
fn gamebuds_button_click_changes_only_the_requested_press_after_readback() {
    let mut rig = played(BUTTONS);
    rig.resize(1140.0, 2100.0, 1.0);
    shows(
        "headset-gamebuds",
        &rig,
        &[
            "Each change applies to both 2.4 GHz and Bluetooth. Call controls, holds and triple presses stay the same. Device Center has not tested button changes on this model.",
        ],
    );
    assert_eq!(rig.selected("Left single press: Noise control"), Some(true));
    assert_eq!(
        rig.selected("Left single press: Voice assistant"),
        Some(false)
    );
    let id = the_id(&rig);
    rig.click("Left single press: Voice assistant");
    answered(&mut rig, id);
    assert_eq!(
        rig.selected("Left single press: Voice assistant"),
        Some(true)
    );
    for other in [
        "Left double press: Previous track",
        "Right single press: Play / pause",
        "Right double press: Next track",
    ] {
        assert_eq!(rig.selected(other), Some(true), "{other}");
    }
    assert!(!rig.has("Triple press") && !rig.has("Hold"));
}

#[test]
fn gamebuds_waiting_keeps_the_confirmed_choice_and_disables_the_other_buttons() {
    let mut s = game_buds();
    let left = s
        .extras
        .iter_mut()
        .find(|row| row.offer.what == Extra::GameBudsLeftSingle)
        .unwrap();
    left.reading = pending(73, 226);
    let mut rig = tall(s, ThemeMode::Dark);
    rig.resize(1140.0, 2100.0, 1.0);
    shows(
        "headset-gamebuds-wait",
        &rig,
        &["Waiting for SteelSeries Arctis GameBuds to confirm…"],
    );
    assert_eq!(rig.selected("Left single press: Noise control"), Some(true));
    assert_eq!(
        rig.selected("Left single press: Mute microphone"),
        Some(false)
    );
    assert!(rig.disabled("Right double press: Voice assistant"));
}

#[test]
fn gamebuds_buttons_hide_stale_missing_and_mismatched_assignments() {
    let old = tall(away(game_buds(), HeadsetState::Off), ThemeMode::Dark);
    assert!(!old.has("Left single press: Noise control"));
    let short = "out 00 b0\nin b0 01 01 03 03 50 4e 06 02 02 00 1e 01 03\n";
    let mut missing = played(&format!("dongle 1038 230a\n{short}{short}"));
    missing.resize(1140.0, 2100.0, 1.0);
    shows(
        "headset-gamebuds-missing",
        &missing,
        &["Connect both earbuds and check again in about a minute."],
    );
    assert!(!missing.has("Right single press: Play / pause"));
    for pair in ["49 51", "ff ff"] {
        let mut unknown = played(&BUTTONS.replace("49 49", pair));
        unknown.resize(1140.0, 2100.0, 1.0);
        shows(
            "headset-gamebuds-unknown",
            &unknown,
            &["This button’s current action cannot be restored here."],
        );
        assert!(!unknown.has("Left single press: Noise control"));
        assert_eq!(
            unknown.selected("Left double press: Previous track"),
            Some(true)
        );
    }
}

#[test]
fn gamebuds_cannot_clear_the_last_action_needed_for_a_readable_table() {
    let last = BUTTONS.replace("cd cd 50 b5 b5 52", "cd cd 00 00 00 00");
    let mut rig = played(&last);
    rig.resize(1140.0, 2100.0, 1.0);
    assert_eq!(rig.selected("Right single press: Play / pause"), Some(true));
    assert!(!rig.has("Right single press: Unassigned"));
    assert_eq!(rig.selected("Right double press: Unassigned"), Some(true));
    assert!(rig.has("Left single press: Unassigned"));
}

#[test]
fn gamebuds_failed_button_change_hides_all_assignments_until_refreshed() {
    // The only replies after the write repeat the old assignment (49).
    let (before, after) = BUTTONS.split_once("out 00 c9").unwrap();
    let (write, readback) = after.split_once("out 00 b0").unwrap();
    let unchanged = readback.replace("51 51", "49 49");
    let mut rig = played(&format!(
        "{before}out 00 c9{write}out 00 b0{unchanged}out 00 b0{unchanged}"
    ));
    rig.resize(1140.0, 2100.0, 1.0);
    let id = the_id(&rig);
    rig.click("Left single press: Voice assistant");
    answered(&mut rig, id);
    shows(
        "headset-gamebuds-failed",
        &rig,
        &[
            "SteelSeries Arctis GameBuds did not confirm the change. Check again in about a minute to read the buttons.",
        ],
    );
    assert!(!rig.has("Left single press: Noise control"));
    assert!(!rig.has("Right double press: Next track"));
    assert!(!rig.has("Try again"));
    rig.go(Route::Home);
    assert!(
        !painted(&rig)
            .iter()
            .any(|text| text.contains("still Noise control"))
    );
    rig.go(Route::Device(id));
    until_shown(&mut rig, "Voice assistant");
    assert_eq!(rig.selected("Left single press: Noise control"), Some(true));
    assert_eq!(rig.selected("Right double press: Next track"), Some(true));
}

#[cfg(feature = "snapshots")]
#[test]
fn the_later_arctis_match_their_snapshots() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (theme, mode) in [("dark", ThemeMode::Dark), ("light", ThemeMode::Light)] {
        for (name, shown, height) in [
            ("nova_omni", nova_omni(), 2600.0),
            // design/mock/try-it.js, `send-bands`.
            ("nova_4", nova_four(), 2100.0),
            ("nova_elite", nova_elite(), 2800.0),
            ("gamebuds", game_buds(), 2100.0),
        ] {
            let mut rig = tall(shown, mode);
            rig.resize(1140.0, height, 1.0);
            rig.snapshot(&format!("headset_{name}_{theme}"));
            results.extend(rig.take_snapshot_results());
        }
    }
}

// Nothing was read of its equalizers: one line for each, not ten.
#[test]
fn an_equalizer_that_is_not_known_is_one_line() {
    let shown = painted(&page("headset-off-new"));
    for title in [
        "Equalizer in the headset",
        "Equalizer for Bluetooth",
        "Equalizer of the microphone",
    ] {
        assert_eq!(shown.iter().filter(|t| *t == title).count(), 1, "{title}");
    }
    assert!(!shown.iter().any(|t| t == "Band 1"));
}

// A Maxwell has presets to choose from and a limiter that is only shown; no other headset has either.
#[test]
fn a_maxwell_offers_its_presets_and_shows_its_limiter() {
    let mut s = charged(model("3329 4b19"), percent(83), false);
    s.sidetone = read(WriteState::Confirmed(5));
    s.power_off = read(WriteState::Confirmed(15));
    s.equalizer = read(WriteState::Confirmed(3));
    s.volume_limiter = read(true);
    s.extras[0].reading = read(WriteState::Confirmed(2));
    let rig = tall(s, ThemeMode::Dark);
    shows(
        "maxwell",
        &rig,
        &["Equalizer", "Bass Boost", "Volume limiter", "On"],
    );
    assert_eq!(rig.selected("Equalizer: Bass Boost"), Some(true));
    assert_eq!(rig.selected("Noise filter: High"), Some(true));
    assert!(!painted(&page("headset")).iter().any(|t| t == "Equalizer"));
}

// The rule file leaves the Xbox dongle out, so its page must not send anyone to it.
#[test]
#[cfg(not(windows))]
fn a_maxwell_with_an_xbox_dongle_and_no_access_names_no_rule_file() {
    let rig = tall(
        away(model("3329 4b18"), HeadsetState::NoAccess),
        ThemeMode::Dark,
    );
    let shown = painted(&rig).join(" ");
    assert!(shown.contains("no rule file for it yet"), "{shown}");
    assert!(
        !shown.contains("60-device-center-headsets.rules"),
        "{shown}"
    );
}

// design/mock/brands/headsets.js, `headset-maxwell2`: no limiter, and why the timer is not there.
#[test]
fn a_maxwell_2_shows_what_it_has_and_who_tried_it() {
    let mut s = charged(model("3329 4b28"), percent(83), false);
    s.sidetone = read(WriteState::Confirmed(5));
    s.equalizer = read(WriteState::Confirmed(3));
    s.extras[0].reading = failed(2, 1);
    let rig = tall(s, ThemeMode::Dark);
    shows(
        "maxwell2",
        &rig,
        &[
            "Noise filter",
            "Keeps sounds around you out of your microphone",
            "How to change it on this model is not confirmed yet.",
        ],
    );
    assert_eq!(rig.selected("Noise filter: High"), Some(true));
    let shown = painted(&rig).join(" ");
    assert!(shown.contains("Still High."), "{shown}");
    assert!(
        shown.contains("Others have changed these settings on this model"),
        "{shown}"
    );
    assert!(!shown.contains("Volume limiter"), "{shown}");
}

// Every change that was not confirmed is under the bell, not only the first two.
#[test]
fn a_preset_and_a_noise_filter_that_were_not_confirmed_need_attention() {
    let mut s = charged(model("3329 4b19"), percent(83), false);
    s.equalizer = failed(3, 5);
    s.extras[0].reading = failed(2, 1);
    let mut rig = listed(vec![s]);
    rig.open_notices();
    let shown = painted(&rig).join(" ");
    assert!(shown.contains("Equalizer: still Bass Boost"), "{shown}");
    assert!(shown.contains("Noise filter: still High"), "{shown}");
}

#[test]
fn a_maxwell_2_that_seems_off_asks_nobody_to_mend_the_access() {
    let rig = tall(
        away(model("3329 4b28"), HeadsetState::SeemsOff),
        ThemeMode::Dark,
    );
    let shown = painted(&rig).join(" ");
    assert!(shown.contains("The headset seems to be off."), "{shown}");
    assert!(
        shown.contains("only open its dongle while the headset is on"),
        "{shown}"
    );
    assert!(!shown.contains(".rules"), "{shown}");
}

/// An H9 II as in design/mock/brands/headsets.js, `headset-inzone-h9`, with this noise control.
fn h9(noise: Reading<WriteState<u8>>) -> HeadsetSnapshot {
    let mut s = charged(model("054c 0fa8"), percent(74), false);
    s.sidetone = read(WriteState::Confirmed(3));
    s.power_off = read(WriteState::Confirmed(30));
    for (extra, value) in s.extras.iter_mut().zip([1, 10, 0, 50, 3, 2, 1, 0]) {
        extra.reading = read(WriteState::Confirmed(value));
    }
    s.extras[0].reading = noise;
    s
}

#[test]
fn an_inzone_h9_has_the_rows_of_its_mock() {
    let rig = tall(h9(read(WriteState::Confirmed(1))), ThemeMode::Dark);
    shows(
        "headset-inzone-h9",
        &rig,
        &[
            "Headset with a USB dongle",
            "Noise cancelling \u{b7} confirmed by the device",
            "Ambient sound level",
            "10 of 20",
            "Only while ambient sound is on.",
            "Focus on voices",
            "3 of 10",
            "Left is more game, right is more chat",
            "Even",
            "When it is switched on",
        ],
    );
    let rig = tall(h9(read(WriteState::Confirmed(2))), ThemeMode::Dark);
    let shown = painted(&rig);
    assert!(!shown.iter().any(|t| t == "Only while ambient sound is on."));
    assert!(
        shown
            .iter()
            .any(|t| t == "Lets voices through more than other sounds")
    );
}

#[test]
fn an_inzone_h9_says_what_waits_and_what_was_not_confirmed() {
    let rig = tall(h9(pending(1, 2)), ThemeMode::Dark);
    let shown = painted(&rig).join(" ");
    assert!(
        shown.contains("to confirm Ambient sound\u{2026}"),
        "{shown}"
    );
    let mut s = h9(read(WriteState::Confirmed(1)));
    s.extras[3].reading = failed(50, 70);
    let shown = painted(&tall(s, ThemeMode::Dark)).join(" ");
    assert!(
        shown.contains("did not confirm the change. Still Even."),
        "{shown}"
    );
}

// design/mock/brands/headsets.js, `headset-inzone-buds`; the coordinator, 2026-12-26: the lower earbud, never the case.
#[test]
fn inzone_buds_show_three_batteries_and_the_lower_earbud_everywhere_else() {
    let mut s = model("054c 0ec2");
    for (part, level) in s.peripheral.batteries.iter_mut().zip([82, 79, 9]) {
        part.reading = read(PeripheralBattery {
            charge: percent(level),
            charging: None,
        });
    }
    let mut rig = tall(s.clone(), ThemeMode::Dark);
    let shown = painted(&rig).join(" ");
    for text in [
        "Earbuds with a USB dongle",
        "Left",
        "Right",
        "Case",
        "The level of the case is from when an earbud was last put in.",
    ] {
        assert!(shown.contains(text), "{text}: {shown}");
    }
    assert!(shown.contains("79%"), "{shown}");
    rig.open_notices();
    assert!(!painted(&rig).join(" ").contains("battery is low"));
}

/// The pages of the makers added on 2026-12-26 against `tests/snapshots/<scene>_<theme>.png`; the drawings are
/// `design/mock/review/<scene>.<theme>.png`.
#[cfg(feature = "snapshots")]
#[test]
fn the_pages_of_the_later_makers_match_their_snapshots() {
    let mut buds = model("054c 0ec2");
    for (part, level) in buds.peripheral.batteries.iter_mut().zip([82, 79, 55]) {
        part.reading = read(PeripheralBattery {
            charge: percent(level),
            charging: None,
        });
    }
    buds.sidetone = read(WriteState::Confirmed(3));
    buds.power_off = read(WriteState::Confirmed(15));
    for (extra, value) in buds.extras.iter_mut().zip([1, 10, 0, 50, 1]) {
        extra.reading = read(WriteState::Confirmed(value));
    }
    let mut second = charged(model("3329 4b28"), percent(83), false);
    second.sidetone = read(WriteState::Confirmed(5));
    second.equalizer = read(WriteState::Confirmed(3));
    second.extras[0].reading = read(WriteState::Confirmed(2));
    let scenes = [
        ("headset_inzone_h9", h9(read(WriteState::Confirmed(1)))),
        ("headset_inzone_h9_wait", h9(pending(1, 2))),
        ("headset_inzone_buds", buds),
        ("headset_maxwell2", second),
        ("headset_razer", blackshark()),
        ("headset_razer_v3", v3_pro()),
        ("headset_razer_v3x", v3_x()),
        ("headset_razer_remote", barracuda_x()),
        ("headset_razer_ps", v2_pro_ps()),
        ("headset_astro_a50", a50()),
        ("headset_astro_a50_gen5", a50_newest()),
        ("headset_nova_pro", nova_pro(4)),
        ("headset_g933", g933()),
    ];
    let mut results = egui_kittest::SnapshotResults::new();
    for (theme, mode) in [("dark", ThemeMode::Dark), ("light", ThemeMode::Light)] {
        for (name, headset) in &scenes {
            let id = headset.peripheral.id;
            let mut rig = page_of(headset.clone(), mode);
            let height = match *name {
                "headset_nova_pro" => 3300.0,
                "headset_g933" => 2000.0,
                _ => 1500.0,
            };
            rig.resize(1140.0, height, 1.0);
            rig.go(Route::Device(id));
            rig.snapshot(&format!("{name}_{theme}"));
            results.extend(rig.take_snapshot_results());
        }
    }
}

/// A `BlackShark` V2 `HyperSpeed` as in design/mock/brands/headsets.js, `headset-razer`.
fn blackshark() -> HeadsetSnapshot {
    let mut s = charged(model("1532 0565"), percent(68), false);
    s.sidetone = read(WriteState::Confirmed(6));
    s.power_off = read(WriteState::Confirmed(15));
    for (extra, value) in s.extras.iter_mut().zip([7, 0, 1]) {
        extra.reading = read(WriteState::Confirmed(value));
    }
    s
}

#[test]
fn a_razer_headset_has_the_rows_of_its_mock() {
    let rig = tall(blackshark(), ThemeMode::Dark);
    shows(
        "headset-razer",
        &rig,
        &[
            "6 of 10",
            "Block Bluetooth calls",
            "Light on the dongle",
            "Shows",
            "Warnings",
        ],
    );
    assert_eq!(rig.selected("Equalizer: Game"), Some(true));
    assert_eq!(rig.selected("Shows: Connection"), Some(true));
    // Another program set more than Razer's app offers: that number is shown as it is.
    let mut loud = blackshark();
    loud.sidetone = read(WriteState::Confirmed(13));
    let shown = painted(&tall(loud, ThemeMode::Dark));
    assert!(shown.iter().any(|t| t == "13"), "{shown:?}");
}

// It has presets, so it is no "battery only" page, and it says why the other two are not there.
#[test]
fn a_kraken_shows_its_presets_and_why_the_rest_is_missing() {
    let mut s = charged(model("1532 0568"), percent(90), false);
    s.extras[0].reading = read(WriteState::Confirmed(8));
    let rig = tall(s, ThemeMode::Dark);
    assert_eq!(rig.selected("Equalizer: Music"), Some(true));
    let shown = painted(&rig).join(" ");
    assert!(shown.contains("does not say what it is set to"), "{shown}");
    assert!(!shown.contains("only reads the battery"), "{shown}");
}

/// A Barracuda X as in design/mock/brands/headsets.js, `headset-razer-remote`.
fn barracuda_x() -> HeadsetSnapshot {
    let mut s = charged(model("1532 0552"), percent(73), false);
    s.power_off = read(WriteState::Confirmed(15));
    for (extra, value) in s.extras.iter_mut().zip([7, 0]) {
        extra.reading = read(WriteState::Confirmed(value));
    }
    s
}

#[test]
fn a_barracuda_x_has_the_rows_of_its_mock_and_says_how_often_it_is_read() {
    let rig = tall(barracuda_x(), ThemeMode::Dark);
    shows("headset-razer-remote", &rig, &["Block Bluetooth calls"]);
    assert_eq!(rig.selected("Equalizer: Game"), Some(true));
    let shown = painted(&rig).join(" ");
    assert!(
        shown.contains("every five minutes and when you open this page"),
        "{shown}"
    );
}

/// A `BlackShark` V2 Pro for `PlayStation` as in design/mock/brands/headsets.js, `headset-razer-ps`.
fn v2_pro_ps() -> HeadsetSnapshot {
    let mut s = charged(model("1532 1014"), percent(50), false);
    s.peripheral.batteries[0].reading = Reading::Error(ReadError::NotReported);
    s
}

#[test]
fn a_headset_that_has_not_told_its_battery_has_none_and_says_when_it_will() {
    let rig = tall(v2_pro_ps(), ThemeMode::Dark);
    let shown = painted(&rig).join(" ");
    assert!(shown.contains("Until then it is not known"), "{shown}");
    assert!(!shown.contains("0%"), "{shown}");
}

/// An A50 of generation 4 as in design/mock/brands/headsets.js, `headset-astro-a50`.
fn a50() -> HeadsetSnapshot {
    let mut s = charged(model("9886 002c"), percent(64), false);
    s.sidetone = read(WriteState::Confirmed(30));
    s.balance = read(Balance { game: 50, chat: 50 });
    for (extra, value) in s.extras.iter_mut().zip([80, 2, 1, 0, 70, 90, 0]) {
        extra.reading = read(WriteState::Confirmed(value));
    }
    s
}

/// One of generation 5 as in the same file, `headset-astro-a50-gen5`.
fn a50_newest() -> HeadsetSnapshot {
    let mut s = charged(model("046d 0b1c"), percent(88), false);
    s.balance = read(Balance { game: 50, chat: 50 });
    s
}

#[test]
fn an_a50_has_the_rows_of_its_mock_and_says_what_its_base_forgets() {
    let rig = tall(a50(), ThemeMode::Dark);
    shows(
        "headset-astro-a50",
        &rig,
        &[
            "Microphone level",
            "80 of 100",
            "Noise gate",
            "What the stream port carries",
            "Aux",
        ],
    );
    assert_eq!(rig.selected("Noise gate: Home"), Some(true));
    assert_eq!(rig.selected("Equalizer: Preset 1"), Some(true));
    let shown = painted(&rig).join(" ");
    assert!(
        shown.contains("lasts until the base loses power"),
        "{shown}"
    );
}

// Its base answers the same while the headset is off, so nothing here says that it is on.
#[test]
fn an_a50_of_generation_5_is_never_said_to_be_on() {
    let rig = tall(a50_newest(), ThemeMode::Dark);
    shows(
        "headset-astro-a50-gen5",
        &rig,
        // The sidebar, and the page.
        &["88% \u{b7} may be off", "Base answers \u{b7} read 14:32"],
    );
    let shown = painted(&rig).join(" ");
    assert!(!shown.contains("On \u{b7}"), "{shown}");
    assert!(
        shown.contains("does not say whether the headset is on"),
        "{shown}"
    );
}

/// A `BlackShark` V3 X as in design/mock/brands/headsets.js, `headset-razer-v3x`.
fn v3_x() -> HeadsetSnapshot {
    let mut s = charged(model("1532 057d"), percent(92), false);
    s.sidetone = read(WriteState::Confirmed(5));
    s.power_off = read(WriteState::Confirmed(60));
    for (extra, value) in s
        .extras
        .iter_mut()
        .zip([1, 0, 7, 3, 6, 6, 6, 6, 6, 6, 6, 12])
    {
        extra.reading = read(WriteState::Confirmed(value));
    }
    for (extra, hertz) in s
        .extras
        .iter_mut()
        .skip(2)
        .zip([31, 63, 125, 250, 500, 1000, 2000, 4000, 8000, 16_000])
    {
        extra.hertz = Some(hertz);
    }
    s
}

#[test]
fn a_v3_x_has_the_rows_of_its_mock() {
    let rig = tall(v3_x(), ThemeMode::Dark);
    shows(
        "headset-razer-v3x",
        &rig,
        &[
            "5 of 15",
            "Noise filter",
            "Power saving",
            "31 Hz",
            "+1 dB",
            "-3 dB",
        ],
    );
}

/// A `BlackShark` V3 Pro as in design/mock/brands/headsets.js, `headset-razer-v3`.
fn v3_pro() -> HeadsetSnapshot {
    let mut s = charged(model("1532 0577"), percent(70), false);
    s.sidetone = read(WriteState::Confirmed(4));
    s.power_off = read(WriteState::Confirmed(30));
    for (extra, value) in s.extras.iter_mut().zip([0x50, 3, 10, 1, 1]) {
        extra.reading = read(WriteState::Confirmed(value));
    }
    s
}

#[test]
fn a_v3_pro_has_the_rows_of_its_mock_and_says_why_it_is_not_asked_often() {
    let rig = tall(v3_pro(), ThemeMode::Dark);
    let shown = painted(&rig).join(" ");
    for text in [
        "Ambient sound \u{b7} confirmed by the device",
        "Noise control level",
        "3 of 4",
        "Game sound during a call",
        "Function key",
        "Sidetone",
        "It is only shown on this headset, because nobody is known to have changed it on this model.",
        "asking often breaks its radio link",
    ] {
        assert!(shown.contains(text), "{text}: {shown}");
    }
    assert!(!shown.contains("once a minute"), "{shown}");
    assert!(!rig.has("Function key: Sidetone"));
    let mut off = v3_pro();
    off.extras[0].reading = read(WriteState::Confirmed(0));
    let shown = painted(&tall(off, ThemeMode::Dark)).join(" ");
    assert!(shown.contains("Only while noise control is on."), "{shown}");
}

/// The same with a trial at this stage (design/mock/try-it.js, `try-headset*`), on the page of the trial.
fn trying(view: Option<TrialStage>, failed: Option<&str>, theme: ThemeMode) -> Rig {
    let mut s = nova_five();
    s.trial = HeadsetTrial::Can;
    let id = s.peripheral.id;
    let report = "TRY IT\nResult: made up".to_owned();
    let view = view.map(|stage| HeadsetTrialView {
        device: id,
        model: "SteelSeries Arctis Nova 5".to_owned(),
        old: "all ten bands at 0 dB".to_owned(),
        value: "-6, -6, -6, 0, 0, 0, 0, 0, 0, 0 dB".to_owned(),
        stage,
        report: matches!(stage, TrialStage::Kept | TrialStage::Back(_)).then_some(report),
    });
    let mut hub = HeadsetHub::showing(vec![s]);
    hub.trials = HeadsetTrials::showing(view, failed.map(str::to_owned));
    let mut rig = page_of(scene("headset"), theme);
    rig.resize(1140.0, 900.0, 1.0);
    rig.use_headsets(hub);
    rig.go(Route::Sub(id, SubPage::TryIt));
    rig
}

fn words_of(rig: &Rig) -> String {
    painted(rig).join("\n")
}

#[test]
fn the_page_of_a_trial_says_what_the_mock_says() {
    let mock = include_str!("../../../design/mock/try-it.js");
    let rig = trying(None, None, ThemeMode::Dark);
    let shown = words_of(&rig);
    for text in [
        "You can find out on your own headset whether Device Center can set this. No harm from it is known on this headset or one like it.",
        "What this equalizer has can be read. How to change it is not confirmed by a second source, and nobody is known to have seen it work.",
        "All ten bands are kept on this computer.",
        "The lowest three bands go down by 6 dB, so there is less bass. Nothing gets louder. Play music from your phone over Bluetooth first: this equalizer is not used for the sound of the computer.",
        "The headset is asked whether it has it",
        "If the headset goes off or the computer fails in the middle, Device Center offers to put the old value back the next time it finds the headset.",
        "Cancel",
    ] {
        assert!(shown.contains(text), "{text}: {shown}");
        assert!(mock.contains(text), "{text}");
    }
    // The way back, at the top left.
    let first = painted(&rig)
        .iter()
        .filter(|t| t.contains("Arctis Nova 5"))
        .count();
    assert!(first > 1, "the sidebar and the way back: {shown}");
    let low = "the lowest three bands are at -10 dB already, and a trial never makes anything louder. Nothing was sent";
    let rig = trying(None, Some(low), ThemeMode::Dark);
    let shown = words_of(&rig);
    assert!(shown.contains("It can't be tried now."), "{shown}");
    let button = |label: &str| painted(&rig).iter().any(|t| t == label);
    assert!(button("Back to the device") && !button("Cancel") && !button("Try it"));

    let until = Instant::now().checked_add(Duration::from_secs(21)).unwrap();
    let rig = trying(Some(TrialStage::Asking { until }), None, ThemeMode::Dark);
    let shown = words_of(&rig);
    for text in [
        "Does the music from your phone have less bass now?",
        "The headset says that it has the new value. Only you can hear whether it does what it should.",
        "Yes, keep it",
        "No, put it back",
    ] {
        assert!(
            shown.contains(text) && mock.contains(text),
            "{text}: {shown}"
        );
    }
    let rig = trying(Some(TrialStage::Back(Because::No)), None, ThemeMode::Dark);
    let shown = words_of(&rig);
    assert!(
        shown.contains("The headset says: all ten bands at 0 dB."),
        "{shown}"
    );
    let rig = trying(Some(TrialStage::Kept), None, ThemeMode::Dark);
    let shown = words_of(&rig);
    let kept = "You can now set each band on the page of this headset. This counts for all headsets of this model with this firmware on this computer. After an update of the firmware it is closed again.";
    assert!(shown.contains(kept) && mock.contains(kept), "{shown}");
}

#[test]
fn an_opened_equalizer_has_a_slider_for_each_band_and_can_be_closed() {
    let now = dc_app::view::time::Now {
        at: now(),
        tz: jiff::tz::TimeZone::UTC,
    };
    let mut s = opened_five();
    let Page::Groups { groups, .. } = page_of_settings(&s, Ask::Nothing, &now) else {
        panic!("no groups");
    };
    let bands = groups.iter().find(|g| g.title == "Equalizer for Bluetooth");
    let rows = &bands.unwrap().rows;
    assert!(rows.iter().all(|r| matches!(r, Row::Slider(_))), "{rows:?}");
    let mut rig = tall(s.clone(), ThemeMode::Dark);
    rig.resize(1140.0, 3000.0, 1.0);
    shows(
        "open",
        &rig,
        &[
            "Opened by you",
            "For all headsets of this model with firmware 1.7.",
            "Close it again",
        ],
    );
    assert!(!words_of(&rig).contains("Not certain on this model"));

    s.trial = HeadsetTrial::Can;
    let mut rig = tall(s, ThemeMode::Dark);
    rig.resize(1140.0, 3000.0, 1.0);
    assert!(words_of(&rig).contains("Not certain on this model"));
}

/// Its bands are open, as the service says it then.
fn opened_five() -> HeadsetSnapshot {
    let mut s = nova_five();
    s.trial = HeadsetTrial::Opened(HeadsetOpened::made_up());
    for extra in &mut s.extras {
        extra.opened = extra.only_shown.is_some();
        extra.only_shown = None;
    }
    s
}

#[test]
fn after_a_crash_home_and_the_page_offer_the_old_value() {
    for on_home in [true, false] {
        let mut rig = trying(Some(TrialStage::Unfinished), None, ThemeMode::Dark);
        let id = nova_five().peripheral.id;
        if on_home {
            rig.show(Screen::Home);
        } else {
            rig.go(Route::Device(id));
        }
        let shown = words_of(&rig);
        assert!(shown.contains("was not finished."), "{shown}");
        assert!(shown.contains("Put it back") && shown.contains("Leave it as it is"));
    }
}

#[cfg(feature = "snapshots")]
#[test]
fn the_pages_of_a_trial_match_their_snapshots() {
    let mut results = egui_kittest::SnapshotResults::new();
    let mut can = nova_five();
    can.trial = HeadsetTrial::Can;
    for (theme, mode) in [("dark", ThemeMode::Dark), ("light", ThemeMode::Light)] {
        let rigs = [
            ("start", trying(None, None, mode)),
            (
                "no",
                trying(Some(TrialStage::Back(Because::No)), None, mode),
            ),
            ("yes", trying(Some(TrialStage::Kept), None, mode)),
        ];
        for (name, mut rig) in rigs {
            rig.snapshot(&format!("headset_trial_{name}_{theme}"));
            results.extend(rig.take_snapshot_results());
        }
        for (name, s) in [("row", can.clone()), ("open", opened_five())] {
            let mut rig = tall(s, mode);
            rig.resize(1140.0, 3000.0, 1.0);
            rig.snapshot(&format!("headset_trial_{name}_{theme}"));
            results.extend(rig.take_snapshot_results());
        }
    }
}
