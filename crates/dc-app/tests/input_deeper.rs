//! The second press of a key of a `SteelSeries` Apex Pro and its guard against slips, on the page of how deep a key must go, and what the second press
//! does (design/mock/magnetic.js, `in-deeper*`). What the keyboard says is made up. Not tested on hardware.

#![expect(
    clippy::unwrap_used,
    reason = "test support: a scene that cannot be built must stop the test"
)]

mod rig;

use dc_api::input_devices::{
    DeeperChange, DeeperKeys, DepthChange, InputSnapshot, KeyAction, KeyBinding, KeyDeeper,
    KeyOffer, KeyPosition, KeyRequest, KeyWrite, PressDepth, SecondPress,
};
use dc_app::route::{InputSub, Route};
use rig::inputs::*;
use rig::{Rig, ThemeMode};

/// Where S is in the made-up list.
const S: KeyPosition = KeyPosition(11);
const S_DEEP: KeyPosition = KeyPosition(0x100 + 11);

fn apex() -> InputSnapshot {
    let mut s = apex_pro();
    let keys = s.keys.as_mut().unwrap();
    let first = keys.offers.clone();
    let deeper = |o: &KeyOffer| KeyDeeper {
        position: o.position,
        second: SecondPress::Bottom,
        least: Some(PressDepth(210)),
        guarded: false,
        by: Some(PressDepth(200)),
    };
    let all = DeeperKeys {
        keys: first.iter().map(deeper).collect(),
        lasts: 500,
        not_tried: false,
    };
    keys.deeper = Some(all.clone());
    keys.deeper_before = Some(all);
    let place = |o: &KeyOffer| KeyPosition(o.position.0.saturating_add(0x100));
    let mut map = keys.map.value().unwrap().clone();
    map.keys.extend(first.iter().map(|o| KeyBinding {
        position: place(o),
        action: KeyAction::Off,
    }));
    keys.map = read(map);
    keys.offers.extend(first.iter().map(|o| KeyOffer {
        position: place(o),
        name: format!("Layer 2, {}", o.name),
        read_only: None,
    }));
    s
}

/// The same with a second press of S at 3.0 mm that types E, and a guard.
fn in_use() -> InputSnapshot {
    let mut s = apex();
    let keys = s.keys.as_mut().unwrap();
    let mut all = keys.deeper.clone().unwrap();
    let key = all.keys.iter_mut().find(|k| k.position == S).unwrap();
    (key.second, key.guarded) = (SecondPress::At(PressDepth(300)), true);
    keys.deeper = Some(all);
    let mut map = keys.map.value().unwrap().clone();
    let one = map.keys.iter_mut().find(|k| k.position == S_DEEP).unwrap();
    one.action = stroke(0, 0x08);
    keys.map = read(map);
    keys.changed = vec![KeyBinding {
        position: S_DEEP,
        action: KeyAction::Off,
    }];
    keys.has_backup = true;
    s
}

fn open(s: &InputSnapshot, sub: InputSub, theme: ThemeMode) -> (Rig, Fake) {
    let fake = Fake::with(vec![s.clone()]);
    fake.0.lock().unwrap().key_read_ends = None;
    let mut rig = home(&fake, theme);
    rig.resize(1140.0, 1500.0, 1.0);
    rig.go(Route::Input(s.peripheral.id, sub));
    rig.advance_ms(100);
    (rig, fake)
}

fn on_s(s: &InputSnapshot, theme: ThemeMode) -> (Rig, Fake) {
    let (mut rig, fake) = open(s, InputSub::Depth, theme);
    let keys = s.keys.as_ref().unwrap();
    let of = |all: &Option<DeeperKeys>| all.as_ref().unwrap().of(S).copied();
    let changed = of(&keys.deeper) != of(&keys.deeper_before);
    rig.click(if changed {
        "S, 2.0 millimetres, changed"
    } else {
        "S, 2.0 millimetres"
    });
    (rig, fake)
}

fn says(rig: &Rig, what: &str) -> bool {
    painted(rig).iter().any(|t| t.contains(what))
}

const GUARD: &str = "For a moment after a key next to it was pressed, S must go deeper to count";

#[test]
fn a_key_as_the_keyboard_came_has_its_second_press_at_the_bottom_and_no_guard() {
    let (mut rig, fake) = on_s(&apex(), ThemeMode::Dark);
    let texts = [
        "S, pressed further down",
        "A second press starts after",
        "Not changed here. Always deeper than the first press.",
        "The very bottom",
        "Just after the first, 2.1 mm",
        "What the second press does",
        "Does nothing",
        "Guard against slips",
        "Guard S",
        GUARD,
        "For how long",
        "For every key with a guard. It ends earlier when the first key is let go.",
        "500 ms",
        "50 ms",
        "1000 ms",
    ];
    shows("in-deeper", &rig, &texts);
    hides("in-deeper", &rig, &["How much deeper"]);
    assert!(says(
        &rig,
        "nobody has tried to change how much deeper a guarded key must go, or for how long, on this model yet"
    ));
    // Every key stands there once.
    assert_eq!(painted(&rig).iter().filter(|t| *t == "Q").count(), 1);
    rig.click("Guard S");
    assert_eq!(
        fake.key_sets(),
        [KeyRequest::Deeper(S, DeeperChange::Guard(true))]
    );
}

#[test]
fn the_sliders_ask_once_and_the_last_place_is_the_bottom() {
    let (mut rig, fake) = on_s(&in_use(), ThemeMode::Dark);
    let texts = [
        "3.0 mm",
        "The original is the very bottom.",
        "E",
        "How much deeper",
        "2.0 mm",
        "4.0 mm",
    ];
    shows("in-deeper-set", &rig, &texts);
    assert!(says(&rig, "The original is off."));
    // The first is that of the first press.
    let held = rig.drag_nth_slider_to_max(1);
    assert_eq!(fake.key_sets(), []);
    rig.release_at(held);
    let asked = |fake: &Fake| fake.key_sets().last().copied();
    assert_eq!(
        asked(&fake),
        Some(KeyRequest::Deeper(S, DeeperChange::Second(None)))
    );
    for (slider, change) in [
        (2, DeeperChange::By(PressDepth(400))),
        (3, DeeperChange::Lasts(1000)),
    ] {
        let (mut rig, fake) = on_s(&in_use(), ThemeMode::Dark);
        let held = rig.drag_nth_slider_to_max(slider);
        rig.release_at(held);
        assert_eq!(asked(&fake), Some(KeyRequest::Deeper(S, change)));
    }
}

#[test]
fn a_change_that_failed_is_said_in_its_group_and_one_time() {
    for (change, text, notice) in [
        (
            DeeperChange::Guard(false),
            "did not confirm the guard of S. It still has what is shown here.",
            "S: still with a guard",
        ),
        (
            DeeperChange::Second(None),
            "did not confirm the second press of S. It still has what is shown here.",
            "S: its second press still starts at 3.0 mm",
        ),
    ] {
        let mut s = in_use();
        s.keys.as_mut().unwrap().change = Some(KeyWrite::NotConfirmed {
            requested: KeyRequest::Deeper(S, change),
            differing: vec![S],
        });
        let (mut rig, fake) = on_s(&s, ThemeMode::Dark);
        assert_eq!(painted(&rig).iter().filter(|t| t.contains(text)).count(), 1);
        rig.click("Try again");
        assert_eq!(fake.key_sets(), [KeyRequest::Deeper(S, change)]);
        rig.go(Route::Home);
        rig.click("Notifications: 1 needs attention");
        assert!(says(&rig, notice), "{:#?}", painted(&rig));
    }
    // A failure of the first press stays with that.
    let mut s = in_use();
    s.keys.as_mut().unwrap().change = Some(KeyWrite::NotConfirmed {
        requested: KeyRequest::Depth(S, DepthChange::Rapid(true)),
        differing: vec![S],
    });
    let (rig, _) = on_s(&s, ThemeMode::Dark);
    let said = painted(&rig);
    assert_eq!(
        said.iter()
            .filter(|t| t.contains("did not confirm"))
            .count(),
        1
    );
}

#[test]
fn what_the_second_press_does_is_on_the_page_of_the_keys() {
    let (mut rig, fake) = on_s(&in_use(), ThemeMode::Dark);
    rig.click("What the second press does");
    let id = apex().peripheral.id;
    assert_eq!(rig.route(), Route::Input(id, InputSub::Keys));
    shows(
        "in-deeper-keys",
        &rig,
        &["First press", "Second press, further down", "Does now: E"],
    );
    // Each says which key it is; the one of S, what it does.
    let caps = painted(&rig);
    assert!(caps.iter().any(|t| t == "Q") && !caps.iter().any(|t| t == "None"));
    assert!(!says(&rig, "Fn key is held") && !says(&rig, "Layer 2"));
    rig.click("Letters, digits");
    rig.click("S: Q");
    assert!(matches!(fake.key_sets()[..], [KeyRequest::One(S_DEEP, _)]));
    // Back again it is the same key.
    rig.go(Route::Input(id, InputSub::Depth));
    shows("back", &rig, &["S, pressed further down"]);
}

#[test]
fn several_keys_and_a_keyboard_without_it_have_no_such_groups() {
    let (mut rig, _) = on_s(&in_use(), ThemeMode::Dark);
    shows(
        "one key changed",
        &rig,
        &["1 key changed: what it does, or how deep it goes"],
    );
    rig.click("W A S D");
    hides("several", &rig, &["Guard against slips"]);
    let (rig, _) = open(&apex_pro(), InputSub::Depth, ThemeMode::Dark);
    hides("without", &rig, &["Guard against slips"]);
}

#[test]
fn only_another_time_is_a_change_that_can_go_back() {
    let mut s = apex();
    let keys = s.keys.as_mut().unwrap();
    keys.deeper.as_mut().unwrap().lasts = 250;
    keys.has_backup = true;
    let (rig, _) = on_s(&s, ThemeMode::Dark);
    let texts = [
        "250 ms",
        "For every key with a guard. It ends earlier when the first key is let go. The original is 500 ms.",
        "Changed: how long a guard against slips lasts",
    ];
    shows("time", &rig, &texts);
}

#[cfg(feature = "snapshots")]
#[test]
fn the_pages_match_their_snapshots() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (theme, mode) in [("dark", ThemeMode::Dark), ("light", ThemeMode::Light)] {
        let (mut rig, _) = on_s(&in_use(), mode);
        rig.snapshot(&format!("input_deeper_{theme}"));
        rig.click("What the second press does");
        rig.snapshot(&format!("input_deeper_keys_{theme}"));
        results.extend(rig.take_snapshot_results());
    }
}
