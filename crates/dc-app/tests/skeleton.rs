//! The skeleton placeholders (the mock's "Skeleton loading", approved 2026-12-01): where a page
//! draws one, where it never does, the reply deadline and the repaint rule.
//!
//! Provenance for every expected value here: derived-doc, design/mock/index.html at commit
//! c447411 (the line is cited at each test), and the owner's ruling of 2026-12-01 for the
//! deadline (a skeleton only while the link is Connecting, or Connected and younger than the
//! session's reply deadline, `dc_api::REPLY_WAIT`).

mod rig;

use dc_api::DeviceSnapshot;
use dc_core::{LinkState, ReadError, Reading, Timestamp};
use rig::{Painted, Rig, ThemeMode};

/// The Sony fixture's device as it is before any read: not connected, never read.
fn fresh_device(rig: &Rig) -> DeviceSnapshot {
    let old = rig.device();
    let mut d = DeviceSnapshot::not_connected(old.id, old.name.clone(), old.model, old.class);
    // The model's own parts and listening modes, as the manager's snapshot of a known model has.
    d.parts = old.parts;
    d.listening_modes = old.listening_modes;
    d
}

/// Every reading of the device page "not read from the device yet" (a session that has started
/// and has had no answer).
fn awaiting(mut d: DeviceSnapshot) -> DeviceSnapshot {
    d.listening = Reading::Error(ReadError::NotReadYet);
    d.equalizer = Reading::Error(ReadError::NotReadYet);
    d.dsee = Reading::Error(ReadError::NotReadYet);
    d.speak_to_chat = Reading::Error(ReadError::NotReadYet);
    d.auto_power_off = Reading::Error(ReadError::NotReadYet);
    d.firmware = Reading::Error(ReadError::NotReadYet);
    d
}

/// The device page, drawn on a bare context at the rig's time.
fn page(rig: &Rig, device: &DeviceSnapshot) -> Painted {
    rig::painted_screen(ThemeMode::Dark, |ui, svgs, pal| {
        dc_app::screens::headphones::show(ui, rig.core(), device, svgs, pal);
    })
}

fn connected_for(rig: &Rig, device: DeviceSnapshot, millis: i64) -> DeviceSnapshot {
    let now = rig.core().now().0.as_millis();
    let mut d = awaiting(device);
    d.link = LinkState::Connected {
        since: Timestamp::from_millis(now.saturating_sub(millis)),
    };
    d
}

// derived-doc: design/mock/index.html:772-781 (`pageHeadphones` while `reading(d)`). The
// Connecting page: the batteries, the listening mode strip and the More rows are skeletons, the
// banner says "Connecting…", and the footnote says changes are off until the headphones answer.
#[test]
fn a_connecting_sony_page_draws_skeletons_banner_and_footnote() {
    let rig = Rig::state("headphones.dark.stale");
    let mut device = fresh_device(&rig);
    device.link = LinkState::Connecting;
    let painted = page(&rig, &device);
    assert!(
        painted.skeletons >= 6,
        "hero, strip and rows: {} {:?} {:?}",
        painted.skeletons,
        painted.texts,
        painted.labels
    );
    for want in [
        "Headphones battery: not read yet",
        "Listening mode: not read yet",
    ] {
        assert!(
            painted.labels.iter().any(|l| l == want),
            "{want:?} in {:?}",
            painted.labels
        );
    }
    assert!(
        painted
            .labels
            .iter()
            .filter(|l| *l == "Not read yet")
            .count()
            >= 3,
        "{:?}",
        painted.labels
    );
    assert!(painted.has("Connecting… Battery and settings appear when the headphones answer."));
    assert!(painted.has("Changes are off until the headphones answer."));
    assert!(
        !painted.has("Equalizer: Off") && !painted.texts.iter().any(|t| t.contains("Equalizer")),
        "no guessed value: {:?}",
        painted.texts
    );
}

// The same page asks for another frame: the sweep is moving.
#[test]
fn a_page_with_a_skeleton_asks_for_the_next_frame() {
    let rig = Rig::state("headphones.dark.stale");
    let mut device = fresh_device(&rig);
    device.link = LinkState::Connecting;
    assert!(page(&rig, &device).repaint_requested);
}

// Owner's rule, 2026-12-01: no frames are requested when nothing on the page is a skeleton.
#[test]
fn a_page_with_no_skeleton_requests_no_repaint() {
    let rig = Rig::state("headphones.dark");
    let painted = page(&rig, &rig.device().clone());
    assert_eq!(painted.skeletons, 0);
    assert!(!painted.repaint_requested);
}

// derived-doc: design/mock/index.html:772 (`reading(d)`) and the owner's deadline ruling: on a
// live link a read that has had no answer is a skeleton for the first reply deadline, and is
// the static "Not read yet" text after it.
#[test]
fn a_connected_link_shows_skeletons_only_until_the_reply_deadline() {
    let rig = Rig::state("headphones.dark");
    let young = connected_for(&rig, fresh_device(&rig), 4_000);
    let painted = page(&rig, &young);
    assert!(painted.skeletons > 0, "at +4 s: {:?}", painted.texts);

    let old = connected_for(&rig, fresh_device(&rig), 6_000);
    let painted = page(&rig, &old);
    assert_eq!(painted.skeletons, 0, "at +6 s: {:?}", painted.texts);
    assert!(!painted.repaint_requested);
    assert!(
        painted
            .texts
            .iter()
            .any(|t| t.contains("not read from the device yet")),
        "the static words: {:?}",
        painted.texts
    );
}

// derived-doc: design/mock/NOTES.md "Skeleton loading": a stale value, an unsupported feature,
// an error, a busy control channel and a disconnected device never read are never a skeleton.
#[test]
fn what_is_not_in_flight_is_never_a_skeleton() {
    let rig = Rig::state("headphones.dark.stale");
    // Stale values.
    assert_eq!(page(&rig, rig.device()).skeletons, 0, "stale");
    // A device never read, not connected.
    let never = fresh_device(&rig);
    let painted = page(&rig, &never);
    assert_eq!(painted.skeletons, 0, "never read: {:?}", painted.texts);
    assert!(!painted.repaint_requested);
    // A link that dropped, and one that is coming back over old values.
    for link in [
        LinkState::Lost {
            at: Timestamp::from_millis(0),
        },
        LinkState::Reconnecting {
            lost_at: Timestamp::from_millis(0),
        },
    ] {
        let mut d = awaiting(fresh_device(&rig));
        d.link = link;
        assert_eq!(page(&rig, &d).skeletons, 0);
    }
    // Errors other than "not read yet", on a young live link.
    for error in [
        ReadError::NoReply,
        ReadError::LinkDropped,
        ReadError::ControlChannelBusy,
        ReadError::NotReported,
        ReadError::ModelNotRecognised,
        ReadError::FeatureNotOnModel,
    ] {
        let mut d = connected_for(&rig, fresh_device(&rig), 1_000);
        d.listening = Reading::Error(error.clone());
        d.equalizer = Reading::Error(error.clone());
        d.dsee = Reading::Error(error.clone());
        d.speak_to_chat = Reading::Error(error.clone());
        d.auto_power_off = Reading::Error(error.clone());
        d.firmware = Reading::Error(error.clone());
        d.battery.clear();
        let painted = page(&rig, &d);
        // Only the batteries (no reading at all) may be in flight.
        assert!(
            painted.skeletons <= 3,
            "{error:?}: {} skeletons in {:?}",
            painted.skeletons,
            painted.labels
        );
        assert!(
            !painted
                .labels
                .iter()
                .any(|l| l == "Listening mode: not read yet"),
            "{error:?}"
        );
    }
}

fn galaxy_page(rig: &Rig, device: &DeviceSnapshot) -> Painted {
    rig::painted_screen(ThemeMode::Dark, |ui, svgs, pal| {
        dc_app::screens::galaxy::show(ui, rig.core(), device, svgs, pal);
    })
}

// derived-doc: design/mock/index.html:1117-1123 (c447411). The Galaxy Connecting page is a
// skeleton page while the first read is in flight, and the old static Connecting page (banner,
// About, Forget) once the link is older than the reply deadline.
#[test]
fn the_galaxy_connecting_page_is_a_skeleton_page_only_until_the_deadline() {
    let rig = Rig::state("galaxy-device.dark.connecting");
    let mut device = rig.device().clone();
    let now = rig.core().now().0.as_millis();
    device.link = LinkState::Connected {
        since: Timestamp::from_millis(now.saturating_sub(4_000)),
    };
    let young = galaxy_page(&rig, &device);
    assert!(
        young.skeletons >= 9,
        "{}: {:?}",
        young.skeletons,
        young.texts
    );
    assert!(young.repaint_requested);
    for want in ["Left earbud", "Right earbud", "Noise Control", "Firmware"] {
        assert!(young.has(want), "{want}");
    }

    device.link = LinkState::Connected {
        since: Timestamp::from_millis(now.saturating_sub(6_000)),
    };
    // While the session still waits for a first reading it stays a skeleton (rule A1).
    device.awaiting_first_read = true;
    assert!(galaxy_page(&rig, &device).skeletons >= 9);
    device.awaiting_first_read = false;
    let old = galaxy_page(&rig, &device);
    assert_eq!(old.skeletons, 0, "{:?}", old.texts);
    assert!(!old.repaint_requested);
    assert!(!old.has("Left earbud"));
}

fn now_of(rig: &Rig) -> dc_app::view::time::Now {
    let (at, tz) = rig.core().now();
    dc_app::view::time::Now { at, tz }
}

// derived-doc: design/mock/index.html:717 (the card's mode line and mini batteries are blocks
// while `reading(d)`) and :915 (the sidebar's ring and charge), c447411. Only while the first
// read is in flight: a stale device, a never-read one (owner, 2026-12-01) and a link past the
// reply deadline keep their static card and row.
#[test]
fn the_home_card_and_the_sidebar_row_are_blocks_only_while_the_first_read_is_in_flight() {
    let rig = Rig::state("galaxy-home.dark.connecting");
    let now = now_of(&rig);
    let devices = rig.core().devices().to_vec();
    let home = dc_app::view::home::home(&devices, &now);
    assert!(
        home.connected.iter().all(|c| c.loading),
        "{:?}",
        home.connected
    );
    let nav = dc_app::view::nav::nav(&devices, &now);
    assert!(
        nav.connected
            .iter()
            .all(|n| matches!(n.sub, dc_app::view::nav::NavSub::Reading { .. }))
    );

    // The same device with its link past the deadline: static.
    let mut late = devices.clone();
    for d in &mut late {
        d.link = LinkState::Connected {
            since: Timestamp::from_millis(now.at.as_millis().saturating_sub(6_000)),
        };
        // the session has stopped waiting too
        d.awaiting_first_read = false;
    }
    let home = dc_app::view::home::home(&late, &now);
    assert!(home.connected.iter().all(|c| !c.loading));
    let nav = dc_app::view::nav::nav(&late, &now);
    assert!(
        nav.connected
            .iter()
            .all(|n| !matches!(n.sub, dc_app::view::nav::NavSub::Reading { .. }))
    );

    // Never read, not connected: no blocks, and no bars on the card.
    let mut never = devices;
    for d in &mut never {
        d.link = LinkState::NotConnected { last_seen: None };
    }
    let home = dc_app::view::home::home(&never, &now);
    assert!(
        home.not_connected
            .iter()
            .all(|c| !c.loading && c.batteries.is_empty())
    );
}

// The sidebar row of a device being read draws the ring placeholder, and says so.
#[test]
fn the_sidebar_row_of_a_device_being_read_says_its_battery_is_not_read_yet() {
    let rig = Rig::state("galaxy-home.dark.connecting");
    assert!(rig.has("Galaxy Buds Pro, Battery: not read yet · Connecting…"));
}

// Owner's rule, 2026-12-01 (and the mock's `prefers-reduced-motion` rule): with motion off the
// placeholder is drawn still and asks for no frames.
#[test]
fn reduced_motion_draws_still_blocks_and_requests_no_repaint() {
    let rig = Rig::state("headphones.dark.stale");
    let mut device = fresh_device(&rig);
    device.link = LinkState::Connecting;
    let painted = rig::painted_screen(ThemeMode::Dark, |ui, svgs, pal| {
        ui.ctx().global_style_mut(|s| s.animation_time = 0.0);
        dc_app::screens::headphones::show(ui, rig.core(), &device, svgs, pal);
    });
    assert!(painted.skeletons > 0);
    assert!(!painted.repaint_requested);
}

/// The skeletons' sweep position is a function of the clock alone: two frames of the same time
/// are the same picture however many frames ran before (the mock's `#skt` hash).
#[cfg(feature = "snapshots")]
mod snapshots {
    use super::*;

    /// Extra frames before the snapshot: one frame is 0.25 s of the frame clock, a fraction of
    /// the sweep's 1.7 s cycle.
    const EXTRA_FRAMES: [usize; 4] = [0, 1, 2, 3];

    #[test]
    fn the_skeleton_snapshot_does_not_depend_on_the_frame_count() {
        let mut results = egui_kittest::SnapshotResults::new();
        for theme in ["dark", "light"] {
            for extra in EXTRA_FRAMES {
                let mut rig = Rig::state(&format!("galaxy-device.{theme}.connecting"));
                for _ in 0..extra {
                    rig.step();
                }
                rig.snapshot(&format!("galaxy_device_connecting_{theme}"));
                results.extend(rig.take_snapshot_results());
            }
        }
    }

    // The Sony Connecting page (design/mock/index.html:772-781, c447411): no earlier values.
    #[test]
    fn the_sony_connecting_page() {
        let rig = Rig::state("headphones.dark.stale");
        let mut device = fresh_device(&rig);
        device.link = LinkState::Connecting;
        rig::snapshot_screen("connecting_first_headphones", 1000.0, |ui, svgs, pal| {
            dc_app::testing::freeze_skeleton(ui.ctx(), rig::SNAPSHOT_SKELETON_SECONDS);
            dc_app::screens::headphones::show(ui, rig.core(), &device, svgs, pal);
        });
    }
}

// derived-doc: design/mock/NOTES.md "Skeleton loading" (Where it deliberately does NOT appear:
// Unsupported) and the review of PR #115: a Galaxy that cannot be read keeps its note on the Home
// card, the sidebar row and the device page, whether its link is Connecting or Connected and
// younger than the reply deadline. It was a model with no session (`SettingsSupport::NotSupported`);
// every Galaxy model has one now, so the device that cannot be read is one whose control channel
// another app holds (`galaxy-home.dark.busy`, design/mock/index.html:981).
#[test]
fn a_busy_galaxy_is_never_a_skeleton_on_home_the_sidebar_or_its_page() {
    let rig = Rig::state("galaxy-home.dark.busy");
    let now = now_of(&rig);
    let base = rig.core().devices().to_vec();
    let links = [
        LinkState::Connecting,
        LinkState::Connected {
            since: Timestamp::from_millis(now.at.as_millis().saturating_sub(1_000)),
        },
    ];
    for link in links {
        let mut devices = base.clone();
        for d in &mut devices {
            d.link = link;
        }
        let home = dc_app::view::home::home(&devices, &now);
        assert!(
            home.connected.iter().all(|c| !c.loading),
            "{link:?}: {:?}",
            home.connected
        );
        let nav = dc_app::view::nav::nav(&devices, &now);
        assert!(
            nav.connected
                .iter()
                .all(|n| !matches!(n.sub, dc_app::view::nav::NavSub::Reading { .. })),
            "{link:?}"
        );
        for d in &devices {
            let page = galaxy_page(&rig, d);
            assert_eq!(page.skeletons, 0, "{link:?}: {:?}", page.texts);
        }
    }
}

// derived-doc: design/mock/index.html:1117-1123 (c447411) with the review of PR #115: only a
// battery part no reading answered yet is a block; a part that already has a typed answer keeps
// its words.
#[test]
fn the_galaxy_hero_blocks_only_the_parts_still_in_flight() {
    let rig = Rig::state("galaxy-device.dark.connecting");
    let mut device = rig.device().clone();
    let now = now_of(&rig);
    device.link = LinkState::Connecting;
    let all =
        dc_app::view::galaxy::page::page(&device, &dc_app::writes::Writes::default(), &now, None)
            .map(|p| p.hero.batteries_loading);
    assert!(
        all.as_ref()
            .is_some_and(|v| !v.is_empty() && v.iter().all(|b| *b)),
        "{all:?}"
    );
    if let Some(first) = device.battery.first_mut() {
        first.reading = Reading::Error(ReadError::NotReported);
    }
    let some =
        dc_app::view::galaxy::page::page(&device, &dc_app::writes::Writes::default(), &now, None)
            .map(|p| p.hero.batteries_loading);
    assert_eq!(
        some.as_ref().map(|v| v.iter().filter(|b| **b).count()),
        all.as_ref().map(|v| v.len().saturating_sub(1)),
        "{some:?}"
    );
}
