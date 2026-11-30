//! The Settings screen. Expected copy and positions come from the mock (`derived-doc:
//! design/mock/index.html:<line>, commit 2428585`), never from the app's own output.

mod rig;

use dc_app::route::Route;
use dc_app::screens::settings::{HEAD, PRIVACY, PRIVACY_ROWS};
use rig::Rig;

#[test]
fn settings_dark_copy() {
    // derived-doc: design/mock/index.html:751, :757-760, commit 2428585 (h1 "Settings"; the Privacy
    // group; G13 omits General).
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
        vec![
            ("Network", Some("None · works fully offline"), None),
            ("Check for updates", Some("Off"), None),
            (
                "Diagnostics log",
                None,
                Some("Device addresses and names are never written in full")
            ),
        ]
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
    // G13: the General group is not drawn.
    for omitted in ["General", "Open at login", "Low-battery alerts"] {
        assert!(!rig.has(omitted), "{omitted}");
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
fn settings_column_is_700_wide_and_starts_at_22() {
    // derived-doc: design/mock/index.html:155-156, commit 2428585 (`.content` padding 22px 28px
    // 48px; `.content-inner` 700 px, centred in the 868 px `.main`).
    let rig = Rig::state("settings.dark");
    let (start, end) = rig.screen_probe().expect("the screen was drawn");
    assert_eq!(start.left(), 272.0 + 28.0 + 56.0);
    assert_eq!(start.width(), 700.0);
    assert_eq!(start.top(), 22.0);
    assert!(end.height() > 0.0);
}

#[cfg(feature = "snapshots")]
mod snapshots {
    use super::*;

    #[test]
    fn settings() {
        let mut results = egui_kittest::SnapshotResults::new();
        for theme in ["dark", "light"] {
            let mut rig = Rig::state(&format!("settings.{theme}"));
            rig.snapshot(&format!("settings_{theme}"));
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
