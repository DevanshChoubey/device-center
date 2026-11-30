//! Cambridge Audio devices through the device manager (helpers come from the parent module).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration-test helpers outside #[test] functions"
)]

use crate::helpers::*;

use std::sync::Arc;

use dc_api::SettingsSupport;
use dc_api::cambridge::{CambridgeSetting, NoiseControl as CambridgeNoiseControl};
use dc_api::testing::{self, ReplayOptions};
use dc_api::{ApiError, DeviceSnapshot, Setting};
use dc_core::{Brand, DeviceClass, Part, Reading};
use dc_protocol::model::{SPP_UUID, Uuid128};
use dc_transport::{BtAddr, PairedDevice, RecordedTransport, Transport, parse};

/// The four Qualcomm vendor UUIDs an A100 advertises.
// derived-upstream: cambridgeBudsDevice.js:22-27, c7d169b
fn vendor_uuids() -> Vec<Uuid128> {
    (4..=7)
        .map(|n| Uuid128::parse(&format!("0000eb0{n}-d102-11e1-9b23-00025b00a5a5")).unwrap())
        .collect()
}

fn a100_device(name: Option<&str>) -> PairedDevice {
    let mut uuids = vec![SPP_UUID];
    uuids.extend(vendor_uuids());
    PairedDevice {
        addr: BtAddr([2, 0, 0, 0, 0, 7]),
        name: name.map(str::to_owned),
        modalias: None,
        uuids,
        connected: true,
    }
}

fn scripted(device: PairedDevice) -> Arc<Scripted> {
    let scripted = Scripted::new(RecordedTransport::new(device, parse("").unwrap()), 0);
    *scripted.modalias.lock().unwrap() = None;
    Arc::new(scripted)
}

fn why<T>(reading: &Reading<T>) -> Option<&str> {
    match reading {
        Reading::Unsupported { reason } => Some(reason),
        Reading::Value { .. } | Reading::Error(_) => None,
    }
}

fn sony_reasons(s: &DeviceSnapshot) -> Vec<Option<&str>> {
    vec![
        why(&s.listening),
        why(&s.equalizer),
        why(&s.speak_to_chat),
        why(&s.speak_to_chat_config),
        why(&s.dsee),
        why(&s.pause_when_taken_off),
        why(&s.auto_power_off),
        why(&s.voice_notifications),
        why(&s.paired_hosts),
    ]
}

#[tokio::test(start_paused = true)]
async fn a100_is_cambridge() {
    let mut h = start(scripted(a100_device(Some("Melomania A100 Desk"))));
    let s = h.first("listing", |_| true).await;
    assert_eq!(s.model, Some("Melomania A100"));
    assert_eq!(s.brand, Some(Brand::CambridgeAudio));
    assert_eq!(s.class, Some(DeviceClass::Earbuds));
    // derived-upstream: deviceConfigs/MelomaniaA100.js batteryCase, c7d169b
    assert_eq!(s.parts, &[Part::Left, Part::Right, Part::Case]);
    assert_eq!(s.settings, SettingsSupport::CliOnly);
    assert_eq!(s.galaxy, None);
    assert!(s.cambridge.is_some());
}

#[tokio::test(start_paused = true)]
async fn cambridge_sony_fields_are_unsupported() {
    let mut h = start(scripted(a100_device(Some("Melomania A100"))));
    let s = h.first("listing", |_| true).await;
    // plan call 12
    assert_eq!(
        sony_reasons(&s),
        vec![Some("not available on Melomania A100"); 9]
    );
}

#[tokio::test(start_paused = true)]
async fn needs_name_opens_no_link() {
    let transport = scripted(a100_device(None));
    let mut h = start(Arc::clone(&transport) as Arc<dyn Transport>);
    let s = h.first("listing", |_| true).await;
    // plan call 6: the UUIDs without a name are not yet a model
    assert_eq!(s.model, None);
    assert_eq!(s.cambridge, None);
    h.at(10_000).await;
    assert_eq!(transport.opens(), Vec::<u128>::new(), "no link is opened");
}

#[tokio::test(start_paused = true)]
async fn another_name_with_the_uuids_is_not_cambridge() {
    let mut h = start(scripted(a100_device(Some("Some Headset"))));
    let s = h.first("listing", |_| true).await;
    assert_eq!(s.model, None);
    assert_eq!(s.cambridge, None);
}

#[tokio::test(start_paused = true)]
async fn sony_and_galaxy_snapshots_have_no_cambridge() {
    let mut h = start(Arc::new(xm4(INIT)));
    let s = h.first("init", init_done).await;
    assert_eq!(s.cambridge, None);
    assert_eq!(s.model, Some("WH-1000XM4"));
    let text = "# provenance: derived-upstream\n# address: 02:00:00:00:00:05\n\
                # name: Pocket Buds\n# model: Galaxy Buds Pro\n";
    let mut h = start(testing::recorded(text, ReplayOptions::default()).unwrap());
    let s = h.first("listing", |_| true).await;
    assert_eq!(s.cambridge, None);
    assert!(s.galaxy.is_some());
}

#[tokio::test(start_paused = true)]
async fn sony_session_refuses_cambridge_setting() {
    let transport = xm4(INIT);
    let mut h = start(Arc::new(transport.clone()));
    let s = h.first("init", init_done).await;
    h.at(500).await;
    let ticket = h.manager().set(
        &s.id,
        Setting::Cambridge(CambridgeSetting::NoiseControl(CambridgeNoiseControl::Anc)),
    );
    assert_eq!(
        answer(&ticket).await,
        Err(ApiError::FeatureNotOnModel {
            feature: "Cambridge Audio settings",
            model: "WH-1000XM4",
        })
    );
    h.at(1_000).await;
    assert_eq!(transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn galaxy_session_refuses_cambridge_setting() {
    let fixture = include_str!("../fixtures/buds_pro_init_derived.txt");
    let transport = testing::recorded(fixture, ReplayOptions::default()).unwrap();
    let mut h = start(transport);
    let s = h
        .first("the noise-control push", |s| {
            s.galaxy
                .as_ref()
                .is_some_and(|g| g.noise_control.value().is_some())
        })
        .await;
    let ticket = h.manager().set(
        &s.id,
        Setting::Cambridge(CambridgeSetting::NoiseControl(CambridgeNoiseControl::Anc)),
    );
    assert_eq!(
        answer(&ticket).await,
        Err(ApiError::FeatureNotOnModel {
            feature: "Cambridge Audio settings",
            model: "Galaxy Buds Pro",
        })
    );
}

#[tokio::test(start_paused = true)]
async fn testing_header_resolves_a_cambridge_model() {
    let text = "# provenance: derived-upstream\n# address: 02:00:00:00:00:07\n\
                # name: Melomania A100 Desk\n# model: Melomania A100\n";
    let mut h = start(testing::recorded(text, ReplayOptions::default()).unwrap());
    let s = h.first("listing", |_| true).await;
    assert_eq!(s.model, Some("Melomania A100"));
    assert_eq!(s.brand, Some(Brand::CambridgeAudio));
}
