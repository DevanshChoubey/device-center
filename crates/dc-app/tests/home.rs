//! The Home screen on the XM4 session of the rig.
//!
//! Expected copy, sizes and behaviour come from the mock (`derived-doc:
//! design/mock/index.html:<line>, commit 2428585`) and the gap rows of `docs/m2-mock-gaps.md`,
//! never from the app's own output.

mod rig;

use std::sync::Arc;

use dc_api::Repaint;
use dc_api::testing::ReplayOptions;
use dc_app::DcApp;
use dc_app::boot::{Boot, Source};
use dc_app::core::AppCore;
use dc_app::route::Route;
use dc_core::{Clock, Freshness, LinkState, Reading, Timestamp};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use rig::{Rig, ThemeMode};

/// The Studio Cans card as assistive tools name it: the name, "card", and the mode line.
const CARD: &str = "Studio Cans card, Noise Cancelling";

/// The page column: Home is given at most 760 points (`.content-inner.home`,
/// design/mock/index.html:157, derived-doc; decided by the controller on the owner's delegation,
/// 2026-12-01, design/mock/NOTES.md). Other pages keep 700 (:156).
const COLUMN: f32 = 760.0;
/// `.cards gap` (design/mock/index.html:281).
const CARDS_GAP: f32 = 12.0;

#[test]
fn home_dark_lists_the_connected_xm4_and_nothing_to_attend_to() {
    // derived-doc: design/mock/index.html:583-602, commit 2428585 (`pageHome`): h1, the count line, the card with
    // its mode, battery and freshness; the bell has no badge when nothing needs attention
    // (docs/m2-mock-gaps.md G9). The mock's own list has four connected devices; the app lists
    // the XM4 only (plan call 8), so the line reads "1 connected" with no zero part (design/mock
    // index.html `headLine`, commit 49b3c2b, UX review P0-2).
    let rig = Rig::state("home.dark");
    assert_eq!(rig.count("Your devices"), 1);
    assert_eq!(rig.count("1 connected"), 1);
    assert_eq!(rig.count(CARD), 1, "the card of Studio Cans names its mode");
    // The card's small battery and freshness line (design/mock/index.html:298-301, :537, commit 2428585).
    // design/mock/index.html:794 `mini()`, commit 49b3c2b: a lone part is named "Battery".
    assert_eq!(rig.count("Battery 72%"), 1);
    // Two nodes: the sidebar's group title and the card's line.
    assert_eq!(rig.count("Connected"), 2);
    // G9: no group and no badge; the bell's name has no count.
    assert_eq!(rig.count("Needs attention"), 0);
    assert_eq!(rig.bell_name(), "Notifications");
    // The groups with no devices are hidden too.
    assert_eq!(rig.count("Not connected"), 0);
}

#[test]
fn the_page_column_holds_the_head_and_the_card() {
    // derived-doc: design/mock/index.html:156, :281-283, commit 2428585 (`.content-inner.home max-width: 760px`, :157; two
    // equal columns with a 12 px gap: one card is (760 - 12) / 2 wide, at the column's left).
    let rig = Rig::state("home.dark");
    let (given, end) = rig.screen_probe().expect("the shell recorded the screen");
    assert_eq!(given.width(), COLUMN);
    assert!(
        given.contains_rect(end),
        "the content {end:?} lies inside the column {given:?}"
    );
    let head = rig.rect_of("Your devices");
    assert_eq!(head.left(), given.left());
    assert_eq!(head.width(), COLUMN);
    let card = rig.rect_of(CARD);
    assert_eq!(card.left(), given.left());
    assert_eq!(card.width(), (COLUMN - CARDS_GAP) / 2.0);
    // derived-doc: design/mock/index.html:283-290, commit 2428585: 18 px padding and a 1 px border round the 68 px drawing at least.
    assert!(
        card.height() >= 68.0 + 2.0 * (18.0 + 1.0),
        "{:?}",
        card.height()
    );
}

#[test]
fn a_click_on_the_card_opens_the_device() {
    // derived-doc: design/mock/index.html:586, :872-875, commit 2428585 (`data-dev` opens the device page).
    let mut rig = Rig::state("home.dark");
    let id = rig.device().id;
    rig.click(CARD);
    assert_eq!(rig.route(), Route::Device(id));
}

#[test]
fn stale_home_says_the_link_was_lost_and_shows_the_values_as_old() {
    // derived-doc: design/mock/index.html:542, :594 and :786, commit 2428585 (short freshness "Link lost 14:29";
    // the alert; the sidebar's "Link lost at 14:29"). The alert's second line is G16's: no
    // reconnect runs, so only the first sentence.
    let mut rig = Rig::state("home.dark.stale");
    // design/mock/NOTES.md, "Notifications button": the row is behind the bell, not on Home.
    assert_eq!(rig.count("Studio Cans lost connection at 14:29"), 0);
    assert_eq!(rig.count("Needs attention"), 0);
    assert_eq!(rig.bell_name(), "Notifications: 1 needs attention");
    assert_eq!(rig.count("Link lost 14:29"), 1, "the card's freshness line");
    assert!(rig.has("Link lost at 14:29"), "the sidebar's line");
    // derived-doc: design/mock/index.html:589, commit 2428585: the mock keeps the mode on a card whose link was lost; the orange line
    // says the values are from before.
    assert_eq!(rig.count(CARD), 1);
    // design/mock/index.html `linkUp`, commit 49b3c2b (P0-2): a lost link is not connected, so
    // the sidebar draws no empty Connected group and the card has no live line.
    assert_eq!(
        rig.count("Connected"),
        0,
        "no Connected group, no live line"
    );
    assert_eq!(rig.count("Not connected"), 1, "the sidebar's group title");
    // The alert is a link row: it opens the device.
    rig.open_notices();
    assert_eq!(rig.count("Needs attention"), 1, "the popover's title");
    assert_eq!(rig.count("Studio Cans lost connection at 14:29"), 1);
    let id = rig.device().id;
    rig.click("Studio Cans lost connection at 14:29");
    assert_eq!(rig.route(), Route::Device(id));
}

#[test]
fn reconnecting_home_keeps_the_full_mock_line() {
    // derived-doc: design/mock/index.html:543, :594, commit 2428585 ("Reconnecting… · values from 14:29"; the
    // alert's full sub line).
    let mut rig = Rig::state("home.dark.reconnecting");
    assert_eq!(rig.count("Reconnecting… · values from 14:29"), 1);
    rig.open_notices();
    assert!(rig.has("Studio Cans lost connection at 14:29"));
}

#[test]
fn a_low_battery_is_listed_and_counted() {
    // derived-doc: design/mock/index.html:593 and :795, commit 2428585 (the row; the badge counts the rows).
    let mut rig = Rig::state("home.dark.batt-low");
    assert_eq!(
        rig.count("Studio Cans battery is low (12%)"),
        0,
        "not on Home"
    );
    assert_eq!(
        rig.count("Needs attention"),
        0,
        "no group and no badge on Home"
    );
    assert_eq!(rig.count("Battery 12%"), 1);
    // The badge draws the count and the bell's name says it: one row, so 1.
    assert_eq!(rig.bell_name(), "Notifications: 1 needs attention");
    rig.open_notices();
    assert_eq!(rig.count("Needs attention"), 1, "the popover's title");
    assert_eq!(rig.count("Studio Cans battery is low (12%)"), 1);
    let id = rig.device().id;
    rig.click("Studio Cans battery is low (12%)");
    assert_eq!(rig.route(), Route::Device(id));
}

#[test]
fn reconnected_device_shows_nothing_old_as_live() {
    // G8: after a drop and a reopen, before the first reply, the link is up but every value is
    // from the earlier link. The card draws the 72% as old and says where it is from; never "live".
    let mut rig = Rig::with_backoff(
        "xm4_mock_base_derived.txt",
        ReplayOptions {
            disconnect_at_ms: Some(60_000),
            ..ReplayOptions::default()
        },
        Some(vec![1_000]),
        ThemeMode::Dark,
    );
    rig.at("14:29:01");
    rig.show(rig::Screen::Home);
    // The precondition: connected again, the battery not read on this link yet.
    let device = rig.device();
    assert!(
        matches!(device.link, LinkState::Connected { .. }),
        "{:?}",
        device.link
    );
    let battery = &device.battery.first().expect("a battery part").reading;
    assert!(
        matches!(
            battery,
            Reading::Value {
                freshness: Freshness::Stale { .. },
                ..
            }
        ),
        "{battery:?}"
    );
    assert_eq!(
        rig.count("Connected · values from 14:29"),
        1,
        "the card says where its values are from"
    );
    // The one "Connected" left is the sidebar's group title: the card has no plain line.
    assert_eq!(rig.count("Connected"), 1, "no plain, live-looking line");
    assert_eq!(rig.count("Battery 72%"), 1, "the value is still drawn");
    // ... and drawn Old: the card is in the off style and its battery bar is the old colour.
    let now = dc_app::view::time::Now {
        at: rig.now(),
        tz: jiff::tz::TimeZone::UTC,
    };
    let view = dc_app::view::home::home(std::slice::from_ref(rig.device()), &now);
    let card = view.connected.first().expect("the card is in Connected");
    assert!(card.off, "the card is drawn in the off style");
    assert_eq!(card.batteries[0].percent, Some(72));
    assert_eq!(card.batteries[0].level, dc_app::view::device::Level::Old);
    assert_eq!(rig.count("Studio Cans card, Noise Cancelling"), 0);
}

/// An app on a boot that `source` decides; the harness is run once, without waiting for it.
fn app_on(source: impl FnOnce() -> Source + Send + 'static) -> Harness<'static, DcApp> {
    let clock = Clock::fixed(Timestamp::from_millis(1_764_081_120_000));
    let mut harness = Harness::<DcApp>::builder()
        .with_size(egui::vec2(1140.0, 780.0))
        .with_pixels_per_point(1.0)
        .with_theme(egui::Theme::Dark)
        .build_eframe(move |cc| {
            dc_app::theme::fonts::install(&cc.egui_ctx);
            let ctx = cc.egui_ctx.clone();
            let repaint: Repaint = Arc::new(move || ctx.request_repaint());
            let boot = Boot::start(source(), clock.clone(), repaint);
            DcApp::from_core(AppCore::new(boot, clock, jiff::tz::TimeZone::UTC))
        });
    harness.state_mut().core_mut().tick();
    harness.run();
    harness
}

/// An app whose manager cannot start: the boot fails with `error`.
fn failed_boot(error: &'static str) -> Harness<'static, DcApp> {
    let mut harness = app_on(move || Source::Built(Box::new(move || Err(error.to_owned()))));
    for _ in 0..1000 {
        harness.state_mut().core_mut().tick();
        if harness.state().core().boot_error().is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    harness.run();
    harness
}

/// The count line with no manager behind it: a guess, never drawn (G8).
const NO_COUNT: &str = "0 connected · 0 not connected";

#[test]
fn no_count_line_while_the_manager_is_starting() {
    // G8 (docs/m2-mock-gaps.md): "no count line while starting". The boot waits until the test
    // lets it go, so the app is still starting when it is drawn.
    let (release, held) = std::sync::mpsc::channel::<()>();
    let mut harness = app_on(move || {
        Source::Built(Box::new(move || {
            held.recv().ok();
            Err("released".to_owned())
        }))
    });
    assert!(harness.state().core().booting());
    assert_eq!(harness.query_all_by_label("Your devices").count(), 1);
    assert_eq!(harness.query_all_by_label(NO_COUNT).count(), 0);
    drop(release);
    harness.run();
}

#[test]
fn boot_error_banner() {
    // G8 (docs/m2-mock-gaps.md): BlueZ unavailable shows a `.banner.err` with the error text, above
    // the head (design/mock/index.html:242-252, :583-602, commit 2428585).
    let error = "Bluetooth is not available on this computer";
    let harness = failed_boot(error);
    assert_eq!(harness.state().core().boot_error(), Some(error));
    let banner = harness.get_by_label(error).rect();
    let head = harness.get_by_label("Your devices").rect();
    assert!(
        banner.bottom() <= head.top(),
        "the banner {banner:?} is above the head {head:?}"
    );
    // No manager ever listed anything: a count of 0 would be a guess (G8).
    assert_eq!(harness.query_all_by_label(NO_COUNT).count(), 0);
    // No device was listed, so no group is drawn.
    assert_eq!(harness.query_all_by_label("Connected").count(), 0);
    assert_eq!(harness.query_all_by_label("Needs attention").count(), 0);
}

#[test]
fn a_change_the_device_did_not_confirm_is_listed() {
    // derived-doc: design/mock/index.html:595, commit 2428585 ("<name> did not confirm a change",
    // "Still on <mode>"). The write is made on the headphones page (Task 17).
    let mut rig = Rig::state("home.dark.failed");
    assert_eq!(
        rig.count("Studio Cans did not confirm a change"),
        0,
        "not on Home"
    );
    assert_eq!(rig.bell_name(), "Notifications: 1 needs attention");
    rig.open_notices();
    assert_eq!(rig.count("Studio Cans did not confirm a change"), 1);
    // The sub line is painted, not labelled.
    assert!(
        rig.painted_texts()
            .iter()
            .any(|(t, ..)| t == "Still on Noise Cancelling"),
        "the sub line names the mode it is still on, not the one asked for"
    );
    assert_eq!(rig.count("Needs attention"), 1, "the popover's title");
}

#[cfg(feature = "snapshots")]
mod snapshots {
    use super::*;

    /// The Home states of Task 1 that do not need a write, in both themes, against
    /// `tests/snapshots/`.
    #[test]
    fn home_states() {
        let mut results = egui_kittest::SnapshotResults::new();
        for (variant, suffix) in [
            (".stale", "stale"),
            (".reconnecting", "reconnecting"),
            (".batt-low", "batt_low"),
            (".failed", "failed"),
        ] {
            for theme in ["dark", "light"] {
                let mut rig = Rig::state(&format!("home.{theme}{variant}"));
                rig.snapshot(&format!("home_{suffix}_{theme}"));
                results.extend(rig.take_snapshot_results());
            }
        }
    }
}

#[test]
fn the_home_title_is_a_level_1_heading() {
    // derived-doc: design/mock/index.html:598, commit 2428585 (`<h1>Your devices</h1>`).
    let rig = Rig::state("home.dark");
    assert_eq!(
        rig.level_of(egui::accesskit::Role::Heading, "Your devices"),
        Some(1)
    );
}
