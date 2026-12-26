//! The sub pages (Task 18): Sound, Controls & Gestures, Battery and About, against the mock
//! (design/mock/index.html at commit 2428585: :705-718 `pageSound`, :726-733 `pageSub`, :740
//! `SUB_TITLE`, :850 the link banner) and the gap rows of `docs/m2-mock-gaps.md`. They show only what the device confirmed:
//! a change is sent on a click or a release and shown once the device confirms it.

#![expect(
    clippy::panic,
    reason = "test code: a page that lacks what the XM4 has must stop the test"
)]

mod rig;

use dc_api::testing::ReplayOptions;
use dc_api::{ApiError, AutoPowerOff, EqPreset, Equalizer, Setting};
use dc_app::route::SubPage;
use dc_app::theme::tokens::{Material, ThemeMode as Mode, palette};
use dc_core::Timestamp;
use dc_core::{LinkState, Reading, WriteState};
use rig::{Rig, Screen, ThemeMode, mixed_drops};

/// A rig on `fixture` at 14:28:01 (the fixtures' writes are at t = 1000 ms), on a sub page.
fn on_sub(fixture: &str, page: SubPage) -> Rig {
    let mut rig = Rig::new(fixture, ReplayOptions::default(), ThemeMode::Dark);
    rig.at("14:28:01");
    rig.show(Screen::Sub(page));
    rig
}

fn connected(rig: &Rig) -> bool {
    matches!(rig.device().link, LinkState::Connected { .. })
}

/// The values of the six sliders of the Sound page, in the page's order: the five bands from
/// 400 Hz to 16 kHz, then Clear Bass.
fn slider_values(rig: &Rig) -> Vec<f64> {
    rig.sliders().into_iter().map(|(_, _, v)| v).collect()
}

fn equalizer(rig: &Rig) -> &WriteState<Equalizer> {
    match &rig.device().equalizer {
        Reading::Value { value, .. } => value,
        other @ (Reading::Unsupported { .. } | Reading::Error(_)) => panic!("{other:?}"),
    }
}

fn switch_drawn(rig: &Rig, title: &str) -> dc_app::testing::DrawnSwitch {
    rig.drawn_switches()
        .into_iter()
        .find(|s| s.title == title)
        .unwrap_or_else(|| panic!("the page drew no switch for {title}"))
}

// derived-doc: design/mock/index.html:705-718 (`pageSound`), :449 (the data: Custom, Clear Bass 2,
// bands 2 3 0 -1 1), commit 2428585; the band order is pinned in the header of
// `xm4_mock_base_derived.txt` (derived-upstream: Clear Bass is index 0).
#[test]
fn sound_dark_shows_the_mocks_equalizer_and_dsee() {
    let rig = Rig::state("sound.dark");
    for text in [
        "Equalizer",
        "Preset",
        "Off",
        "Bright",
        "Excited",
        "Mellow",
        "Custom",
        "400",
        "1k",
        "2.5k",
        "6.3k",
        "16k",
        "Clear Bass",
        "Enhancements",
        "DSEE Extreme",
        "Page title: Sound",
    ] {
        assert!(rig.has(text), "{text} is not on the page");
    }
    // The preset: "Custom" is on, the other four are not.
    assert_eq!(rig.selected("Custom"), Some(true));
    for other in ["Off", "Bright", "Excited", "Mellow"] {
        assert_eq!(rig.selected(other), Some(false), "{other}");
    }
    // The values the sliders hold and the numbers over the bands: "+2 +3 0 -1 +1" and "+2" for
    // Clear Bass (the 400 Hz band is 2 as well, so "+2" is drawn twice).
    assert_eq!(slider_values(&rig), [2.0, 3.0, 0.0, -1.0, 1.0, 2.0]);
    assert_eq!(rig.count("+2"), 2);
    for text in ["+3", "0", "-1", "+1"] {
        assert_eq!(rig.count(text), 1, "{text}");
    }
    assert!(rig.sliders().iter().all(|(_, disabled, _)| !disabled));
    // The numbers sit over their bands, in the order of the frequencies.
    let freq: Vec<f32> = ["400", "1k", "2.5k", "6.3k", "16k"]
        .iter()
        .map(|f| rig.rect_of(f).center().x)
        .collect();
    assert!(freq.windows(2).all(|w| w[0] < w[1]), "{freq:?}");
    for (i, text) in ["+3", "0", "-1", "+1"].iter().enumerate() {
        let x = rig.rect_of(text).center().x;
        let band = freq.get(i + 1).copied().expect("five bands");
        assert!((x - band).abs() < 6.0, "{text} at {x}, its band at {band}");
    }
    // DSEE is on, and the footnote says what the numbers are.
    let dsee = switch_drawn(&rig, "DSEE Extreme");
    assert!(dsee.on && dsee.enabled && !dsee.pending, "{dsee:?}");
    assert!(rig.switch_on("DSEE Extreme"));
    assert!(rig.has(
        "Values shown are the ones the headphones confirmed. A change shows as pending until they confirm it."
    ));
    // Not on a live link: no banner.
    assert!(!rig.has("Connection lost"));
    assert!(!rig.has("Not connected."));
}

// derived-doc (commit 2428585): design/mock/index.html:705-718 (`pageSound`, the same copy in both
// themes), :449 (Custom is on).
#[test]
fn sound_light_draws_the_same_copy() {
    let rig = Rig::state("sound.light");
    assert!(rig.has("Clear Bass"));
    assert_eq!(rig.selected("Custom"), Some(true));
}

// derived-doc (commit 2428585): design/mock/index.html:716 (the DSEE row's sub line). The sub lines
// are painted, not labelled.
#[test]
fn the_sound_page_draws_the_dsee_sub_line() {
    let rig = Rig::state("sound.dark");
    assert!(
        rig.painted_texts()
            .iter()
            .any(|(t, ..)| t == "Upscales compressed music")
    );
}

// derived-upstream: the SET is the one mos9527 d9f7a61 records for a WH-1000XM4, bytes in
// `xm4_mock_write_eq_400hz_derived.txt`; a frame the session does not expect drops the link, so
// a connected link afterwards means the six bands went out exactly as the fixture has them.
#[test]
fn eq_band_release_sends_six_bands_from_confirmed() {
    let mut rig = on_sub("xm4_mock_write_eq_400hz_derived.txt", SubPage::Sound);
    let id = rig.device().id;
    let held = rig.drag_nth_slider_to_max(0);
    assert!(
        !rig.core().write_pending(id),
        "nothing is sent while the thumb is held"
    );
    rig.release_at(held);
    assert!(rig.core().write_pending(id), "released: one write");
    rig.advance_ms(10);
    assert!(connected(&rig), "the SET was not the one the fixture has");
    match equalizer(&rig) {
        WriteState::Pending {
            requested,
            last_confirmed,
            ..
        } => {
            // provenance: derived-upstream, mos9527 commit d9f7a61 (a real WH-1000XM4 selects
            // Manual when it takes bands).
            assert_eq!(requested.preset, EqPreset::Manual);
            assert_eq!(requested.bands, [2, 10, 3, 0, -1, 1]);
            assert_eq!(last_confirmed.bands, [2, 2, 3, 0, -1, 1]);
        }
        other @ (WriteState::Confirmed(_) | WriteState::NotConfirmed { .. }) => panic!("{other:?}"),
    }
    // Nothing is shown as applied: the sliders hold what the device confirmed, and a second
    // click or drag sends nothing while this one waits.
    assert_eq!(slider_values(&rig), [2.0, 3.0, 0.0, -1.0, 1.0, 2.0]);
    assert!(rig.sliders().iter().all(|(_, disabled, _)| *disabled));
    rig.at("14:28:02");
    assert!(matches!(equalizer(&rig), WriteState::Confirmed(_)));
    assert_eq!(slider_values(&rig), [10.0, 3.0, 0.0, -1.0, 1.0, 2.0]);
    assert!(rig.sliders().iter().all(|(_, disabled, _)| !disabled));
    // The control has no segment for Manual, so none is lit and the row names it (G3, G40).
    assert_eq!(rig.sub_of("Preset").as_deref(), Some("Currently Manual"));
}

// derived-upstream: as above, `xm4_mock_write_eq_bass_derived.txt`: Clear Bass is band index 0.
#[test]
fn clear_bass_release_changes_band_zero_only() {
    let mut rig = on_sub("xm4_mock_write_eq_bass_derived.txt", SubPage::Sound);
    let id = rig.device().id;
    let held = rig.drag_nth_slider_to_max(5);
    assert!(!rig.core().write_pending(id));
    rig.release_at(held);
    assert!(rig.core().write_pending(id));
    rig.advance_ms(10);
    assert!(connected(&rig), "the SET was not the one the fixture has");
    match equalizer(&rig) {
        WriteState::Pending { requested, .. } => {
            assert_eq!(requested.bands, [10, 2, 3, 0, -1, 1]);
        }
        other @ (WriteState::Confirmed(_) | WriteState::NotConfirmed { .. }) => panic!("{other:?}"),
    }
    rig.at("14:28:02");
    assert_eq!(slider_values(&rig), [2.0, 3.0, 0.0, -1.0, 1.0, 10.0]);
    assert_eq!(
        rig.count("+10"),
        1,
        "the Clear Bass value, signed like the bands"
    );
}

// derived-doc (commit 2428585): design/mock/index.html:716 (the DSEE row), docs/m2-mock-gaps.md G8/G22 (a pending
// switch is drawn with the switch's pending look). A second click is refused by `AppCore` itself
// (core.rs `request_write`), so it is not asserted here.
#[test]
fn dsee_switch_pending_dimmed() {
    let mut rig = on_sub("xm4_mock_write_dsee_never_derived.txt", SubPage::Sound);
    let id = rig.device().id;
    assert!(!switch_drawn(&rig, "DSEE Extreme").pending);
    rig.click("DSEE Extreme");
    assert!(rig.core().write_pending(id));
    rig.advance_ms(10);
    assert!(connected(&rig), "the SET was not the one the fixture has");
    match &rig.device().dsee {
        Reading::Value {
            value: WriteState::Pending { requested, .. },
            ..
        } => assert!(!requested, "DSEE asked to be turned off"),
        other @ (Reading::Value { .. } | Reading::Unsupported { .. } | Reading::Error(_)) => {
            panic!("{other:?}")
        }
    }
    // Drawn as waiting, and still showing what the device confirmed: on.
    let drawn = switch_drawn(&rig, "DSEE Extreme");
    assert!(drawn.pending, "{drawn:?}");
    assert!(drawn.on, "the requested value is not shown as applied");
    // The device never answers: the write is given up, the confirmed value stays, and the switch
    // is drawn as usable again.
    rig.at("14:28:07");
    assert!(!rig.core().write_pending(id));
    let drawn = switch_drawn(&rig, "DSEE Extreme");
    assert!(!drawn.pending && drawn.on && drawn.enabled, "{drawn:?}");
}

// One request at a time (G22), as on the headphones page: while one setting's write waits, every
// other switch is drawn disabled, not enabled with a click that is silently dropped (T18 M4).
#[test]
fn a_switch_is_drawn_disabled_while_another_settings_write_waits() {
    let mut rig = on_sub("xm4_mock_write_dsee_never_derived.txt", SubPage::Sound);
    let id = rig.device().id;
    assert!(switch_drawn(&rig, "DSEE Extreme").enabled);
    rig.click("DSEE Extreme");
    rig.advance_ms(10);
    assert!(rig.core().write_pending(id));
    rig.show(Screen::Sub(SubPage::Controls));
    let other = switch_drawn(&rig, "Speak-to-Chat");
    assert!(!other.enabled, "{other:?}");
    rig.show(Screen::Sub(SubPage::Battery));
    let other = switch_drawn(&rig, "Auto power off");
    assert!(!other.enabled, "{other:?}");
    // The write is given up: the switches are usable again.
    rig.at("14:28:07");
    assert!(!rig.core().write_pending(id));
    assert!(switch_drawn(&rig, "Auto power off").enabled);
}

// derived-doc (commit 2428585): design/mock/index.html:731 (the Auto power off row). The XM4 has no timer: on is
// "when taken off", off is off (docs/m2-mock-gaps.md G8).
#[test]
fn auto_power_off_switch_writes_when_taken_off() {
    let mut rig = on_sub("xm4_mock_write_auto_off_derived.txt", SubPage::Battery);
    assert!(switch_drawn(&rig, "Auto power off").on);
    assert_eq!(
        rig.device().auto_power_off.value().map(|w| *w.shown()),
        Some(AutoPowerOff::WhenTakenOff)
    );
    rig.click("Auto power off");
    rig.at("14:28:02");
    assert!(connected(&rig), "the SET was not the one the fixture has");
    assert_eq!(
        rig.device().auto_power_off.value().map(|w| *w.shown()),
        Some(AutoPowerOff::Off)
    );
    assert!(!switch_drawn(&rig, "Auto power off").on);
    // Back on: written as "when taken off".
    rig.at("14:28:03");
    rig.click("Auto power off");
    rig.at("14:28:04");
    assert!(connected(&rig));
    assert_eq!(
        rig.device().auto_power_off.value().map(|w| *w.shown()),
        Some(AutoPowerOff::WhenTakenOff)
    );
    assert!(switch_drawn(&rig, "Auto power off").on);
}

// derived-doc (commit 2428585): design/mock/index.html:726-728 (Controls: "Touch panel" with the Speak-to-Chat row;
// the other two rows are G4), :450 (speak-to-chat off).
#[test]
fn controls_shows_speak_to_chat_and_turns_it_on() {
    let mut rig = on_sub(
        "xm4_mock_write_speak_to_chat_derived.txt",
        SubPage::Controls,
    );
    assert!(rig.has("Touch panel"));
    assert!(rig.has("Speak-to-Chat"));
    assert!(
        rig.painted_texts()
            .iter()
            .any(|(t, ..)| t == "Pauses music and lets sound in when you talk")
    );
    assert!(!rig.has("Touch and hold"), "G4: not in the snapshot");
    assert!(!rig.has("Quick Attention"), "G4: not in the snapshot");
    assert!(!switch_drawn(&rig, "Speak-to-Chat").on);
    rig.click("Speak-to-Chat");
    rig.at("14:28:02");
    assert!(connected(&rig), "the SET was not the one the fixture has");
    assert_eq!(
        rig.device().speak_to_chat.value().map(|w| *w.shown()),
        Some(true)
    );
    assert!(switch_drawn(&rig, "Speak-to-Chat").on);
}

fn painted(rig: &Rig, text: &str) -> bool {
    rig.painted_texts().iter().any(|(t, ..)| t == text)
}

// derived-doc: design/mock/index.html pageSub "controls" (the "Wearing" and "Taps and swipes"
// groups) and scenes ear-sony and ear-sony-wait, approved by the coordinator 2026-12-05 (NOTES.md
// "New features", 3); the base fixture's pause reply is on (f7 03 00 01, mock "Last known: on").
#[test]
fn controls_has_the_pause_switch_and_turns_it_off_once_confirmed() {
    let mut rig = on_sub("xm4_mock_write_pause_derived.txt", SubPage::Controls);
    let id = rig.device().id;
    assert!(rig.has("Wearing"));
    assert!(painted(&rig, "Pause when you take them off"));
    assert!(painted(&rig, "The headphones pause the music themselves."));
    let drawn = switch_drawn(&rig, "Pause when you take them off");
    assert!(drawn.on && drawn.enabled && !drawn.pending, "{drawn:?}");
    assert!(rig.has("Taps and swipes"));
    assert!(painted(&rig, "Change what taps and swipes do"));
    assert!(painted(
        &rig,
        "Device Center cannot change this on Sony WH-1000XM4."
    ));
    // The Touch panel group stays above.
    assert!(rig.rect_of("Touch panel").top() < rig.rect_of("Wearing").top());
    assert!(rig.rect_of("Wearing").top() < rig.rect_of("Taps and swipes").top());
    rig.click("Pause when you take them off");
    rig.advance_ms(10);
    assert!(connected(&rig), "the SET was not the one the fixture has");
    assert!(rig.core().write_pending(id));
    // Waiting: still drawn on (what the device confirmed), with the mock's line.
    let drawn = switch_drawn(&rig, "Pause when you take them off");
    assert!(drawn.on && drawn.pending, "{drawn:?}");
    assert!(rig.has("Waiting for Studio Cans to confirm\u{2026}"));
    rig.at("14:28:02");
    assert!(connected(&rig));
    assert_eq!(
        rig.device()
            .pause_when_taken_off
            .value()
            .map(|w| *w.shown()),
        Some(false)
    );
    let drawn = switch_drawn(&rig, "Pause when you take them off");
    assert!(!drawn.on && !drawn.pending && drawn.enabled, "{drawn:?}");
    assert!(!rig.has("Waiting for Studio Cans to confirm\u{2026}"));
}

// derived-doc: design/mock/index.html pageSub "controls" (`fmsg` of xm4.pause) and scene
// ear-sony-failed, approved by the coordinator 2026-12-05.
#[test]
fn a_pause_change_the_headphones_never_confirm_says_so_and_offers_try_again() {
    let mut rig = on_sub("xm4_mock_write_pause_never_derived.txt", SubPage::Controls);
    let id = rig.device().id;
    rig.click("Pause when you take them off");
    rig.advance_ms(10);
    assert!(connected(&rig), "the SET was not the one the fixture has");
    rig.at("14:28:07");
    assert!(!rig.core().write_pending(id));
    assert!(rig.has("Studio Cans did not confirm the change. Still on."));
    let drawn = switch_drawn(&rig, "Pause when you take them off");
    assert!(drawn.on && drawn.enabled && !drawn.pending, "{drawn:?}");
    assert!(rig.has("Try again"));
}

// derived-doc: design/mock/index.html pageSub "controls": not live, the row says "Last known: on"
// with a dash and no switch (approved by the coordinator 2026-12-05).
#[test]
fn a_lost_link_shows_the_last_known_pause_setting_with_no_switch() {
    let rig = Rig::state("controls.dark");
    let mut device = rig.device().clone();
    let at = rig.core().now().0;
    device.link = LinkState::Lost { at };
    set_stale(
        &mut device.pause_when_taken_off,
        dc_core::Freshness::Stale { since: at },
    );
    let page = rig.painted_page(&device, SubPage::Controls);
    assert!(page.has("Pause when you take them off"));
    assert!(page.has("Last known: on"));
    assert!(!page.has("The headphones pause the music themselves."));
    // A model without the setting has no Wearing group at all.
    let mut device = rig.device().clone();
    device.pause_when_taken_off = Reading::Unsupported {
        reason: "not on this model".to_owned(),
    };
    let page = rig.painted_page(&device, SubPage::Controls);
    assert!(!page.has("Wearing"));
    assert!(!page.has("Pause when you take them off"));
}

// derived-doc (commit 2428585): design/mock/index.html:729-731 (Battery: the Auto power off row and the footnote);
// "Charging notifications" is M4 (G13).
#[test]
fn battery_page_has_the_auto_power_off_row_and_its_footnote() {
    let rig = Rig::state("battery.dark");
    assert!(rig.has("Page title: Battery"));
    assert!(rig.has("Auto power off"));
    assert!(!rig.has("Charging notifications"), "G13");
    assert!(rig.has("Battery levels are read from the device itself, not estimated."));
    assert!(
        rig.painted_texts()
            .iter()
            .any(|(t, ..)| t
                == "Pauses, then powers off, when you take the headphones off. No timer.")
    );
}

// derived-doc (commit 2428585): design/mock/index.html:733 (About: Model, Firmware, the footnote), :451 (2.5.0);
// Serial number and Support status are G4.
#[test]
fn about_shows_firmware_2_5_0() {
    let rig = Rig::state("about.dark");
    assert!(rig.has("Page title: About"));
    assert!(rig.has("Model"));
    assert!(rig.has("Sony WH-1000XM4"));
    assert!(rig.has("Firmware"));
    assert!(rig.has("2.5.0"));
    assert!(rig.has("Firmware updates are done in the maker's app for now."));
    assert!(!rig.has("Serial number"), "G4");
    assert!(!rig.has("Support status"), "G4");
}

// derived-doc (commit 2428585): design/mock/index.html:705-718, :850 (the banner above the page), :628 (the lost
// link). The banner is drawn from the same view data as the device page's, and the controls are
// off with the last values still shown as the last known ones.
#[test]
fn sound_dark_stale_shows_the_banner_and_disables_the_controls() {
    let mut rig = Rig::state("sound.dark.stale");
    assert!(rig.has("Connection lost at 14:29."));
    // derived-doc: design/mock/index.html:1573 `fBanner` (New features, approved 2026-12-05).
    assert!(rig.has("Turn Studio Cans on or bring them closer, then connect."));
    assert_eq!(rig.sliders().len(), 6);
    assert!(rig.sliders().iter().all(|(_, disabled, _)| *disabled));
    assert!(rig.disabled("Custom"));
    assert_eq!(rig.selected("Custom"), Some(true), "the last known preset");
    let dsee = switch_drawn(&rig, "DSEE Extreme");
    assert!(!dsee.enabled && dsee.on, "{dsee:?}");
    // A click sends nothing and leaves no refusal behind.
    let id = rig.device().id;
    rig.click("DSEE Extreme");
    rig.click("Bright");
    assert!(!rig.core().write_pending(id));
    assert_eq!(rig.core().write_refusal(id), None);
}

#[test]
fn a_reconnecting_link_shows_its_banner_on_a_sub_page() {
    let mut rig = Rig::state("headphones.dark.reconnecting");
    rig.show(Screen::Sub(SubPage::Controls));
    // The sidebar says "Reconnecting…" as well: the page's own banner has the second sentence.
    assert!(rig.has("Values below are from"));
    let drawn = rig.drawn_switches();
    assert!(
        !drawn.is_empty() && drawn.iter().all(|s| !s.enabled),
        "{drawn:?}"
    );
}

// derived-doc: docs/m2-mock-gaps.md G8 (a refused write shows on the control of that setting) and
// G40 (under its group).
#[test]
fn a_refusal_shows_only_under_the_group_of_its_setting() {
    let mut rig = Rig::state("sound.dark");
    let pal = palette(Mode::Dark, Material::Solid);
    let busy = ApiError::ControlChannelBusy;
    // design/mock/NOTES.md "Strips and reasons" item 9: the text as a sentence.
    let text = "Another app is using the device's control channel; close it and try again.";
    rig.refuse_write(Setting::Dsee(false), busy.clone());
    let lines: Vec<_> = rig
        .painted_texts()
        .into_iter()
        .filter(|(t, ..)| *t == text)
        .collect();
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!(lines[0].1, pal.red_text);
    assert!(
        lines[0].2.y > rig.rect_of("Enhancements").bottom(),
        "under the Enhancements group"
    );
    // The other page does not show it.
    rig.show(Screen::Sub(SubPage::Battery));
    assert!(rig.painted_texts().iter().all(|(t, ..)| *t != text));
    // A refusal of the equalizer is above the Enhancements group, and not under DSEE.
    let mut rig = Rig::state("sound.dark");
    rig.refuse_write(Setting::EqBands([0; 6]), busy);
    let lines: Vec<_> = rig
        .painted_texts()
        .into_iter()
        .filter(|(t, ..)| *t == text)
        .collect();
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].2.y < rig.rect_of("Enhancements").top());
    // A refusal of the listening mode is not a sub page's.
    let mut rig = Rig::state("sound.dark");
    rig.refuse_write(
        Setting::Listening(dc_api::NcAsmSetting {
            mode: dc_api::ListeningMode::Off,
            focus_on_voice: true,
            ambient_level: 12,
        }),
        ApiError::ControlChannelBusy,
    );
    assert!(rig.painted_texts().iter().all(|(t, ..)| *t != text));
}

#[cfg(feature = "snapshots")]
mod snapshots {
    use super::*;

    /// A sub page of the checklist in both themes, against `tests/snapshots/sub_<name>_<theme>.png`.
    fn pair(name: &str, id: &str) {
        let mut results = egui_kittest::SnapshotResults::new();
        for theme in ["dark", "light"] {
            let (screen, variant) = id.split_once('.').map_or((id, ""), |(s, v)| (s, v));
            let state = if variant.is_empty() {
                format!("{screen}.{theme}")
            } else {
                format!("{screen}.{theme}.{variant}")
            };
            let mut rig = Rig::state(&state);
            rig.snapshot(&format!("sub_{name}_{theme}"));
            results.extend(rig.take_snapshot_results());
        }
    }

    #[test]
    fn sound() {
        pair("sound", "sound");
    }

    #[test]
    fn sound_stale() {
        pair("sound_stale", "sound.stale");
    }

    #[test]
    fn controls() {
        pair("controls", "controls");
    }

    #[test]
    fn battery() {
        pair("battery", "battery");
    }

    #[test]
    fn about() {
        pair("about", "about");
    }

    #[test]
    fn about_earlier() {
        pair("about_earlier", "about.earlier");
    }

    /// The Controls page `wait_ms` after a click on the pause switch, in both themes, against
    /// `tests/snapshots/<name>_<theme>.png` (design/mock/index.html scenes ear-sony-wait and
    /// ear-sony-failed, approved by the coordinator 2026-12-05).
    fn pause_after_click(name: &str, fixture: &str, wait_ms: i64) {
        let mut results = egui_kittest::SnapshotResults::new();
        for (theme, mode) in [("dark", ThemeMode::Dark), ("light", ThemeMode::Light)] {
            let mut rig = Rig::new(fixture, ReplayOptions::default(), mode);
            rig.at("14:28:01");
            rig.show(Screen::Sub(SubPage::Controls));
            rig.click("Pause when you take them off");
            rig.advance_ms(wait_ms);
            rig.snapshot(&format!("{name}_{theme}"));
            results.extend(rig.take_snapshot_results());
        }
    }

    #[test]
    fn pause_waiting() {
        pause_after_click("ear_sony_wait", "xm4_mock_write_pause_derived.txt", 200);
    }

    #[test]
    fn pause_not_confirmed() {
        pause_after_click(
            "ear_sony_failed",
            "xm4_mock_write_pause_never_derived.txt",
            6_000,
        );
    }

    // Not connected: "Last known: on" and a dash (design/mock/index.html `pageSub` "controls").
    #[test]
    fn pause_last_known() {
        let rig = Rig::state("controls.dark");
        let mut device = rig.device().clone();
        let at = rig.core().now().0;
        device.link = LinkState::Lost { at };
        set_stale(
            &mut device.pause_when_taken_off,
            dc_core::Freshness::Stale { since: at },
        );
        rig::snapshot_screen("ear_sony_last_known", 900.0, |ui, svgs, pal| {
            dc_app::screens::sub::show(ui, rig.core(), &device, SubPage::Controls, svgs, pal);
        });
    }

    // The Sound page over values kept while connecting again (G41), as the mock's Reconnecting
    // banner (design/mock/index.html:629) over the page.
    #[test]
    fn sound_connecting_over_old_values() {
        let (rig, device) = connecting_over_old_values();
        rig::snapshot_screen("connecting_sound", 900.0, |ui, svgs, pal| {
            dc_app::screens::sub::show(ui, rig.core(), &device, SubPage::Sound, svgs, pal);
        });
    }
}

// derived-upstream: the SET is sonySocketV1.js:setEqualizerPreset, c7d169b, bytes in
// `xm4_mock_write_eq_preset_derived.txt` (a frame the session does not expect drops the link).
#[test]
fn a_preset_click_writes_the_preset_and_shows_it_once_confirmed() {
    let mut rig = on_sub("xm4_mock_write_eq_preset_derived.txt", SubPage::Sound);
    let id = rig.device().id;
    assert_eq!(rig.selected("Custom"), Some(true));
    rig.click("Bright");
    assert!(rig.core().write_pending(id), "one write is waiting");
    rig.advance_ms(10);
    assert!(connected(&rig), "the SET was not the one the fixture has");
    match equalizer(&rig) {
        WriteState::Pending { requested, .. } => assert_eq!(requested.preset, EqPreset::Bright),
        other @ (WriteState::Confirmed(_) | WriteState::NotConfirmed { .. }) => panic!("{other:?}"),
    }
    assert_eq!(
        rig.selected("Custom"),
        Some(true),
        "nothing is shown as applied yet"
    );
    rig.at("14:28:02");
    assert!(matches!(equalizer(&rig), WriteState::Confirmed(_)));
    assert_eq!(rig.selected("Bright"), Some(true));
}

// derived-doc: docs/m2-mock-gaps.md G8 (values from an earlier link on a live link are old, never
// current: the device page's capsule says "Connected · values from 14:29"). Sub pages have no
// capsule, so they draw that line, from the same view data (`fresh_line`), above the page.
#[test]
fn values_from_an_earlier_link_are_marked_old_on_every_sub_page() {
    for page in [
        SubPage::Sound,
        SubPage::Controls,
        SubPage::Battery,
        SubPage::About,
    ] {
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
        rig.show(Screen::Sub(page));
        assert!(connected(&rig), "{:?}", rig.device().link);
        assert!(
            rig.has("Connected · values from 14:29"),
            "{page:?} marks its values as old"
        );
        // The sidebar row's label is longer; the page's own note is exactly the shared line.
        assert_eq!(
            rig.count("Connected · values from 14:29"),
            1,
            "{page:?} draws the freshness line of the device page, and no other copy"
        );
        let drawn = rig.drawn_switches();
        assert!(drawn.iter().all(|s| !s.enabled), "{drawn:?}");
    }
}

#[test]
fn current_values_are_not_marked_old() {
    let rig = Rig::state("sound.dark");
    assert!(!rig.has("values from"));
}

// derived-doc: docs/m2-mock-gaps.md G8 and G40 (a value still from an earlier link is never drawn
// as current, even when other readings of the link are). The XM4 answers its init requests one by
// one, so for a moment a link is current while one reading is not.
#[test]
fn a_single_old_reading_on_a_current_link_is_marked_on_its_page() {
    let rig = Rig::state("sound.dark");
    let since = rig.core().now().0;
    let stale = dc_core::Freshness::Stale { since };
    let marked = |texts: &[String]| texts.iter().any(|t| t.starts_with("Values from "));
    let mut cases = Vec::new();
    for page in [
        SubPage::Sound,
        SubPage::Controls,
        SubPage::Battery,
        SubPage::About,
    ] {
        let mut device = rig.device().clone();
        match page {
            SubPage::Sound => set_stale(&mut device.dsee, stale),
            SubPage::Controls => set_stale(&mut device.speak_to_chat, stale),
            SubPage::Battery => set_stale(&mut device.auto_power_off, stale),
            SubPage::About => set_stale(&mut device.firmware, stale),
            // The loop above lists the Sony v1 pages only; a Galaxy page has no Sony reading,
            // the Microphone and Connection pages read the sound system, not the device, and
            // Touch Controls is a v2 device's page (tests/sony_touch.rs).
            SubPage::GalaxyNoise
            | SubPage::GalaxySound
            | SubPage::GalaxyAmbient
            | SubPage::GalaxyControls
            | SubPage::GalaxyEar
            | SubPage::Microphone
            | SubPage::SoundCorrection
            | SubPage::SoundPresets
            | SubPage::Connection
            | SubPage::SonyTouch
            | SubPage::OppoTouch
            | SubPage::TryIt => continue,
        }
        cases.push((page, device));
    }
    for (page, device) in &cases {
        assert!(
            matches!(
                dc_app::view::device::link_view(device),
                dc_app::view::device::LinkView::Live { .. }
                    | dc_app::view::device::LinkView::Snapshot { .. }
            ),
            "the link is current while one reading is not"
        );
        assert!(
            marked(&rig.painted_page(device, *page).texts),
            "{page:?} marks the old reading"
        );
        assert!(
            !marked(&rig.painted_page(rig.device(), *page).texts),
            "{page:?} marks nothing when every reading is current"
        );
    }
}

fn set_stale<T>(reading: &mut Reading<T>, stale: dc_core::Freshness) {
    if let Reading::Value { freshness, .. } = reading {
        *freshness = stale;
    }
}

// derived-doc: docs/m2-mock-gaps.md G40(h). Sound reads two readings; the equalizer alone being
// old (DSEE current) must still mark the page.
#[test]
fn an_old_equalizer_alone_marks_the_sound_page() {
    let rig = Rig::state("sound.dark");
    let mut device = rig.device().clone();
    set_stale(
        &mut device.equalizer,
        dc_core::Freshness::Stale {
            since: rig.core().now().0,
        },
    );
    let texts = rig.painted_page(&device, SubPage::Sound).texts;
    assert!(texts.iter().any(|t| t.starts_with("Values from ")));
}

#[cfg(feature = "snapshots")]
mod ink {
    use super::*;

    // derived-doc: design/mock/index.html:310-314 (`.eq`: 230 high, padding 22 20 10; the band's
    // range input has the browser's 2 px margin and is 149 high), :273-275 (`.slider-row`:
    // padding 6 16 16, as tall as its text; the label and the value shrink with the 100 % wide
    // range input, so the track starts at x 468.8 and the thumb of +2 is at 774..=797), commit
    // 2428585. Observed in `design/compare/sound.dark.mock.png` (Google Chrome 142, Linux,
    // 2026-11-30): the "400" label's ink rows 388..=395, the "Clear Bass" label's top row 419, the
    // Clear Bass thumb's first column 774, the "Enhancements" title's top row 508.
    #[test]
    fn the_sound_page_is_laid_out_as_the_mocks_is() {
        let mut rig = Rig::state("sound.dark");
        let freq = rig
            .ink_rows(420..470, 375..405, 120)
            .expect("the 400 label");
        let label = rig
            .ink_rows(372..470, 400..460, 120)
            .expect("the Clear Bass label");
        let thumb = rig
            .first_ink_column(480..1040, 400..460, 235)
            .expect("the Clear Bass thumb");
        let title = rig
            .ink_rows(360..560, 500..545, 200)
            .expect("the Enhancements title");
        assert!(
            freq.0.abs_diff(388) <= 1 && freq.1.abs_diff(395) <= 1,
            "{freq:?}"
        );
        assert!(label.0.abs_diff(419) <= 1, "{label:?}");
        assert!(thumb.abs_diff(774) <= 1, "{thumb}");
        // Two text boxes above it (the page title and the footnote) are rounded to whole pixels by
        // the browser and not by egui (gap G44): up to 1 px each. The row bug was 8 px.
        assert!(title.0.abs_diff(508) <= 2, "{title:?}");
    }

    // derived-doc: design/mock/index.html:312 (`.eq-band input`: 150 high in a column that leaves
    // 149 once the browser's 2 px margins are taken), :193 (6 px track), commit 2428585. Observed
    // in `design/compare/sound.light.mock.png` (Google Chrome 142, Linux, 2026-11-30): at the first
    // band's column (x 440) the track, which is the only thing there but the thumb, spans rows
    // 226..=374, 149 high; the card is white there. The slider took a fixed 150 before.
    #[test]
    fn an_eq_band_track_fills_its_slot_and_no_more() {
        let mut rig = Rig::state("sound.light");
        let rows: Vec<(u32, u32)> = (215..382).map(|y| (440, y)).collect();
        let pixels = rig.pixels(&rows);
        let covered: Vec<u32> = rows
            .iter()
            .zip(&pixels)
            .filter(|(_, p)| p.iter().any(|&c| c < 252))
            .map(|(&(_, y), _)| y)
            .collect();
        let (first, last) = (covered[0], covered[covered.len() - 1]);
        assert_eq!(last - first + 1, 149, "{first}..={last}");
    }

    // derived-doc: design/mock/index.html:196 (`input:disabled { opacity: .4 }` fades the whole
    // input, so its opaque white thumb hides its own shadow), commit 2428585. Observed in
    // `design/compare/sound.light.stale.mock.png` (Google Chrome 142, Linux, 2026-11-30): the
    // disabled Clear Bass thumb is a flat disc of 40 % white over the card, which is white, so
    // its centre is (255, 255, 255). The shadow showed through it before.
    #[test]
    fn a_disabled_thumb_is_a_flat_pale_disc() {
        // Observed in `sound.dark.stale.mock.png` (same capture): the dark thumb is 40 % white
        // over the group's (48, 48, 48), centre (130, 130, 130) within 2 levels.
        for (id, want) in [("sound.light.stale", 255_i32), ("sound.dark.stale", 130)] {
            let mut rig = Rig::state(id);
            // The centre of the Clear Bass thumb (+2) with the banner above.
            let [centre] = rig.pixels(&[(786, 507)])[..] else {
                panic!("one pixel was asked for");
            };
            assert!(
                centre.iter().all(|&c| (i32::from(c) - want).abs() <= 2),
                "{id}: {centre:?}"
            );
        }
    }
}
/// The rig's lost XM4 as it is when the user connects again: the link is `Connecting`, and dc-api
/// keeps the values of the earlier link (supervisor.rs `connecting` changes only the link), which
/// went stale at 14:29 when the link was lost.
fn connecting_over_old_values() -> (Rig, dc_api::DeviceSnapshot) {
    let rig = Rig::state("headphones.dark.stale");
    let mut device = rig.device().clone();
    assert!(matches!(device.link, LinkState::Lost { .. }));
    device.link = LinkState::Connecting;
    (rig, device)
}

const SUB_PAGES: [SubPage; 4] = [
    SubPage::Sound,
    SubPage::Controls,
    SubPage::Battery,
    SubPage::About,
];

// derived-doc: design/mock/index.html:885, commit 49b3c2b (the Reconnecting banner: "Reconnecting…" and "Values
// below are from 14:29."), commit 2428585. While a connection attempt runs over values from the
// earlier link, every sub page marks them old with that banner.
#[test]
fn connecting_over_old_values_marks_them_old_on_every_sub_page() {
    let (rig, device) = connecting_over_old_values();
    for page in SUB_PAGES {
        let painted = rig.painted_page(&device, page);
        assert!(
            painted.has("Reconnecting… Values below are from 14:29. Controls come back when Studio Cans answers."),
            "{page:?} dates its old values: {:?}",
            painted.texts
        );
        assert!(painted.has_warn_banner(), "{page:?} draws a Warn banner");
    }
}

// G41: with no values from an earlier link there is nothing to mark. The guard sees a banner
// drawn by mistake: the banner is one text that starts with its bold lead, and it is a Warn one.
#[test]
fn connecting_with_no_earlier_values_marks_nothing_on_any_sub_page() {
    let (rig, old) = connecting_over_old_values();
    let mut device =
        dc_api::DeviceSnapshot::not_connected(old.id, old.name.clone(), old.model, old.class);
    device.link = LinkState::Connecting;
    for page in SUB_PAGES {
        let painted = rig.painted_page(&device, page);
        assert!(
            !painted.texts.iter().any(|t| t.starts_with("Reconnecting…")
                || t.contains("values from")
                || t.starts_with("Values ")
                || t.contains("Values below")),
            "{page:?} has no old values to mark: {:?}",
            painted.texts
        );
        assert!(!painted.has_warn_banner(), "{page:?} draws no Warn banner");
    }
}

// derived-doc: docs/m2-mock-gaps.md G40(h). Controls draws Speak-to-Chat and pause when taken
// off; the pause reading alone being old (Speak-to-Chat current) must still mark the page.
#[test]
fn an_old_pause_setting_alone_marks_the_controls_page() {
    let rig = Rig::state("controls.dark");
    let mut device = rig.device().clone();
    set_stale(
        &mut device.pause_when_taken_off,
        dc_core::Freshness::Stale {
            since: rig.core().now().0,
        },
    );
    let texts = rig.painted_page(&device, SubPage::Controls).texts;
    assert!(
        texts.iter().any(|t| t.starts_with("Values from ")),
        "{texts:?}"
    );
}

// derived-doc: design/mock/index.html:629 and docs/m2-mock-gaps.md G40(h), G41. The time a banner
// names is the newest of the readings the page draws, never newer: after two drops the readings
// carry different times, and a reading these pages do not draw (`paired_hosts`, drawn only on Connection) is newer than all of them.
// Sound draws the equalizer (14:05) and DSEE (14:10), Controls Speak-to-Chat (14:20) and pause
// when taken off (14:18), Battery auto power off (14:15), About the firmware (14:00).
#[test]
fn a_sub_page_dates_its_banner_by_the_readings_it_draws() {
    let rig = Rig::state("headphones.dark.stale");
    let base = mixed_drops(rig.device(), rig.core().now().0);
    let t = |h: &str| Timestamp::from_millis(jiff_ms(h));
    let cases = [
        (SubPage::Sound, "14:10"),
        (SubPage::Controls, "14:20"),
        (SubPage::Battery, "14:15"),
        (SubPage::About, "14:00"),
    ];
    for (link, banner) in [
        (
            LinkState::Connecting,
            "Reconnecting… Values below are from {}. Controls come back when Studio Cans answers.",
        ),
        (
            LinkState::Reconnecting {
                lost_at: t("2026-11-25T14:29:00Z"),
            },
            "Reconnecting… Values below are from {}. Controls come back when Studio Cans answers.",
        ),
        (
            LinkState::Connected {
                since: t("2026-11-25T14:31:00Z"),
            },
            "Connected · values from {}",
        ),
    ] {
        let mut device = base.clone();
        device.link = link;
        for (page, time) in cases {
            let painted = rig.painted_page(&device, page);
            let want = banner.replace("{}", time);
            assert!(
                painted.has(&want),
                "{link:?} {page:?}: want {want:?} in {:?}",
                painted.texts
            );
        }
    }
}

fn jiff_ms(rfc3339: &str) -> i64 {
    rfc3339
        .parse::<jiff::Timestamp>()
        .map_or(0, jiff::Timestamp::as_millisecond)
}
