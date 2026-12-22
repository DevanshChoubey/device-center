//! Galaxy readings take part in the link's freshness (whole-branch review I2 and M3).
//!
//! A Galaxy page dates its banner by the Galaxy readings it draws, a connected link counts them
//! among its values, and the About page marks a firmware version that is not current. Four
//! cases: live, reconnecting over old values, connected but not read again, and after a shutdown.
//!
//! Provenance: texts are the approved mock's, `design/mock/index.html` at commit ad7aa27, at the
//! line each test names (`derived-doc`): :629 (the Reconnecting banner, "Values below are from
//! 14:29."), :630 (Not connected), :1045 (" · as of 14:29" for a value from a lost link) and
//! :1091 (About). The sessions are the generated fixtures `fixtures/galaxy_mock_*_derived.txt`
//! (`derived-upstream`, BudsLink `galaxyBudsSocket.js` at c7d169b, via `gen_galaxy.py`). The rig's
//! `stale` state drops the link 60 s into the session (14:29:00) and is drawn at 14:32:00. The
//! times in the mixed-drops case are set by this file. Nothing here is output of the code under
//! test.

#![expect(
    clippy::panic,
    reason = "test code: a fixture that is not a Galaxy device, or a link state the case does not \
              set, must stop the test"
)]

mod rig;

use dc_api::DeviceSnapshot;
use dc_app::route::SubPage;
use dc_app::view::device::{LinkView, Scope, drawn_since, link_view, link_view_for};
use dc_core::{Freshness, LinkState, Reading, Timestamp};
use rig::{Painted, Rig, ThemeMode, painted_screen};

/// The five Galaxy sub pages.
const PAGES: [SubPage; 5] = [
    SubPage::GalaxyNoise,
    SubPage::GalaxySound,
    SubPage::GalaxyAmbient,
    SubPage::GalaxyControls,
    SubPage::About,
];

/// The Galaxy sub scopes (About is the shared one).
fn scopes() -> Vec<Scope> {
    PAGES.into_iter().map(Scope::Sub).collect()
}

/// mock :629 over values from the drop at 14:29.
const RECONNECTING_1429: &str = "Reconnecting\u{2026} Values below are from 14:29. Controls come back when Galaxy Buds Pro answers.";

/// What `galaxy_sub::show` paints for `page` of `device`, with the rig's clock.
fn painted(rig: &Rig, device: &DeviceSnapshot, page: SubPage) -> Painted {
    painted_screen(ThemeMode::Dark, |ui, svgs, pal| {
        dc_app::screens::galaxy_sub::show(ui, rig.core(), device, page, svgs, pal);
    })
}

/// The rig's Buds Pro after the link dropped at 14:29 and nothing reconnected it, at 14:32.
fn stale_rig() -> Rig {
    let rig = Rig::state("galaxy-device.dark.stale");
    assert!(
        matches!(rig.device().link, LinkState::Lost { .. }),
        "{:?}",
        rig.device().link
    );
    rig
}

/// The time `hh:mm` on the rig's day, worked out from the rig's 14:32:00.
fn at(rig: &Rig, hh_mm: &str) -> Timestamp {
    let (h, m) = hh_mm.split_once(':').unwrap_or(("0", "0"));
    let minutes = h
        .parse::<i64>()
        .unwrap_or(0)
        .saturating_mul(60)
        .saturating_add(m.parse::<i64>().unwrap_or(0));
    // 14:32 is minute 872 of the day.
    let back = 872_i64.saturating_sub(minutes).saturating_mul(60_000);
    Timestamp::from_millis(rig.now().as_millis().saturating_sub(back))
}

/// `reading`'s value, now from `freshness`. A reading with no value stays as it is; the test
/// checks that the readings it dates have values.
fn set<T>(reading: &mut Reading<T>, freshness: Freshness) -> bool {
    match reading {
        Reading::Value { freshness: f, .. } => {
            *f = freshness;
            true
        }
        Reading::Unsupported { .. } | Reading::Error(_) => false,
    }
}

/// Every Galaxy-only reading of `device`, from `freshness`.
fn set_galaxy(device: &mut DeviceSnapshot, freshness: Freshness) {
    let Some(g) = device.galaxy.as_mut() else {
        panic!("a Galaxy device");
    };
    for w in &mut g.wear {
        set(&mut w.reading, freshness);
    }
    set(&mut g.noise_control, freshness);
    set(&mut g.ambient_level, freshness);
    set(&mut g.anc_level, freshness);
    set(&mut g.noise_cycle, freshness);
    set(&mut g.detect_conversations, freshness);
    set(&mut g.conversation_timeout, freshness);
    set(&mut g.eq, freshness);
    set(&mut g.stereo_balance, freshness);
    set(&mut g.touch_lock, freshness);
    set(&mut g.touch_and_hold, freshness);
    set(&mut g.sidetone, freshness);
    set(&mut g.one_earbud, freshness);
    set(&mut g.outside_double_tap, freshness);
    set(&mut g.ambient_custom, freshness);
    set(&mut g.low_latency, freshness);
}

// ---- Live ----

// A live link over current values: no banner, and nothing on any page says "as of".
#[test]
fn live_pages_have_no_banner_and_no_old_mark() {
    let rig = Rig::state("galaxy-device.dark");
    let device = rig.device().clone();
    assert!(matches!(device.link, LinkState::Connected { .. }));
    for page in PAGES {
        let p = painted(&rig, &device, page);
        assert!(
            !p.texts.iter().any(|t| t.contains("as of")
                || t.starts_with("Reconnecting")
                || t.contains("alues from")),
            "{page:?}: {:?}",
            p.texts
        );
        assert!(!p.has_warn_banner(), "{page:?}");
    }
}

// Each Galaxy scope draws Galaxy readings, so it has a time of its own (I2: it used to be empty).
#[test]
fn every_galaxy_scope_dates_the_readings_it_draws() {
    let rig = Rig::state("galaxy-device.dark");
    let device = rig.device();
    for scope in scopes().into_iter().chain([Scope::Device]) {
        assert!(
            drawn_since(device, scope).is_some(),
            "{scope:?} draws Galaxy values"
        );
    }
}

// A connected link whose only values are Galaxy readings is live: the Galaxy readings are values
// of the link (I2: `value_freshness` held none, so this read "Connected" with no time).
#[test]
fn galaxy_readings_alone_make_a_connected_link_current() {
    let rig = Rig::state("galaxy-device.dark");
    let mut device = rig.device().clone();
    device.battery.clear();
    device.firmware = Reading::Error(dc_core::ReadError::NotReadYet);
    let now = rig.now();
    set_galaxy(&mut device, Freshness::Live { received_at: now });
    assert_eq!(link_view(&device), LinkView::Live { at: now });
    for scope in scopes() {
        if scope == Scope::Sub(SubPage::About) {
            continue;
        }
        assert_eq!(
            link_view_for(&device, scope),
            LinkView::Live { at: now },
            "{scope:?}"
        );
    }
}

// ---- Reconnecting with old values ----

// mock :629, G41: a connection attempt over the values kept from the link that dropped at 14:29
// is the Reconnecting banner on every Galaxy page, as on the Sony pages (`tests/sub.rs`).
#[test]
fn connecting_over_old_galaxy_values_is_the_reconnecting_banner_on_every_page() {
    let rig = stale_rig();
    let mut device = rig.device().clone();
    device.link = LinkState::Connecting;
    for page in PAGES {
        let p = painted(&rig, &device, page);
        assert_eq!(
            p.texts.iter().filter(|t| *t == RECONNECTING_1429).count(),
            1,
            "{page:?}: {:?}",
            p.texts
        );
        assert!(p.has_warn_banner(), "{page:?}");
    }
}

// mock :629: a reconnect over the same values says the same.
#[test]
fn reconnecting_over_old_galaxy_values_is_the_reconnecting_banner_on_every_page() {
    let rig = stale_rig();
    let mut device = rig.device().clone();
    device.link = LinkState::Reconnecting {
        lost_at: at(&rig, "14:29"),
    };
    for page in PAGES {
        let p = painted(&rig, &device, page);
        assert!(p.has(RECONNECTING_1429), "{page:?}: {:?}", p.texts);
        assert!(p.has_warn_banner(), "{page:?}");
    }
}

/// The rig's stale device with its readings from different drops, each page's set at its own
/// time, and readings a page does not draw newer than the ones it does:
///
/// - batteries and firmware 14:00;
/// - Noise: voice detection and one earbud 14:05, the timeout 14:06 (the device page does not
///   draw the timeout);
/// - Sound: equalizer and balance 14:10;
/// - Ambient: custom ambient and sidetone 14:15;
/// - Controls: touch lock and touch and hold 14:20, the cycle and the double tap 14:21 (the
///   device page draws neither);
/// - the device page only: wear, noise control and both levels 14:18.
fn mixed(rig: &Rig) -> DeviceSnapshot {
    let stale = |hh_mm| Freshness::Stale {
        since: at(rig, hh_mm),
    };
    let mut d = rig.device().clone();
    for b in &mut d.battery {
        assert!(set(&mut b.reading, stale("14:00")));
    }
    assert!(set(&mut d.firmware, stale("14:00")));
    let Some(g) = d.galaxy.as_mut() else {
        panic!("a Galaxy device");
    };
    for w in &mut g.wear {
        assert!(set(&mut w.reading, stale("14:18")));
    }
    let dated = [
        set(&mut g.noise_control, stale("14:18")),
        set(&mut g.ambient_level, stale("14:18")),
        set(&mut g.anc_level, stale("14:18")),
        set(&mut g.detect_conversations, stale("14:05")),
        set(&mut g.one_earbud, stale("14:05")),
        set(&mut g.conversation_timeout, stale("14:06")),
        set(&mut g.eq, stale("14:10")),
        set(&mut g.stereo_balance, stale("14:10")),
        set(&mut g.ambient_custom, stale("14:15")),
        set(&mut g.low_latency, stale("14:05")),
        set(&mut g.sidetone, stale("14:15")),
        set(&mut g.touch_lock, stale("14:20")),
        set(&mut g.touch_and_hold, stale("14:20")),
        set(&mut g.noise_cycle, stale("14:21")),
        set(&mut g.outside_double_tap, stale("14:21")),
    ];
    assert!(dated.iter().all(|d| *d), "{dated:?}");
    d
}

/// Each page and the time of the newest value it draws in [`mixed`].
const MIXED: [(SubPage, &str); 5] = [
    (SubPage::GalaxyNoise, "14:06"),
    (SubPage::GalaxySound, "14:10"),
    (SubPage::GalaxyAmbient, "14:15"),
    (SubPage::GalaxyControls, "14:21"),
    (SubPage::About, "14:00"),
];

// derived-doc: design/mock/index.html:629 and docs/m2-mock-gaps.md G40(h), G41, as Sony's
// `a_sub_page_dates_its_banner_by_the_readings_it_draws` (`tests/sub.rs`): the time a banner names
// is the newest of the readings the page draws, never newer.
#[test]
fn a_galaxy_page_dates_its_banner_by_the_readings_it_draws() {
    let rig = stale_rig();
    let base = mixed(&rig);
    for link in [
        LinkState::Connecting,
        LinkState::Reconnecting {
            lost_at: at(&rig, "14:29"),
        },
    ] {
        let mut device = base.clone();
        device.link = link;
        for (page, time) in MIXED {
            let p = painted(&rig, &device, page);
            let want = format!(
                "Reconnecting\u{2026} Values below are from {time}. Controls come back when Galaxy Buds Pro answers."
            );
            assert!(
                p.has(&want),
                "{link:?} {page:?}: want {want:?} in {:?}",
                p.texts
            );
        }
        // The device page draws the wear, the mode and levels and the More rows: 14:20 (touch
        // lock), not the 14:21 of the cycle and the double tap it does not draw.
        let device_from = match link_view_for(&device, Scope::Device) {
            LinkView::Connecting { earlier } => earlier,
            LinkView::Reconnecting { values_from } => Some(values_from),
            other @ (LinkView::Live { .. }
            | LinkView::Snapshot { .. }
            | LinkView::Earlier { .. }
            | LinkView::NoValues
            | LinkView::Busy
            | LinkView::Lost { .. }
            | LinkView::NotResponding { .. }
            | LinkView::NotConnected { .. }) => panic!("{link:?}: {other:?}"),
        };
        assert_eq!(device_from, Some(at(&rig, "14:20")), "{link:?}");
    }
}

// A card and a sidebar row draw the Galaxy mode while the link is not connected
// (`view::galaxy::home::mode_line`, mock :656, :846), the way a Sony card draws its listening
// mode, so the mode dates their line then. On a connected link an old mode is "Not read yet",
// not drawn, and dates nothing.
#[test]
fn a_card_dates_its_line_by_the_galaxy_mode_it_draws() {
    let rig = stale_rig();
    let mut device = mixed(&rig);
    device.link = LinkState::Reconnecting {
        lost_at: at(&rig, "14:29"),
    };
    assert_eq!(
        drawn_since(&device, Scope::Summary),
        Some(at(&rig, "14:18"))
    );
    device.link = LinkState::Connected {
        since: at(&rig, "14:31"),
    };
    assert_eq!(
        drawn_since(&device, Scope::Summary),
        Some(at(&rig, "14:00"))
    );
}

// ---- Connected but not read again ----

// G8: the link is back and nothing is read on it yet. Every value the pages draw is from the
// earlier link, so each page's line is "values from" that link, not "Connected" with no time
// (I2: the Galaxy scopes drew no readings, so this was `NoValues`).
#[test]
fn connected_over_old_galaxy_values_is_values_from_the_earlier_link() {
    let rig = stale_rig();
    let base = mixed(&rig);
    let mut device = base.clone();
    device.link = LinkState::Connected {
        since: at(&rig, "14:31"),
    };
    for (page, time) in MIXED {
        assert_eq!(
            link_view_for(&device, Scope::Sub(page)),
            LinkView::Earlier { at: at(&rig, time) },
            "{page:?}"
        );
    }
    assert_eq!(
        link_view(&device),
        LinkView::Earlier {
            at: at(&rig, "14:20")
        }
    );
}

// G40, A1: the batteries are read again on the new link and the Galaxy settings are not yet. The
// link reads as current, so each page's own values must say they are old: the page knows when
// (`stale_since`), and every drawn value carries "as of 14:29" (mock :1045). About's firmware too
// (M3).
#[test]
fn connected_with_batteries_read_again_marks_every_old_galaxy_value() {
    let rig = stale_rig();
    let mut device = rig.device().clone();
    let since = at(&rig, "14:31");
    device.link = LinkState::Connected { since };
    for b in &mut device.battery {
        assert!(set(&mut b.reading, Freshness::Live { received_at: since }));
    }
    assert!(matches!(link_view(&device), LinkView::Live { .. }));
    for page in PAGES {
        assert_eq!(
            dc_app::view::sub::stale_since(page, &device),
            Some(at(&rig, "14:29")),
            "{page:?} knows its values are from the earlier link"
        );
        let p = painted(&rig, &device, page);
        assert!(
            p.texts.iter().any(|t| t.contains("as of 14:29")),
            "{page:?}: {:?}",
            p.texts
        );
    }
}

// M3, mock :1091 and :1045: the firmware version from an earlier link says when it is from, as
// its own line under the row; a current one says nothing of the kind.
#[test]
fn about_marks_an_old_firmware_version() {
    let rig = stale_rig();
    let mut device = rig.device().clone();
    let since = at(&rig, "14:31");
    device.link = LinkState::Connected { since };
    let p = painted(&rig, &device, SubPage::About);
    assert!(p.has("Firmware"), "{:?}", p.texts);
    assert!(p.has("as of 14:29"), "{:?}", p.texts);
    let live = Rig::state("galaxy-device.dark");
    let p = painted(&live, live.device(), SubPage::About);
    assert!(
        !p.texts.iter().any(|t| t.contains("as of")),
        "{:?}",
        p.texts
    );
}

// ---- Shutdown ----

/// The device as the manager's shutdown leaves it (`AppCore::refresh`): the link not connected,
/// last seen at the shutdown, and every reading made stale then (`DeviceSnapshot::make_stale`).
fn after_shutdown(rig: &Rig) -> DeviceSnapshot {
    let since = at(rig, "14:31");
    let mut device = rig.device().clone();
    device.link = LinkState::NotConnected {
        last_seen: Some(since),
    };
    device.make_stale(since);
    device
}

// mock :630 and :1045: after a shutdown every page says the device is not connected and when its
// values are from, and About's firmware is marked as of then, never shown as a current read (M3).
#[test]
fn after_shutdown_no_galaxy_value_reads_as_current() {
    let rig = Rig::state("galaxy-device.dark");
    let device = after_shutdown(&rig);
    for page in PAGES {
        let p = painted(&rig, &device, page);
        assert!(
            p.texts
                .iter()
                .any(|t| t.starts_with("Not connected.") && t.contains("Values below are from")),
            "{page:?}: {:?}",
            p.texts
        );
        assert!(
            p.texts.iter().any(|t| t.contains("as of 14:31")),
            "{page:?}: {:?}",
            p.texts
        );
    }
    let p = painted(&rig, &device, SubPage::About);
    assert!(p.has("as of 14:31"), "{:?}", p.texts);
}

#[cfg(feature = "snapshots")]
mod snapshots {
    use super::*;

    // M3: About after the link dropped (mock :1091 with :1045's mark), both themes.
    #[test]
    fn about_stale() {
        let mut results = egui_kittest::SnapshotResults::new();
        for theme in ["dark", "light"] {
            let mut rig = Rig::state(&format!("galaxy-about.{theme}.stale"));
            rig.snapshot(&format!("galaxy_about_stale_{theme}"));
            results.extend(rig.take_snapshot_results());
        }
    }
}
