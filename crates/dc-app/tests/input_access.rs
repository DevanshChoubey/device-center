//! The rule that lets Device Center open one keyboard on Linux.
//!
//! derived-doc: the texts are the mock's (design/mock/access.js). The service makes the snapshots from a made-up `sysfs`. Not tried on hardware.

#![cfg(target_os = "linux")]
mod rig;

use dc_api::input_devices::{Access, InputSnapshot, InputState, NoRule};
use dc_app::route::{InputSub, Route};
use rig::inputs::*;
use rig::{Rig, ThemeMode};

/// A Keychron K3 Pro that Linux does not let us open, as the service says it.
fn closed(access: Option<Access>) -> InputSnapshot {
    let mut s = fun60();
    s.peripheral.name = Some("Keychron K3 Pro".to_owned());
    (s.settings, s.keys) = (None, None);
    (s.ids, s.state, s.access) = ((0x3434, 0x0230), InputState::NoAccess, access);
    s
}

fn with_rule() -> InputSnapshot {
    let rule = dc_api::input_devices::testing_rule((0x3434, 0x0230), 1);
    closed(Some(Access::Rule(rule)))
}

fn open(s: &InputSnapshot, page: Option<InputSub>, theme: ThemeMode) -> (Rig, Fake) {
    let fake = Fake::with(vec![s.clone()]);
    let mut rig = home(&fake, theme);
    rig.resize(1140.0, 900.0, 1.0);
    let id = s.peripheral.id;
    rig.go(page.map_or(Route::Device(id), |sub| Route::Input(id, sub)));
    (rig, fake)
}

fn says(rig: &Rig, what: &str) -> bool {
    painted(rig).iter().any(|t| t.contains(what))
}

const PRICE: &str = "every program you run could then change the keys of the keyboard";

#[test]
fn a_row_leads_to_the_rule_which_is_only_copied() {
    let (mut rig, fake) = open(&with_rule(), None, ThemeMode::Dark);
    assert!(
        says(&rig, "Linux does not let Device Center open this keyboard.") && says(&rig, PRICE)
    );
    assert!(
        !says(&rig, "60-device-center-input.rules"),
        "that file does not open it"
    );
    rig.click("Allow it for this keyboard");
    let id = with_rule().peripheral.id;
    assert_eq!(rig.route(), Route::Input(id, InputSub::Access));
    for text in [
        "The price: every program you run can then change what the keys do.",
        "The rule for Keychron K3 Pro",
        "ATTRS{idVendor}==\"3434\", ATTRS{idProduct}==\"0230\", TAG+=\"uaccess\"",
        "/etc/udev/rules.d/61-device-center-3434-0230.rules",
        "opens its settings by itself. If it doesn't, check the name of the file",
        "Delete the file",
        "Device Center never installs it.",
        "We have not tried it on a real keyboard.",
    ] {
        assert!(says(&rig, text), "{text}");
    }
    assert!(!says(&rig, "Copied."));
    rig.click("Copy the rule");
    assert!(says(&rig, "Copied. Paste it into the file of step 1."));
    assert_eq!(fake.key_sets(), []);
}

// `A9 30` tells every program with the rule how deep a key is.
#[test]
fn of_a_magnetic_keychron_keyboard_that_price_is_said_too() {
    let rule = dc_api::input_devices::testing_rule((0x3434, 0x0B10), 1);
    let mut s = closed(Some(Access::Rule(rule)));
    (s.ids, s.peripheral.name) = ((0x3434, 0x0B10), Some("Keychron Q1 HE".to_owned()));
    let (mut rig, _) = open(&s, None, ThemeMode::Dark);
    assert!(
        says(
            &rig,
            "see how deep each key is pressed, and so what you type."
        ) && !says(&rig, PRICE)
    );
    rig.click("Allow it for this keyboard");
    for text in [
        "Every program you run can then see how deep each key is pressed, and so what you type.",
        "which also says how deep each key is.",
    ] {
        assert!(says(&rig, text), "{text}");
    }
}

fn wooting_closed() -> InputSnapshot {
    let rule = dc_api::input_devices::testing_rule((0x31E3, 0x1340), 2);
    let mut s = closed(Some(Access::Rule(rule)));
    s.peripheral.name = Some("Wooting 60HE v2".to_owned());
    s.ids = (0x31E3, 0x1340);
    s
}

#[test]
fn of_a_keyboard_that_tells_how_deep_keys_are_the_price_is_said_first_and_plainly() {
    let s = wooting_closed();
    let (mut rig, _) = open(&s, None, ThemeMode::Dark);
    assert!(says(
        &rig,
        "could then see how deep each key is pressed, and so what you type"
    ));
    assert!(!says(&rig, "60-device-center-input.rules"));
    rig.click("Allow it for this keyboard");
    for text in [
        "Every program you run can then see how deep each key is pressed, and so what you type.",
        "Device Center never asks how deep the keys are.",
        "ATTRS{idVendor}==\"31e3\", ATTRS{idProduct}==\"1340\", TAG+=\"uaccess\"",
        "The rule opens the connection for the settings, which also says how deep each key is.",
    ] {
        assert!(says(&rig, text), "{text}");
    }
    assert!(!says(&rig, "not the one for what you type"));
}

#[test]
fn it_goes_when_the_keyboard_is_open_or_no_rule_is_there() {
    let mut on = with_rule();
    on.state = InputState::On;
    for s in [
        on,
        closed(None),
        closed(Some(Access::No(NoRule::NotCertain))),
    ] {
        let (rig, _) = open(&s, Some(InputSub::Access), ThemeMode::Dark);
        assert_eq!(rig.route(), Route::Device(s.peripheral.id));
        assert!(!says(&rig, "Allow it for this keyboard"));
    }
}

#[test]
fn without_a_rule_the_page_says_why() {
    for (why, text) in [
        (
            NoRule::TypedKeys,
            "What you type comes over the same connection",
        ),
        (NoRule::NotCertain, "Linux does not say for certain"),
        (
            NoRule::Flatpak,
            "The Flatpak version cannot open this keyboard",
        ),
    ] {
        let (rig, _) = open(&closed(Some(Access::No(why))), None, ThemeMode::Dark);
        assert!(
            says(&rig, "It can't be allowed here") && says(&rig, text),
            "{why:?}"
        );
    }
}

// design/mock/review/in-access*.png.
#[cfg(feature = "snapshots")]
#[test]
fn the_pages_match_their_snapshots() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (theme, mode) in [("dark", ThemeMode::Dark), ("light", ThemeMode::Light)] {
        let shared = closed(Some(Access::No(NoRule::TypedKeys)));
        for (name, s, page) in [
            ("row", with_rule(), None),
            ("rule", with_rule(), Some(InputSub::Access)),
            ("none", shared, None),
        ] {
            let (mut rig, _) = open(&s, page, mode);
            rig.snapshot(&format!("input_access_{name}_{theme}"));
            results.extend(rig.take_snapshot_results());
        }
    }
}
