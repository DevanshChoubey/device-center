//! Devices as JSON (`dc_api::json`), over the init fixtures on the paused clock.
//!
//! The format is ours (`docs/json.md`). The values are those the fixture headers and the session
//! tests name; times are the fixture's, in milliseconds.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "integration-test helpers outside #[test] functions"
)]

use std::sync::Arc;

use dc_api::testing::{self, ReplayOptions};
use dc_api::{DeviceSnapshot, ListeningMode, NcAsmSetting, Setting, json};
use serde_json::{Value, json};

use super::helpers::*;

fn parsed(s: &DeviceSnapshot) -> Value {
    serde_json::from_str(&json::device(s)).unwrap()
}

/// The readings of a fixture's device `t` ms after it connected, as (state, value) by name.
async fn readings(fixture: &str, t: u64) -> Value {
    let config = dc_api::ManagerConfig {
        xiaomi_challenge: testing::replay_challenge(fixture),
        ..dc_api::ManagerConfig::new([7; 32])
    };
    let h = start_with(
        testing::recorded(fixture, ReplayOptions::default()).unwrap(),
        config,
    );
    h.at(t).await;
    let device = parsed(&h.devices()[0]);
    check(&device);
    device["device"]["readings"].clone()
}

/// What holds for every device: no null, no address, and every reading says what it is.
fn check(device: &Value) {
    let text = device.to_string();
    assert!(!text.contains("null"), "{text}");
    assert!(!text.contains("02:00:00"), "{text}");
    for (name, r) in device["device"]["readings"].as_object().unwrap() {
        let keys: &[&str] = match r["state"].as_str().unwrap() {
            "live" | "read" | "stale" => &["at_ms", "value"],
            "unsupported" => &["reason"],
            "error" => &["error", "message"],
            other => panic!("{name}: {other}"),
        };
        for key in keys {
            assert!(r.get(key).is_some(), "{name} has no {key}: {r}");
        }
    }
}

/// The names a family's readings have: part of the format (`docs/json.md`), in any order.
#[track_caller]
fn assert_names(readings: &Value, names: &str) {
    let mut expected: Vec<&str> = names.split_whitespace().collect();
    let mut got: Vec<&String> = readings.as_object().unwrap().keys().collect();
    expected.sort_unstable();
    got.sort();
    assert_eq!(got, expected);
}

#[track_caller]
fn assert_values(readings: &Value, state: &str, expected: &Value) {
    for (name, value) in expected.as_object().unwrap() {
        assert_eq!(readings[name]["state"], state, "{name}");
        assert_eq!(readings[name]["value"], *value, "{name}");
    }
}

#[tokio::test(start_paused = true)]
async fn a_sony_device_matches_its_golden_file() {
    let h = start(Arc::new(xm4(INIT)));
    h.at(400).await;
    let mut device = parsed(&h.devices()[0]);
    check(&device);
    assert_eq!(device["device"]["id"], h.devices()[0].id.to_string());
    device["device"]["id"] = json!("ID");
    let golden: Value = serde_json::from_str(include_str!("../golden/xm4.json")).unwrap();
    assert_eq!(device, golden, "{device:#}");
}

#[tokio::test(start_paused = true)]
async fn the_list_names_each_device_and_its_link() {
    let h = start(Arc::new(xm4(INIT)));
    h.at(400).await;
    let devices = h.devices();
    let list: Value = serde_json::from_str(&json::devices(&devices)).unwrap();
    assert_eq!(
        list,
        json!({ "format": 1, "devices": [{
            "id": devices[0].id.to_string(), "name": "Studio Cans", "model": "WH-1000XM4",
            "maker": "sony", "kind": "headphones", "link": { "state": "connected", "at_ms": 0 },
        }] })
    );
    let empty: Value = serde_json::from_str(&json::devices(&[])).unwrap();
    assert_eq!(empty, json!({ "format": 1, "devices": [] }));
}

#[tokio::test(start_paused = true)]
async fn a_pending_change_is_not_the_value() {
    let transport = xm4(&format!("{INIT}{SET_AMBIENT_12}"));
    let h = start(Arc::new(transport));
    h.at(1000).await;
    let ticket = h.manager().set(
        &h.devices()[0].id,
        Setting::Listening(NcAsmSetting {
            mode: ListeningMode::Ambient,
            focus_on_voice: false,
            ambient_level: 12,
        }),
    );
    h.at(1005).await;
    let listening = parsed(&h.devices()[0])["device"]["readings"]["listening"].clone();
    assert_eq!(listening["value"]["mode"], "noise-cancelling");
    assert_eq!(listening["change"]["state"], "pending");
    assert_eq!(listening["change"]["requested"]["ambient_level"], 12);
    assert!(answer(&ticket).await.is_ok());
    let listening = parsed(&h.devices()[0])["device"]["readings"]["listening"].clone();
    assert_eq!(listening["value"]["mode"], "ambient");
    assert_eq!(listening.get("change"), None);
}

#[tokio::test(start_paused = true)]
async fn a_lost_device_has_stale_readings_and_an_unread_one_has_errors() {
    let transport = xm4(INIT);
    let mut h = start(Arc::new(transport.clone()));
    h.first("init", init_done).await;
    transport.set_connected(false);
    let s = h
        .first("lost", |s| {
            matches!(s.link, dc_core::LinkState::Lost { .. })
        })
        .await;
    let device = parsed(&s);
    check(&device);
    assert_eq!(device["device"]["link"]["state"], "lost");
    assert_eq!(device["device"]["readings"]["battery"]["state"], "stale");

    let transport = xm4(INIT);
    transport.set_connected(false);
    let mut h = start(Arc::new(transport));
    let device = parsed(&h.first("listed", |_| true).await);
    check(&device);
    assert_eq!(
        device["device"]["link"],
        json!({ "state": "not-connected" })
    );
    assert_eq!(
        device["device"]["readings"]["battery"]["error"],
        "not-connected"
    );
}

// A connected device whose identity facts the OS has not read yet (m3 ruling on M3 I1, rule A1)
// is not identified yet: its model is unknown because it is unread, so no reading may call it
// "not recognised". The expected words are this format's own (docs/json.md).
#[test]
fn a_device_not_identified_yet_is_never_called_unrecognised() {
    let mut s = DeviceSnapshot::not_connected(
        dc_core::DeviceId::from_bytes([1; 16]),
        Some("Studio Cans".to_owned()),
        None,
        None,
    );
    s.identified = false;
    s.link = dc_core::LinkState::Connected {
        since: dc_core::Timestamp::from_millis(5),
    };
    let device = parsed(&s);
    check(&device);
    assert_eq!(device["device"]["identified"], json!(false));
    assert_eq!(
        device["device"]["readings"]["battery"]["error"],
        "not-read-yet"
    );
    let text = device.to_string();
    assert!(!text.contains("model-not-recognised"), "{text}");

    s.identified = true;
    let device = parsed(&s);
    assert!(device["device"].get("identified").is_none(), "{device}");
    assert_eq!(
        device["device"]["readings"]["battery"]["error"],
        "model-not-recognised"
    );
}

// The maker word of an OPPO-branded device is this format's own (docs/json.md).
#[test]
fn an_oppo_device_has_the_maker_oppo() {
    let mut s = DeviceSnapshot::not_connected(
        dc_core::DeviceId::from_bytes([1; 16]),
        Some("Studio Cans".to_owned()),
        Some("Enco X"),
        None,
    );
    s.brand = Some(dc_core::Brand::Oppo);
    let device = parsed(&s);
    check(&device);
    assert_eq!(device["device"]["maker"], json!("oppo"));
}

// The maker word of a DIZO device is this format's own (docs/json.md).
#[test]
fn a_dizo_device_has_the_maker_dizo() {
    let mut s = DeviceSnapshot::not_connected(
        dc_core::DeviceId::from_bytes([1; 16]),
        Some("Studio Cans".to_owned()),
        Some("GoPods"),
        None,
    );
    s.brand = Some(dc_core::Brand::Dizo);
    let device = parsed(&s);
    check(&device);
    assert_eq!(device["device"]["maker"], json!("dizo"));
}

// derived-upstream: the values are those of the session test
// init_reads_every_pro_reading_as_snapshot, on the same status frame.
#[tokio::test(start_paused = true)]
async fn galaxy_readings() {
    let r = readings(include_str!("../fixtures/buds_pro_init_derived.txt"), 500).await;
    assert_names(
        &r,
        "battery_left battery_right battery_case firmware wear_left wear_right \
         noise_control ambient_level noise_cancelling_level noise_control_cycle \
         detect_conversations conversation_timeout equalizer stereo_balance touch_lock \
         touch_and_hold sidetone noise_control_with_one_earbud double_tap_volume \
         ambient_customization low_latency",
    );
    assert_values(
        &r,
        "read",
        &json!({
            "battery_left": { "percent": 72 }, "battery_right": { "percent": 65 },
            "battery_case": { "percent": 40 }, "noise_control": "ambient", "ambient_level": 2,
            "noise_cancelling_level": 1,
            "noise_control_cycle": {
                "left": { "off": true, "ambient": false, "noise_cancelling": true },
                "right": { "off": false, "ambient": true, "noise_cancelling": true },
            },
            "detect_conversations": true, "conversation_timeout": "10-s", "equalizer": "dynamic",
            "stereo_balance": 16, "touch_lock": false,
            "touch_and_hold": { "left": "noise-control", "right": "voice-assistant" },
            "sidetone": false, "noise_control_with_one_earbud": false, "double_tap_volume": true,
            "ambient_customization": { "enabled": true, "left": 3, "right": 2, "tone": 2 },
            "low_latency": false,
            "wear_left": "in-ear",
        }),
    );
    assert_eq!(r["firmware"]["state"], "error");
    assert_eq!(r.get("dsee"), None);
}

// derived-upstream: the values are those of the manager test nothing_replay::init_reads.
#[tokio::test(start_paused = true)]
async fn nothing_readings() {
    let r = readings(
        include_str!("../fixtures/nothing_ear_init_derived.txt"),
        600,
    )
    .await;
    assert_names(
        &r,
        "battery_left battery_right battery_case firmware model_id noise_control \
         personalised_noise_cancelling equalizer enhanced_bass low_latency \
         in_ear_detection spatial_audio multipoint",
    );
    assert_values(
        &r,
        "read",
        &json!({
            "battery_left": { "percent": 72, "charging": false },
            "battery_case": { "percent": 40, "charging": true }, "model_id": "B171",
            "firmware": "2.0.9.98", "noise_control": "transparency",
            "enhanced_bass": { "enabled": true, "level": 3 }, "low_latency": false,
            "in_ear_detection": true, "multipoint": true, "equalizer": "more-bass",
        }),
    );
    assert_eq!(r["spatial_audio"]["state"], "unsupported");
}

// The sources disagree on the levels of a CMF Buds Neo (`guard::WRITES_OFF`): it has none here.
#[test]
fn a_nothing_bass_level_that_is_not_known_is_left_out() {
    let mut s = testing::nothing_snapshot("Pocket Buds", 0xB193).unwrap();
    s.nothing.as_mut().unwrap().enhanced_bass = dc_core::Reading::Value {
        value: dc_core::WriteState::Confirmed(dc_api::nothing::EnhancedBass {
            enabled: true,
            level: None,
        }),
        freshness: dc_core::Freshness::Snapshot {
            read_at: dc_core::Timestamp::from_millis(5),
        },
    };
    let device = parsed(&s);
    check(&device);
    let bass = &device["device"]["readings"]["enhanced_bass"];
    assert_eq!(bass["value"], json!({ "enabled": true }));
}

// derived-upstream: the values are those of the session tests (soundcore/tests/reads.rs) on the
// same state.
#[tokio::test(start_paused = true)]
async fn soundcore_readings() {
    let r = readings(
        include_str!("../fixtures/liberty_4_nc_init_derived.txt"),
        900,
    )
    .await;
    assert_names(
        &r,
        "battery_left battery_right battery_case firmware noise_control \
         noise_cancelling_type noise_cancelling_level adaptive_level transparency \
         transport wind_noise_reduction environment_detection equalizer single_press_left \
         single_press_right double_press_left double_press_right triple_press_left \
         triple_press_right long_press_left long_press_right noise_control_cycle \
         sound_leak_compensation gaming_mode touch_tone surround_sound auto_play_pause \
         wearing_tone touch_lock low_battery_prompt auto_power_off volume_limit ldac \
         multipoint paired_devices",
    );
    assert_values(
        &r,
        "read",
        &json!({
            "battery_left": { "percent": 80, "charging": false },
            "battery_right": { "percent": 60, "charging": true },
            "firmware": "08.61 / 08.60", "noise_control": "noise-cancelling",
            "noise_cancelling_type": "adaptive", "noise_cancelling_level": 3, "adaptive_level": 2,
            "transparency": "full", "transport": "plane", "wind_noise_reduction": false,
            "environment_detection": true, "equalizer": { "preset": "bass-booster" },
            "double_press_left": "next-track",
            "noise_control_cycle": {
                "noise_cancelling": true, "transparency": true, "normal": false,
            },
            "touch_tone": true, "gaming_mode": false, "auto_power_off": { "after_minutes": 30 },
            "ldac": false, "multipoint": true,
        }),
    );
    assert_eq!(r["volume_limit"]["value"]["enabled"], false);
    assert_eq!(r["paired_devices"]["value"][0]["name"], "Desk Laptop");
}

// derived-upstream: the values are those of the fixture header.
#[tokio::test(start_paused = true)]
async fn pixel_readings() {
    let r = readings(include_str!("../fixtures/pixel_buds_init_derived.txt"), 500).await;
    assert_names(
        &r,
        "battery_left battery_right battery_case firmware noise_control \
         noise_control_modes volume_eq equalizer equalizer_preset last_saved_equalizer \
         hold_modes hold_actions stereo_balance in_ear_detection touch_controls multipoint mono \
         volume_notifications conversation_detection case_alerts case_return_sound head_gestures",
    );
    assert_values(
        &r,
        "live",
        &json!({ "battery_right": { "percent": 65, "charging": true } }),
    );
    assert_values(
        &r,
        "read",
        &json!({
            "firmware": "1.2.300", "noise_control": "noise-cancelling",
            "noise_control_modes": ["off", "transparency", "noise-cancelling"], "volume_eq": true,
            "equalizer": { "tenths_of_db": [50, 30, 0, 0, 0] }, "equalizer_preset": "bass-boost",
            "last_saved_equalizer": { "tenths_of_db": [-10, 0, 40, 20, 0] },
            "hold_modes": {
                "off": true, "transparency": true, "noise_cancelling": true, "adaptive": false,
            },
        }),
    );
    // The replayed device has no modalias, so its model is not known.
    assert_eq!(r["multipoint"]["state"], "unsupported");
}

// derived-upstream: the values are those of the fixture header.
#[tokio::test(start_paused = true)]
async fn oppo_readings() {
    let r = readings(include_str!("../fixtures/oppo_air7_init_derived.txt"), 500).await;
    assert_names(
        &r,
        "battery_left battery_right battery_case firmware noise_control equalizer bass_level \
         dynamic_bass_levels dynamic_bass vocal_enhancement wind_noise_reduction spatial_audio high_res_audio \
         game_mode in_ear_detection dual_connection auto_answer hearing_profile \
         custom_equalizer dual_connection_devices gesture_left_single_tap gesture_left_double_tap gesture_left_triple_tap \
         gesture_left_long_press gesture_right_single_tap gesture_right_double_tap \
         gesture_right_triple_tap gesture_right_long_press",
    );
    assert_values(
        &r,
        "read",
        &json!({
            "battery_left": { "percent": 72, "charging": false },
            "battery_right": { "percent": 65, "charging": true },
            "firmware": "1.2.3.4", "noise_control": "noise-cancelling-high",
            "equalizer": "deep-bass", "game_mode": false,
            // the fixture's synthetic gesture table: double tap next, triple tap previous, hold
            // the noise cycle
            "gesture_left_double_tap": "next-track", "gesture_right_triple_tap": "previous-track",
            "gesture_right_long_press": "noise-control-cycle",
        }),
    );
    // The Air 7 has no single tap (derived-private: PN-OPPO-301).
    assert_eq!(r["gesture_left_single_tap"]["state"], json!("unsupported"));
    // The Air 7's hearing profile is not ported (no `0B` in its entry, PN-OPPO-373); its handshake
    // answer carries no bitmap, so
    // its custom curves (BudsLink RealmeBudsAir7.js:17) are not read, and the reason says so.
    assert_eq!(r["hearing_profile"]["state"], json!("unsupported"));
    assert_eq!(r["custom_equalizer"]["state"], json!("unsupported"));
    assert_eq!(
        r["custom_equalizer"]["reason"],
        json!(dc_api::oppo::CUSTOM_EQ_CAPS_NOT_READ)
    );
}

// derived-doc: the values are those of the fixture header.
#[tokio::test(start_paused = true)]
async fn cambridge_readings() {
    let r = readings(
        include_str!("../fixtures/cambridge_a100_init_derived.txt"),
        500,
    )
    .await;
    assert_names(
        &r,
        "battery_left battery_right battery_case firmware noise_control mono",
    );
    assert_values(
        &r,
        "live",
        &json!({ "battery_left": { "percent": 98, "charging": false } }),
    );
    assert_values(&r, "read", &json!({ "mono": false }));
}

// derived-doc: the values are those of the fixture (its target info is OpenXia's frame 293).
#[tokio::test(start_paused = true)]
async fn xiaomi_readings() {
    let r = readings(
        include_str!("../fixtures/redmi_buds_6_play_init_derived.txt"),
        500,
    )
    .await;
    assert_names(
        &r,
        "battery_left battery_right battery_case firmware noise_control noise_level automatic_noise_cancelling auto_answer equalizer low_latency \
         gestures",
    );
    assert_values(
        &r,
        "live",
        &json!({
            "battery_left": { "percent": 100, "charging": false },
            "battery_right": { "percent": 70, "charging": true },
        }),
    );
    assert_values(
        &r,
        "read",
        &json!({
            "firmware": "2.0.2.2", "equalizer": "standard", "low_latency": false,
            "gestures": [
                { "gesture": "single-tap", "left": "none", "right": "none" },
                { "gesture": "double-tap", "left": "play-pause", "right": "play-pause" },
                { "gesture": "triple-tap", "left": "next-track", "right": "previous-track" },
                { "gesture": "touch-and-hold", "left": "volume-up", "right": "volume-down" },
            ],
        }),
    );
    assert_eq!(r["noise_control"]["state"], "unsupported");
}

// derived-doc: the values are those of the fixture (a real Momentum 4's frames). The names of the
// paired devices are left out.
#[tokio::test(start_paused = true)]
async fn sennheiser_readings() {
    let r = readings(include_str!("../fixtures/momentum_4_init_derived.txt"), 500).await;
    assert_names(
        &r,
        "battery firmware noise_cancelling adaptive anti_wind transparency pause_in_transparency \
         transparency_level on_head_detection smart_pause auto_answer comfort_call bass_boost \
         auto_power_off sidetone sound_mode equalizer touch_controls battery_protection low_latency \
         immersive_audio head_tracking voice_prompts tap_sensitivity codec_in_use",
    );
    assert_values(
        &r,
        "read",
        &json!({
            "touch_controls": true, "voice_prompts": "voice", "codec_in_use": "aptX HD",
            "sound_mode": "equalizer",
            "battery": { "percent": 90 }, "sidetone": 0,
            "noise_cancelling": true, "adaptive": true, "anti_wind": "auto",
            "transparency": true, "pause_in_transparency": false, "transparency_level": 100,
            "on_head_detection": true, "smart_pause": false, "auto_answer": false,
            "comfort_call": true, "bass_boost": true,
            "auto_power_off": { "after_minutes": 15 }, "equalizer": [60, 60, 22, 22, 0],
        }),
    );
    assert_eq!(r["firmware"]["state"], "unsupported");
    assert_eq!(r["immersive_audio"]["state"], "unsupported");
}

// provenance: derived-doc: the values are those of the fixture (a real vivo TWS 4's reports).
#[tokio::test(start_paused = true)]
async fn vivo_readings() {
    let r = readings(include_str!("../fixtures/vivo_tws_4_init_derived.txt"), 500).await;
    assert_names(
        &r,
        "battery_left battery_right battery_case firmware noise_control noise_cancelling_level \
         transparency equalizer game_mode wear_detection wear",
    );
    assert_values(
        &r,
        "read",
        &json!({
            "battery_left": { "percent": 100, "charging": false },
            "battery_right": { "percent": 95, "charging": false },
            "noise_control": "off", "noise_cancelling_level": "mild", "transparency": "standard",
            "equalizer": "bass", "game_mode": true, "wear_detection": true,
            "wear": { "left": "out", "right": "worn" },
        }),
    );
    assert_values(&r, "live", &json!({ "firmware": "2.60.1" }));
    assert_eq!(r["battery_case"]["error"], "not-reported");
}

// derived-doc: the values are those of the fixture (a real AirPods Pro 2's battery report).
#[tokio::test(start_paused = true)]
async fn airpods_readings() {
    let r = readings(
        // provenance: observed (upstream capture), the ear detection report is that of an AirPods Pro
        // 2 USB-C with one earbud out of the case, CAPod AirPodsPro2UsbcAapSessionTest.kt:216.
        concat!(
            include_str!("../fixtures/airpods_pro_2_init_derived.txt"),
            "300 in 04 00 04 00 06 00 01 02\n"
        ),
        500,
    )
    .await;
    assert_names(
        &r,
        "battery_left battery_right battery_case firmware noise_control conversational_awareness \
         ear_detection personalized_volume volume_swipe volume_swipe_length",
    );
    assert_values(
        &r,
        "live",
        &json!({
            "battery_left": { "percent": 99, "charging": true },
            "battery_right": { "percent": 100, "charging": false },
            "battery_case": { "percent": 17, "charging": false },
            "noise_control": "noise-cancelling",
            "ear_detection": ["out-of-ear", "in-case"],
        }),
    );
    assert_eq!(r["firmware"]["state"], "unsupported");
    // Reported once at connect and never on a change (librepods `docs/AAP Definitions.md` L138).
    assert_eq!(r["conversational_awareness"]["state"], "unsupported");
    assert_eq!(
        r["conversational_awareness"]["reason"],
        "the earbuds report it only when they connect, not when it changes"
    );
}

// derived-upstream: the values are those of the dcx test
// bose_status_shows_every_reading_with_freshness, derived from boseBudsSocket.js c7d169b.
#[tokio::test(start_paused = true)]
async fn bose_readings() {
    let r = readings(
        include_str!("../fixtures/qc_ultra_earbuds_init_derived.txt"),
        500,
    )
    .await;
    assert_names(
        &r,
        "battery_left battery_right battery_case firmware in_ear_left in_ear_right \
         noise_cancelling noise_cancelling_level mode equalizer spatial_audio multipoint \
         auto_answer auto_pause auto_transparency sidetone voice_prompts auto_power_off",
    );
    assert_values(
        &r,
        "read",
        &json!({
            "battery_left": { "percent": 70 }, "firmware": "1.2.3", "in_ear_left": true,
            "in_ear_right": true, "noise_cancelling_level": { "level": 10, "enabled": true },
            "mode": { "index": 0, "name": "Quiet" }, "spatial_audio": "off", "sidetone": "low",
            "auto_answer": false, "auto_pause": true, "auto_transparency": true, "multipoint": true,
            "voice_prompts": { "enabled": true, "language": "en-US", "battery_announce": false },
        }),
    );
    let gains: Vec<&Value> = r["equalizer"]["value"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| &b["gain"])
        .collect();
    assert_eq!(gains, [0, 2, -2]);
}

// derived-upstream: the values are those of the fixture header.
#[tokio::test(start_paused = true)]
async fn fast_pair_readings() {
    let r = readings(include_str!("../fixtures/gfps_buds_init_derived.txt"), 500).await;
    assert_names(
        &r,
        "battery_left battery_right battery_case firmware noise_control \
         noise_control_modes fast_pair_model_id",
    );
    assert_values(
        &r,
        "live",
        &json!({
            "battery_left": { "percent": 87, "charging": false }, "fast_pair_model_id": 0x00aa_bbcc,
            "firmware": "1.2.3",
        }),
    );
    assert_eq!(r["battery_case"]["error"], "not-reported");
}

// derived-upstream: the fixture's auto power off is 20 minutes (dcx test qc35_ii_status).
#[tokio::test(start_paused = true)]
async fn bose_auto_power_off() {
    let r = readings(include_str!("../fixtures/qc35_ii_init_derived.txt"), 500).await;
    assert_eq!(r["auto_power_off"]["value"], json!({ "after_minutes": 20 }));
}

// observed: the values are those of the X5 Pro fixture (BudsLink pull request 76, 2026-08-17).
#[tokio::test(start_paused = true)]
async fn edifier_readings() {
    let r = readings(include_str!("../fixtures/edifier_x5_pro_observed.txt"), 500).await;
    assert_names(
        &r,
        "battery_left battery_right battery_case firmware noise_control",
    );
    assert_values(
        &r,
        "live",
        &json!({
            "battery_left": { "percent": 100 },
            "battery_right": { "percent": 100 },
            "noise_control": "noise-cancelling",
        }),
    );
    assert_values(&r, "read", &json!({ "firmware": "1.0.1" }));
    assert_eq!(r["battery_case"]["error"], "not-reported");
}

// derived-doc: the values are those of the Elite 8 Active fixture (Kindleshard, cb19218).
#[tokio::test(start_paused = true)]
async fn jabra_readings() {
    let r = readings(
        include_str!("../fixtures/elite_8_active_init_derived.txt"),
        500,
    )
    .await;
    assert_names(
        &r,
        "battery_left battery_right battery_case firmware noise_control hear_through_level \
         equalizer in_ear_detection auto_pause reduce_wind hear_through_music one_earbud_hear_through \
         button_modes sidetone call_sound call_volume answer_by_wearing mute_by_taking_out mute_reminder \
         sleep_timer announcements",
    );
    assert_values(
        &r,
        "read",
        &json!({
            "battery_left": { "percent": 80 },
            "battery_right": { "percent": 85 },
            "battery_case": { "percent": 90 },
            "firmware": "4.6.0",
            "noise_control": "noise-cancelling",
            "hear_through_level": 3,
            "equalizer": { "preset": "bass-boost" },
            "in_ear_detection": true,
            "auto_pause": false,
            "reduce_wind": true,
            "hear_through_music": "plays on",
            "one_earbud_hear_through": false,
            "button_modes": "all three",
            "sidetone": "4",
            "call_sound": "neutral",
            "call_volume": true,
            "answer_by_wearing": false,
            "mute_by_taking_out": false,
            "mute_reminder": false,
            "sleep_timer": "30 minutes",
            "announcements": "voice",
        }),
    );
}

// derived-doc: the values are those of dc-app's Elite 3 fixture (PairFree 67877f47, docs/jabra/PROTOCOL.md L155-L159).
#[tokio::test(start_paused = true)]
async fn jabra_bands_that_the_earbuds_say() {
    let r = readings(
        include_str!("../../../dc-app/tests/fixtures/elite_3_derived.txt"),
        500,
    )
    .await;
    assert_values(
        &r,
        "read",
        &json!({
            "equalizer": { "preset": "bass-boost" },
            "equalizer_bands": {
                "hertz": [80, 300, 1000, 3000, 10000],
                "highest_gains": [360, 360, 360, 360, 600],
            },
        }),
    );
}
