//! The Sound presets page against a replayed WH-1000XM4: what is sent, when it counts, and the way
//! back. The recordings are `gen.py`'s (derived; their sources are in `docs/sound-presets.md`). A
//! request the recording does not have drops the link, so a page that is still connected sent
//! exactly those.

#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "integration-test helpers outside #[test] functions"
)]

mod rig;

use dc_api::testing::ReplayOptions;
use dc_api::{EqPreset, Repaint};
use dc_app::core::SoundPresets;
use dc_app::route::{Route, SubPage};
use dc_core::{LinkState, Reading};
use rig::{Rig, ThemeMode};

const KEPT: &str = "xm4_mock_sound_preset_derived.txt";
const NOT_KEPT: &str = "xm4_mock_sound_preset_not_kept_derived.txt";

fn noop() -> Repaint {
    std::sync::Arc::new(|| {})
}

/// Lets the worker that reads or writes the copy finish; the rig's time stands still.
fn settle(rig: &mut Rig) {
    for _ in 0..2000 {
        rig.core_mut().tick();
        if !rig.core().sound_preset_file_busy() {
            rig.step();
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    panic!("the copy was never read or written");
}

/// Whether the page has painted `text`, whole or as part of a longer one.
fn says(rig: &Rig, text: &str) -> bool {
    rig.painted_texts().iter().any(|(t, _, _)| t.contains(text))
}

/// The page, opened from the Sound page, at 14:28:01.
fn open_in(dir: &std::path::Path, fixture: &str, theme: ThemeMode) -> Rig {
    let mut rig = Rig::new(fixture, ReplayOptions::default(), theme);
    rig.resize(1140.0, 1000.0, 1.0);
    rig.core_mut()
        .use_sound_presets(SoundPresets::in_data_dir(dir, noop()));
    rig.at("14:28:01");
    let id = rig.device().id;
    rig.go(Route::Sub(id, SubPage::Sound));
    rig.click("Sound presets");
    assert_eq!(rig.route(), Route::Sub(id, SubPage::SoundPresets));
    settle(&mut rig);
    rig
}

fn equalizer(rig: &Rig) -> (EqPreset, [i8; 6]) {
    assert!(
        matches!(rig.device().link, LinkState::Connected { .. }),
        "a request the recording does not have"
    );
    let Reading::Value { value, .. } = &rig.device().equalizer else {
        panic!("no equalizer");
    };
    (value.shown().preset, value.shown().bands)
}

const IN_MANUAL: [i8; 6] = [3, 1, 0, 0, 2, 1];
const VOICES: [i8; 6] = [-3, -1, 0, 0, -1, -3];

/// Chooses Manual and asks for Voices: the question is open at 14:28:02.
fn asked(rig: &mut Rig) {
    assert!(says(
        rig,
        "Custom 1 is in use. The headphones show what is in Manual only while it is in use."
    ));
    assert!(rig.disabled("Store Voices"));
    rig.click("Switch to Manual");
    settle(rig);
    rig.at("14:28:02");
    assert_eq!(equalizer(rig), (EqPreset::Manual, IN_MANUAL));
    rig.click("Store Voices");
    assert!(says(rig, "Replace what is in Manual?"));
}

#[test]
fn a_preset_is_stored_and_the_original_put_back_after_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let mut rig = open_in(dir.path(), KEPT, ThemeMode::Dark);
    asked(&mut rig);
    let sent = rig.written_chunks().len();
    rig.click("Cancel");
    assert!(!says(&rig, "Replace what is in Manual?"));
    assert_eq!(rig.written_chunks().len(), sent, "nothing is sent");

    rig.click("Store Voices");
    rig.click("Replace");
    settle(&mut rig);
    assert!(says(&rig, "Waiting for Studio Cans to confirm Voices…"));
    // Confirmed, and not yet called kept.
    rig.at("14:28:03");
    assert_eq!(equalizer(&rig), (EqPreset::Manual, VOICES));
    assert!(says(&rig, "Checking that Studio Cans kept Voices…"));
    assert!(!says(&rig, "Studio Cans kept Voices."));
    rig.at("14:28:07");
    assert_eq!(equalizer(&rig), (EqPreset::Manual, VOICES));
    assert!(says(&rig, "Studio Cans kept Voices."));
    assert!(says(&rig, "In Manual"));

    // The app was closed and opened again: only the file knows.
    rig.core_mut()
        .use_sound_presets(SoundPresets::in_data_dir(dir.path(), noop()));
    rig.core_mut().tick();
    settle(&mut rig);
    assert!(says(
        &rig,
        "Clear Bass +3 · 400 Hz +1 · 1 kHz 0 · 2.5 kHz 0 · 6.3 kHz +2 · 16 kHz +1. Then Custom 1 is in use again."
    ));
    rig.at("14:28:10");
    rig.click("Put back");
    settle(&mut rig);
    rig.at("14:28:16");
    assert_eq!(equalizer(&rig), (EqPreset::Custom1, [2, 2, 3, 0, -1, 1]));
    assert!(says(
        &rig,
        "The original is back in Manual, and Custom 1 is in use again."
    ));
    assert!(!says(&rig, "Put the original back"));
}

#[test]
fn a_preset_the_headphones_go_back_from_is_said_to_be_not_kept() {
    let dir = tempfile::tempdir().unwrap();
    let mut rig = open_in(dir.path(), NOT_KEPT, ThemeMode::Dark);
    asked(&mut rig);
    rig.click("Replace");
    settle(&mut rig);
    rig.at("14:28:07");
    assert_eq!(equalizer(&rig), (EqPreset::Manual, IN_MANUAL));
    assert!(says(
        &rig,
        "Studio Cans did not confirm that it kept Voices. What Manual has now is shown above."
    ));
    assert!(!says(&rig, "In Manual"));
    assert!(says(&rig, "Put the original back"));
}

// `dcx` and the app share the copy. What `dcx` noted while the page was open counts here too, or
// a preset of ours would be taken for the person's own values.
#[test]
fn a_copy_dcx_wrote_while_the_page_was_open_is_kept() {
    use dc_api::sound_preset::{Original, Originals};
    let dir = tempfile::tempdir().unwrap();
    let mut rig = open_in(dir.path(), KEPT, ThemeMode::Dark);
    asked(&mut rig);
    let (id, own) = (rig.device().id, [1; 6]);
    let mut original = Original::default();
    original.replace(own, IN_MANUAL);
    let copies = Originals::in_data_dir(dir.path());
    copies.save(id, &original).unwrap();
    rig.click("Replace");
    settle(&mut rig);
    let kept = copies.load(id).unwrap().replaced.unwrap();
    assert_eq!(kept.bands, own);
}

#[test]
fn nothing_is_sent_when_the_old_values_cannot_be_kept() {
    let dir = tempfile::tempdir().unwrap();
    // A file where the folder has to be.
    let blocked = dir.path().join("file");
    let mut rig = open_in(&blocked, KEPT, ThemeMode::Dark);
    std::fs::write(&blocked, "").unwrap();
    let sent = rig.written_chunks().len();
    rig.click("Switch to Manual");
    settle(&mut rig);
    assert!(says(
        &rig,
        "What is in Manual could not be saved on this computer, so nothing was changed."
    ));
    rig.advance_ms(500);
    assert_eq!(rig.written_chunks().len(), sent);
}

#[test]
fn an_app_without_a_data_folder_changes_nothing() {
    let mut rig = Rig::new(KEPT, ReplayOptions::default(), ThemeMode::Dark);
    rig.at("14:28:01");
    let id = rig.device().id;
    rig.go(Route::Sub(id, SubPage::SoundPresets));
    assert!(rig.disabled("Switch to Manual"));
}

#[cfg(feature = "snapshots")]
mod pictures {
    use super::*;

    /// The way to a stored preset.
    fn stored(theme: ThemeMode, name: &str) {
        let dir = tempfile::tempdir().unwrap();
        let mut rig = open_in(dir.path(), KEPT, theme);
        rig.snapshot(&format!("sound_presets_other.{name}"));
        asked(&mut rig);
        rig.snapshot(&format!("sound_presets_ask.{name}"));
        rig.click("Replace");
        settle(&mut rig);
        rig.snapshot(&format!("sound_presets_waiting.{name}"));
        rig.at("14:28:07");
        rig.snapshot(&format!("sound_presets_stored.{name}"));
    }

    fn not_kept(theme: ThemeMode, name: &str) {
        let dir = tempfile::tempdir().unwrap();
        let mut rig = open_in(dir.path(), NOT_KEPT, theme);
        asked(&mut rig);
        rig.click("Replace");
        settle(&mut rig);
        rig.at("14:28:07");
        rig.snapshot(&format!("sound_presets_not_kept.{name}"));
    }

    #[test]
    fn stored_light() {
        stored(ThemeMode::Light, "light");
    }

    #[test]
    fn stored_dark() {
        stored(ThemeMode::Dark, "dark");
    }

    #[test]
    fn not_kept_light() {
        not_kept(ThemeMode::Light, "light");
    }

    #[test]
    fn not_kept_dark() {
        not_kept(ThemeMode::Dark, "dark");
    }
}
