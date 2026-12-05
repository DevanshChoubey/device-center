//! The Galaxy Buds Pro on Home. Moved unchanged from `tests/galaxy.rs` by Galaxy Task 3 so the
//! device pages (Task 4) and Home (Task 5) have a test file each.
//!
//! The session is `fixtures/galaxy_buds_pro_init_derived.txt`, a copy of
//! `crates/dc-api/tests/fixtures/buds_pro_init_derived.txt` (derived-upstream, galaxyBudsSocket.js,
//! c7d169b). Every expectation is our rules A1 and A10, not output of the app.

mod rig;

use dc_api::testing::ReplayOptions;
use rig::{Rig, Screen, ThemeMode};

fn galaxy() -> Rig {
    let mut rig = Rig::new(
        "galaxy_buds_pro_init_derived.txt",
        ReplayOptions::default(),
        ThemeMode::Dark,
    );
    rig.at("14:28:02");
    rig
}

// design/mock/index.html:656, commit ad7aa27: the card draws the mode label; our rule A1: a
// reason written for another place is not shown as a fact about the device.
#[test]
fn home_card_says_the_galaxy_mode() {
    let mut rig = galaxy();
    rig.show(Screen::Home);
    assert!(rig.has("Pocket Buds"), "the device is listed");
    assert!(!rig.has("not available on"), "no Sony reason on the card");
    // The fixture reads the noise control as Noise Cancelling (the session's first mode byte).
    assert!(rig.has("Pocket Buds card, Noise Cancelling"));
}

// ---- Galaxy Task 5: Galaxy on Home and in the sidebar ----
//
// Provenance: every text is the approved mock's, `design/mock/index.html` at commit ad7aa27, at
// the line each test names (`derived-doc`). The sessions are the generated fixtures behind the
// `galaxy-home.*` state ids (`fixtures/gen_galaxy.py`, derived-upstream). Nothing here is output
// of the code under test.

use dc_api::GalaxyEq;
use dc_app::view::home::{Alert, AlertKind, AlertSub, HomeView, home};
use dc_app::view::nav::{Nav, nav};
use dc_app::view::time::Now;
use dc_core::{Reading, WriteState};

fn now_of(rig: &Rig) -> Now {
    Now {
        at: rig.now(),
        tz: jiff::tz::TimeZone::UTC,
    }
}

fn home_of(id: &str) -> (HomeView, Nav, Rig) {
    let rig = Rig::state(id);
    let now = now_of(&rig);
    let devices = rig.core().devices();
    (home(devices, &now), nav(devices, &now), rig)
}

fn texts(alerts: &[Alert]) -> Vec<(String, Option<String>)> {
    alerts
        .iter()
        .map(|a| (a.title.clone(), a.sub.text().map(str::to_owned)))
        .collect()
}

fn card_line(id: &str) -> String {
    let (h, _, _) = home_of(id);
    h.connected
        .iter()
        .chain(&h.not_connected)
        .next()
        .map_or_else(String::new, |c| c.mode_line.clone())
}

fn nav_text(id: &str) -> String {
    let (_, n, _) = home_of(id);
    n.connected
        .iter()
        .chain(&n.not_connected)
        .next()
        .map_or_else(String::new, |i| i.sub.text())
}

// mock :863 (homeAlertCount) and :993 (the low-bud row)
#[test]
fn low_bud_alert_at_12() {
    let (base, base_nav, _) = home_of("galaxy-home.dark");
    assert!(base.alerts.is_empty(), "{:?}", texts(&base.alerts));
    let (h, n, _) = home_of("galaxy-home.dark.low-bud");
    assert_eq!(
        texts(&h.alerts),
        vec![(
            "Galaxy Buds Pro left earbud battery is low (12%)".to_owned(),
            Some("Reported by the earbuds".to_owned())
        )]
    );
    assert_eq!(h.alerts[0].kind, AlertKind::BatteryLow);
    assert_eq!(n.badge, base_nav.badge + 1);
}

// spec §3: a case that does not report is never an alert (mock :996 is the Sony example only)
#[test]
fn case_not_reported_is_no_alert() {
    let mut rig = Rig::new(
        "galaxy_mock_case_nr_derived.txt",
        dc_api::testing::ReplayOptions::default(),
        ThemeMode::Dark,
    );
    rig.at("14:32:00");
    let now = now_of(&rig);
    let h = home(rig.core().devices(), &now);
    assert!(h.alerts.is_empty(), "{:?}", texts(&h.alerts));
    assert_eq!(nav(rig.core().devices(), &now).badge, 0);
}

// mock :981 and :990
#[test]
fn busy_alert_and_nav_note() {
    let (h, n, _) = home_of("galaxy-home.dark.busy");
    assert_eq!(
        texts(&h.alerts),
        vec![(
            "Galaxy Buds Pro is in use by another app".to_owned(),
            Some("Device Center keeps trying".to_owned())
        )]
    );
    assert_eq!(n.badge, 1);
    assert_eq!(
        n.connected[0].sub.text(),
        "\u{2014} \u{b7} Control channel in use"
    );
    // mock :990 draws it with `I.warn` in `var(--red)`, not the lost link's orange `I.link`
    // (Task 14 mismatch 9).
    assert_eq!(h.alerts[0].kind, AlertKind::ChannelBusy);
}

// mock :991, :1247 (`FX()`, New features, approved 2026-12-05): the stale row and the
// reconnecting row
#[test]
fn stale_and_reconnecting_alerts() {
    let (h, _, _) = home_of("galaxy-home.dark.stale");
    assert_eq!(
        texts(&h.alerts),
        vec![(
            "Galaxy Buds Pro lost connection at 14:29".to_owned(),
            Some("Values are from before then.".to_owned())
        )]
    );
}

// mock :662 (`${GN[field]}: still ${gval}`), with the written value never shown (A5)
#[test]
fn failed_row_reads_setting_still_value() {
    // The screens that make the write are Task 6's; the state they leave is built by hand: the
    // base session (equalizer Dynamic, mock :519) with a change to Bass boost that was not
    // confirmed.
    let rig = Rig::state("galaxy-home.dark");
    let now = now_of(&rig);
    let mut device = rig.device().clone();
    let g = device.galaxy.as_mut().expect("galaxy");
    let Reading::Value { value, .. } = &mut g.eq else {
        panic!("the base session reads the equalizer");
    };
    *value = WriteState::NotConfirmed {
        requested: GalaxyEq::BassBoost,
        last_confirmed: GalaxyEq::Dynamic,
    };
    let h = home(std::slice::from_ref(&device), &now);
    assert_eq!(
        texts(&h.alerts),
        vec![(
            "Galaxy Buds Pro did not confirm a change".to_owned(),
            Some("equalizer: still Dynamic".to_owned())
        )]
    );
    assert_eq!(h.alerts[0].kind, AlertKind::NotConfirmed);
    assert!(matches!(h.alerts[0].sub, AlertSub::Text(_)));
}

// mock :974
#[test]
fn unrec_nav_note_says_unrecognised_mode() {
    assert_eq!(card_line("galaxy-home.dark.unrec"), "Unrecognised mode");
    assert_eq!(
        // mock :518: the lowest of 64, 61 and 82 is the right earbud's 61
        nav_text("galaxy-home.dark.unrec"),
        "61% \u{b7} Unrecognised mode"
    );
}

// mock :975
#[test]
fn noreply2_nav_note() {
    assert_eq!(
        card_line("galaxy-home.dark.noreply2"),
        "Noise control: no answer"
    );
    assert!(nav_text("galaxy-home.dark.noreply2").ends_with("Noise control: no answer"));
}

// the existing Sony expectations hold: the Studio Cans fixture's low battery row
#[test]
fn xm4_alerts_unchanged() {
    let rig = Rig::state("home.dark.batt-low");
    let now = now_of(&rig);
    let h = home(rig.core().devices(), &now);
    assert_eq!(h.alerts[0].title, "Studio Cans battery is low (12%)");
    // mock :593: "Reported live at <time>"; the time is the fixture's, not asserted here.
    assert!(
        h.alerts[0]
            .sub
            .text()
            .is_some_and(|t| t.starts_with("Reported live at "))
    );
    assert_eq!(h.alerts.len(), 1);
}

// mock :656 and :846 (the card and the sidebar say the same), :974-983
#[test]
fn card_mode_line() {
    assert_eq!(card_line("galaxy-home.dark"), "Noise Cancelling");
    assert_eq!(card_line("galaxy-home.dark.busy"), "Control channel in use");
    assert_eq!(card_line("galaxy-home.dark.unrec"), "Unrecognised mode");
    assert_eq!(card_line("galaxy-home.dark.unported"), "Not supported yet");
    assert_eq!(
        card_line("galaxy-home.dark.connecting"),
        "Connecting\u{2026}"
    );
    // `unread` cannot be built from a replay yet (interface request pending): the snapshot is
    // given the link by hand.
    let mut rig = Rig::state_before_ui("galaxy-home.dark.unread");
    let _ = &mut rig;
    let mut device = rig.device().clone();
    device.link = dc_core::LinkState::NotConnected { last_seen: None };
    let now = now_of(&rig);
    let h = home(std::slice::from_ref(&device), &now);
    assert_eq!(h.not_connected[0].mode_line, "Not read yet");
    let n = nav(std::slice::from_ref(&device), &now);
    assert_eq!(
        n.not_connected[0].sub.text(),
        "Not connected \u{b7} not read yet"
    );
}

// mock :656: a battery with no value says why (:980-983's part note), never 0
#[test]
fn card_batteries_use_the_part_note() {
    let (h, _, _) = home_of("galaxy-home.dark.busy");
    let b = &h.connected[0].batteries;
    // derived-doc: design/mock/index.html (NOTES "Unknown parts", commit 6047e05): the unknown
    // case is left out of a card, so two of the three parts remain.
    assert_eq!(b.len(), 2);
    assert!(b.iter().all(|p| p.percent.is_none()));
    assert!(b.iter().all(|p| p.note.as_deref() == Some("not read")));
    let (h, _, _) = home_of("galaxy-home.dark.unported");
    assert!(
        h.connected[0]
            .batteries
            .iter()
            .all(|p| p.note.as_deref() == Some("not ported yet"))
    );
}

// mock :654, :849: a state that replaces the settings is "unsupported", not off: a device whose
// link is up stays under Connected and its card is not dimmed. The "connecting" state is a link
// that is up with nothing read yet (`LinkState::Connected`, `LinkView::NoValues`; NOTES "Sidebar
// groups": NoValues and Syncing are Connected). A device whose link is down and being
// re-established is `LinkState::Connecting`, listed under Not connected (`linkUp`, :815).
// The head line has no zero part (`headLine`, commit 49b3c2b).
#[test]
fn busy_connecting_and_unported_stay_in_connected_and_undimmed() {
    for id in [
        "galaxy-home.dark.busy",
        "galaxy-home.dark.connecting",
        "galaxy-home.dark.unported",
    ] {
        let (h, n, _) = home_of(id);
        assert_eq!(h.connected.len(), 1, "{id}");
        assert!(!h.connected[0].off, "{id}");
        assert_eq!(h.head, "1 connected", "{id}");
        assert_eq!(n.connected.len(), 1, "{id}");
        assert!(!n.connected[0].dim, "{id}");
    }
}

// mock :656: the card's short freshness line of each state (:980-983)
#[test]
fn card_freshness_is_the_states_short_line() {
    let fresh = |id| home_of(id).0.connected[0].fresh.text.clone();
    assert_eq!(fresh("galaxy-home.dark.busy"), "Controls in use elsewhere");
    assert_eq!(fresh("galaxy-home.dark.unported"), "Not ported yet");
    assert_eq!(fresh("galaxy-home.dark.connecting"), "Connecting\u{2026}");
}

// the Sony v2 card keeps today's empty line (no mock for its mode)
#[test]
fn sony_v2_card_line_unchanged() {
    let mut rig = Rig::new(
        "sony_v2_xm5_init_derived.txt",
        dc_api::testing::ReplayOptions::default(),
        ThemeMode::Dark,
    );
    rig.at("14:28:02");
    let now = now_of(&rig);
    let h = home(rig.core().devices(), &now);
    assert_eq!(h.connected[0].mode_line, "");
}

#[cfg(feature = "snapshots")]
mod snapshots {
    use super::*;

    /// `galaxy-home.*`, against `tests/snapshots/galaxy_home_<variant>_<theme>.png`. The default
    /// is `default`; `failed` is a mode write that never confirms, made on the device page and
    /// drawn back on the list; `unread` waits for the pending interface request (`Rig::state` panics).
    #[test]
    fn galaxy_home_states() {
        let mut results = egui_kittest::SnapshotResults::new();
        for (variant, suffix) in [
            ("", "default"),
            (".busy", "busy"),
            (".stale", "stale"),
            (".low-bud", "low_bud"),
            (".unrec", "unrec"),
            (".noreply2", "noreply2"),
            (".unported", "unported"),
            (".connecting", "connecting"),
            (".failed", "failed"),
        ] {
            for theme in ["dark", "light"] {
                let mut rig = Rig::state(&format!("galaxy-home.{theme}{variant}"));
                rig.snapshot(&format!("galaxy_home_{suffix}_{theme}"));
                results.extend(rig.take_snapshot_results());
            }
        }
    }
}
