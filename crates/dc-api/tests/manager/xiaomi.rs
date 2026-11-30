//! Xiaomi and Redmi earbuds through the device manager (helpers come from the parent module).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration-test helpers outside #[test] functions"
)]

use crate::helpers::*;

use std::sync::Arc;

use dc_api::testing::{self, ReplayOptions};
use dc_api::{ChallengeSource, ManagerConfig, SettingsSupport};
use dc_core::{DeviceClass, LinkState};
use dc_protocol::model::{GALAXY_MEP_UUID, SONY_V1_UUID, XIAOMI_UUID};
use dc_transport::{BtAddr, PairedDevice, RecordedTransport, parse};

const SIX_PRO: &str = include_str!("../fixtures/redmi_buds_6_pro_init_derived.txt");

/// The challenge the six-Pro fixture was written with (its first `out` frame carries `00 .. 0f`).
const CHALLENGE: [u8; 16] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];

fn fixed() -> ManagerConfig {
    let mut config = ManagerConfig::new([7; 32]);
    config.challenge = ChallengeSource::Fixed(CHALLENGE);
    config
}

fn xiaomi_device(uuids: Vec<dc_protocol::model::Uuid128>) -> PairedDevice {
    PairedDevice {
        addr: BtAddr([2, 0, 0, 0, 0, 1]),
        name: Some("Studio Buds".to_owned()),
        modalias: None,
        uuids,
        connected: true,
    }
}

#[tokio::test(start_paused = true)]
async fn xiaomi_device_runs_a_session() {
    assert_eq!(testing::replay_challenge(SIX_PRO), Some(CHALLENGE));
    let transport = testing::recorded(SIX_PRO, ReplayOptions::default()).unwrap();
    let mut h = start_with(transport, fixed());
    let s = h
        .first("the init exchange", |s| {
            s.xiaomi
                .as_ref()
                .is_some_and(|x| x.noise_control.value().is_some())
        })
        .await;
    // derived-upstream: the fixture's `# model:` header (the info reply's model bytes name the
    // six Pro), c7d169b
    assert_eq!(s.model, Some("Redmi Buds 6 Pro"));
    assert_eq!(s.class, Some(DeviceClass::Earbuds));
    // our rule A1: no app screen yet, so the CLI is the only way to change a setting
    assert_eq!(s.settings, SettingsSupport::CliOnly);
    assert_eq!(s.link, LinkState::Connected { since: ms(0) });
    assert!(s.battery.iter().any(|b| b.reading.value().is_some()));
}

#[tokio::test(start_paused = true)]
async fn xiaomi_listed_before_connect() {
    // our rule A1: nothing is known before the session runs, so no reading holds a value
    let scripted = Scripted::new(
        RecordedTransport::new(xiaomi_device(vec![XIAOMI_UUID]), parse("").unwrap()),
        0,
    );
    let mut h = start(Arc::new(scripted));
    let s = h.first("listing", |_| true).await;
    assert_eq!(s.name.as_deref(), Some("Studio Buds"));
    assert_eq!(s.model, None);
    assert_eq!(s.settings, SettingsSupport::CliOnly);
    assert!(s.xiaomi.is_some());
    assert!(s.battery.iter().all(|b| b.reading.value().is_none()));
    assert!(s.firmware.value().is_none());
}

#[tokio::test(start_paused = true)]
async fn model_survives_link_drop() {
    let transport = testing::recorded(
        SIX_PRO,
        ReplayOptions {
            disconnect_at_ms: Some(2000),
            ..ReplayOptions::default()
        },
    )
    .unwrap();
    let mut h = start_with(transport, fixed());
    h.first("identified", |s| s.model == Some("Redmi Buds 6 Pro"))
        .await;
    let s = h
        .first("reconnecting", |s| {
            matches!(s.link, LinkState::Reconnecting { .. })
        })
        .await;
    // the model is a fact about the device, not a reading: a drop does not forget it, while the
    // values read from the device are no longer current (checked by the Galaxy and Sony drops)
    assert_eq!(s.model, Some("Redmi Buds 6 Pro"));
}

#[tokio::test(start_paused = true)]
async fn xiaomi_uuid_wins_over_other_families() {
    // our ruling: a device advertising the Xiaomi UUID is Xiaomi whatever else it advertises
    let scripted = Scripted::new(
        RecordedTransport::new(
            xiaomi_device(vec![SONY_V1_UUID, GALAXY_MEP_UUID, XIAOMI_UUID]),
            parse("").unwrap(),
        ),
        0,
    );
    let mut h = start(Arc::new(scripted));
    let s = h.first("listing", |_| true).await;
    assert!(s.xiaomi.is_some());
    assert!(s.galaxy.is_none());
}
