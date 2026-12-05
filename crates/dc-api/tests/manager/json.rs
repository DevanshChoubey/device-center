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
    let h = start(testing::recorded(fixture, ReplayOptions::default()).unwrap());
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
    assert_eq!(json::devices(&[]), r#"{"devices":[],"format":1}"#);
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

#[tokio::test(start_paused = true)]
async fn galaxy_readings() {
    let r = readings(include_str!("../fixtures/buds_pro_init_derived.txt"), 500).await;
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
            "wear_left": "in-ear",
        }),
    );
    assert_eq!(r["firmware"]["state"], "error");
    assert_eq!(r.get("dsee"), None);
}

#[tokio::test(start_paused = true)]
async fn nothing_readings() {
    let r = readings(
        include_str!("../fixtures/nothing_ear_init_derived.txt"),
        300,
    )
    .await;
    assert_values(
        &r,
        "read",
        &json!({
            "battery_left": { "percent": 72, "charging": false },
            "battery_case": { "percent": 40, "charging": true }, "model_id": "B171",
            "firmware": "2.0.9.98", "noise_control": "transparency",
            "enhanced_bass": { "enabled": true, "level": 3 }, "low_latency": false,
            "in_ear_detection": true, "multipoint": true,
        }),
    );
    assert_eq!(
        r["equalizer"],
        json!({
            "state": "unsupported",
            "reason": "preset number 3 has no confirmed name on this model yet",
        })
    );
    assert_eq!(r["spatial_audio"]["state"], "unsupported");
}

#[tokio::test(start_paused = true)]
async fn soundcore_readings() {
    let r = readings(
        include_str!("../fixtures/liberty_4_nc_init_derived.txt"),
        900,
    )
    .await;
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

#[tokio::test(start_paused = true)]
async fn pixel_readings() {
    let r = readings(include_str!("../fixtures/pixel_buds_init_derived.txt"), 500).await;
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
        }),
    );
}

#[tokio::test(start_paused = true)]
async fn bose_readings() {
    let r = readings(
        include_str!("../fixtures/qc_ultra_earbuds_init_derived.txt"),
        500,
    )
    .await;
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

#[tokio::test(start_paused = true)]
async fn fast_pair_readings() {
    let r = readings(include_str!("../fixtures/gfps_buds_init_derived.txt"), 500).await;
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
