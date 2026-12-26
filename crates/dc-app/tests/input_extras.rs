//! The knobs, the layout options and the times for tapping of a keyboard.
//!
//! derived-doc: the texts are the mock's (design/mock/try-it.js, "Nine settings", approved 2026-12-26 by the coordinator, under the
//! owner's delegation). The service is a fake one that keeps what it was asked. Not tested on hardware.

#![expect(
    clippy::unwrap_used,
    reason = "test support: a scene that cannot be built must stop the test"
)]

mod rig;

use dc_api::WriteOutcome;
use dc_api::input_devices::{Extra, ExtraTakes, ExtraView, Extras, Tap, extra_code, key_change};
use dc_app::route::{InputSub, Route};
use dc_app::view::input::extras::ExtraAsk;
use dc_core::DeviceId;
use rig::inputs::*;
use rig::{Rig, ThemeMode};

const SOONER: Extra = Extra::Tap(Tap::PermissiveHold);
const TERM: Extra = Extra::Tap(Tap::Term);

fn code(text: &str) -> u32 {
    extra_code(key_change(text).unwrap()).unwrap()
}

fn knob(layer: u8, right: bool) -> Extra {
    Extra::Knob {
        layer,
        knob: 0,
        right,
    }
}

fn of(which: Extra, takes: ExtraTakes, value: u32, original: Option<u32>) -> ExtraView {
    ExtraView {
        which,
        label: if matches!(which, Extra::Layout(_)) {
            "Backspace".to_owned()
        } else {
            String::new()
        },
        takes,
        value: Ok(value),
        read_only: None,
        original,
    }
}

fn extras() -> Extras {
    let names = ["One key", "Two keys"].map(str::to_owned);
    let term = ExtraTakes::Range {
        min: 100,
        max: 500,
        step: 5,
        unit: "ms",
    };
    let keys = |which, text| of(which, ExtraTakes::Keys, code(text), None);
    Extras {
        all: vec![
            keys(knob(0, false), "volume-down"),
            keys(knob(0, true), "volume-up"),
            keys(knob(1, false), "page-up"),
            keys(knob(1, true), "page-down"),
            of(
                Extra::Layout(0),
                ExtraTakes::Choices((0..).zip(names).collect()),
                0,
                None,
            ),
            of(TERM, term, 200, Some(175)),
            of(SOONER, ExtraTakes::Switch, 0, None),
        ],
        read_at: at("14:32"),
    }
}

fn page() -> (Rig, Fake, DeviceId) {
    let s = keyboard();
    let id = s.peripheral.id;
    let fake = Fake::with(vec![s]);
    fake.0.lock().unwrap().extras = Some(extras());
    let mut rig = page_in(&fake, ThemeMode::Dark);
    rig.resize(1140.0, 2400.0, 1.0);
    rig.advance_ms(100);
    (rig, fake, id)
}

fn asks(fake: &Fake) -> Vec<ExtraAsk> {
    fake.0.lock().unwrap().extra_asks.clone()
}

fn says(rig: &Rig, wanted: &str) -> bool {
    painted(rig).join("\n").contains(wanted)
}

#[test]
fn the_page_of_the_keyboard_has_them_and_a_change_waits_for_the_keyboard() {
    let (mut rig, fake, _) = page();
    let shown = [
        "Knobs",
        "1 knob, in 2 layers. Nothing is changed here",
        "Layout",
        "Tapping and holding",
        "200 ms",
        "Tap or hold was 175 ms.",
    ];
    shows("page", &rig, &shown);
    rig.click("Hold sooner");
    assert_eq!(asks(&fake), [ExtraAsk::Set(SOONER, 1)]);
    rig.advance_ms(100);
    assert!(says(&rig, "Changing Hold sooner to on"));
    fake.0.lock().unwrap().extra_ends = Some(Ok(WriteOutcome::NotConfirmed));
    rig.advance_ms(200);
    assert!(says(
        &rig,
        "The keyboard did not confirm Hold sooner. It is still off."
    ));
    rig.click("Backspace: Two keys");
    rig.advance_ms(100);
    rig.click("Put it back");
    let layout = ExtraAsk::Set(Extra::Layout(0), 1);
    assert_eq!(asks(&fake)[1..], [layout, ExtraAsk::Back(TERM)]);
}

#[test]
fn the_page_of_the_knobs_lists_each_way_to_turn_them() {
    let (mut rig, fake, id) = page();
    rig.click("What each knob does");
    assert_eq!(rig.route(), Route::Input(id, InputSub::Knobs));
    let shown = [
        "Knob 1, turned left",
        "Does now: Volume down",
        "Not changed here.",
    ];
    shows("knobs", &rig, &shown);
    rig.click("Knob 1, turned left: Mute");
    let mute = ExtraAsk::Set(knob(0, false), code("mute"));
    assert_eq!(asks(&fake), [mute]);
    fake.0.lock().unwrap().extra_ends = Some(Ok(WriteOutcome::Confirmed));
    rig.advance_ms(200);
    rig.click("Layer 2");
    rig.advance_ms(100);
    shows("layer", &rig, &["Does now: Page Up"]);
    rig.click("Knob 1, turned right: Page Down");
    rig.advance_ms(100);
    shows("right", &rig, &["Does now: Page Down"]);
}

#[cfg(feature = "snapshots")]
#[test]
fn the_pages_match_their_snapshots() {
    let mut results = egui_kittest::SnapshotResults::new();
    let (more, _, _) = page();
    let (mut knobs, _, _) = page();
    knobs.click("What each knob does");
    knobs.advance_ms(100);
    for (name, height, mut rig) in [("page", 2400.0, more), ("knobs", 760.0, knobs)] {
        rig.resize(1140.0, height, 1.0);
        rig.snapshot(&format!("input_extras_{name}_dark"));
        results.extend(rig.take_snapshot_results());
    }
}
