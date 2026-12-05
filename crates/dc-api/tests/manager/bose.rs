//! Bose devices through the device manager (helpers come from the parent module).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration-test helpers outside #[test] functions"
)]

use crate::helpers::*;

use std::sync::Arc;

use dc_api::bose::{BoseSetting, SpatialMode};
use dc_api::testing::{self, ReplayOptions};
use dc_api::{ApiError, Setting};

const BUDS_PRO_INIT: &str = include_str!("../fixtures/buds_pro_init_derived.txt");

// our rule A3: a Sony session has no Bose settings and sends nothing
#[tokio::test(start_paused = true)]
async fn sony_session_refuses_bose_setting() {
    let transport = xm4(INIT);
    let mut h = start(Arc::new(transport.clone()));
    let s = h.first("init", init_done).await;
    h.at(500).await;
    let ticket = h
        .manager()
        .set(&s.id, Setting::Bose(BoseSetting::Multipoint(true)));
    assert_eq!(
        answer(&ticket).await,
        Err(ApiError::FeatureNotOnModel {
            feature: "Bose settings",
            model: "WH-1000XM4",
        })
    );
    h.at(1_000).await;
    assert_eq!(transport.mismatches(), Vec::<String>::new());
}

// our rule A3: a Galaxy session has no Bose settings
#[tokio::test(start_paused = true)]
async fn galaxy_session_refuses_bose_setting() {
    let transport = testing::recorded(BUDS_PRO_INIT, ReplayOptions::default()).unwrap();
    let mut h = start(transport);
    let s = h
        .first("battery", |s| {
            s.galaxy.is_some() && s.battery.iter().any(|p| p.reading.value().is_some())
        })
        .await;
    let ticket = h
        .manager()
        .set(&s.id, Setting::Bose(BoseSetting::Spatial(SpatialMode::Off)));
    assert_eq!(
        answer(&ticket).await,
        Err(ApiError::FeatureNotOnModel {
            feature: "Bose settings",
            model: "Galaxy Buds Pro",
        })
    );
}

// derived-upstream: boseBudsConfig.js (QC35SE.js, id 4020, QuietComfort 35 II), c7d169b
#[tokio::test(start_paused = true)]
async fn bose_device_is_listed_with_its_model() {
    let text = "# provenance: derived-upstream\n# address: 02:00:00:00:00:09\n\
                # name: Pocket Buds\n# model: QuietComfort 35 II\n";
    let mut h = start(testing::recorded(text, ReplayOptions::default()).unwrap());
    let s = h.first("listing", |_| true).await;
    assert_eq!(s.model, Some("QuietComfort 35 II"));
    assert_eq!(s.brand, Some(dc_core::Brand::Bose));
    assert_eq!(s.settings, dc_api::SettingsSupport::CliOnly);
}
