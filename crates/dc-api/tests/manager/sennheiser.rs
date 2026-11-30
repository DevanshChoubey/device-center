//! Sennheiser devices through the device manager (helpers come from the parent module).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration-test helpers outside #[test] functions"
)]

use crate::helpers::*;

use std::sync::Arc;

use dc_api::sennheiser::{SennheiserReadings, SennheiserSetting};
use dc_api::testing::{self, ReplayOptions};
use dc_api::{ApiError, DeviceSnapshot, Setting, SettingsSupport};
use dc_core::{Brand, ReadError, Reading};
use dc_protocol::model::SENNHEISER_UUID;
use dc_transport::{BtAddr, PairedDevice, RecordedTransport, parse};

const BUDS_PRO_INIT: &str = include_str!("../fixtures/buds_pro_init_derived.txt");

/// A paired Sennheiser that is not connected: the UUID is the only fact the OS has.
fn sennheiser_device(connected: bool) -> PairedDevice {
    PairedDevice {
        addr: BtAddr([2, 0, 0, 0, 0, 7]),
        // A name no table knows: recognition is by service UUID alone.
        name: Some("Quiet Cans".to_owned()),
        modalias: None,
        // derived-upstream: senhBuds/senhBudsConfig.js (the RFCOMM service UUID), c7d169b
        uuids: vec![SENNHEISER_UUID],
        connected,
    }
}

fn sennheiser_transport(connected: bool) -> Arc<Scripted> {
    let recorded = RecordedTransport::new(sennheiser_device(connected), parse("").unwrap());
    // the recorded transport reports a device connected until it is told otherwise
    recorded.set_connected(connected);
    let scripted = Scripted::new(recorded, 0);
    *scripted.modalias.lock().unwrap() = None;
    Arc::new(scripted)
}

fn reading_errors(r: &SennheiserReadings) -> Vec<Option<&ReadError>> {
    fn e<T>(reading: &Reading<T>) -> Option<&ReadError> {
        match reading {
            Reading::Error(error) => Some(error),
            Reading::Value { .. } | Reading::Unsupported { .. } => None,
        }
    }
    vec![
        e(&r.wear),
        e(&r.anc),
        e(&r.anti_wind),
        e(&r.adaptive),
        e(&r.noise_level),
        e(&r.audio_mode),
        e(&r.eq),
        e(&r.bass_boost),
        e(&r.crossfeed),
        e(&r.sidetone),
        e(&r.comfort_call),
        e(&r.pause_on_transparency),
        e(&r.on_head_detection),
        e(&r.smart_pause),
        e(&r.auto_answer),
        e(&r.auto_power_off),
        e(&r.codec),
    ]
}

#[tokio::test(start_paused = true)]
async fn uuid_alone_is_sennheiser() {
    let mut h = start(sennheiser_transport(false));
    let s = h.first("listing", |_| true).await;
    assert_eq!(s.brand, Some(Brand::Sennheiser));
    // The model is learned after the first connect (owner ruling 1), never guessed from a name.
    assert_eq!(s.model, None);
    assert_eq!(s.name.as_deref(), Some("Quiet Cans"));
    assert_eq!(s.settings, SettingsSupport::CliOnly);
    assert_eq!(s.galaxy, None);
    assert!(s.sennheiser.is_some());
}

#[tokio::test(start_paused = true)]
async fn not_connected_readings() {
    let mut h = start(sennheiser_transport(false));
    let s = h.first("listing", |_| true).await;
    let r = s.sennheiser.expect("a Sennheiser device has readings");
    // our rule A1: nothing was read, and the device is not connected: no value, and the reason
    // is that it is not connected
    assert!(
        reading_errors(&r)
            .iter()
            .all(|e| *e == Some(&ReadError::NotConnected)),
        "{r:?}"
    );
    assert_eq!(s.battery.len(), 0);
    assert_eq!(s.firmware, Reading::Error(ReadError::NotConnected));
    // every Sony-only field says it is not available on this brand
    assert!(matches!(s.listening, Reading::Unsupported { .. }));
    assert!(matches!(s.dsee, Reading::Unsupported { .. }));
}

#[tokio::test(start_paused = true)]
async fn replay_header_sennheiser() {
    let text = "# provenance: derived-upstream\n# protocol: sennheiser\n\
                # address: 02:00:00:00:00:01\n# name: Quiet Cans\n";
    let mut h = start(testing::recorded(text, ReplayOptions::default()).unwrap());
    let s = h.first("listing", |_| true).await;
    assert_eq!(s.brand, Some(Brand::Sennheiser));
    assert_eq!(h.manager().protocol_header(&s.id), Some("sennheiser"));
    // a Sony device still has no header, and a Sennheiser fixture needs no `model` line
    let mut h = start(Arc::new(xm4(INIT)));
    let s = h.first("listing", |_| true).await;
    assert_eq!(h.manager().protocol_header(&s.id), None);
}

#[tokio::test(start_paused = true)]
async fn replay_header_rejects_an_unknown_protocol() {
    let text = "# protocol: bose\n# address: 02:00:00:00:00:01\n";
    assert!(testing::recorded(text, ReplayOptions::default()).is_err());
}

#[tokio::test(start_paused = true)]
async fn other_brands_refuse_sennheiser_setting() {
    // our rule A3: a Sony session and a Galaxy session have no Sennheiser settings, and send nothing
    let setting = Setting::Sennheiser(SennheiserSetting::Anc(true));
    let transport = xm4(INIT);
    let mut h = start(Arc::new(transport.clone()));
    let s = h.first("init", init_done).await;
    h.at(500).await;
    let ticket = h.manager().set(&s.id, setting);
    assert_eq!(
        answer(&ticket).await,
        Err(ApiError::FeatureNotOnModel {
            feature: "Sennheiser settings",
            model: "WH-1000XM4",
        })
    );
    h.at(1_000).await;
    assert_eq!(transport.mismatches(), Vec::<String>::new());

    let galaxy = testing::recorded(BUDS_PRO_INIT, ReplayOptions::default()).unwrap();
    let mut h = start(galaxy);
    let s: DeviceSnapshot = h
        .first("the noise-control push", |s| {
            s.galaxy
                .as_ref()
                .is_some_and(|g| g.noise_control.value().is_some())
        })
        .await;
    let ticket = h.manager().set(&s.id, setting);
    assert_eq!(
        answer(&ticket).await,
        Err(ApiError::FeatureNotOnModel {
            feature: "Sennheiser settings",
            model: "Galaxy Buds Pro",
        })
    );
}
