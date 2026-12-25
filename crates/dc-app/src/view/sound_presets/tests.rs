use dc_api::sound_preset::offer;
use dc_core::WriteState;

use super::*;
use crate::view::fixtures::{live_at, lost, studio_cans};

/// The mock: every text is its (approved 2026-12-24 by the coordinator, under the owner's delegation).
const MOCK: &str = include_str!("../../../../../design/mock/sound-presets.js");

const OLD: [i8; 6] = [2, 2, 3, 0, -1, 1];

fn cans(preset: EqPreset, bands: [i8; 6]) -> DeviceSnapshot {
    let mut s = studio_cans(80);
    s.equalizer = Reading::Value {
        value: WriteState::Confirmed(Equalizer { preset, bands }),
        freshness: live_at("2026-11-25T14:32:00Z"),
    };
    s
}

fn state(copy: &Original) -> State<'_> {
    State {
        copy: Copy::Read(copy),
        doing: None,
        busy: false,
        notice: None,
    }
}

fn replaced() -> Original {
    let mut original = Original {
        before: Some(EqPreset::Bright),
        replaced: None,
    };
    original.replace(OLD, [-3, -1, 0, 0, -1, -3]);
    original
}

#[test]
fn the_fixed_texts_and_the_values_are_the_mocks() {
    for text in [
        TITLE,
        ROW_GROUP,
        ROW_SUB,
        WHERE,
        OTHER_SLOTS,
        OTHER_SLOTS_SUB,
        PRESETS,
        NEUTRAL,
        NEUTRAL_SUB,
        NOTE,
        ASK,
        UNDO,
        PUT_BACK_TITLE,
        SWITCH,
        CANCEL,
        REPLACE,
        PUT_BACK,
        IN_MANUAL,
        AWAY,
        NO_COPY,
    ] {
        assert!(MOCK.contains(text), "{text}");
    }
    for (preset, bands) in offer("WH-1000XM4").unwrap().presets {
        let row = format!("[\"{}\", \"{}\", {bands:?}]", preset.name(), preset.about());
        assert!(MOCK.contains(&row), "{row}");
    }
}

#[test]
fn what_is_in_manual_is_shown_only_while_it_is_in_use() {
    let none = Original::default();
    let other = page(&cans(EqPreset::Bright, OLD), state(&none), false).unwrap();
    assert_eq!(
        other.slot_sub,
        "Bright is in use. The headphones show what is in Manual only while it is in use."
    );
    assert_eq!((other.switch, other.over), (Some(true), None));
    let ready = page(&cans(EqPreset::Manual, OLD), state(&none), false).unwrap();
    assert_eq!(
        ready.slot_sub,
        "Now in it: Clear Bass +2 \u{b7} 400 Hz +2 \u{b7} 1 kHz +3 \u{b7} 2.5 kHz 0 \u{b7} 6.3 kHz -1 \u{b7} 16 kHz +1"
    );
    assert_eq!((ready.switch, ready.over), (None, Some(OLD)));
    assert_eq!(ready.undo, None);
}

#[test]
fn headphones_that_are_away_show_no_value_and_take_nothing() {
    let copy = replaced();
    let mut away = cans(EqPreset::Manual, OLD);
    away = lost(away);
    let away = page(&away, state(&copy), false).unwrap();
    assert_eq!(away.slot_sub, AWAY);
    assert_eq!((away.switch, away.over), (None, None));
    assert!(away.presets.iter().all(|p| !p.stored));
    assert!(away.undo.unwrap().ends_with("Then Bright is in use again."));
}

#[test]
fn nothing_can_be_pressed_while_something_waits_or_the_copy_is_not_there() {
    let copy = replaced();
    let device = cans(EqPreset::Manual, OLD);
    let busy = State {
        busy: true,
        ..state(&copy)
    };
    let reading = State {
        copy: Copy::Reading,
        ..state(&copy)
    };
    let unreadable = State {
        copy: Copy::Unreadable,
        ..state(&copy)
    };
    for (state, writing) in [
        (busy, false),
        (reading, false),
        (unreadable, false),
        (state(&copy), true),
    ] {
        assert_eq!(
            page(&device, state, writing).unwrap().over,
            None,
            "{state:?}"
        );
    }
    let line = page(&device, unreadable, false).unwrap().line.unwrap();
    assert_eq!((line.text.as_str(), line.error), (COPY_UNREADABLE, true));
}

#[test]
fn every_end_is_said() {
    let copy = replaced();
    let voices = Doing::Storing(SoundPreset::Voices);
    let said = |device: &DeviceSnapshot, notice| {
        let state = State {
            notice: Some(notice),
            ..state(&copy)
        };
        page(device, state, false)
            .unwrap()
            .line
            .map(|l| (l.text, l.error))
    };
    let device = cans(EqPreset::Manual, OLD);
    for (notice, text, error) in [
        (Notice::Kept(voices), "Studio Cans kept Voices.", false),
        (
            Notice::NotKept(voices),
            "Studio Cans did not confirm that it kept Voices. What Manual has now is shown above.",
            true,
        ),
        (
            Notice::NotKept(Doing::Opening),
            "Studio Cans did not confirm the switch to Manual.",
            true,
        ),
        (
            Notice::NotKept(Doing::PuttingBack),
            "Studio Cans did not confirm that the original is back. What Manual has now is shown above.",
            true,
        ),
        (
            Notice::Restored(Some(EqPreset::Bright), true),
            "The original is back in Manual, and Bright is in use again.",
            false,
        ),
        (
            Notice::Restored(Some(EqPreset::Bright), false),
            "The original is back in Manual. Studio Cans did not confirm the switch to Bright.",
            true,
        ),
        (
            Notice::Restored(None, true),
            "The original is back in Manual.",
            false,
        ),
        (Notice::NoCopy, NO_COPY, true),
    ] {
        assert_eq!(said(&device, notice), Some((text.to_owned(), error)));
    }
    // Nothing is above to point to.
    let mut away = device;
    away = lost(away);
    let (text, _) = said(&away, Notice::NotKept(voices)).unwrap();
    assert_eq!(text, "Studio Cans did not confirm that it kept Voices.");
}

#[test]
fn other_models_have_no_page() {
    let mut other = cans(EqPreset::Manual, OLD);
    for model in [Some("WH-1000XM3"), Some("WH-1000XM4C"), None] {
        other.model = model;
        assert!(!has_page(&other));
        assert_eq!(page(&other, state(&Original::default()), false), None);
    }
}
