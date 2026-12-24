//! The Settings screen. Expected copy and positions come from the mock (`derived-doc:
//! design/mock/index.html:<line>, commit 2428585`), never from the app's own output.

mod rig;

use dc_app::prefs::Appearance;
use dc_app::route::Route;
use dc_app::screens::settings::{
    ALERTS, APPEARANCE, GENERAL, HEAD, LOGIN, PRIVACY, PRIVACY_ROWS, TRAY,
};
use rig::Rig;

#[test]
fn settings_dark_copy() {
    // derived-doc: design/mock/index.html:751, :757-760, commit 2428585 (h1 "Settings"; the Privacy
    // group; the "Check for updates" row left it for the Updates group, `pageSettings`, approved
    // 2026-12-23 by the coordinator, under the owner's delegation), and `fGeneral` (the General rows, approved by the owner 2026-12-05).
    // Painted values and subs are not in the accessibility tree: the consts below and the
    // snapshots cover them; row titles are checked by label.
    let rig = Rig::state("settings.dark");
    assert_eq!(rig.route(), Route::Settings);
    assert_eq!(HEAD, "Settings");
    assert_eq!(PRIVACY, "Privacy");
    let rows: Vec<_> = PRIVACY_ROWS
        .iter()
        .map(|r| (r.title, r.value, r.sub))
        .collect();
    assert_eq!(
        rows,
        vec![("Network", Some("None · works fully offline"), None),]
    );
    // The head, the group title and every row title are on screen.
    // The head is a heading named "Settings"; the gear, a button, has the same name (G34).
    assert_eq!(
        rig.count_with_role(egui::accesskit::Role::Heading, "Settings"),
        1
    );
    assert_eq!(
        rig.count_with_role(egui::accesskit::Role::Button, "Settings"),
        1,
        "the gear"
    );
    assert_eq!(
        rig.count("Settings"),
        2,
        "the head and the gear, and nothing else"
    );
    assert_eq!(rig.count(PRIVACY), 1);
    for r in PRIVACY_ROWS {
        assert_eq!(rig.count(r.title), 1, "{}", r.title);
    }
    // derived-doc: design/mock/check.js, approved 2026-12-23 (its row stands where "Diagnostics log" was,
    // which opened nothing).
    assert_eq!(rig.count("Diagnostics log"), 0);
    assert_eq!(
        rig.count_with_role(egui::accesskit::Role::Button, "Check my device"),
        1
    );
    // The General group is drawn with the Appearance row (mock, approved 2026-12-01,
    // design/mock/index.html:814-817, commit ae45a25), then the tray, open-at-login and alerts
    // rows of feature 2 (G13 closed): each title once, as text.
    assert_eq!(rig.count(GENERAL), 1);
    assert_eq!(rig.count(APPEARANCE), 1);
    for title in [TRAY, LOGIN, ALERTS] {
        assert_eq!(
            rig.count_with_role(egui::accesskit::Role::Label, title),
            1,
            "{title}"
        );
    }
}

#[test]
fn settings_rows_are_not_links() {
    // derived-doc: design/mock/index.html:165, commit 2428585 (only `.row.link` is clickable), :757-760 and
    // G13 (no chevrons: their sub screens are not in the mock).
    let rig = Rig::state("settings.dark");
    for r in PRIVACY_ROWS {
        // A link row is a button; these are plain labels.
        assert_eq!(
            rig.role_of(r.title),
            egui::accesskit::Role::Label,
            "{}",
            r.title
        );
    }
}

#[test]
fn settings_column_is_700_wide_and_starts_under_the_bar() {
    // derived-doc: design/mock/index.html:155-156, commit 2428585 (`.content` padding 22px 28px
    // 48px; `.content-inner` 700 px, centred in the 868 px `.main`), and `.main-bar:not(:empty) +
    // .content { padding-top: 64px }` since the page has the way back Home (the owner, 2026-12-23).
    let rig = Rig::state("settings.dark");
    let (start, end) = rig.screen_probe().expect("the screen was drawn");
    assert_eq!(start.left(), 272.0 + 28.0 + 56.0);
    assert_eq!(start.width(), 700.0);
    assert_eq!(start.top(), 64.0);
    assert!(end.height() > 0.0);
}

#[test]
fn appearance_is_the_first_row_of_general_and_system_is_on() {
    // derived-doc: design/mock/index.html:814-817, commit ae45a25 (General first, Appearance its
    // first row, segments System / Light / Dark, `appearance: "system"` the default).
    let rig = Rig::state("settings.dark");
    assert_eq!(rig.appearance(), Appearance::System);
    let labels: Vec<_> = Appearance::ALL.map(Appearance::label).to_vec();
    assert_eq!(labels, ["System", "Light", "Dark"]);
    for l in &labels {
        assert_eq!(rig.role_of(l), egui::accesskit::Role::RadioButton, "{l}");
    }
    assert_eq!(rig.selected("System"), Some(true));
    assert_eq!(
        (rig.selected("Light"), rig.selected("Dark")),
        (Some(false), Some(false))
    );
    assert_eq!(
        rig.description_of(APPEARANCE).as_deref(),
        Some("Follows your desktop's light or dark style")
    );
    let (general, appearance, privacy) = (
        rig.top_of(GENERAL),
        rig.top_of(APPEARANCE),
        rig.top_of(PRIVACY),
    );
    assert!(general < appearance && appearance < privacy);
}

#[test]
fn choosing_a_value_sets_the_egui_theme_at_once() {
    // derived-doc: design/mock/index.html:816, :1260, :901, commit ae45a25 (each choice applies
    // when clicked; Light and Dark hold whatever the desktop uses, System follows it).
    for os in [Some(egui::Theme::Dark), Some(egui::Theme::Light)] {
        let mut rig = Rig::state("settings.dark");
        rig.set_os_theme(os);
        rig.click("Light");
        assert_eq!(rig.appearance(), Appearance::Light);
        assert_eq!(rig.egui_preference(), egui::ThemePreference::Light);
        assert_eq!(rig.egui_theme(), egui::Theme::Light, "Light, OS {os:?}");
        assert_eq!(rig.selected("Light"), Some(true));
        assert_eq!(
            rig.description_of(APPEARANCE).as_deref(),
            Some("Stays light whatever the desktop uses")
        );
        rig.click("Dark");
        assert_eq!(rig.egui_preference(), egui::ThemePreference::Dark);
        assert_eq!(rig.egui_theme(), egui::Theme::Dark, "Dark, OS {os:?}");
        assert_eq!(
            rig.description_of(APPEARANCE).as_deref(),
            Some("Stays dark whatever the desktop uses")
        );
        rig.click("System");
        assert_eq!(rig.egui_preference(), egui::ThemePreference::System);
        if let Some(os) = os {
            assert_eq!(rig.egui_theme(), os, "System follows the OS");
        }
    }
}

#[test]
fn system_follows_the_desktop_while_it_changes_and_falls_back_to_dark_when_unknown() {
    let mut rig = Rig::state("settings.dark");
    rig.click("Light");
    rig.click("System");
    rig.set_os_theme(Some(egui::Theme::Light));
    assert_eq!(rig.egui_theme(), egui::Theme::Light);
    rig.set_os_theme(Some(egui::Theme::Dark));
    assert_eq!(rig.egui_theme(), egui::Theme::Dark);
    // The desktop does not say: egui's fallback, dark, the app's default theme.
    rig.set_os_theme(None);
    assert_eq!(rig.egui_theme(), egui::Theme::Dark);
    // Light holds against the desktop.
    rig.click("Light");
    rig.set_os_theme(Some(egui::Theme::Dark));
    assert_eq!(rig.egui_theme(), egui::Theme::Light);
}

#[test]
fn the_choice_is_saved_and_the_next_start_reads_it() {
    let dir = tempfile::tempdir().unwrap();
    let mut rig = Rig::state("settings.dark");
    rig.use_prefs_dir(dir.path());
    rig.click("Dark");
    rig.click("Light");
    // Dropping the app writes what is waiting.
    drop(rig);
    let stored = dc_app::prefs::Prefs::load(dir.path());
    assert_eq!(stored.appearance, Appearance::Light);
}

#[cfg(feature = "snapshots")]
mod snapshots {
    use super::*;

    #[test]
    fn settings() {
        let mut results = egui_kittest::SnapshotResults::new();
        for theme in ["dark", "light"] {
            let mut rig = Rig::state(&format!("settings.{theme}"));
            // The desktop of the mock's `settings` scene (feature 2's rows with their switches).
            let _desktop = rig.mock_desktop();
            rig.snapshot(&format!("settings_{theme}"));
            results.extend(rig.take_snapshot_results());
        }
    }

    #[test]
    fn settings_with_an_explicit_choice() {
        // The Light and Dark segments on, against the opposite desktop theme, so the picture is
        // of the choice winning over the desktop.
        let mut results = egui_kittest::SnapshotResults::new();
        for (desktop, choice) in [("dark", "Light"), ("light", "Dark")] {
            let mut rig = Rig::state(&format!("settings.{desktop}"));
            let _desktop = rig.mock_desktop();
            rig.click(choice);
            rig.snapshot(&format!("settings_{}_on_{desktop}", choice.to_lowercase()));
            results.extend(rig.take_snapshot_results());
        }
    }
}

#[test]
fn the_settings_title_is_a_level_1_heading() {
    // derived-doc: design/mock/index.html:751, commit 2428585 (`<h1>Settings</h1>`).
    let rig = Rig::state("settings.dark");
    assert_eq!(
        rig.level_of(egui::accesskit::Role::Heading, "Settings"),
        Some(1)
    );
}
