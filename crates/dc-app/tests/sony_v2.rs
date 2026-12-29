//! A Sony protocol v2 device (a WH-1000XM5) through the app's pages: its settings on the device
//! page (G141, `view::brands::sonyv2`; design/mock/brands/sonyv2.js), with Touch Controls (G124),
//! Connection and About under More. Touch Controls itself is `tests/sony_touch.rs`. The WH-1000XM6
//! and WF-1000XM6 sessions, and that of the WH-1000XM4C, are written by `fixtures/gen_sony_xm6.py`; their values are the mock's.
//!
//! The session is `fixtures/sony_v2_xm5_init_derived.txt`, a copy of
//! `crates/dc-api/tests/fixtures/xm5_init_derived.txt` (derived-upstream, sonySocketV2.js,
//! c7d169b; its values are synthetic, not observed). Every expected value is that fixture's (its
//! header names them), every text the mock's; none is output of the app.

mod rig;

use dc_api::desktop::service::{CodecCommand, Command};
use dc_api::testing::ReplayOptions;
use dc_app::route::{Route, SubPage};
use dc_core::Reading;
use rig::{Rig, Screen, ThemeMode};

/// What a page says in place of settings the app does not draw.
const NOTICE: &str = "Settings for this model aren't in the app yet; use the `dcx` CLI";

fn xm5() -> Rig {
    let mut rig = Rig::new(
        "sony_v2_xm5_init_derived.txt",
        ReplayOptions::default(),
        ThemeMode::Dark,
    );
    rig.at("14:28:02");
    rig
}

// Scene `sonyv2`: every setting shows what the headphones confirmed (rule A5), in place of the
// notice (G141, which closes G66).
#[test]
fn a_v2_device_page_shows_its_settings() {
    let mut rig = xm5();
    rig.show(Screen::Device);
    assert!(rig.has("Studio Cans"), "the device is listed");
    assert!(!rig.has(NOTICE), "no notice beside the settings");
    // derived-upstream: the fixture's 67 17 (Ambient, voice on, level 12), as
    // dc-api tests/v2.rs `assert_xm5_rest`.
    assert!(rig.has("Listening mode"));
    assert!(rig.has("Ambient level"));
    assert!(rig.switch_on("Focus on voice"));
    // derived-upstream: 57 00 10 06 (Bright, Clear Bass 0, bands 2 3 0 -1 1).
    assert_eq!(rig.selected("Preset: Bright"), Some(true));
    assert_eq!(rig.selected("Preset: Off"), Some(false));
    let sliders: Vec<f64> = rig
        .sliders()
        .into_iter()
        .map(|(_, _, value)| value)
        .collect();
    assert_eq!(sliders, [12.0, 2.0, 3.0, 0.0, -1.0, 1.0, 0.0]);
    // derived-upstream: e7 01 01, f7 01 00, 27 05 10, f7 0c 01, fb 0c 01 02.
    assert!(rig.switch_on("DSEE"));
    assert!(rig.switch_on("Pause when you take them off"));
    assert!(rig.switch_on("Auto power off"));
    assert!(!rig.switch_on("Speak-to-Chat"));
    assert_eq!(rig.selected("Sensitivity: High"), Some(true));
    assert_eq!(rig.selected("Duration: Long"), Some(true));
    // A setting the wire guard turns off keeps its row, with dc-api's reason and no value.
    let Reading::Unsupported { reason } = &rig.device().voice_notifications else {
        panic!("voice notifications have a value");
    };
    assert_eq!(
        rig.subs_of("Voice notifications"),
        [dc_app::view::kit::sentence(reason)]
    );
}

// More: Touch Controls (the WH-1000XM5 has the noise control cycle, G124), Connection and About.
#[test]
fn a_v2_device_page_has_touch_controls_connection_and_about_by_model() {
    let mut rig = xm5();
    rig.show(Screen::Device);
    assert_eq!(rig.count("More"), 1, "one More group");
    for row in ["Touch Controls", "Connection", "About"] {
        assert_eq!(rig.count(row), 1, "{row}");
    }
    // A v2 model with neither touch setting has no Touch Controls row (the Sony ULT;
    // derived-upstream: deviceConfigs/Sony-ULT.js, c7d169b, has neither flag).
    let mut ult = rig.device().clone();
    ult.model = Some("Sony ULT");
    let painted = rig::painted_screen(ThemeMode::Dark, |ui, svgs, pal| {
        dc_app::screens::headphones::show(ui, rig.core(), &ult, svgs, pal);
    });
    assert!(!painted.has(NOTICE));
    assert!(painted.has("Listening mode"));
    assert!(painted.has("More"));
    assert!(painted.has("Connection"));
    assert!(painted.has("About"));
    assert!(!painted.has("Touch Controls"));
    assert!(!painted.has("Equalizer"), "the model has none");
}

// our rule A1: what the session read is shown: the battery the init exchange delivered.
#[test]
fn a_v2_device_page_still_shows_what_the_session_read() {
    let mut rig = xm5();
    rig.show(Screen::Device);
    assert!(rig.has("80%"), "the battery the session read");
}

// The WH-1000XM4's sub pages are not this device's: its settings are on its page.
#[test]
fn a_v1_settings_page_of_a_v2_device_goes_to_the_device_page() {
    for page in [SubPage::Sound, SubPage::Controls, SubPage::Battery] {
        let mut rig = xm5();
        rig.show(Screen::Sub(page));
        assert_eq!(rig.route(), Route::Device(rig.device().id), "{page:?}");
    }
}

// Scenes `codec` and `devices`: the Connection page draws its groups on a v2 device too.
#[test]
fn a_v2_connection_page_draws_its_groups() {
    let mut rig = xm5();
    rig.show(Screen::Sub(SubPage::Connection));
    assert!(!rig.has(NOTICE));
    assert!(rig.has(dc_app::view::connection::devices::GROUP));
    assert!(rig.has(dc_app::view::connection::devices::ADDRESS));
}

// The About row opens the About page, which draws the model and the firmware
// the session read, and no control.
#[test]
fn a_v2_about_page_with_touch_controls_shows_what_was_read() {
    let mut rig = xm5();
    rig.show(Screen::Sub(SubPage::About));
    assert!(!rig.has(NOTICE));
    assert!(rig.has("Firmware"));
    assert!(rig.has("1.2.3"), "the firmware the init exchange delivered");
    assert!(rig.drawn_switches().is_empty(), "no switch");
    assert_eq!(rig.sliders().len(), 0);
}

/// A WH-1000XM6 or WF-1000XM6 session on the device page, in a window that shows all of it.
fn xm6_page(fixture: &str, mode: ThemeMode) -> Rig {
    let mut rig = Rig::new(fixture, ReplayOptions::default(), mode);
    rig.at("14:28:01");
    rig.show(Screen::Device);
    rig.resize(1140.0, 2800.0, 1.0);
    rig
}

const XM6: &str = "sony_v2_xm6_init_derived.txt";
const XM6_NC: &str = "sony_v2_xm6_nc_write_derived.txt";
const XM6_BAND: &str = "sony_v2_xm6_band_write_derived.txt";
const WF_XM6: &str = "sony_v2_wf_xm6_init_derived.txt";

// Scene `sonyv2-xm6`: the ambient level, then the ten bands; the preset is shown.
#[test]
fn the_xm6_headphones_draw_their_ten_bands() {
    let rig = xm6_page(XM6, ThemeMode::Dark);
    let sliders: Vec<f64> = rig.sliders().iter().map(|(_, _, value)| *value).collect();
    assert_eq!(
        sliders,
        [12.0, 4.0, 3.0, 1.0, 0.0, 0.0, -1.0, 0.0, 2.0, 3.0, 1.0]
    );
    assert!(rig.sliders().iter().all(|(_, off, _)| !off));
    assert!(rig.has("Custom"));
    assert!(rig.has("A change to a band selects the Custom preset."));
}

// A row is 54 high and its slider 32: 6 above, 16 below, and the input's 6 with its 2 of margin at
// both sides (design/mock/index.html, `.row`, `.slider-row`, `input[type=range]`).
#[test]
fn a_slider_row_is_as_high_as_in_the_mock() {
    let rig = xm6_page(XM6, ThemeMode::Dark);
    let tops: Vec<f32> = rig.sliders().iter().map(|(r, _, _)| r.top()).collect();
    for pair in tops.windows(2).skip(1) {
        let [upper, lower] = pair else { continue };
        assert!((lower - upper - 86.0).abs() < 0.5, "{tops:?}");
    }
}

// Scene `sonyv2-xm6`, a click on the strip: the frame is the fixture's, and the page follows the
// read-back (rule A5).
#[test]
fn the_xm6_noise_control_changes_from_the_strip() {
    let mut rig = xm6_page(XM6_NC, ThemeMode::Dark);
    assert_eq!(rig.selected("Ambient Sound"), Some(true));
    rig.click("Noise Cancelling");
    rig.advance_ms(100);
    assert_eq!(rig.selected("Noise Cancelling"), Some(true));
    assert!(!rig.has("Ambient level"), "the level is Ambient Sound's");
}

// Scene `sonyv2-xm6`, a band let go at its end.
#[test]
fn an_xm6_band_changes_from_its_slider() {
    let mut rig = xm6_page(XM6_BAND, ThemeMode::Dark);
    // After the ambient level: 31, 63, 125, 250, 500 Hz, then 1 kHz.
    let at = rig.drag_nth_slider_to_max(6);
    rig.release_at(at);
    rig.advance_ms(100);
    let bands: Vec<f64> = rig.sliders().iter().skip(1).map(|(_, _, v)| *v).collect();
    assert_eq!(bands, [4.0, 3.0, 1.0, 0.0, 0.0, 6.0, 0.0, 2.0, 3.0, 1.0]);
}

// The WF-1000XM6 has the page of the WH-1000XM6 (scene `sonyv2-xm6`) since 2026-12-25; scene
// `sonyv2-xm6-buds`, values and reasons, was its page while it was only read.
#[test]
fn the_xm6_earbuds_have_the_controls_of_the_headphones() {
    let rig = xm6_page(WF_XM6, ThemeMode::Dark);
    assert_eq!(rig.sliders().len(), 11, "the ambient level and ten bands");
    assert!(rig.has("Noise Cancelling"), "the strip");
    for preset in ["Off", "Heavy", "Clear", "Hard", "Soft"] {
        assert!(!rig.disabled(&format!("Preset: {preset}")), "{preset}");
    }
    assert!(rig.has("Preset: Custom. No option is selected."));
}

// The WH-1000XM4C (scene `sonyv2-readonly` until 2026-12-25): what two owners have can be changed,
// the rest is a value with its reason.
#[test]
fn the_xm4c_changes_what_two_sources_have() {
    let rig = xm6_page(XM4C, ThemeMode::Dark);
    assert_eq!(rig.sliders().len(), 11);
    assert!(rig.has("Noise Cancelling") && !rig.has("Wind"));
    let titles: Vec<String> = rig.drawn_switches().into_iter().map(|s| s.title).collect();
    assert_eq!(titles, ["Focus on voice", "DSEE", "Auto power off"]);
    let why = dc_api::sony::refuses_pause("WH-1000XM4C").expect("only read");
    assert_eq!(
        rig.subs_of("Pause when you take them off"),
        [why.to_owned()]
    );
}

const XM4C: &str = "sony_v2_xm4c_init_derived.txt";
const CLIP: &str = "sony_v2_clip_init_derived.txt";

// The LinkBuds Clip was only read until 2026-12-28 (scene `sonyv2-clip`). It has no noise control.
#[test]
fn the_linkbuds_clip_has_its_controls() {
    let rig = xm6_page(CLIP, ThemeMode::Dark);
    assert!(!rig.has(dc_app::view::device::NO_SETTINGS_YET), "no notice");
    assert_eq!(rig.sliders().len(), 10);
    assert!(!rig.disabled("Preset: Heavy"));
    assert!(rig.has("Preset: Custom. No option is selected."));
    let titles: Vec<String> = rig.drawn_switches().into_iter().map(|s| s.title).collect();
    assert_eq!(titles, ["DSEE"]);
    assert!(!rig.has("Noise Cancelling"), "no strip");
}

const OWN: &str = "sony_v2_own_derived.txt";
const OWN_REFUSED: &str = "sony_v2_own_refused_derived.txt";
const CLIP_OWN: &str = "sony_v2_clip_own_derived.txt";

// Scene `sonyv2-own`: the groups of what the device lists itself, with its answers (gen_sony_listed.py).
#[test]
fn what_the_device_lists_itself_is_on_its_page() {
    let rig = xm6_page(OWN, ThemeMode::Dark);
    for title in ["Music", "Ways of listening", "Touch and gestures", "Calls"] {
        assert!(rig.has(title), "{title}");
    }
    assert!(rig.has("LDAC"));
    assert!(!rig.switch_on("Background music"));
    assert_eq!(rig.selected("Room: Medium"), Some(true));
    assert!(rig.switch_on("Touch controls"));
    assert_eq!(rig.selected("Tap sensitivity: Low"), Some(true));
    assert!(!rig.switch_on("Hear your own voice in calls"));
    assert!(!rig.switch_on("Battery care"));
}

// Scene `sonyv2-own-refused`. The device says that it would not take it now: nothing is changed, and the row says why.
#[test]
fn a_way_of_listening_the_device_refuses_stays_off_and_says_why() {
    let mut rig = xm6_page(OWN_REFUSED, ThemeMode::Dark);
    refuse_cinema(&mut rig);
    assert!(!rig.switch_on("Cinema"));
    let why = "The headphones say that this is not available now.";
    let shown = rig.painted_texts();
    assert!(shown.iter().any(|(text, ..)| text.starts_with(why)));
    // `E8` would be the change
    let changed = |sent: &Vec<u8>| sent.get(7) == Some(&0xE8);
    assert!(!rig.written_chunks().iter().any(changed));
}

fn refuse_cinema(rig: &mut Rig) {
    rig.click_switch("Cinema");
    rig.advance_ms(100);
}

// The LinkBuds Clip with the settings a real one lists (mos9527, WF-LC900 on firmware 2.0.3).
#[test]
fn the_linkbuds_clip_has_what_it_lists() {
    let rig = xm6_page(CLIP_OWN, ThemeMode::Dark);
    let titles: Vec<String> = rig.drawn_switches().into_iter().map(|s| s.title).collect();
    assert_eq!(
        titles,
        [
            "DSEE",
            "Adaptive volume",
            "Background music",
            "Voice boost",
            "Less sound for others"
        ]
    );
    assert_eq!(rig.selected("Room: Large"), Some(true));
    assert!(!rig.has("Cinema"));
}

#[cfg(feature = "snapshots")]
mod snapshots {
    use super::*;

    fn pair(name: &str, fixture: &str, steps: impl Fn(&mut Rig)) {
        let mut results = egui_kittest::SnapshotResults::new();
        for (mode, theme) in [(ThemeMode::Dark, "dark"), (ThemeMode::Light, "light")] {
            let mut rig = xm6_page(fixture, mode);
            steps(&mut rig);
            rig.snapshot(&format!("{name}_{theme}"));
            results.extend(rig.take_snapshot_results());
        }
    }

    #[test]
    fn sonyv2_xm6() {
        pair("sonyv2_xm6", XM6, |_| {});
    }

    #[test]
    fn sonyv2_xm6_mode_wait() {
        pair("sonyv2_xm6_mode_wait", XM6_NC, |rig| {
            rig.click("Noise Cancelling");
            rig.advance_ms(5);
        });
    }

    #[test]
    fn sonyv2_xm6_buds() {
        pair("sonyv2_xm6_buds", WF_XM6, |_| {});
    }

    #[test]
    fn sonyv2_own() {
        pair("sonyv2_own", OWN, |_| {});
    }

    #[test]
    fn sonyv2_own_refused() {
        pair("sonyv2_own_refused", OWN_REFUSED, refuse_cinema);
    }

    #[test]
    fn sonyv2_clip() {
        pair("sonyv2_clip", CLIP_OWN, |_| {});
    }

    #[test]
    fn sonyv2_readonly() {
        pair("sonyv2_readonly", XM4C, |_| {});
    }
}

// The row and the page of a v2 device show the codec, so the sound system is read for it, as for a
// v1 device (tests/connection.rs).
#[test]
fn a_v2_device_reads_its_codec() {
    for screen in [Screen::Device, Screen::Sub(SubPage::Connection)] {
        let mut rig = xm5();
        let remote = rig.use_desktop(Vec::new(), true);
        rig.show(screen);
        assert!(
            remote
                .commands()
                .contains(&Command::Codec(CodecCommand::Read)),
            "{screen:?}"
        );
    }
}
