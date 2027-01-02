//! The Add a device page (Galaxy Task 12), on a scripted radio.
//!
//! Provenance: every expected string is the approved mock's (`design/mock/index.html:<line>`,
//! commit ad7aa27, :1099-1230, cited per test) or a coordinator ruling recorded in
//! `docs/m2-mock-gaps.md` (G51, G52, G61-G64, G68, G72-G76); the radio scripts are ours (`tests/rig/add.rs`). No
//! expectation is read back from the app's own constants or output.

mod rig;

use std::sync::Arc;

use dc_api::testing::{
    AdapterState, FakeRadio, PairError, RadioScript, RelayOpts, ReplayOptions, ScanEvent,
};
use rig::add::{
    adapter_script, addr_of, asks_for, compares, empty_script, fails, galaxy_pairs, names,
    pairs_after, pairs_not_connected, pairs_to_no_match, pairs_unresolved, script,
    script_gbp_leaves, script_low_energy, script_scan_ends, script_tv_only, shows_code, sony_pairs,
};
use rig::{Rig, Screen, ThemeMode};

use dc_app::route::Route;
use dc_app::view::add::AddView;
use dc_core::Brand;
use names::{BUDS2, GBP, SPEAKER, TV, XM5};

fn on(script: RadioScript) -> (Rig, Arc<FakeRadio>) {
    let (mut rig, radio) = Rig::with_radio_handle(script, ThemeMode::Dark);
    rig.open_add();
    (rig, radio)
}

/// Picks the row whose button is `label`, confirms with the dialog's button (`Pair`, or `Pair as
/// Audio` for an audio-only confirmation), and lets the first second pass.
fn pair(rig: &mut Rig, label: &str) {
    rig.add_click(label);
    let audio = label.starts_with("Pair as audio");
    rig.add_click(if audio { "Pair as Audio" } else { "Pair" });
    rig.add_run_ms(1000);
}

/// Asserts that the page paints (or labels) each text exactly.
fn shows(rig: &Rig, texts: &[&str]) {
    for t in texts {
        assert!(rig.says_exactly(t), "the page does not show exactly {t:?}");
    }
}

/// Asserts that the page shows none of the texts, exactly or as part of a longer one.
fn hides(rig: &Rig, texts: &[&str]) {
    for t in texts {
        assert!(!rig.says(t), "the page shows {t:?}");
    }
}

const FOOTNOTE: &str = "Pairing uses your computer's Bluetooth. Scanning stops when you leave this page. Nearby lists only devices seen in this scan. Labels before pairing come from the name alone: Device Center confirms the model once the device is paired, and only then talks to it.";
const PAIR_EFFECT_TEXT: &str =
    "Pairs it with this computer, marks it trusted and connects it. You can unpair it later.";
// Ruling 18: the mock's sub line (:1109, "a Galaxy Buds Pro") with "<brand label> <model>"
// substituted, as for the Sony line (:1110).
const GBP_SUB: &str =
    "From its name only. Confirmed as a Samsung Galaxy Buds Pro, or not, once it is paired.";
const XM5_SUB: &str =
    "From its name only. Confirmed as a Sony WH-1000XM5, or not, once it is paired.";
// The mock's row for this model (:1110) is an audio-only one with no controls. Every Galaxy model
// has a session and the app has its pages for it (`dc_api::Support::InApp`), so its row is the
// Buds Pro's, with its own model (the same sub line as `GBP_SUB`, rewritten from the audio-only
// one).
const BUDS2_SUB: &str =
    "From its name only. Confirmed as a Samsung Galaxy Buds2, or not, once it is paired.";
const SPEAKER_SUB: &str =
    "Its name matches no model Device Center knows. Pairs as a normal audio device.";
const TV_SUB: &str =
    "Seen in this scan. Does not look like an audio device. Pairs without controls.";

// mock :1154-1155 (head), :1186-1188 (group title, footnote button), :1155 (footnote).
#[test]
fn head_and_footnote_match_mock() {
    let (rig, _) = on(script(false, vec![]));
    shows(
        &rig,
        &[
            "Add a device",
            "Put the device in pairing mode. Only devices you choose are paired.",
            FOOTNOTE,
            "Show all nearby",
            "\u{b7} other devices seen in this scan are hidden",
        ],
    );
}

// mock :1157-1159 (the three emptyState texts), G63 note on the bt-unavailable sentence.
#[test]
fn adapter_empty_states_copy() {
    let (rig, _) = on(adapter_script(AdapterState::PoweredOff));
    assert!(matches!(rig.add_view(), AddView::BtOff));
    shows(
        &rig,
        &[
            "Bluetooth is off",
            "Turn Bluetooth on in your system settings. This page starts scanning by itself when it is on.",
        ],
    );
    let (rig, _) = on(adapter_script(AdapterState::NoAdapter));
    assert!(matches!(rig.add_view(), AddView::NoAdapter));
    shows(
        &rig,
        &[
            "No Bluetooth adapter found",
            "Connect a Bluetooth adapter or check that it is enabled. Device Center looks again when one appears.",
        ],
    );
    let (rig, _) = on(adapter_script(AdapterState::ServiceUnavailable {
        error: "the Bluetooth service did not answer".to_owned(),
    }));
    assert!(matches!(rig.add_view(), AddView::BtUnavailable { .. }));
    shows(
        &rig,
        &[
            "The Bluetooth service of this computer is not running",
            "Devices show up again when it is.",
            "Bluetooth error: the Bluetooth service did not answer.",
        ],
    );
}

// G62.
#[test]
fn not_on_this_platform_copy() {
    let (rig, _) = on(adapter_script(AdapterState::NotOnThisPlatform));
    assert!(matches!(rig.add_view(), AddView::NotOnThisPlatform));
    shows(
        &rig,
        &[
            "Adding devices is not available on this system yet. Pair it in the system Bluetooth settings; it then appears in the sidebar.",
        ],
    );
}

// mock :1109-1113 (TARGETS: tag, sub, button), :1116.
#[test]
fn scan_rows_match_targets() {
    let (rig, _) = on(script(false, vec![]));
    shows(
        &rig,
        &[
            "Likely Galaxy Buds Pro",
            "Likely WH-1000XM5",
            "Likely Galaxy Buds2",
            "Not recognised",
            GBP_SUB,
            XM5_SUB,
            BUDS2_SUB,
            SPEAKER_SUB,
            "Pair Galaxy Buds Pro",
            "Pair WH-1000XM5",
            "Pair Galaxy Buds2",
            "Pair as audio Speaker 3C",
        ],
    );
    for name in [GBP, XM5, BUDS2, SPEAKER] {
        assert!(rig.says_exactly(name), "{name}");
    }
    hides(&rig, &[TV, TV_SUB, "Not an audio device"]);
}

// mock :1186-1188 and :1112 (the TV row).
#[test]
fn show_all_lists_other_devices() {
    let (mut rig, _) = on(script(false, vec![]));
    rig.add_click("Show all nearby");
    shows(
        &rig,
        &[
            TV,
            TV_SUB,
            "Not an audio device",
            "Pair as audio Living room TV",
            "Show audio devices only",
        ],
    );
    hides(&rig, &["other devices seen in this scan are hidden"]);
    rig.add_click("Show audio devices only");
    hides(&rig, &[TV, TV_SUB]);
    shows(&rig, &["Show all nearby"]);
}

// mock `pairedGroup` and note "Add a device: all devices" (approved 2027-01-01): a paired device is
// in its own group with its state, no longer a row of Nearby.
#[test]
fn already_paired_row_opens() {
    let (mut rig, _) = on(script(true, vec![]));
    shows(
        &rig,
        &[
            "Already paired with this computer",
            "Not connected",
            "Samsung Galaxy Buds Pro. It is in the sidebar.",
            "Open Galaxy Buds Pro",
        ],
    );
    assert!(
        !rig.says_exactly("Pair Galaxy Buds Pro"),
        "a paired device has no Pair button"
    );
    rig.add_click("Open Galaxy Buds Pro");
    assert!(matches!(rig.core().route(), Route::Device(_)));
}

// mock :1160.
#[test]
fn scan_empty_row() {
    let (rig, _) = on(empty_script());
    assert!(matches!(rig.add_view(), AddView::ScanEmpty));
    shows(
        &rig,
        &[
            "No devices found yet",
            "Check that the device is on, close to this computer and in pairing mode. For most earbuds: open the case and hold its button until the light blinks.",
            FOOTNOTE,
        ],
    );
}

// I2 (review): the scan found a device, the audio filter hides it. Saying "No devices found yet"
// would be false and would leave no way to reach it; the page keeps "Show all nearby" (gap G72).
#[test]
fn a_hidden_only_device_is_not_no_devices_found() {
    let (mut rig, _) = on(script_tv_only());
    assert!(matches!(rig.add_view(), AddView::Scanning { .. }));
    hides(&rig, &["No devices found yet", TV]);
    shows(&rig, &["Show all nearby", "Nearby \u{b7} scanning"]);
    assert!(rig.says("other devices seen in this scan are hidden"));
    rig.add_click("Show all nearby");
    shows(&rig, &[TV, "Pair as audio Living room TV"]);
}

// mock :1152-1185 (`pageAdd`): the pairing, success and failure pages return `flowHero(...)` with
// no head, so no "Add a device" title is drawn above the hero.
#[test]
fn flow_pages_draw_no_page_head() {
    let (mut rig, _) = on(script(false, vec![(GBP, pairs_after(30_000))]));
    shows(&rig, &["Add a device"]);
    rig.add_click("Pair Galaxy Buds Pro");
    rig.add_click("Pair");
    rig.add_run_ms(1000);
    hides(&rig, &["Add a device", "Put the device in pairing mode"]);
    let (mut rig, _) = on(script(false, vec![(GBP, galaxy_pairs())]));
    pair(&mut rig, "Pair Galaxy Buds Pro");
    hides(&rig, &["Add a device", "Put the device in pairing mode"]);
    let (mut rig, _) = on(script(false, vec![(GBP, fails(PairError::Rejected))]));
    pair(&mut rig, "Pair Galaxy Buds Pro");
    hides(&rig, &["Add a device", "Put the device in pairing mode"]);
}

// mock :1194-1201.
#[test]
fn confirm_dialog_facts() {
    let (mut rig, radio) = on(script(false, vec![]));
    rig.add_click("Pair Galaxy Buds Pro");
    shows(
        &rig,
        &[
            "Pair Galaxy Buds Pro with this computer?",
            "Make sure it is in pairing mode and close to this computer.",
            "Device",
            "Model",
            "Controls",
            "Part",
            "Effect",
            "Likely Samsung Galaxy Buds Pro (from its name)",
            "Only if it is confirmed as that model once paired. Untested on hardware.",
            "Whole device",
            PAIR_EFFECT_TEXT,
            "Cancel",
            "Pair",
        ],
    );
    // "Galaxy Buds Pro" as the Device fact: the row title behind the dialog is a second one.
    assert_eq!(rig.count_exactly("Galaxy Buds Pro"), 2);
    hides(&rig, &["Pair as Audio"]);
    assert_eq!(
        radio.pair_calls(),
        0,
        "nothing is sent before the confirmation"
    );
}

// mock :1197-1200 (audio variant), :1112 (class), G52.
#[test]
fn confirm_audio_variant_facts() {
    let (mut rig, _) = on(script(false, vec![]));
    rig.add_click("Pair as audio Speaker 3C");
    shows(
        &rig,
        &[
            "Pair Speaker 3C with this computer?",
            "None until it is recognised, normal audio device",
            "Whole device",
            PAIR_EFFECT_TEXT,
            "Cancel",
            "Pair as Audio",
        ],
    );
}

// G52, ruling 17: the TV has no model hint, so its Model fact is "Not recognised", never
// "Likely Not recognised (from its name)". The Speaker's tag behind the dialog is a second
// "Not recognised", so the dialog's own adds one.
#[test]
fn confirm_tv_model_is_not_recognised() {
    let (mut rig, _) = on(script(false, vec![]));
    rig.add_click("Show all nearby");
    let behind = rig.count_exactly("Not recognised");
    assert_eq!(behind, 1, "only the Speaker's tag says it");
    rig.add_click("Pair as audio Living room TV");
    assert_eq!(rig.count_exactly("Not recognised"), behind + 1);
    hides(&rig, &["Likely Not recognised", "(from its name)"]);
    shows(&rig, &["None until it is recognised, normal audio device"]);
}

// mock :1200 (audio = t.btn !== "Pair"), brief copy table. Rewritten from
// `confirm_buds2_is_audio_only`: the mock (:1110) drew the Buds2 as an audio-only row because its
// protocol was not ported; every Galaxy model has a session now, so its dialog is the Buds Pro's.
#[test]
fn confirm_buds2_has_controls_like_the_pro() {
    let (mut rig, _) = on(script(false, vec![]));
    rig.add_click("Pair Galaxy Buds2");
    shows(
        &rig,
        &[
            "Likely Samsung Galaxy Buds2 (from its name)",
            "Only if it is confirmed as that model once paired. Untested on hardware.",
            "Pair",
        ],
    );
    hides(&rig, &["Pair as Audio", "None until it is recognised"]);
}

// G52 (b), rewritten from `confirm_xm5_names_the_cli`: the app has a page for Sony v2 since G141.
#[test]
fn confirm_xm5_has_controls() {
    let (mut rig, _) = on(script(false, vec![]));
    rig.add_click("Pair WH-1000XM5");
    shows(
        &rig,
        &[
            "Pair WH-1000XM5 with this computer?",
            "Likely Sony WH-1000XM5 (from its name)",
            "Only if it is confirmed as that model once paired. Untested on hardware.",
            "Pair",
        ],
    );
    hides(&rig, &["Pair as Audio", "In the dcx command-line tool"]);
}

#[test]
fn cancel_on_confirm_sends_nothing() {
    let (mut rig, radio) = on(script(false, vec![]));
    rig.add_click("Pair Galaxy Buds Pro");
    rig.add_click("Cancel");
    assert_eq!(radio.pair_calls(), 0);
    shows(&rig, &["Pair Galaxy Buds Pro"]);
    assert!(rig.says("Nearby"));
    hides(&rig, &["Pair Galaxy Buds Pro with this computer?"]);
    // Escape backs out too.
    rig.add_click("Pair Galaxy Buds Pro");
    rig.add_escape();
    assert_eq!(radio.pair_calls(), 0);
    hides(&rig, &["Pair Galaxy Buds Pro with this computer?"]);
}

// mock :1162-1166.
#[test]
fn pairing_progress_rows() {
    let (mut rig, radio) = on(script(false, vec![(GBP, pairs_after(30_000))]));
    pair(&mut rig, "Pair Galaxy Buds Pro");
    assert_eq!(radio.pair_calls(), 1);
    shows(
        &rig,
        &[
            "Progress",
            "Found Galaxy Buds Pro",
            "Pairing with this computer\u{2026}",
            "Stops by itself after 60 seconds",
            "Connecting to read battery and settings",
            "Cancelling stops the attempt and removes anything half-paired.",
            "Pairing\u{2026}",
            "Galaxy Buds Pro",
            // G52, ruling 17.
            "Likely Samsung Galaxy Buds Pro",
            "Cancel",
        ],
    );
}

// mock :1162 (waiting step), :1203-1213.
#[test]
fn prompt_states_show_waiting_for_you() {
    let (mut rig, _) = on(script(false, vec![(XM5, compares(sony_pairs(0)))]));
    pair(&mut rig, "Pair WH-1000XM5");
    shows(&rig, &["Waiting for you\u{2026}", "Confirm the code"]);
    hides(&rig, &["Type the code"]);

    let (mut rig, _) = on(script(false, vec![(XM5, asks_for("0000", sony_pairs(0)))]));
    pair(&mut rig, "Pair WH-1000XM5");
    shows(&rig, &["Waiting for you\u{2026}", "Type the code"]);
    hides(&rig, &["Confirm the code", "Type the code on the device"]);

    let (mut rig, _) = on(script(
        false,
        vec![(SPEAKER, shows_code(pairs_to_no_match()))],
    ));
    pair(&mut rig, "Pair as audio Speaker 3C");
    shows(
        &rig,
        &["Waiting for you\u{2026}", "Type the code on the device"],
    );
}

// mock :1202-1205; the answer is forwarded, and No is "They don't match".
#[test]
fn compare_dialog_and_answers() {
    let (mut rig, _) = on(script(false, vec![(XM5, compares(sony_pairs(0)))]));
    pair(&mut rig, "Pair WH-1000XM5");
    shows(
        &rig,
        &[
            "Does this code match?",
            "Check that WH-1000XM5 shows the same code. Only confirm if both match.",
            "482 915",
            "They don't match",
            "They match",
        ],
    );
    // A yes is forwarded: the radio then pairs, and the model resolves (G52, ruling 16).
    rig.add_click("They match");
    rig.add_run_ms(1000);
    shows(&rig, &["Recognised as Sony WH-1000XM5"]);
    hides(&rig, &["Does this code match?", "Pairing was rejected."]);

    let (mut rig, _) = on(script(false, vec![(XM5, compares(sony_pairs(0)))]));
    pair(&mut rig, "Pair WH-1000XM5");
    rig.add_click("They don't match");
    rig.add_run_ms(1000);
    assert!(rig.says("You said the codes did not match."));
    hides(
        &rig,
        &["Recognised as Sony WH-1000XM5", "Does this code match?"],
    );
}

// mock :1206-1209, owner ruling 7: the Sony hint is for Sony only.
#[test]
fn enter_dialog_sony_hint_only_for_sony() {
    let (mut rig, _) = on(script(false, vec![(XM5, asks_for("0000", sony_pairs(0)))]));
    pair(&mut rig, "Pair WH-1000XM5");
    shows(
        &rig,
        &[
            "Enter the code for WH-1000XM5",
            "Your computer is asking for a code. It may be called a PIN or passkey. Sony's guide for this headset gives 0000.",
            "Continue",
        ],
    );
    let (mut other, _) = on(script(false, vec![(GBP, asks_for("0000", galaxy_pairs()))]));
    pair(&mut other, "Pair Galaxy Buds Pro");
    shows(
        &other,
        &[
            "Enter the code for Galaxy Buds Pro",
            "Your computer is asking for a code. It may be called a PIN or passkey.",
        ],
    );
    hides(&other, &["Sony's guide"]);
}

// A typed code is forwarded, and the right one pairs; a wrong one does not.
#[test]
fn typed_code_is_forwarded() {
    let (mut rig, _) = on(script(false, vec![(XM5, asks_for("0000", sony_pairs(0)))]));
    pair(&mut rig, "Pair WH-1000XM5");
    rig.add_type("0000");
    rig.add_click("Continue");
    rig.add_run_ms(1000);
    shows(&rig, &["Recognised as Sony WH-1000XM5"]);

    let (mut rig, _) = on(script(false, vec![(XM5, asks_for("0000", sony_pairs(0)))]));
    pair(&mut rig, "Pair WH-1000XM5");
    rig.add_type("1234");
    rig.add_click("Continue");
    rig.add_run_ms(1000);
    hides(&rig, &["Recognised as Sony WH-1000XM5"]);
    assert!(
        matches!(rig.add_view(), AddView::Failed { .. }),
        "a wrong code does not pair"
    );
}

// mock :1210-1213: closes by itself on PromptEnded (the script ends it after 30 s).
#[test]
fn show_dialog_closes_itself() {
    let (mut rig, _) = on(script(
        false,
        vec![(SPEAKER, shows_code(pairs_to_no_match()))],
    ));
    pair(&mut rig, "Pair as audio Speaker 3C");
    shows(
        &rig,
        &[
            "Type this code on Speaker 3C",
            "The device asks for it. This closes by itself when it has the code.",
            "519 047",
        ],
    );
    rig.add_run_ms(27_000);
    shows(&rig, &["519 047"]);
    rig.add_run_ms(4_000);
    hides(&rig, &["519 047", "Type this code on Speaker 3C"]);
}

// mock :1167; G51 for the sub line of a model the app has screens for.
#[test]
fn success_recognised() {
    let (mut rig, _) = on(script(false, vec![(GBP, galaxy_pairs())]));
    pair(&mut rig, "Pair Galaxy Buds Pro");
    shows(
        &rig,
        &[
            "Paired with this computer",
            "It is now in the sidebar",
            "Recognised as Samsung Galaxy Buds Pro",
            "Matched by the model information it reported. Controls are untested on hardware.",
            "Connecting to read battery and settings\u{2026}",
            "Paired",
            "Add another device",
            "Open Galaxy Buds Pro",
        ],
    );
    rig.add_click("Open Galaxy Buds Pro");
    assert!(matches!(rig.core().route(), Route::Device(_)));
}

// G52 (b), rewritten from `success_xm5_names_the_cli`: the app has a page for Sony v2 since G141.
#[test]
fn success_xm5_has_controls() {
    let (mut rig, _) = on(script(false, vec![(XM5, sony_pairs(0))]));
    pair(&mut rig, "Pair WH-1000XM5");
    shows(
        &rig,
        &[
            "Recognised as Sony WH-1000XM5",
            "Matched by the model information it reported. Controls are untested on hardware.",
            // The device is in the sidebar and the app reads it.
            "Connecting to read battery and settings\u{2026}",
        ],
    );
    hides(&rig, &["Its settings are in the dcx command-line tool"]);
}

/// A session of a model of `brand` that dc-api changes; `None` while it changes none (no iQOO model
/// was tried, and no Skullcandy model has a setting). Without a wildcard, so a new brand is added here and its page is looked at below.
fn session_of(brand: Brand) -> Option<&'static str> {
    Some(match brand {
        Brand::Sony => "sony_v2_xm5_init_derived.txt",
        Brand::Samsung => "galaxy_buds_pro_init_derived.txt",
        Brand::Google => "pixel_buds_init_derived.txt",
        Brand::Nothing => "nothing_ear_init_derived.txt",
        Brand::Soundcore => "soundcore_liberty_4_nc_init_derived.txt",
        Brand::Bose => "bose_qc_ultra_earbuds_init_derived.txt",
        Brand::OnePlus => "oppo_nord4_init_derived.txt",
        Brand::Realme => "oppo_air7_init_derived.txt",
        Brand::CambridgeAudio => "cambridge_a100_init_derived.txt",
        Brand::Xiaomi => "redmi_buds_6_play_init_derived.txt",
        Brand::Sennheiser => "momentum_4_init_derived.txt",
        Brand::Apple => "airpods_pro_2_init_derived.txt",
        Brand::Edifier => "edifier_x5_pro_observed.txt",
        Brand::Oppo => "oppo_free4_unconfirmed_derived.txt",
        Brand::Dizo => "oppo_gopods_unconfirmed_derived.txt",
        Brand::Vivo => "vivo_tws_4_init_derived.txt",
        Brand::Jbl => "jbl_live_770nc_derived.txt",
        Brand::Jabra => "elite_8_active_init_derived.txt",
        Brand::Iqoo => return None,
        Brand::Huawei => "huawei_freebuds_5_derived.txt",
        Brand::Honor => "honor_x5_pro_derived.txt",
        Brand::Soundpeats => "soundpeats_h3_init_derived.txt",
        Brand::Truefree => "truefree_clip_c10_init_derived.txt",
        Brand::Earfun => "earfun_air_pro_4_init_derived.txt",
        Brand::OneMore => "1more_q30_init_derived.txt",
        Brand::Technics => "technics_az100_init_derived.txt",
        Brand::Moondrop => "moondrop_space_travel_2_init_derived.txt",
        Brand::Motorola => "motorola_buds_2_init_derived.txt",
        Brand::Baseus => "baseus_mh1_init_derived.txt",
        Brand::Haylou => "haylou_s40_init_derived.txt",
        Brand::Shokz => "shokz_openfit_air_init_derived.txt",
        // Noise control of the Rail and Rail ANC is closed since 2027-01-01, and they have nothing else to change.
        Brand::Skullcandy => return None,
        Brand::Qcy => "qcy_h3_pro_init_derived.txt",
        Brand::Tozo => "tozo_aerosound6_pro_init_derived.txt",
    })
}

// The Add flow says a model dc-api changes has its controls in the app; the pages are the authority. One
// session of each brand, replayed: no page sends people to `dcx`.
#[test]
fn every_brand_the_add_flow_promises_controls_for_has_its_page() {
    use dc_app::view::device::NOT_IN_APP_YET;
    for brand in [
        Brand::Sony,
        Brand::Samsung,
        Brand::Google,
        Brand::Nothing,
        Brand::Soundcore,
        Brand::Bose,
        Brand::OnePlus,
        Brand::Realme,
        Brand::CambridgeAudio,
        Brand::Xiaomi,
        Brand::Sennheiser,
        Brand::Apple,
        Brand::Edifier,
        Brand::Oppo,
        Brand::Dizo,
        Brand::Vivo,
        Brand::Jbl,
        Brand::Jabra,
        Brand::Iqoo,
        Brand::Huawei,
        Brand::Honor,
        Brand::Soundpeats,
        Brand::Truefree,
        Brand::Earfun,
        Brand::OneMore,
        Brand::Technics,
        Brand::Moondrop,
        Brand::Motorola,
        Brand::Baseus,
        Brand::Haylou,
        Brand::Shokz,
        Brand::Skullcandy,
        Brand::Qcy,
        Brand::Tozo,
    ] {
        let Some(fixture) = session_of(brand) else {
            continue;
        };
        let mut rig = Rig::new(fixture, ReplayOptions::default(), ThemeMode::Dark);
        rig.at("14:28:02");
        rig.show(Screen::Device);
        let s = rig.device().clone();
        assert_eq!(s.brand, Some(brand), "{fixture}");
        assert_eq!(s.settings, dc_api::SettingsSupport::CliOnly, "{fixture}");
        assert!(!rig.has(NOT_IN_APP_YET), "{fixture}");
    }
}

// G51, rewritten from `success_not_ported_names_it`: a Galaxy model the app had no screens for. Every
// Galaxy model has them now, so its success is the Buds Pro's, and nothing says "not supported yet".
#[test]
fn success_of_another_galaxy_model_has_controls() {
    let (mut rig, _) = on(script(false, vec![(BUDS2, galaxy_pairs())]));
    pair(&mut rig, "Pair Galaxy Buds2");
    shows(
        &rig,
        &[
            "Recognised as Samsung Galaxy Buds2",
            "Matched by the model information it reported. Controls are untested on hardware.",
            "It is now in the sidebar",
            "Add another device",
        ],
    );
    hides(&rig, &["Controls for this model are not supported yet."]);
}

/// The Galaxy Buds Pro script whose paired list never shows the device: paired, never listed.
fn hidden_gbp(script: RadioScript, opts: RelayOpts) -> (Rig, Arc<FakeRadio>) {
    let opts = RelayOpts {
        hidden: Some(addr_of(GBP)),
        ..opts
    };
    let (mut rig, radio) = Rig::with_relay_handle(script, ThemeMode::Dark, opts);
    rig.open_add();
    (rig, radio)
}

// G64. The manager never lists the device, so the model cannot be read either: the page is the
// checking page, and it must not say the device is in the sidebar.
#[test]
fn not_listed_yet_does_not_claim_the_sidebar() {
    let (mut rig, _) = hidden_gbp(
        script(false, vec![(GBP, galaxy_pairs())]),
        RelayOpts::default(),
    );
    pair(&mut rig, "Pair Galaxy Buds Pro");
    // The manager is given dc-api's whole LISTED_WITHIN bound before the page says so.
    rig.add_run_ms(10_000);
    assert!(matches!(
        rig.add_view(),
        AddView::Checking { listed: false, .. }
    ));
    shows(
        &rig,
        &[
            "Paired with this computer",
            "Not in the sidebar yet. It appears when Bluetooth reports it.",
            "Add another device",
        ],
    );
    hides(&rig, &["It is now in the sidebar", "Open Galaxy Buds Pro"]);
}

// Ruling on connected:false: the backend's channel closes after Bonded, so the pairing ends
// Done(Ok{connected:false}); the page says paired, not connected, and is not a failure.
// The device is listed here, so it can be opened from the sidebar.
#[test]
fn paired_but_not_connected_when_the_channel_closes() {
    let (mut rig, radio) = Rig::with_relay_handle(
        script(false, vec![(GBP, galaxy_pairs())]),
        ThemeMode::Dark,
        RelayOpts {
            close_after_bonded: true,
            hidden: None,
        },
    );
    rig.open_add();
    pair(&mut rig, "Pair Galaxy Buds Pro");
    rig.add_run_ms(10_000);
    assert!(
        matches!(rig.add_view(), AddView::NotConnected { listed: true, .. }),
        "the pairing ends paired, not connected"
    );
    shows(
        &rig,
        &[
            "Paired with this computer",
            "Not connected yet. Connect it from your system's Bluetooth settings.",
            "Add another device",
            "Open Galaxy Buds Pro",
        ],
    );
    hides(
        &rig,
        &[
            "Nothing was paired.",
            "Try again",
            "Not paired",
            "Recognised as",
            "It is now in the sidebar",
        ],
    );
    assert_eq!(radio.forget_calls(), 0, "a bonded device is never removed");
}

// The same, when the manager does not list the device: G64's copy, not the interim one.
#[test]
fn paired_but_not_connected_and_not_listed_uses_g64() {
    let (mut rig, radio) = hidden_gbp(
        script(false, vec![(GBP, galaxy_pairs())]),
        RelayOpts {
            close_after_bonded: true,
            hidden: None,
        },
    );
    pair(&mut rig, "Pair Galaxy Buds Pro");
    rig.add_run_ms(10_000);
    assert!(matches!(
        rig.add_view(),
        AddView::NotConnected { listed: false, .. }
    ));
    shows(
        &rig,
        &[
            "Paired with this computer",
            "Not in the sidebar yet. It appears when Bluetooth reports it.",
            "Add another device",
        ],
    );
    hides(
        &rig,
        &[
            "Not connected yet. Connect it from your system's Bluetooth settings.",
            "Open Galaxy Buds Pro",
            "Nothing was paired.",
        ],
    );
    assert_eq!(radio.forget_calls(), 0);
}

// A transport that bonds and trusts but cannot connect also ends paired, not as a failure and
// never as a removal.
#[test]
fn a_failed_connect_after_bonding_is_not_a_failure() {
    let (mut rig, radio) = on(script(false, vec![(GBP, pairs_not_connected())]));
    pair(&mut rig, "Pair Galaxy Buds Pro");
    rig.add_run_ms(10_000);
    assert!(
        !matches!(rig.add_view(), AddView::Failed { .. }),
        "bonded and trusted is paired"
    );
    hides(&rig, &["Nothing was paired.", "Try again"]);
    assert_eq!(radio.forget_calls(), 0);
}

// mock :1171-1173.
#[test]
fn success_checking_rows() {
    let (mut rig, _) = on(script(false, vec![(XM5, pairs_unresolved())]));
    pair(&mut rig, "Pair WH-1000XM5");
    shows(
        &rig,
        &[
            "Paired \u{b7} checking the model",
            "Paired with this computer",
            "It is now in the sidebar",
            "Waiting for the model information the device reports. Device Center shows no controls until it knows.",
            "Add another device",
        ],
    );
    // design/mock/index.html:1253 at commit c447411 (approved 2026-12-01): the hero's model line is
    // a block labelled "Model: not read yet"; only the step still reads "Checking the model…".
    assert_eq!(rig.count_exactly("Checking the model\u{2026}"), 1);
    assert_eq!(rig.count("Model: not read yet"), 1);
    hides(&rig, &["Open WH-1000XM5"]);
}

// mock :1174-1177.
#[test]
fn success_nomatch_banner() {
    let (mut rig, _) = on(script(false, vec![(XM5, pairs_to_no_match())]));
    pair(&mut rig, "Pair WH-1000XM5");
    shows(
        &rig,
        &[
            "Paired \u{b7} audio only",
            "No supported model",
            "The model information it reported matches no supported model",
            "Add another device",
        ],
    );
    assert!(rig.says(
        "Paired. WH-1000XM5 matches no model Device Center supports. It works as a normal audio device. Device Center shows no controls for it."
    ));
    // The hero model and the step title.
    assert_eq!(rig.count_exactly("No supported model"), 2);
}

// mock :1178-1181: the 15 s bound is measured from Done(Ok), in 100 ms frames.
#[test]
fn not_reported_after_15_s() {
    let (mut rig, _) = on(script(false, vec![(XM5, pairs_unresolved())]));
    rig.add_click("Pair WH-1000XM5");
    rig.add_click("Pair");
    // Wait until the pairing has completed (Checking), then count 100 ms frames to NotReported.
    let mut guard = 0;
    while !matches!(rig.add_view(), AddView::Checking { .. }) {
        rig.add_run_ms(100);
        guard += 1;
        assert!(guard < 50, "the pairing never reached Checking");
    }
    let mut elapsed = 0;
    while matches!(rig.add_view(), AddView::Checking { .. }) {
        rig.add_run_ms(100);
        elapsed += 100;
        assert!(elapsed <= 16_000, "never reported as not reported");
    }
    assert!(matches!(rig.add_view(), AddView::NotReported { .. }));
    assert!(
        (14_900..=15_200).contains(&elapsed),
        "not reported after {elapsed} ms, expected 15000"
    );
    shows(
        &rig,
        &[
            "Model not reported",
            "Paired \u{b7} audio only",
            "Model information not reported",
            "The device did not send it",
        ],
    );
    assert!(rig.says(
        "Paired. WH-1000XM5 did not report its model. Device Center cannot tell whether it is supported, so it shows no controls. It works as a normal audio device."
    ));
}

// A model that arrives late replaces the not-reported page.
#[test]
fn late_model_replaces_not_reported() {
    let (mut rig, _) = on(script(false, vec![(XM5, sony_pairs(20_000))]));
    pair(&mut rig, "Pair WH-1000XM5");
    rig.add_run_ms(16_000);
    assert!(matches!(rig.add_view(), AddView::NotReported { .. }));
    rig.add_run_ms(5_000);
    shows(&rig, &["Recognised as Sony WH-1000XM5"]);
    hides(
        &rig,
        &[
            "did not report its model.",
            "Model information not reported",
        ],
    );
}

// mock :1182-1185 and :1114-1122: each failure has its banner, the tip of its model, and the
// two buttons.
#[test]
fn failure_banners_and_tips() {
    let galaxy_tip = [
        "Put it in pairing mode",
        "Put both earbuds in your ears. Touch and hold both touchpads for a few seconds until they enter pairing mode.",
        "Source: Samsung support, \"How to connect your Samsung Galaxy earbuds\": samsung.com/us/support/answer/ANS10001319 (read 30 Nov 2026).",
    ];
    let xm5_tip = [
        "Put it in pairing mode",
        "If the headset has no pairing information, turning it on starts pairing mode. Otherwise press and hold the power button for about 5 seconds, until the blue indicator flashes twice in a row, repeatedly, and a voice says \u{201c}Pairing\u{201d}. Pairing mode ends after 5 minutes.",
        "Source: Sony help guide, \"Pairing and connecting with a Bluetooth device\": helpguide.sony.net/mdr/wh1000xm5/v1/en/contents/TP1000534541.html (read 30 Nov 2026).",
    ];
    let other_tip = [
        "Put it in pairing mode",
        "Check the device's manual for how to start pairing mode, switch it on close to this computer, then try again.",
    ];
    for (name, label, err, banner, tip) in [
        (
            GBP,
            "Pair Galaxy Buds Pro",
            PairError::Rejected,
            "Pairing was rejected. Galaxy Buds Pro refused the pairing, or did not accept the code it was given. Nothing was paired.",
            &galaxy_tip[..],
        ),
        (
            GBP,
            "Pair Galaxy Buds Pro",
            PairError::NotReached,
            "Could not reach Galaxy Buds Pro. It may be switched off, out of range or not in pairing mode. Device Center cannot tell which. Nothing was paired.",
            &galaxy_tip[..],
        ),
        (
            XM5,
            "Pair WH-1000XM5",
            PairError::NotReached,
            "Could not reach WH-1000XM5. It may be switched off, out of range or not in pairing mode. Device Center cannot tell which. Nothing was paired.",
            &xm5_tip[..],
        ),
        (
            SPEAKER,
            "Pair as audio Speaker 3C",
            PairError::NotReached,
            "Could not reach Speaker 3C. It may be switched off, out of range or not in pairing mode. Device Center cannot tell which. Nothing was paired.",
            &other_tip[..],
        ),
        (
            GBP,
            "Pair Galaxy Buds Pro",
            PairError::TimedOut,
            "Pairing timed out. Galaxy Buds Pro did not finish pairing within 60 seconds. Nothing was paired.",
            &galaxy_tip[..],
        ),
    ] {
        let (mut rig, _) = on(script(false, vec![(name, fails(err))]));
        pair(&mut rig, label);
        assert!(rig.says(banner), "{banner}");
        shows(&rig, tip);
        shows(&rig, &["Not paired", "Back to nearby devices", "Try again"]);
        if tip.len() == 2 {
            hides(&rig, &["Source:"]);
        }
    }
}

// mock :1182-1185, "You said the codes did not match.", with the XM5's tip.
#[test]
fn mismatch_failure_banner() {
    let (mut rig, _) = on(script(false, vec![(XM5, compares(sony_pairs(0)))]));
    pair(&mut rig, "Pair WH-1000XM5");
    rig.add_click("They don't match");
    rig.add_run_ms(1000);
    assert!(rig.says(
        "You said the codes did not match. Pairing with WH-1000XM5 was stopped on this computer. Nothing was paired."
    ));
    shows(&rig, &["Back to nearby devices", "Try again"]);
}

// mock :1183: the timeout is dc-api's 60 s. The passkey dialog closes with it, and says why.
#[test]
fn timeout_closes_the_passkey_dialog() {
    let (mut rig, _) = on(script(false, vec![(XM5, compares(sony_pairs(0)))]));
    pair(&mut rig, "Pair WH-1000XM5");
    shows(&rig, &["Does this code match?"]);
    rig.add_run_ms(58_000);
    shows(&rig, &["Does this code match?"]);
    rig.add_run_ms(4_000);
    hides(&rig, &["Does this code match?", "482 915"]);
    assert!(rig.says(
        "Pairing timed out. WH-1000XM5 did not finish pairing within 60 seconds. Nothing was paired."
    ));
}

// G63.
#[test]
fn busy_already_paired_and_bluetooth_copy() {
    let (mut rig, _) = on(script(false, vec![(GBP, fails(PairError::Busy))]));
    pair(&mut rig, "Pair Galaxy Buds Pro");
    assert!(rig.says("Another pairing is in progress. Nothing was paired."));

    let (mut rig, _) = on(script(false, vec![(GBP, fails(PairError::AlreadyPaired))]));
    pair(&mut rig, "Pair Galaxy Buds Pro");
    // The manager does not list it: the bond flag is the OS's, so the sidebar is not claimed (G74).
    assert!(rig.says(
        "Galaxy Buds Pro is already paired with this computer. It is not in the sidebar yet."
    ));
    hides(&rig, &["It is in the sidebar."]);

    let (mut rig, _) = on(script(
        false,
        vec![(
            GBP,
            fails(PairError::Transport("the stack hung".to_owned())),
        )],
    ));
    pair(&mut rig, "Pair Galaxy Buds Pro");
    assert!(rig.says("Bluetooth error: the stack hung. Nothing was paired."));
}

// G62: a backend that cannot pair says so, and the page offers no pretence.
#[test]
fn pairing_on_a_platform_without_a_backend() {
    let (mut rig, _) = on(script(
        false,
        vec![(GBP, fails(PairError::NotOnThisPlatform))],
    ));
    pair(&mut rig, "Pair Galaxy Buds Pro");
    assert!(rig.says(
        "Adding devices is not available on this system yet. Pair it in the system Bluetooth settings; it then appears in the sidebar."
    ));
}

// Round 2, M11 (coordinator ruling): an Err(ApiError) from `pair` returns to the list with app
// copy, never dc-api's Display text, which hints at the CLI (`dcx list`). The sentence is interim
// (gap G75; the mock draws no such state).
#[test]
fn a_refused_pair_shows_app_copy_not_the_cli_hint() {
    let (mut rig, radio) = on(script_gbp_leaves(2_000));
    rig.add_click("Pair Galaxy Buds Pro");
    rig.add_run_ms(3_000);
    // The device went out of range while the dialog was open.
    rig.add_click("Pair");
    assert_eq!(
        radio.pair_calls(),
        0,
        "the manager refused before the radio"
    );
    shows(&rig, &["This device can't be paired from here."]);
    hides(&rig, &["dcx list", "no paired device matches"]);
    assert!(!matches!(rig.add_view(), AddView::Failed { .. }));
    hides(&rig, &["Pair Galaxy Buds Pro with this computer?"]);
}

// Round 2, M8: Escape is not an answer. On "Does this code match?" it cancels the pairing (the
// Cancelled banner); only the "They don't match" button says the codes did not match.
#[test]
fn escape_on_the_compare_dialog_cancels_the_pairing() {
    let (mut rig, _) = on(script(false, vec![(XM5, compares(sony_pairs(0)))]));
    pair(&mut rig, "Pair WH-1000XM5");
    shows(&rig, &["Does this code match?"]);
    rig.add_escape();
    rig.add_run_ms(1000);
    hides(
        &rig,
        &["You said the codes did not match.", "Does this code match?"],
    );
    assert!(rig.says("Pairing cancelled."));
    assert!(rig.says("WH-1000XM5 was not paired."));
}

// Round 2, M8: the same on the dialogs that wait for a code.
#[test]
fn escape_on_a_code_dialog_cancels_the_pairing() {
    let (mut rig, _) = on(script(false, vec![(XM5, asks_for("0000", sony_pairs(0)))]));
    pair(&mut rig, "Pair WH-1000XM5");
    shows(&rig, &["Enter the code for WH-1000XM5"]);
    rig.add_escape();
    rig.add_run_ms(1000);
    hides(&rig, &["Enter the code for WH-1000XM5"]);
    assert!(rig.says("Pairing cancelled."));
}

// Round 2, M10: `NearbyRow.paired` is the OS bond flag. A bonded device the manager does not list
// does not claim the sidebar, and has no Open button (gap G74).
#[test]
fn a_bonded_row_the_manager_does_not_list_does_not_claim_the_sidebar() {
    let (mut rig, _) = hidden_gbp(script(true, vec![]), RelayOpts::default());
    rig.add_run_ms(1000);
    shows(
        &rig,
        &["Already paired with this computer. It is not in the sidebar yet."],
    );
    hides(&rig, &["It is in the sidebar.", "Open Galaxy Buds Pro"]);
}

// Round 2, M12: a scan whose event channel closed is not "scanning". The page says nothing is
// happening and offers "Scan again", which starts a new scan (gap G76).
#[test]
fn an_ended_scan_is_not_shown_as_scanning_and_can_be_started_again() {
    let (mut rig, radio) = on(script_scan_ends());
    rig.add_run_ms(1000);
    shows(&rig, &["Galaxy Buds Pro"]);
    assert!(rig.says("Nearby \u{b7} scanning"));
    rig.add_run_ms(6_000);
    hides(
        &rig,
        &[
            "Nearby \u{b7} scanning",
            "No devices found yet",
            "Galaxy Buds Pro",
        ],
    );
    shows(&rig, &["Nearby", "Scan again"]);
    assert!(!radio.scanning());
    #[cfg(feature = "snapshots")]
    rig.add_snapshot("add_scan_ended_dark");
    rig.add_click("Scan again");
    rig.add_run_ms(1000);
    assert!(radio.scanning(), "a new scan runs");
    assert!(rig.says("Nearby \u{b7} scanning"));
    shows(&rig, &["Galaxy Buds Pro"]);
    hides(&rig, &["Scan again"]);
}

// design/mock/index.html:1269 and :1232 (commit c447411, approved 2026-12-01): a scan that is
// running lists one placeholder row after the devices found, labelled "Searching for nearby
// devices"; once the scan has ended there is nothing to wait for and no placeholder.
#[test]
fn a_running_scan_lists_one_placeholder_row_and_an_ended_one_none() {
    let (mut rig, _) = on(script_scan_ends());
    rig.add_run_ms(1000);
    shows(&rig, &["Galaxy Buds Pro"]);
    assert_eq!(rig.count("Searching for nearby devices"), 1);
    rig.add_run_ms(6_000);
    assert_eq!(rig.count("Searching for nearby devices"), 0);
}

// mock :1226 (`cancelled`).
#[test]
fn cancel_returns_with_banner() {
    let (mut rig, radio) = on(script(false, vec![(GBP, pairs_after(30_000))]));
    pair(&mut rig, "Pair Galaxy Buds Pro");
    rig.add_click("Cancel");
    rig.add_run_ms(1000);
    assert_eq!(radio.cancels(), 1);
    assert!(rig.says("Pairing cancelled. Galaxy Buds Pro was not paired."));
    shows(&rig, &["Pair Galaxy Buds Pro"]);
    assert!(rig.says("Nearby"));
    hides(&rig, &["Cancelling stops the attempt"]);
}

// Task 3's q12: leaving cancels.
#[test]
fn leaving_the_page_cancels() {
    let (mut rig, radio) = on(script(false, vec![(GBP, pairs_after(30_000))]));
    pair(&mut rig, "Pair Galaxy Buds Pro");
    rig.go(Route::Home);
    rig.add_run_ms(1000);
    assert_eq!(radio.cancels(), 1);
    assert!(!rig.core().add.is_active());
}

// Leaving a finished pairing, or opening the device, never removes the device.
#[test]
fn open_after_success_keeps_the_device() {
    let (mut rig, radio) = on(script(false, vec![(GBP, galaxy_pairs())]));
    pair(&mut rig, "Pair Galaxy Buds Pro");
    rig.add_click("Open Galaxy Buds Pro");
    rig.add_run_ms(2_000);
    assert!(matches!(rig.core().route(), Route::Device(_)));
    assert_eq!(radio.forget_calls(), 0);
    assert_eq!(radio.cancels(), 0);

    let (mut rig, radio) = on(script(false, vec![(GBP, galaxy_pairs())]));
    pair(&mut rig, "Pair Galaxy Buds Pro");
    rig.go(Route::Home);
    rig.add_run_ms(2_000);
    assert_eq!(radio.forget_calls(), 0);
    assert_eq!(radio.cancels(), 0);
}

#[test]
fn try_again_reopens_the_confirmation() {
    let (mut rig, radio) = on(script(false, vec![(GBP, fails(PairError::Rejected))]));
    pair(&mut rig, "Pair Galaxy Buds Pro");
    rig.add_click("Try again");
    shows(&rig, &["Pair Galaxy Buds Pro with this computer?"]);
    assert_eq!(radio.pair_calls(), 1, "one attempt, until confirmed again");
    rig.add_click("Cancel");
    assert!(rig.says("Nearby"));
}

// Round 3, D12 I1 (gap G90): after a failure the row may be gone (the device left pairing mode and
// stopped advertising). "Try again" must not re-pair a stale row: it goes back to the list.
#[test]
fn try_again_does_not_re_pair_a_row_that_left_the_scan() {
    let mut s = script(false, vec![(GBP, fails(PairError::Rejected))]);
    let stopped = s.scan.len().saturating_sub(1);
    s.scan
        .insert(stopped, (5_000, ScanEvent::Gone(addr_of(GBP))));
    let (mut rig, radio) = on(s);
    pair(&mut rig, "Pair Galaxy Buds Pro");
    assert!(matches!(rig.add_view(), AddView::Failed { .. }));
    rig.add_run_ms(20_000);
    rig.add_click("Try again");
    hides(&rig, &["Pair Galaxy Buds Pro with this computer?"]);
    assert!(
        matches!(rig.add_view(), AddView::Scanning { .. }),
        "back on the list of scanned devices"
    );
    assert!(rig.says(
        "Galaxy Buds Pro is not seen nearby any more. Put it in pairing mode. It appears here when it is seen."
    ));
    hides(&rig, &["This device can't be paired from here."]);
    assert_eq!(radio.pair_calls(), 1, "no second attempt on a stale row");
}

// The same when the scan itself has ended: no scan can supply the device (G90).
#[test]
fn try_again_with_no_scan_says_to_put_it_in_pairing_mode_and_scan_again() {
    let mut s = script_scan_ends();
    s.pairs = vec![(addr_of(GBP), fails(PairError::Rejected))];
    let (mut rig, radio) = on(s);
    pair(&mut rig, "Pair Galaxy Buds Pro");
    assert!(matches!(rig.add_view(), AddView::Failed { .. }));
    rig.add_run_ms(8_000);
    rig.add_click("Try again");
    hides(&rig, &["Pair Galaxy Buds Pro with this computer?"]);
    assert!(rig.says(
        "Galaxy Buds Pro is not seen nearby any more. Put it in pairing mode and scan again."
    ));
    shows(&rig, &["Scan again"]);
    assert_eq!(radio.pair_calls(), 1);
}

// Round 3, M1 (app): the passkey is shown as "482 915"; typed that way it is the same code.
// A code that still is not six or fewer digits is malformed and does not pair.
#[test]
fn a_passkey_typed_with_a_space_is_accepted() {
    let (mut rig, _) = on(script(
        false,
        vec![(XM5, asks_for("482915", sony_pairs(0)))],
    ));
    pair(&mut rig, "Pair WH-1000XM5");
    rig.add_type("482 915");
    rig.add_click("Continue");
    rig.add_run_ms(1000);
    shows(&rig, &["Recognised as Sony WH-1000XM5"]);
}

#[test]
fn a_passkey_that_is_not_digits_is_still_malformed() {
    let (mut rig, _) = on(script(
        false,
        vec![(XM5, asks_for("482915", sony_pairs(0)))],
    ));
    pair(&mut rig, "Pair WH-1000XM5");
    rig.add_type("48x 915");
    rig.add_click("Continue");
    rig.add_run_ms(1000);
    hides(&rig, &["Recognised as Sony WH-1000XM5"]);
    assert!(
        matches!(rig.add_view(), AddView::Failed { .. }),
        "a code with a letter in it does not pair"
    );
}

// Round 3, M2 (app): discovery stuck is not "the service is not running" (G91).
#[test]
fn stuck_discovery_says_to_restart_device_center() {
    let (rig, _) = on(adapter_script(AdapterState::ServiceUnavailable {
        error: "Bluetooth discovery is stuck; restart Device Center".to_owned(),
    }));
    assert!(matches!(rig.add_view(), AddView::BtUnavailable { .. }));
    shows(
        &rig,
        &[
            "Bluetooth discovery is stuck",
            "Restart Device Center, then try again.",
        ],
    );
    hides(
        &rig,
        &[
            "The Bluetooth service of this computer is not running",
            "Devices show up again when it is.",
        ],
    );
}

#[test]
fn the_rig_knows_exactly_the_add_states() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("docs")
        .join("galaxy-mock-checklist.md");
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    let mut checklist: Vec<String> = text
        .lines()
        .filter_map(|l| l.strip_prefix("| `add-"))
        .filter_map(|l| l.split_once('`').map(|(id, _)| format!("add-{id}")))
        .collect();
    let mut rig = Rig::all_add_state_ids();
    assert_ne!(checklist.len(), 0, "the checklist lists no add- states");
    checklist.sort();
    rig.sort();
    assert_eq!(rig, checklist);
}

/// One test per mock state, so no single test runs every state (nor the 61 s and 16 s waits of
/// two of them together): the state builds on its radio in both themes, and its snapshot matches.
macro_rules! state_tests {
    ($($name:ident => $id:literal),* $(,)?) => {
        const STATE_TESTS: &[&str] = &[$($id),*];
        $(
            #[test]
            fn $name() {
                check_state($id);
            }
        )*
    };
}

fn check_state(state: &str) {
    #[cfg(feature = "snapshots")]
    let mut results = egui_kittest::SnapshotResults::new();
    for theme in ["dark", "light"] {
        let id = format!("add-{state}.{theme}");
        let built = Rig::add_state(&id);
        assert!(built.is_ok(), "{id}: {:?}", built.as_ref().err());
        #[cfg_attr(
            not(feature = "snapshots"),
            expect(unused_mut, reason = "only the snapshot step needs `rig` mutable")
        )]
        let Ok((mut rig, _)) = built else {
            continue;
        };
        assert!(rig.core().add.is_active(), "{id}");
        #[cfg(feature = "snapshots")]
        {
            rig.add_snapshot(&format!("add_{}_{theme}", state.replace('-', "_")));
            results.extend(rig.take_snapshot_results());
        }
    }
}

state_tests! {
    state_scan => "scan",
    state_scan_unpaired => "scan-unpaired",
    state_confirm_buds2 => "confirm-buds2",
    state_confirm_xm5 => "confirm-xm5",
    state_not_on_this_platform => "not-on-this-platform",
    state_scan_all => "scan-all",
    state_scan_le => "scan-le",
    state_scan_empty => "scan-empty",
    state_bt_off => "bt-off",
    state_no_adapter => "no-adapter",
    state_bt_unavailable => "bt-unavailable",
    state_confirm_galaxy => "confirm-galaxy",
    state_confirm_audio => "confirm-audio",
    state_pairing => "pairing",
    state_passkey_compare => "passkey-compare",
    state_passkey_enter => "passkey-enter",
    state_passkey_show => "passkey-show",
    state_success => "success",
    state_success_checking => "success-checking",
    state_success_nomatch => "success-nomatch",
    state_success_noinfo => "success-noinfo",
    state_fail_mismatch => "fail-mismatch",
    state_fail_timeout => "fail-timeout",
    state_fail_rejected => "fail-rejected",
    state_fail_notmode_galaxy => "fail-notmode-galaxy",
    state_fail_notmode_xm5 => "fail-notmode-xm5",
    state_fail_notmode_other => "fail-notmode-other",
    state_cancelled => "cancelled",
}

#[test]
fn the_state_tests_cover_every_rig_state() {
    let mut tested: Vec<String> = STATE_TESTS
        .iter()
        .flat_map(|s| ["dark", "light"].map(|t| format!("add-{s}.{t}")))
        .collect();
    let mut rig = Rig::all_add_state_ids();
    tested.sort();
    rig.sort();
    assert_eq!(tested, rig);
}

// mock `ADD_LE_ROWS`, `ADD_HELP` and `ADD_PAIRED` (scene `scan-le`, approved 2027-01-01).
#[test]
fn low_energy_and_nameless_devices_are_explained() {
    let (mut rig, _) = on(script_low_energy());
    shows(
        &rig,
        &[
            "Buds Air",
            "Low Energy only",
            "Heard over Bluetooth Low Energy only, so its sound cannot be paired yet. Keep it in pairing mode: Pair appears when it also answers classic Bluetooth.",
            "Not in the list? It has to be in pairing mode and close to this computer. For most earbuds: open the case and hold its button until the light blinks.",
        ],
    );
    // An audio device heard over Low Energy only has no button, and a mouse is hidden by the audio
    // filter, as are the four nameless devices.
    hides(
        &rig,
        &["Pair Buds Air", "Travel Mouse", "more without a name"],
    );
    rig.add_click("Show all nearby");
    shows(
        &rig,
        &[
            "Travel Mouse",
            "Seen over Bluetooth Low Energy. Does not look like an audio device. Pairs without controls.",
            "Pair Travel Mouse",
            "4 more without a name",
        ],
    );
    hides(&rig, &["Pair as audio Travel Mouse", "Unnamed device"]);
    rig.add_click("Pair Travel Mouse");
    shows(
        &rig,
        &["None. Device Center has no controls for it.", "Pair"],
    );
    hides(
        &rig,
        &[
            "Pair as Audio",
            "None until it is recognised, normal audio device",
        ],
    );
}

// mock `pairedGroup`: a paired device of no model is listed with its state, and "Connect" only
// while it is not connected.
#[test]
fn paired_devices_without_controls_are_listed_with_their_state() {
    let (rig, _) = on(script_low_energy());
    shows(
        &rig,
        &[
            "Already paired with this computer",
            "Car Kit",
            "Clip Mic",
            "Connected",
            "Not connected",
            "Device Center has no controls for it.",
            "Connect Car Kit",
        ],
    );
    hides(&rig, &["Connect Clip Mic", "Open Car Kit", "Open Clip Mic"]);
}

// mock `pairedGroup` and note "Add a device: all devices": "Connect" asks the system, and the row
// says what became of it, in the words of a device's page (gap G119's copy). The scripted radio
// cannot connect anything, which is the "not on this system" answer.
#[test]
fn connect_in_the_paired_group_says_what_became_of_it() {
    let (mut rig, _) = on(script_low_energy());
    rig.add_click("Connect Car Kit");
    rig.add_run_ms(2000);
    assert!(rig.says("Device Center cannot connect devices on this system. Connect Car Kit in your Bluetooth settings."));
}
