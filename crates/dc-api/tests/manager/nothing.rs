//! Nothing and CMF devices through the device manager (helpers come from the parent module).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration-test helpers outside #[test] functions"
)]

use crate::helpers::*;

use std::sync::Arc;

use dc_api::nothing::{NothingNoise, NothingSetting};
use dc_api::{ApiError, Setting, SettingsSupport};
use dc_core::{Brand, DeviceClass, Part};
use dc_protocol::model::SPP_UUID;
use dc_protocol::nothing::models::NOTHING_UUID;
use dc_transport::{BtAddr, PairedDevice, RecordedTransport, parse};

// derived-upstream: nothingBudsDevice.js:16-21 (vendor UUID), c7d169b.
fn nothing_device() -> PairedDevice {
    PairedDevice {
        addr: BtAddr([2, 0, 0, 0, 0, 0x31]),
        name: Some("Nothing Ear (a)".to_owned()),
        modalias: None,
        uuids: vec![SPP_UUID, NOTHING_UUID],
        connected: false,
        identity_known: true,
    }
}

#[tokio::test(start_paused = true)]
async fn nothing_device_lists_as_nothing() {
    let scripted = Scripted::new(
        RecordedTransport::new(nothing_device(), parse("").unwrap()),
        0,
    );
    *scripted.modalias.lock().unwrap() = None;
    let mut h = start(Arc::new(scripted));
    let s = h.first("listing", |_| true).await;
    assert_eq!(s.brand, Some(Brand::Nothing));
    assert_eq!(s.model, Some("Nothing Ear (a)"));
    assert_eq!(s.class, Some(DeviceClass::Earbuds));
    assert_eq!(s.settings, SettingsSupport::CliOnly);
    assert_eq!(s.parts, &[Part::Left, Part::Right, Part::Case]);
    assert!(s.nothing.is_some());
    assert_eq!(s.galaxy, None);
}

#[tokio::test(start_paused = true)]
async fn sony_session_refuses_nothing_setting() {
    let transport = xm4(INIT);
    let mut h = start(Arc::new(transport.clone()));
    let s = h.first("init", init_done).await;
    h.at(500).await;
    let ticket = h.manager().set(
        &s.id,
        Setting::Nothing(NothingSetting::NoiseControl(NothingNoise::Off)),
    );
    assert_eq!(
        answer(&ticket).await,
        Err(ApiError::FeatureNotOnModel {
            feature: "Nothing settings",
            model: "WH-1000XM4",
        })
    );
    h.at(1_000).await;
    assert_eq!(transport.mismatches(), Vec::<String>::new());
}
