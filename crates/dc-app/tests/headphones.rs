//! The headphones page (Task 17): its copy against the mock, and its writes, which show only what
//! the device confirms (design/mock/index.html:634-648, :868-869).

#![expect(
    clippy::expect_used,
    reason = "test code: a page that lacks what the XM4 has must stop the test"
)]

mod rig;

use dc_api::testing::ReplayOptions;
use dc_api::{ListeningMode, Setting};
use dc_app::theme::tokens::{Material, ThemeMode as Mode, palette};
use dc_app::view::headphones::more_rows;
use dc_app::view::labels::{EarlierWhy, ModeStatus, mode_block};
use dc_app::widgets::switch::{SwitchState, switch};
use dc_core::LinkState;
use dc_core::Timestamp;
use rig::{Rig, Screen, ThemeMode, mixed_drops};

/// The status line the page drew (a painted line has no label), read from the page itself and not
/// rebuilt from the snapshot, so a screen that drew another line shows.
fn status(rig: &Rig) -> ModeStatus {
    rig.drawn_mode_status()
        .expect("the headphones page drew its mode line")
}

/// The mode line the page drew in its last frame, read from the page itself (not rebuilt here),
/// so a screen that dropped a refusal shows.
fn refusal_status(rig: &Rig) -> ModeStatus {
    rig.drawn_mode_status()
        .expect("the headphones page drew its mode line")
}

/// A rig on `fixture` at 14:28:01 (the fixtures' writes are at t = 1000 ms), on the page.
fn at_the_click(fixture: &str) -> Rig {
    let mut rig = Rig::new(fixture, ReplayOptions::default(), ThemeMode::Dark);
    rig.at("14:28:01");
    rig.show(Screen::Device);
    rig
}

fn connected(rig: &Rig) -> bool {
    matches!(rig.device().link, LinkState::Connected { .. })
}

// derived-doc: design/mock/index.html:634-648 (`pageHeadphones`), commit 2428585; the rows
// without Connection (G4), and with "Forget This Device…" alone in a group after "More" (:646-647).
#[test]
fn headphones_dark_copy() {
    let rig = Rig::state("headphones.dark");
    for text in [
        "Studio Cans",
        "WH-1000XM4",
        "Listening mode",
        "Noise Cancelling",
        "Ambient Sound",
        "Off",
        "More",
        "Sound",
        "Controls & Gestures",
        "Battery",
        "About",
        "Forget This Device\u{2026}",
        "Every setting shows what the headphones last confirmed.",
    ] {
        assert!(rig.has(text), "{text} is not on the page");
    }
    // Sub lines from the snapshot (G37): the mock's :640, :641, :644 with the fixture's values.
    let subs: Vec<Option<String>> = more_rows(rig.device()).into_iter().map(|r| r.sub).collect();
    assert_eq!(
        subs,
        [
            Some("Equalizer: Custom · DSEE Extreme on".to_owned()),
            Some("Speak-to-Chat off".to_owned()),
            Some("Auto power off: On".to_owned()),
            // Connection: its line is the sound system's codec, which the screen fills in.
            None,
            // Microphone: its line is the sound system's, which the screen fills in; with no
            // desktop (this rig) it is not available on this computer (G117).
            None,
            Some("Firmware 2.5.0".to_owned()),
        ]
    );
    assert_eq!(
        rig.description_of("Microphone").as_deref(),
        Some("Not available on this computer")
    );
    // The Connection row (New features 6, G121): with no desktop (this rig) the codec is not
    // available on this computer.
    assert_eq!(
        rig.description_of("Connection").as_deref(),
        Some("Not available on this computer")
    );
    // Not drawn: the banner of a live link, the footnote's "Changes are off" (the link is
    // live). No dialog until the row is clicked.
    assert!(!rig.has("Forget Studio Cans?"));
    assert!(!rig.has("Changes are off"));
    assert!(!rig.has("Reconnecting"));
    assert_eq!(rig.selected("Noise Cancelling"), Some(true));
    assert!(!rig.disabled("Ambient Sound"));
}

#[test]
fn headphones_light_draws_the_same_copy() {
    let rig = Rig::state("headphones.light");
    assert!(rig.has("Listening mode"));
    assert!(rig.has("Controls & Gestures"));
}

// derived-doc: design/mock/index.html:868-869, commit 2428585 (a write confirms 450 ms after the click) and
// :613-616 (the status lines).
#[test]
fn mode_click_shows_pending_then_confirmed() {
    let mut rig = at_the_click("xm4_mock_write_confirms_derived.txt");
    rig.click("Ambient Sound");
    // The request is out, and nothing is shown as applied yet.
    assert!(rig.core().write_pending(rig.device().id));
    assert_eq!(rig.selected("Noise Cancelling"), Some(true));
    rig.advance_ms(100);
    assert_eq!(
        status(&rig),
        ModeStatus::Waiting {
            mode: ListeningMode::Ambient
        }
    );
    // The requested segment is drawn as waiting: no click, not marked as the mode.
    assert_eq!(rig.selected("Ambient Sound"), Some(false));
    let block = mode_block(rig.device(), &now_of(&rig), None)
        .into_block()
        .expect("the XM4 has listening modes");
    let ambient = block
        .buttons
        .iter()
        .find(|b| b.mode == ListeningMode::Ambient)
        .expect("an Ambient segment");
    assert!(ambient.pending && !ambient.on, "{ambient:?}");
    rig.advance_ms(100);
    assert_eq!(
        status(&rig),
        ModeStatus::Waiting {
            mode: ListeningMode::Ambient
        }
    );
    assert_eq!(
        rig.selected("Noise Cancelling"),
        Some(true),
        "the old mode stays shown while pending"
    );
    rig.at("14:28:02");
    assert_eq!(
        status(&rig),
        ModeStatus::Confirmed {
            mode: ListeningMode::Ambient
        }
    );
    assert_eq!(rig.selected("Ambient Sound"), Some(true));
    assert_eq!(rig.selected("Noise Cancelling"), Some(false));
    assert!(!rig.core().write_pending(rig.device().id));
    assert!(connected(&rig));
}

// derived-doc: design/mock/index.html:869, commit 2428585 (slow: 2200 ms).
#[test]
fn slow_confirm_stays_pending() {
    let mut rig = at_the_click("xm4_mock_write_slow_derived.txt");
    rig.click("Ambient Sound");
    rig.at("14:28:03");
    assert_eq!(
        status(&rig),
        ModeStatus::Waiting {
            mode: ListeningMode::Ambient
        }
    );
    assert_eq!(rig.selected("Noise Cancelling"), Some(true));
    // Pending: the other modes do not take clicks (the pill is busy).
    rig.at("14:28:04");
    assert_eq!(
        status(&rig),
        ModeStatus::Confirmed {
            mode: ListeningMode::Ambient
        }
    );
}

// derived-doc: design/mock/index.html:615, commit 2428585 (the failed line) and :868-869 (never confirms).
#[test]
fn never_confirms_fails_with_still_on_and_try_again() {
    let mut rig = at_the_click("xm4_mock_write_never_derived.txt");
    rig.click("Ambient Sound");
    rig.at("14:28:07");
    assert_eq!(
        status(&rig),
        ModeStatus::Failed {
            requested: ListeningMode::Ambient,
            still: ListeningMode::NoiseCancelling,
        }
    );
    assert_eq!(rig.selected("Noise Cancelling"), Some(true));
    assert!(rig.has("Try again"));
    assert!(connected(&rig));
}

#[test]
fn try_again_sends_exactly_one_write() {
    let mut rig = at_the_click("xm4_mock_write_retry_derived.txt");
    rig.click("Ambient Sound");
    rig.at("14:28:07");
    assert!(rig.has("Try again"));
    // The first read-back never got a reply. The session forgets that owed reply 30 s after its
    // 5 s window, so a retry before then could not tell the device's late answer from its own.
    rig.at("14:28:40");
    assert!(rig.has("Try again"));
    rig.click("Try again");
    assert!(rig.core().write_pending(rig.device().id));
    // The fixture holds one retry: a second write, or a different one, is not in it and closes
    // the link, so a connected link and a confirmed mode are one write that matched.
    rig.at("14:28:42");
    assert_eq!(rig.selected("Ambient Sound"), Some(true));
    rig.at("14:29:05");
    assert!(connected(&rig));
    assert_eq!(rig.selected("Ambient Sound"), Some(true));
    assert!(!rig.has("Try again"));
}

// derived-doc: the session's owed-reply rule (docs in dc-api sony_v1.rs, Amendment 2): the first
// read-back's reply never came, so for 35 s the next reply of that setting pays that debt and
// cannot confirm a write. The fixture's one reply to the retry at t = 7 s is that reply: the
// retry ends not confirmed, the mode stays as it was, and 'Try again' is offered again.
#[test]
fn try_again_within_35_s_of_a_dropped_reply_is_not_confirmed_again() {
    let mut rig = at_the_click("xm4_mock_write_retry_soon_derived.txt");
    rig.click("Ambient Sound");
    rig.at("14:28:07");
    assert!(rig.has("Try again"));
    rig.click("Try again");
    assert!(rig.core().write_pending(rig.device().id));
    rig.at("14:28:20");
    assert_eq!(
        status(&rig),
        ModeStatus::Failed {
            requested: ListeningMode::Ambient,
            still: ListeningMode::NoiseCancelling,
        }
    );
    assert_eq!(rig.selected("Noise Cancelling"), Some(true));
    assert!(rig.has("Try again"));
    assert!(connected(&rig));
}

#[test]
fn second_click_while_pending_sends_nothing() {
    let mut rig = at_the_click("xm4_mock_write_slow_derived.txt");
    rig.click("Ambient Sound");
    // Before the session has even answered, and again once it shows pending: nothing goes out.
    rig.click("Off");
    rig.advance_ms(300);
    rig.click("Off");
    rig.click("Noise Cancelling");
    rig.at("14:28:06");
    // A second write is not in the fixture: it would have closed the link and left Ambient
    // unconfirmed.
    assert!(connected(&rig));
    assert_eq!(rig.selected("Ambient Sound"), Some(true));
}

// derived-doc: dc-api WriteState: a write pending when the link drops keeps the last confirmed
// value as the one shown.
#[test]
fn link_drop_during_pending_mode() {
    let opts = ReplayOptions {
        disconnect_at_ms: Some(2_000),
        ..ReplayOptions::default()
    };
    let mut rig = Rig::with_backoff(
        "xm4_mock_write_slow_derived.txt",
        opts,
        Some(vec![600_000]),
        ThemeMode::Dark,
    );
    rig.at("14:28:01");
    rig.show(Screen::Device);
    rig.click("Ambient Sound");
    rig.at("14:28:05");
    assert!(!connected(&rig));
    // The requested mode is never shown as applied, and nothing can be changed.
    assert_eq!(rig.selected("Ambient Sound"), Some(false));
    assert!(rig.disabled("Ambient Sound"));
    assert!(rig.has("Reconnecting"));
    assert!(rig.has("Changes are off while not connected."));
    // What was confirmed stays shown, as the last known value, and nothing is outstanding.
    // derived-doc: design/mock/index.html:867, commit 49b3c2b: the mode line of a reconnect.
    assert_eq!(
        status(&rig),
        ModeStatus::Earlier {
            from: "14:28".to_owned(),
            why: EarlierWhy::Reconnecting
        }
    );
    assert_eq!(rig.selected("Noise Cancelling"), Some(true));
    assert!(!rig.core().write_pending(rig.device().id));
    // The notifications say the link was lost, from the same snapshot.
    let (at, tz) = rig.core().now();
    let now = dc_app::view::time::Now { at, tz };
    let alerts = dc_app::view::notices::attention(rig.core().devices(), &now).rows();
    assert!(
        alerts
            .iter()
            .any(|a| a.kind == dc_app::view::notices::AlertKind::LinkLost),
        "{alerts:?}"
    );
    // G8 hides a held NotConfirmed while the link is down (it is not the current state), so the
    // alerts name the lost link and not the unconfirmed write.
    assert!(
        !alerts
            .iter()
            .any(|a| a.kind == dc_app::view::notices::AlertKind::NotConfirmed),
        "{alerts:?}"
    );
}

// derived-doc: design/mock/index.html:613, commit 2428585, :627-630 (stale: last known mode, controls off).
#[test]
fn stale_disables_controls() {
    let rig = Rig::state("headphones.dark.stale");
    // derived-doc: design/mock/index.html:867, commit 49b3c2b: the mode is dated, never current.
    assert_eq!(
        status(&rig),
        ModeStatus::Earlier {
            from: "14:29".to_owned(),
            why: EarlierWhy::Disconnected
        }
    );
    for mode in ["Noise Cancelling", "Ambient Sound", "Off"] {
        assert!(rig.disabled(mode), "{mode} takes clicks on a lost link");
    }
    assert!(rig.has("Connection lost at 14:29."));
    // derived-doc: design/mock/index.html:1573 `fBanner` (New features, approved 2026-12-05):
    // the way forward is Connect.
    assert!(rig.has("Turn Studio Cans on or bring them closer, then connect."));
    assert!(rig.has("Changes are off while not connected."));
    // The last known mode is still marked, as the last known one.
    assert_eq!(rig.selected("Noise Cancelling"), Some(true));
    // A click on a control sends nothing and leaves no refusal behind.
    let mut rig = rig;
    let id = rig.device().id;
    rig.click("Off");
    assert!(!rig.core().write_pending(id));
    assert_eq!(rig.core().write_refusal(id), None);
    assert_eq!(rig.selected("Noise Cancelling"), Some(true));
}

#[test]
fn a_request_refused_while_not_connected_leaves_the_mode_line_last_known() {
    // Not connected: the manager has the device but the link is down.
    let mut rig = Rig::state("headphones.dark.stale");
    let id = rig.device().id;
    let setting = Setting::Listening(dc_api::NcAsmSetting {
        mode: ListeningMode::Off,
        focus_on_voice: true,
        ambient_level: 12,
    });
    rig.inject_intent(dc_app::screens::Intent::Write(id, setting));
    assert!(rig.core().write_refusal(id).is_some());
    assert!(!rig.core().write_pending(id));
    // derived-doc: design/mock/index.html:867, commit 49b3c2b.
    assert!(matches!(
        refusal_status(&rig),
        ModeStatus::Earlier {
            why: EarlierWhy::Disconnected,
            ..
        }
    ));
}

// derived-doc: docs/m2-mock-gaps.md G8 (a refusal shows on the mode line of the setting it was
// for), design/mock/index.html:612-616 (the status lines).
#[test]
fn a_connected_device_shows_a_listening_refusal_on_its_mode_line() {
    let mut rig = Rig::state("headphones.dark");
    assert!(connected(&rig));
    let off = Setting::Listening(dc_api::NcAsmSetting {
        mode: ListeningMode::Off,
        focus_on_voice: true,
        ambient_level: 12,
    });
    let busy = dc_api::ApiError::ControlChannelBusy;
    // design/mock/NOTES.md "Strips and reasons" item 9: the text as a sentence.
    let text = "Another app is using the device's control channel; close it and try again.";
    rig.refuse_write(off, busy.clone());
    assert_eq!(refusal_status(&rig), ModeStatus::Refused(text.to_owned()));
    // The mode is still the confirmed one, and the page takes the next click.
    assert_eq!(rig.selected("Noise Cancelling"), Some(true));
    assert!(!rig.disabled("Off"));
    // A refusal of another setting is not on the mode line.
    let mut rig = Rig::state("headphones.dark");
    rig.refuse_write(Setting::Dsee(true), busy);
    assert_eq!(
        refusal_status(&rig),
        ModeStatus::Confirmed {
            mode: ListeningMode::NoiseCancelling
        }
    );
}

// derived-doc: dc-api LinkState: a refusal belongs to the link it was made on. A request refused
// while the link was down must not come back as the current state when the link is up again.
#[test]
fn a_refusal_does_not_outlive_the_link_it_was_made_on() {
    let mut rig = Rig::with_backoff(
        "xm4_mock_base_derived.txt",
        ReplayOptions {
            disconnect_at_ms: Some(60_000),
            ..ReplayOptions::default()
        },
        Some(vec![5_000]),
        ThemeMode::Dark,
    );
    rig.at("14:29:02");
    rig.show(Screen::Device);
    assert!(!connected(&rig));
    let id = rig.device().id;
    let off = Setting::Listening(dc_api::NcAsmSetting {
        mode: ListeningMode::Off,
        focus_on_voice: true,
        ambient_level: 12,
    });
    rig.inject_intent(dc_app::screens::Intent::Write(id, off));
    assert!(rig.core().write_refusal(id).is_some(), "refused while down");
    rig.at("14:29:12");
    assert!(connected(&rig), "the link is back");
    assert_eq!(
        rig.core().write_refusal(id),
        None,
        "the old refusal is gone"
    );
    assert!(!matches!(refusal_status(&rig), ModeStatus::Refused(_)));
}

// derived-doc: design/mock/index.html:618, commit 2428585 (`<input type="range" min="1" max="20">`); the write
// is sent when the thumb is let go (CLAUDE.md: a write is applied only when the device confirms).
#[test]
fn ambient_slider_sends_on_release_only() {
    let mut rig = Rig::state("headphones.dark.ambient");
    let id = rig.device().id;
    assert!(!rig.core().write_pending(id));
    rig.drag_slider_to_the_end();
    assert!(
        !rig.core().write_pending(id),
        "nothing is sent while the thumb is held"
    );
    rig.release_slider();
    assert!(rig.core().write_pending(id), "released: one write");
    // Nothing is shown as applied: the confirmed level is still 12, now and when the session
    // has answered (this fixture has no such write, so the link drops and it is not confirmed).
    let confirmed = |rig: &Rig| {
        rig.device()
            .listening
            .value()
            .map(|w| w.shown().ambient_level)
    };
    assert_eq!(
        confirmed(&rig),
        Some(12),
        "the level the device last confirmed"
    );
    rig.advance_ms(100);
    assert_eq!(confirmed(&rig), Some(12), "still the confirmed level");
    let block = mode_block(rig.device(), &now_of(&rig), None)
        .into_block()
        .expect("the XM4 has listening modes");
    assert_eq!(block.ambient.map(|a| a.level), Some(12));
}

// G37 / N6: the shell sets the page-entered flag for the first frame of a page and clears it for
// the next. This test does not show the knob not sliding: at the kittest step (250 ms a frame,
// longer than the switch's 200 ms slide) the knob lands in one frame with or without the flag.
// The slide itself is pinned by the bare-context test below.
#[test]
fn the_shell_sets_the_page_entered_flag_for_the_first_frame_only() {
    let mut rig = Rig::state("headphones.dark.voice-pending");
    let id = rig.device().id;
    // Leave before the device answers; it turns focus on voice off at 14:28:04.2.
    rig.go(dc_app::route::Route::Home);
    rig.at("14:28:06");
    rig.go_one_frame(dc_app::route::Route::Device(id));
    assert!(rig.page_entered(), "the shell marks the first frame");
    assert!(!rig.switch_on("Focus on voice"));
    // The knob is at the confirmed value on the first frame.
    rig.step();
    assert!(!rig.page_entered(), "the second frame is an ordinary one");
    assert!(!rig.switch_on("Focus on voice"));
}

/// One frame of a bare context with a switch showing `state`, and how long until the next frame
/// it asked for (`Duration::MAX`: none).
fn switch_frame(
    ctx: &egui::Context,
    now: f64,
    state: SwitchState,
    entered: bool,
) -> std::time::Duration {
    let pal = palette(Mode::Dark, Material::Solid);
    dc_app::widgets::set_page_entered(ctx, entered);
    let input = egui::RawInput {
        time: Some(now),
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(200.0, 100.0),
        )),
        ..egui::RawInput::default()
    };
    let mut output = ctx.run_ui(input, |ui| {
        switch(ui, state, false, true, &pal);
    });
    output.textures_delta.clear();
    output
        .viewport_output
        .get(&egui::ViewportId::ROOT)
        .map_or(std::time::Duration::MAX, |v| v.repaint_delay)
}

// N6: a value that changed while a page was away is drawn at once on the page's first frame, and
// no repaint is asked for to slide it there; on any other frame the same change slides.
#[test]
fn the_first_frame_of_a_page_draws_the_confirmed_value_without_an_animation() {
    for (entered, slides) in [(true, false), (false, true)] {
        let ctx = egui::Context::default();
        // The page was last drawn with the switch off ...
        for t in [0.0, 1.0, 2.0] {
            switch_frame(&ctx, t, SwitchState::Off, false);
        }
        // ... and the device says on when it is drawn again.
        let delay = switch_frame(&ctx, 10.0, SwitchState::On, entered);
        assert_eq!(
            delay != std::time::Duration::MAX,
            slides,
            "page entered: {entered}, repaint asked in {delay:?}"
        );
    }
}

#[test]
fn the_busy_channel_is_a_banner_only_while_busy() {
    let rig = Rig::state("headphones.dark");
    assert!(!rig.has("Another app is using"), "a live XM4 is not busy");
}

#[test]
fn the_title_capsule_shows_after_150_px_on_the_real_page() {
    // derived-doc: design/mock/index.html:852, :899-900 (`scrollTop > 150`), commit 2428585.
    // The page is scrolled as it is, with no room added: with Ambient Sound confirmed it draws
    // the level and voice rows, and at 1140 x 780 the content (916) is 206 px more than the
    // column (710) takes plus its padding. The default page (Connection is omitted, G4) can
    // scroll 122 px only, short of 150, so it never shows the capsule (G39).
    let mut rig = Rig::state("headphones.dark.ambient");
    let title = "Page title: Studio Cans";
    assert_eq!(rig.count(title), 0);
    let (column, content) = rig.screen_probe().expect("the page was drawn");
    assert!(content.height() > column.height(), "{column:?} {content:?}");
    rig.scroll(100.0);
    assert_eq!(rig.count(title), 0, "100 px is not past 150");
    rig.scroll(51.0);
    assert_eq!(rig.count(title), 1, "151 px is past 150");
}

// The mode line a frame drew is read back by tests (`testing::mode_status`); a later frame whose
// page draws no mode line must not leave the earlier one there.
#[test]
fn a_frame_without_a_mode_line_leaves_none_of_an_earlier_frame() {
    let rig = Rig::state("headphones.dark");
    let core = rig.core();
    let live = rig.device().clone();
    let mut unreadable = live.clone();
    unreadable.listening = dc_core::Reading::Error(dc_core::ReadError::NotConnected);
    let ctx = egui::Context::default();
    dc_app::theme::fonts::install(&ctx);
    let pal = palette(Mode::Dark, Material::Solid);
    let mut svgs = dc_app::paint::svg::Svgs::default();
    for (device, drew) in [(&live, true), (&unreadable, false)] {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(600.0, 900.0),
            )),
            ..egui::RawInput::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            dc_app::screens::headphones::show(ui, core, device, &mut svgs, &pal);
        });
        output.textures_delta.clear();
        assert_eq!(
            dc_app::testing::mode_status(&ctx).is_some(),
            drew,
            "a frame whose page draws a mode line: {drew}"
        );
    }
}

#[test]
fn the_default_page_scrolls_as_far_as_the_capsule_with_the_disconnect_row() {
    // G39: the page with Forget and without Connection (G4) was 122 px past the window at
    // 1140 x 780, short of the capsule's 150 px. The Disconnect row above Forget
    // (design/mock/index.html `discRow`, New features, approved 2026-12-05) adds a two-line row,
    // so the default page now reaches the capsule, as the mock's does.
    let mut rig = Rig::state("headphones.dark");
    rig.scroll(500.0);
    assert_eq!(rig.count("Page title: Studio Cans"), 1);
    let (_, content) = rig.screen_probe().expect("the page was drawn");
    assert_eq!(content.bottom(), 780.0 - 48.0, "scrolled to the end");
}

#[cfg(feature = "snapshots")]
mod snapshots {
    use super::*;

    /// The states `headphones.<theme>[.<variant>]` of the checklist, in both themes, checked
    /// against `tests/snapshots/headphones_<name>_<theme>.png`.
    fn pair(name: &str, variant: Option<&str>) {
        let mut results = egui_kittest::SnapshotResults::new();
        for theme in ["dark", "light"] {
            let id = match variant {
                Some(v) => format!("headphones.{theme}.{v}"),
                None => format!("headphones.{theme}"),
            };
            let mut rig = Rig::state(&id);
            rig.snapshot(&format!("headphones_{name}_{theme}"));
            results.extend(rig.take_snapshot_results());
        }
    }

    #[test]
    fn live() {
        pair("live", None);
    }

    #[test]
    fn pending() {
        pair("pending", Some("pending"));
    }

    #[test]
    fn failed() {
        pair("failed", Some("failed"));
    }

    #[test]
    fn ambient() {
        pair("ambient", Some("ambient"));
    }

    #[test]
    fn voice_pending() {
        pair("voice_pending", Some("voice-pending"));
    }

    #[test]
    fn stale() {
        pair("stale", Some("stale"));
    }

    #[test]
    fn reconnecting() {
        pair("reconnecting", Some("reconnecting"));
    }

    #[test]
    fn snapshot_read() {
        pair("polled", Some("snapshot"));
    }

    #[test]
    fn batteries_low() {
        pair("batt_low", Some("batt-low"));
    }

    #[test]
    fn battery_not_reported() {
        pair("batt_unknown", Some("batt-unknown"));
    }

    #[test]
    fn battery_charging() {
        pair("batt_charging", Some("batt-charging"));
    }

    #[test]
    fn off() {
        pair("off", Some("off"));
    }
}

// derived-doc: design/mock/index.html:271, :63, commit 2428585. Layout observed in Google Chrome 142
// (Linux) on 2026-11-30, `getBoundingClientRect` of the XM4 page at 1140 x 780, link live, mode
// confirmed: "Listening mode" heading top 311.8, "More" heading top 488.8, so 177 apart. The
// mock's `.mode-status` is `min-height: 18px` with `box-sizing: border-box` and `padding-bottom:
// 14px`, so a one-line status is 29 px high (15 px text), not 18 + 14.
#[test]
fn the_listening_mode_card_is_as_tall_as_the_mocks() {
    let rig = Rig::state("headphones.dark");
    let listening = rig.rect_of("Listening mode");
    let more = rig.rect_of("More");
    // Within one point: the section heading's box is 21 high here and 20 in Chromium (text
    // metrics rounding); the status line's 3 px were the bug (it was 18 + 14 high).
    let apart = more.top() - listening.top();
    assert!((apart - 177.0).abs() <= 1.0, "{apart}");
}

#[cfg(feature = "snapshots")]
mod ink {
    use super::*;

    /// A device page starts below the bar with "Home" (`.main-bar:not(:empty) + .content`, 64 px;
    /// `devBar`, gap G154); the mock pictures the rows below were read from are older, with the page at
    /// `.content`'s own 22 px.
    const BAR: u32 = 64 - 22;

    // derived-doc: design/mock/index.html:221 (`.hero-name`, line-height 1.05), :230 (`.batt-num`,
    // line-height 1), commit 2428585. Observed: the rows of white ink of the title and of the "72"
    // in `design/compare/headphones.dark.mock.png`, Google Chrome 142 (Linux), 2026-11-30:
    // the title's ink spans rows 62..=87 and the numeral's 181..=209. A line box shorter than
    // the font's own puts the glyphs higher in it (negative half-leading); egui does not.
    #[test]
    fn hero_title_and_numeral_sit_in_their_line_boxes_as_the_mocks_do() {
        let mut rig = Rig::state("headphones.dark");
        let title = rig
            .ink_rows(589..900, 35 + BAR..100 + BAR, 235)
            .expect("the title is drawn");
        let numeral = rig
            .ink_rows(589..625, 170 + BAR..225 + BAR, 200)
            .expect("the 72 is drawn");
        assert!(
            title.0.abs_diff(62 + BAR) <= 1 && title.1.abs_diff(87 + BAR) <= 1,
            "{title:?}"
        );
        assert!(
            numeral.0.abs_diff(181 + BAR) <= 1 && numeral.1.abs_diff(209 + BAR) <= 1,
            "{numeral:?}"
        );
    }

    // derived-doc: design/mock/index.html:301-306, commit 49b3c2b (P0-7, approved in PR #121:
    // `.mode { padding: 0 10px; overflow: hidden }`, the label is `Wind`, one line). This replaces
    // the test that pinned the icon at the segment's left because the old long label wrapped
    // (observed in design/compare/headphones.dark.mock.png, Chrome 142, 2026-11-30, mock commit
    // 2428585): the content is now centred in its own cell, 10 pt in from each edge at least.
    #[test]
    fn the_wind_icon_sits_inside_its_own_segment() {
        let rig = Rig::state("headphones.dark");
        let cell = rig.rect_of("Wind Noise Reduction");
        let (_, label, _) = rig
            .painted_text_boxes()
            .into_iter()
            .find(|(t, r, _)| t == "Wind" && cell.contains_rect(*r))
            .expect("the short label is drawn in the cell");
        let icon = rig
            .painted_icon_boxes()
            .into_iter()
            .find(|i| cell.contains_rect(*i))
            .expect("the Wind icon is drawn in the cell");
        // `.mode { justify-content: center; padding: 0 10px }`: icon, 8 pt gap and label are
        // centred as one block, 10 pt in from each edge at least.
        assert!(icon.right() < label.left(), "{icon:?} {label:?}");
        assert!(icon.left() >= cell.left() + 10.0, "{icon:?} in {cell:?}");
        assert!(
            label.right() <= cell.right() - 10.0,
            "{label:?} in {cell:?}"
        );
        let block = icon.union(label);
        assert!(
            (block.center().x - cell.center().x).abs() <= 1.0,
            "block {block:?} is not centred in {cell:?}"
        );
    }

    // derived-doc: design/mock/index.html:273 (`.slider-row`: padding 6 16 16, centred), :162
    // (`.row`), commit 2428585. Observed in `design/compare/headphones.dark.ambient.mock.png`
    // (Chrome 142, 2026-11-30; DOM rects: slider row 457.8..495.8, 38 high, then the 54 px voice
    // row): the "Ambient level" label's ink starts at row 469 and the "Focus on voice" title's at
    // 508. The row is as tall as its text, not as its 24 px thumb, which overflows it.
    #[test]
    fn the_ambient_level_row_is_as_tall_as_its_text() {
        let mut rig = Rig::state("headphones.dark.ambient");
        let label = rig
            .ink_rows(372..470, 455 + BAR..500 + BAR, 150)
            .expect("the level label");
        let voice = rig
            .ink_rows(372..520, 497 + BAR..545 + BAR, 150)
            .expect("the voice title");
        assert!(label.0.abs_diff(469 + BAR) <= 1, "{label:?}");
        assert!(voice.0.abs_diff(508 + BAR) <= 1, "{voice:?}");
    }

    // derived-doc: design/mock/index.html:273-275, commit 2428585 (the label and the value shrink
    // with the 100 % wide range input; DOM rects: label 79.8 wide, track 468.8..1000.6). Observed
    // in `design/compare/headphones.dark.ambient.mock.png` (Chrome 142, 2026-11-30): the thumb of
    // level 12 spans columns 763..=786.
    #[test]
    fn the_ambient_slider_track_starts_where_the_mocks_does() {
        let mut rig = Rig::state("headphones.dark.ambient");
        let thumb = rig
            .first_ink_column(480..1040, 455 + BAR..500 + BAR, 235)
            .expect("the thumb");
        assert!(thumb.abs_diff(763) <= 1, "{thumb}");
    }
}

fn paint_device(rig: &Rig, device: &dc_api::DeviceSnapshot) -> rig::Painted {
    rig::painted_screen(ThemeMode::Dark, |ui, svgs, pal| {
        dc_app::screens::headphones::show(ui, rig.core(), device, svgs, pal);
    })
}

// derived-doc: design/mock/index.html:543 (the capsule: "Reconnecting… · values from 14:29") and
// :629 (the banner: "Reconnecting…", "Values below are from 14:29."), commit 2428585. A link that
// is connecting over the values of an earlier link draws what the mock draws for Reconnecting,
// not a plain "Connecting…" over values that look current.
#[test]
fn connecting_over_old_values_draws_the_reconnecting_marks() {
    let rig = Rig::state("headphones.dark.stale");
    let mut device = rig.device().clone();
    assert!(matches!(device.link, LinkState::Lost { .. }));
    device.link = LinkState::Connecting;
    let painted = paint_device(&rig, &device);
    for want in [
        "Reconnecting… · values from 14:29",
        "Reconnecting… Values below are from 14:29. Controls come back when Studio Cans answers.",
    ] {
        assert!(painted.has(want), "{want:?} in {:?}", painted.texts);
    }
    assert!(painted.has_warn_banner());
    assert!(
        !painted.has("Connecting…"),
        "the plain capsule is gone: {:?}",
        painted.texts
    );
}

// G41: with no values from an earlier link the capsule stays "Connecting…" and nothing is dated.
// The guard sees a banner drawn by mistake: the banner is one text that starts with its bold lead,
// and it is a Warn one.
#[test]
fn connecting_with_no_earlier_values_keeps_the_plain_capsule() {
    let rig = Rig::state("headphones.dark.stale");
    let old = rig.device();
    let mut device =
        dc_api::DeviceSnapshot::not_connected(old.id, old.name.clone(), old.model, old.class);
    device.link = LinkState::Connecting;
    let painted = paint_device(&rig, &device);
    assert!(painted.has("Connecting…"), "{:?}", painted.texts);
    assert!(
        !painted.texts.iter().any(|t| t.starts_with("Reconnecting…")
            || t.contains("values from")
            || t.contains("Values below")),
        "{:?}",
        painted.texts
    );
    assert!(!painted.has_warn_banner());
}

// derived-doc: design/mock/index.html:543 and :629, G41. The device page draws the batteries, the
// listening mode and the readings behind its rows; its time is the newest of those (14:20,
// Speak-to-Chat), never the 14:29 of `paired_hosts`, which only the Connection page draws.
#[test]
fn the_device_page_dates_its_marks_by_the_readings_it_draws() {
    let rig = Rig::state("headphones.dark.stale");
    let base = mixed_drops(rig.device(), rig.core().now().0);
    let t = |s: &str| {
        Timestamp::from_millis(
            s.parse::<jiff::Timestamp>()
                .map_or(0, jiff::Timestamp::as_millisecond),
        )
    };
    for (link, capsule, banner) in [
        (
            LinkState::Connecting,
            "Reconnecting… · values from 14:20",
            Some(
                "Reconnecting… Values below are from 14:20. Controls come back when Studio Cans answers.",
            ),
        ),
        (
            LinkState::Reconnecting {
                lost_at: t("2026-11-25T14:29:00Z"),
            },
            "Reconnecting… · values from 14:20",
            Some(
                "Reconnecting… Values below are from 14:20. Controls come back when Studio Cans answers.",
            ),
        ),
        (
            LinkState::Connected {
                since: t("2026-11-25T14:31:00Z"),
            },
            "Connected · values from 14:20",
            None,
        ),
    ] {
        let mut device = base.clone();
        device.link = link;
        let painted = paint_device(&rig, &device);
        assert!(
            painted.has(capsule),
            "{link:?}: {capsule:?} in {:?}",
            painted.texts
        );
        if let Some(banner) = banner {
            assert!(
                painted.has(banner),
                "{link:?}: {banner:?} in {:?}",
                painted.texts
            );
        }
    }
}

#[cfg(feature = "snapshots")]
mod connecting_snapshots {
    use super::*;

    // The page-level state: the device page over values kept while connecting again. The window
    // differs from `headphones.*.reconnecting` in the sidebar (G41); the page is the mock's
    // Reconnecting state (design/mock/index.html:543, :629).
    #[test]
    fn connecting_over_old_values() {
        let rig = Rig::state("headphones.dark.stale");
        let mut device = rig.device().clone();
        device.link = LinkState::Connecting;
        rig::snapshot_screen("connecting_headphones", 960.0, |ui, svgs, pal| {
            dc_app::screens::headphones::show(ui, rig.core(), &device, svgs, pal);
        });
    }
}

/// The rig's clock as the views take it.
fn now_of(rig: &Rig) -> dc_app::view::time::Now {
    let (at, tz) = rig.core().now();
    dc_app::view::time::Now { at, tz }
}

// Review of PR #124 (the snapshot of the button): the banner's button is drawn inside the banner
// and must not move what follows it. The error banner under it starts after the banner's bottom
// edge, with the banner's own top margin between.
#[test]
fn the_banner_button_does_not_move_the_page_below_it() {
    // The lost link's banner has one button, Connect, panel or not (`fBanner`, New features,
    // approved 2026-12-05): the page below it stays where it is.
    let plain = Rig::state("headphones.dark.stale");
    let mut stale = Rig::state("headphones.dark.stale");
    stale.with_panel("dc-no-such-panel");
    let below = |rig: &Rig| rig.rect_of("Listening mode").top();
    assert_eq!(below(&stale), below(&plain));
    // A connect that failed offers "Try again" and the settings, which wrap into two rows
    // (`.banner .f-acts { max-width: 180px }`); the error banner of a panel that did not open
    // comes below that banner, never over it.
    let mut with = Rig::state_probed("headphones.dark.stale");
    with.with_panel("dc-no-such-panel");
    with.answer_links(dc_api::testing::LinkAnswer::Fail);
    with.click("Connect");
    with.advance_ms(500);
    with.click("Open Bluetooth settings");
    with.wait_until_shown("Bluetooth settings did not open");
    let banner = with.rect_containing("Could not connect to Studio Cans.");
    let error = with.rect_containing("Bluetooth settings did not open");
    assert!(
        error.top() >= banner.bottom(),
        "the error banner ({error:?}) overlaps the banner ({banner:?})"
    );
}
