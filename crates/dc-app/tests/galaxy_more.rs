//! The settings of the newer Galaxy Buds on the pages (design/mock/brands/galaxy-more.js). Which rows a model has is checked in
//! `view::galaxy::more`; here, that the window draws them and what a click sends.
//!
//! The Buds3 Pro state is a recorded one with the mock's values (`fixtures/gen_galaxy.py`, which names the source of each byte).

mod rig;

use dc_api::testing::ReplayOptions;
use dc_app::route::SubPage;
use rig::{Rig, Screen, ThemeMode};

fn on(fixture: &str, page: SubPage) -> Rig {
    let mut rig = Rig::new(fixture, ReplayOptions::default(), ThemeMode::Dark);
    rig.at("14:28:02");
    rig.show(Screen::Sub(page));
    rig
}

#[test]
fn the_buds3_pro_pages_have_their_new_groups() {
    for (page, titles) in [
        (
            SubPage::GalaxySound,
            ["Voices and volume", "Voice boost", "Adaptive volume"],
        ),
        (
            SubPage::GalaxyNoise,
            ["Around you", "Listen for sirens", "Voice detection"],
        ),
        (
            SubPage::GalaxyEar,
            [
                "On the earbuds",
                "Pause by the earbuds",
                "Calls in the earbuds when worn",
            ],
        ),
        (
            SubPage::GalaxyAmbient,
            ["People near you", "Conversation boost", "Left volume"],
        ),
        (
            SubPage::GalaxyControls,
            ["Gestures", "Double pinch", "Swipe"],
        ),
    ] {
        let rig = on("galaxy_mock_buds3pro_derived.txt", page);
        for title in titles {
            assert!(rig.has(title), "{page:?}: {title}");
        }
        // a Buds Pro has none of it
        let rig = on("galaxy_mock_base_derived.txt", page);
        assert!(!rig.has(titles[1]), "{page:?}");
    }
    let rig = on("galaxy_mock_buds3pro_derived.txt", SubPage::GalaxyAmbient);
    assert!(!rig.has("Tone"), "this model's set has no tone");
}

// Rule A4: siren detection is a safety feature, so turning it off is asked about. Only a yes sends `DE 00`.
#[test]
fn siren_detection_is_turned_off_after_a_yes() {
    const TITLE: &str = "Stop listening for sirens on Galaxy Buds3 Pro?";
    let mut rig = on("galaxy_mock_write_siren_derived.txt", SubPage::GalaxyNoise);
    let before = rig.written_chunks();
    rig.click("Listen for sirens");
    assert!(rig.has(TITLE));
    assert!(rig.has("Effect Sirens do not bring ambient sound"));
    rig.click("Cancel");
    assert_eq!(rig.written_chunks(), before);
    rig.click("Listen for sirens");
    rig.click("Turn Off");
    rig.at("14:28:05");
    let sent = rig.written_chunks().split_off(before.len());
    assert_eq!(
        sent.first().and_then(|c| c.get(3..5)),
        Some(&[0xDE, 0x00][..]),
        "{sent:x?}"
    );
    let siren = rig
        .drawn_switches()
        .into_iter()
        .find(|s| s.title == "Listen for sirens")
        .unwrap();
    assert!(!siren.on);
}

#[test]
fn a_band_of_the_own_curve_is_sent_when_the_slider_is_let_go() {
    let mut rig = on("galaxy_mock_write_curve_derived.txt", SubPage::GalaxySound);
    assert!(rig.has("Your own curve"));
    assert_eq!(rig.sliders().len(), 10, "nine bands and the balance");
    let end = rig.drag_nth_slider_to_max(0);
    let before = rig.written_chunks();
    rig.release_at(end);
    rig.at("14:28:06");
    let sent = rig.written_chunks().split_off(before.len());
    assert_eq!(sent.first().and_then(|c| c.get(3).copied()), Some(0x89));
    assert!(rig.slider_words().iter().any(|w| w.contains("+10")));
}

#[cfg(feature = "snapshots")]
#[test]
fn the_new_groups_match_their_snapshots() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (name, fixture, page) in [
        ("sound", "buds3pro_curve", SubPage::GalaxySound),
        ("noise", "buds3pro", SubPage::GalaxyNoise),
        ("ear", "buds3pro", SubPage::GalaxyEar),
        ("ambient", "buds3pro", SubPage::GalaxyAmbient),
        ("controls", "buds3pro", SubPage::GalaxyControls),
    ] {
        for (theme, mode) in [("dark", ThemeMode::Dark), ("light", ThemeMode::Light)] {
            let fixture = format!("galaxy_mock_{fixture}_derived.txt");
            let mut rig = Rig::new(&fixture, ReplayOptions::default(), mode);
            rig.at("14:28:02");
            rig.show(Screen::Sub(page));
            if page == SubPage::GalaxyControls {
                rig.scroll(400.0);
            }
            rig.snapshot(&format!("galaxy_more_{name}_{theme}"));
            results.extend(rig.take_snapshot_results());
        }
    }
}

// The Buds3 Pro name no "Other" action, so the note about it is not there.
#[test]
fn the_note_about_other_needs_an_option_called_other() {
    let rig = on("galaxy_mock_buds3pro_derived.txt", SubPage::GalaxyControls);
    let notes = |rig: &Rig| {
        let texts = rig.painted_texts();
        texts.iter().filter(|t| t.0.starts_with("Other is")).count()
    };
    assert_eq!(notes(&rig), 0);
    let rig = on("galaxy_mock_base_derived.txt", SubPage::GalaxyControls);
    assert_eq!(notes(&rig), 1);
}
