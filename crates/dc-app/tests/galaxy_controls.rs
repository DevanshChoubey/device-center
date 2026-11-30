//! The Galaxy Controls & Gestures page (Galaxy Task 8).
//!
//! Provenance: texts are the approved mock's, `design/mock/index.html` at commit ad7aa27, at the
//! line each test names (`derived-doc`); the sessions are the generated fixtures
//! `fixtures/galaxy_mock_*_derived.txt` (`derived-upstream`, BudsLink `galaxyBudsSocket.js`
//! c7d169b, via `gen_galaxy.py`). Nothing here is output of the code under test.
mod rig;

use dc_api::testing::ReplayOptions;
use dc_api::{
    ApiError, CycleSet, DeviceSnapshot, GalaxySetting, NoiseCycle, Setting, TouchAction, TouchHold,
};
use dc_app::view::galaxy::controls::{CYCLE_NOTE, CycleBody, TOUCH_NOTE, TouchBody, page};
use dc_app::view::galaxy::{CYCLE_REFUSED, CycleMode, Side, WriteLine};
use dc_app::writes::Writes;
use dc_core::{Freshness, Reading, Timestamp, WriteState};
use rig::{Rig, Screen, ThemeMode};

fn device(fixture: &str) -> DeviceSnapshot {
    device_at(fixture, "14:28:02")
}

fn device_at(fixture: &str, time: &str) -> DeviceSnapshot {
    let mut rig = Rig::new(fixture, ReplayOptions::default(), ThemeMode::Dark);
    rig.at(time);
    rig.device().clone()
}

fn base_page() -> dc_app::view::galaxy::controls::ControlsPage {
    page(&device("galaxy_mock_base_derived.txt"), &Writes::new())
}

fn painted(rig: &Rig, text: &str) -> usize {
    rig.painted_texts().iter().filter(|t| t.0 == text).count()
}

fn state(variant: &str) -> Rig {
    if variant.is_empty() {
        Rig::state("galaxy-controls.dark")
    } else {
        Rig::state(&format!("galaxy-controls.dark.{variant}"))
    }
}

fn labels(side: &dc_app::view::galaxy::controls::TouchSide) -> Vec<&'static str> {
    match &side.body {
        TouchBody::Options { options, .. } => options.iter().map(|o| o.label).collect(),
        TouchBody::Missing(_) => Vec::new(),
    }
}

fn set(off: bool, ambient: bool, anc: bool) -> CycleSet {
    CycleSet { off, ambient, anc }
}

// derived-doc: design/mock/index.html:933, :1074 (`TL`, `tOpts`).
#[test]
fn touch_options_per_side() {
    let p = base_page();
    assert_eq!(
        labels(&p.touch.sides[0]),
        [
            "Assistant",
            "Noise control",
            "Volume",
            "Spotify",
            "Other (left action)"
        ]
    );
    assert_eq!(
        labels(&p.touch.sides[1]),
        [
            "Assistant",
            "Noise control",
            "Volume",
            "Spotify",
            "Other (right action)"
        ]
    );
    // derived-doc: mock :520 (touch: nc on both sides).
    for side in &p.touch.sides {
        let TouchBody::Options { options, .. } = &side.body else {
            panic!("options");
        };
        let on: Vec<_> = options.iter().map(|o| o.on).collect();
        assert_eq!(on, [false, true, false, false, false]);
    }
}

// derived-doc: design/mock/index.html:1254 (`data-gset` handler, one side); dc-api `TouchAndHold` keeps a `None` side.
#[test]
fn left_click_sends_only_left() {
    let p = base_page();
    assert_eq!(
        p.touch.write(Side::Left, 2),
        Some(GalaxySetting::TouchAndHold {
            left: Some(TouchAction::Volume),
            right: None
        })
    );
    assert_eq!(
        p.touch.write(Side::Right, 4),
        Some(GalaxySetting::TouchAndHold {
            left: None,
            right: Some(TouchAction::OtherRight)
        })
    );
    // The option that is already on changes nothing.
    assert_eq!(p.touch.write(Side::Left, 1), None);
}

// derived-upstream: galaxyBudsSocket.js c7d169b, touch set 0x92 [05 02]; the fixture's bytes
// only match when the click wrote the left earbud and kept the right.
#[test]
fn clicking_other_left_writes_the_left_earbud() {
    let rig = state("touch-pending");
    let g = rig.device().galaxy.as_ref().expect("galaxy");
    let Some(WriteState::Pending {
        requested,
        last_confirmed,
        ..
    }) = g.touch_and_hold.value()
    else {
        panic!("a pending touch write");
    };
    assert_eq!(requested.left, TouchAction::OtherLeft);
    assert_eq!(requested.right, TouchAction::NoiseControl);
    assert_eq!(last_confirmed.left, TouchAction::NoiseControl);
}

// derived-doc: spec section 4.1 ("a cross-reported value is drawn with the other side's label").
#[test]
fn cross_reported_other_uses_the_other_label() {
    let mut s = device("galaxy_mock_base_derived.txt");
    let g = s.galaxy.as_mut().expect("galaxy");
    g.touch_and_hold = Reading::Value {
        value: WriteState::Confirmed(TouchHold {
            left: TouchAction::OtherRight,
            right: TouchAction::NoiseControl,
        }),
        freshness: Freshness::Live {
            received_at: Timestamp::from_millis(0),
        },
    };
    let p = page(&s, &Writes::new());
    let TouchBody::Options {
        options,
        value_line,
        ..
    } = &p.touch.sides[0].body
    else {
        panic!("options");
    };
    assert_eq!(value_line.as_deref(), Some("Other (right action)"));
    assert!(options.iter().all(|o| !o.on));
}

// derived-doc: design/mock/index.html:1075 (`tRow`, `gOut`), :936 (touch.l 9).
#[test]
fn touch_unrecognised_line() {
    let p = page(&device("galaxy_mock_unrec_derived.txt"), &Writes::new());
    let TouchBody::Options { options, note, .. } = &p.touch.sides[0].body else {
        panic!("options");
    };
    assert_eq!(
        note.as_deref(),
        Some("Left earbud: unrecognised value (9). No option is selected.")
    );
    assert!(options.iter().all(|o| !o.on));
    let mut rig = state("unrec");
    rig.show(Screen::Sub(dc_app::route::SubPage::GalaxyControls));
    assert_eq!(
        painted(
            &rig,
            "Left earbud: unrecognised value (9). No option is selected."
        ),
        1
    );
}

// derived-doc: design/mock/index.html:1072-1073 (`cycBtn`, `cycle`, `aria-pressed`), :377 (the check).
#[test]
fn cycle_chips_pressed_with_check() {
    let rig = state("");
    for (name, on) in [
        ("Left earbud: Off", false),
        ("Left earbud: Ambient Sound", true),
        ("Left earbud: Noise Cancelling", true),
        ("Right earbud: Off", false),
        ("Right earbud: Ambient Sound", true),
        ("Right earbud: Noise Cancelling", true),
    ] {
        assert_eq!(rig.selected(name), Some(on), "{name}");
    }
    assert_eq!(painted(&rig, "\u{2713}"), 4);
}

// derived-doc: design/mock/index.html:1262-1267 (`data-gcyc`: both sides in `next`).
#[test]
fn cycle_toggle_sends_both_sides() {
    let p = base_page();
    assert_eq!(
        p.cycle.toggle(Side::Left, CycleMode::Off),
        Ok(Some(GalaxySetting::NoiseCycle(NoiseCycle {
            left: set(true, true, true),
            right: set(false, true, true),
        })))
    );
    // The fixture's write bytes (upstream cycle setter) match what the click made.
    let rig = state("cycle-pending");
    let g = rig.device().galaxy.as_ref().expect("galaxy");
    let Some(WriteState::Pending { requested, .. }) = g.noise_cycle.value() else {
        panic!("a pending cycle write");
    };
    assert_eq!(requested.left, set(true, true, true));
    assert_eq!(requested.right, set(false, true, true));
}

// derived-doc: design/mock/index.html:1266 (the refusal text); no write is sent, so the lockstep
// replay (which closes the link on an unexpected `out` frame) still has its link and the cycle
// is as confirmed.
#[test]
fn cycle_refused_text_and_nothing_sent() {
    let mut rig = state("cycle-refused");
    assert_eq!(painted(&rig, CYCLE_REFUSED), 1);
    assert_eq!(
        CYCLE_REFUSED,
        "Each earbud needs at least one mode. Device Center did not send this change."
    );
    rig.advance_ms(10_000);
    let d = rig.device();
    assert!(
        matches!(d.link, dc_core::LinkState::Connected { .. }),
        "{:?}",
        d.link
    );
    let g = d.galaxy.as_ref().expect("galaxy");
    assert!(matches!(
        g.noise_cycle.value(),
        Some(WriteState::Confirmed(_))
    ));
    assert!(!rig.core().write_pending(d.id));
    assert_eq!(painted(&rig, CYCLE_REFUSED), 1, "still shown");
}

#[test]
fn cycle_pending_chip_dashed() {
    let p = page(&state("cycle-pending").device().clone(), &Writes::new());
    let CycleBody::Chips { left, right } = &p.cycle.body else {
        panic!("chips");
    };
    assert!(left[0].pending && !left[0].on);
    assert!(left.iter().skip(1).all(|c| !c.pending));
    assert!(right.iter().all(|c| !c.pending));
}

// derived-doc: design/mock/index.html:1008-1010, :1090.
#[test]
fn cycle_noreply_row() {
    let p = page(
        &device_at("galaxy_mock_noreply_derived.txt", "14:32:00"),
        &Writes::new(),
    );
    assert_eq!(
        p.cycle.body,
        CycleBody::Missing("The earbuds did not answer".to_owned())
    );
    let mut rig = state("noreply");
    rig.show(Screen::Sub(dc_app::route::SubPage::GalaxyControls));
    assert_eq!(painted(&rig, "Modes in the cycle"), 1);
    // The double tap row says it too: the fixture pushes the lock but not the double tap.
    assert_eq!(painted(&rig, "The earbuds did not answer"), 2);
}

// derived-doc: design/mock/index.html:1075, :1005-1011 (noreply2 covers lock and touch).
#[test]
fn noreply2_touch_rows() {
    let p = page(
        &device_at("galaxy_mock_noreply2_derived.txt", "14:32:00"),
        &Writes::new(),
    );
    for side in &p.touch.sides {
        assert_eq!(
            side.body,
            TouchBody::Missing("The earbuds did not answer".to_owned())
        );
    }
    let mut rig = state("noreply2");
    rig.show(Screen::Sub(dc_app::route::SubPage::GalaxyControls));
    assert_eq!(
        painted(&rig, "\u{2014} \u{b7} The earbuds did not answer"),
        2
    );
    assert_eq!(rig.count("Assistant"), 0, "no segment");
    // The lock row: the reason under the title and "—" at the right.
    assert!(painted(&rig, "The earbuds did not answer") >= 1);
    assert!(painted(&rig, "\u{2014}") >= 1);
}

// derived-doc: design/mock/index.html:1012, :1032, :1237 (every control off while a write waits).
#[test]
fn every_control_disabled_while_a_write_waits() {
    let rig = state("touch-pending");
    let p = page(&rig.device().clone(), &Writes::new());
    assert!(!p.touch.enabled);
    assert!(p.panel.iter().all(|r| !r.enabled && r.write.is_none()));
    let CycleBody::Chips { left, right } = &p.cycle.body else {
        panic!("chips");
    };
    assert!(left.iter().chain(right).all(|c| !c.enabled));
    assert!(rig.disabled("Left earbud: Off"));
    assert!(rig.disabled("Other (left action)"));
}

// derived-doc: design/mock/index.html:1024 (`gMsg`), :951 (`gval` of a switch).
#[test]
fn lock_failed_still_off() {
    let mut rig = state("lock-failed");
    let p = page(&rig.device().clone(), &Writes::new());
    assert_eq!(
        p.panel_line,
        WriteLine::NotConfirmed {
            text: "Galaxy Buds Pro did not confirm touch lock. Still off.".to_owned()
        }
    );
    assert_eq!(p.panel[0].cell, dc_app::view::galaxy::Cell::Value(false));
    assert_eq!(p.panel_retry, Some(GalaxySetting::TouchLock(true)));
    assert_eq!(painted(&rig, "Try again"), 1);
    rig.click("Try again");
    let id = rig.device().id;
    assert!(rig.core().write_pending(id), "Try again sends one request");
}

// derived-doc: design/mock/index.html:1012, :373 (the pending control is not clickable).
#[test]
fn lock_pending_switch_disabled() {
    let rig = state("lock-pending");
    let p = page(&rig.device().clone(), &Writes::new());
    assert!(p.panel[0].pending);
    assert!(!p.panel[0].enabled && p.panel[0].write.is_none());
    assert!(!p.panel[1].pending && !p.panel[1].enabled);
    assert!(!p.touch.enabled);
}

// derived-doc: design/mock/index.html:956 (`gval` touch), :1024.
#[test]
fn touch_failed_still_noise_control() {
    let rig = state("touch-failed");
    let p = page(&rig.device().clone(), &Writes::new());
    assert_eq!(
        p.touch.line,
        WriteLine::NotConfirmed {
            text: "Galaxy Buds Pro did not confirm touch and hold. Still left noise control, right noise control.".to_owned()
        }
    );
    assert_eq!(
        p.touch.retry,
        Some(GalaxySetting::TouchAndHold {
            left: Some(TouchAction::OtherLeft),
            right: Some(TouchAction::NoiseControl)
        })
    );
    assert_eq!(painted(&rig, "Try again"), 1);
}

// derived-doc: design/mock/index.html:957 (`gval` cycle), :1024.
#[test]
fn cycle_failed_still_the_shown_cycle() {
    let rig = state("cycle-failed");
    let p = page(&rig.device().clone(), &Writes::new());
    assert_eq!(
        p.cycle.line,
        WriteLine::NotConfirmed {
            text: "Galaxy Buds Pro did not confirm noise control cycle. Still left Ambient Sound, Noise Cancelling; right Ambient Sound, Noise Cancelling.".to_owned()
        }
    );
    let CycleBody::Chips { left, .. } = &p.cycle.body else {
        panic!("chips");
    };
    assert_eq!(
        left.iter().map(|c| c.on).collect::<Vec<_>>(),
        [false, true, true]
    );
    assert!(p.cycle.retry.is_some());
}

// derived-doc: design/mock/index.html:911, :1029, :1074 (`!isLiveish` disables every control).
#[test]
fn controls_stale_disabled() {
    let rig = state("stale");
    let p = page(&rig.device().clone(), &Writes::new());
    assert!(!p.live);
    assert!(!p.touch.enabled);
    assert!(p.panel.iter().all(|r| !r.enabled));
    let CycleBody::Chips { left, right } = &p.cycle.body else {
        panic!("chips");
    };
    assert!(left.iter().chain(right).all(|c| !c.enabled));
    assert!(rig.disabled("Left earbud: Off"));
}

// derived-doc: design/mock/index.html:1089-1090.
#[test]
fn footnotes() {
    let mut rig = state("");
    rig.show(Screen::Sub(dc_app::route::SubPage::GalaxyControls));
    assert_eq!(
        TOUCH_NOTE,
        "Other is an action the Samsung app defines for that earbud. Device Center cannot show what it does."
    );
    assert_eq!(
        CYCLE_NOTE,
        "Touch and hold steps through the modes you tick. Each earbud needs at least one."
    );
    assert_eq!(painted(&rig, TOUCH_NOTE), 1);
    assert_eq!(painted(&rig, CYCLE_NOTE), 1);
}

#[test]
fn manager_refusal_is_shown_under_its_group() {
    let rig = state("");
    let s = rig.device().clone();
    let mut writes = Writes::new();
    writes.refuse(
        s.id,
        Setting::Galaxy(GalaxySetting::TouchLock(true)),
        ApiError::NotConnected,
    );
    let p = page(&s, &writes);
    assert!(matches!(p.panel_line, WriteLine::Refused(_)));
    assert_eq!(p.touch.line, WriteLine::None);
}

#[test]
fn every_controls_state_builds() {
    for id in Rig::all_galaxy_state_ids() {
        if id.starts_with("galaxy-controls.") {
            let _ = Rig::state(&id);
        }
    }
}

#[cfg(feature = "snapshots")]
mod snapshots {
    use super::*;

    #[test]
    fn controls_states() {
        let mut results = egui_kittest::SnapshotResults::new();
        for id in Rig::all_galaxy_state_ids() {
            let Some(rest) = id.strip_prefix("galaxy-controls.") else {
                continue;
            };
            let (theme, variant) = rest.split_once('.').unwrap_or((rest, "default"));
            let mut rig = Rig::state(&id);
            rig.snapshot(&format!(
                "galaxy_controls_{}_{theme}",
                variant.replace('-', "_")
            ));
            results.extend(rig.take_snapshot_results());
        }
    }
}

// derived-doc: design/mock/index.html:997-1002, :914 (`linkBanner` on every Galaxy sub page) and
// the Noise page's "as of" (Task 6): a value from before the link was lost says when.
#[test]
fn stale_page_says_when_its_values_are_from() {
    let mut rig = state("stale");
    let p = page(&rig.device().clone(), &Writes::new());
    assert!(p.panel.iter().all(|r| r.stale.is_some()));
    assert!(p.touch.sides.iter().all(|r| r.stale.is_some()));
    assert!(p.cycle.stale.is_some());
    rig.show(Screen::Sub(dc_app::route::SubPage::GalaxyControls));
    // Two switch rows, two touch rows and the two cycle rows.
    assert_eq!(painted(&rig, "as of 14:29"), 6, "{:?}", rig.painted_texts());
}

#[test]
fn live_page_has_no_as_of() {
    let mut rig = state("");
    rig.show(Screen::Sub(dc_app::route::SubPage::GalaxyControls));
    assert!(rig.painted_texts().iter().all(|t| !t.0.contains("as of")));
    let p = base_page();
    assert!(p.panel.iter().all(|r| r.stale.is_none()));
}

#[test]
fn link_banner_is_drawn_by_the_shared_frame_on_every_page() {
    // derived-doc: design/mock/index.html:914 (`linkBanner(d)` before every `pageGSub`).
    for page in [
        dc_app::route::SubPage::GalaxyControls,
        dc_app::route::SubPage::GalaxySound,
        dc_app::route::SubPage::GalaxyNoise,
    ] {
        let mut rig = state("stale");
        rig.show(Screen::Sub(page));
        let banners = rig
            .painted_texts()
            .iter()
            .filter(|t| t.0.starts_with("Connection lost at 14:29."))
            .count();
        assert_eq!(banners, 1, "{page:?}");
    }
    let mut rig = state("");
    rig.show(Screen::Sub(dc_app::route::SubPage::GalaxySound));
    assert!(
        rig.painted_texts()
            .iter()
            .all(|t| !t.0.starts_with("Connection lost"))
    );
}

#[test]
fn controls_page_has_no_interim_notice() {
    let mut rig = state("");
    rig.show(Screen::Sub(dc_app::route::SubPage::GalaxyControls));
    assert_eq!(
        painted(
            &rig,
            "Settings for this model aren't in the app yet; use the `dc` CLI"
        ),
        0
    );
}

// derived-doc: design/mock/index.html:1262-1267 (a refused toggle returns before `gwrite`).
#[test]
fn refused_toggle_writes_no_bytes_and_a_valid_one_writes() {
    let mut refused = Rig::state_before_ui("galaxy-controls.dark.cycle-refused");
    let before = refused.written_chunks().len();
    refused.click("Right earbud: Noise Cancelling");
    refused.advance_ms(10_000);
    assert_eq!(refused.written_chunks().len(), before, "nothing was sent");

    let mut valid = Rig::state_before_ui("galaxy-controls.dark.cycle-pending");
    let before = valid.written_chunks().len();
    valid.click("Left earbud: Off");
    valid.advance_ms(1_000);
    // The cycle setter of the fixture's `out` line at 1000 ms (derived-upstream, BudsLink
    // galaxyBudsSocket.js; see `gen_galaxy.py`): the first chunk the click made.
    let sent = valid.written_chunks();
    assert_eq!(
        sent.get(before),
        Some(&vec![
            0xfd, 0x09, 0x00, 0x79, 0x01, 0x01, 0x01, 0x00, 0x01, 0x01, 0xf8, 0x15, 0xdd
        ])
    );
}

// derived-doc: design/mock/index.html:1237, :1266 (the next `gwrite` replaces `S.pending`).
#[test]
fn refusal_clears_on_the_next_write_and_on_leaving_the_page() {
    let mut rig = state("cycle-refused");
    assert_eq!(painted(&rig, CYCLE_REFUSED), 1);
    rig.click("Right earbud: Ambient Sound");
    assert_eq!(painted(&rig, CYCLE_REFUSED), 0, "a later write");

    let mut rig = state("cycle-refused");
    assert_eq!(painted(&rig, CYCLE_REFUSED), 1);
    rig.show(Screen::Sub(dc_app::route::SubPage::GalaxyNoise));
    rig.show(Screen::Sub(dc_app::route::SubPage::GalaxyControls));
    assert_eq!(painted(&rig, CYCLE_REFUSED), 0, "leaving the page");
}
