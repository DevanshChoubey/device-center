//! Google Fast Pair devices through the device manager (helpers come from the parent module).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration-test helpers outside #[test] functions"
)]

use crate::helpers::*;

use dc_api::testing::{self, ReplayOptions};
use dc_api::{AncState, SettingsSupport};
use dc_core::{DeviceClass, Freshness, LinkState, Part, ReadError, Reading, WriteState};

const BUDS: &str = include_str!("../fixtures/gfps_buds_init_derived.txt");

// derived-upstream: gfpsSocket.js:80-197, gfpsDevice.js:59-85, c7d169b (the init exchange); the
// values are the fixture's synthetic inputs
#[tokio::test(start_paused = true)]
async fn gfps_device_gets_a_session_on_replay() {
    let transport = testing::recorded(BUDS, ReplayOptions::default()).unwrap();
    let mut h = start(transport);
    let s = h
        .first("the init exchange", |s| {
            s.firmware.value().is_some()
                && s.gfps
                    .as_ref()
                    .is_some_and(|g| g.noise_control.value().is_some())
        })
        .await;
    assert_eq!(s.model, Some("Fast Pair device"));
    assert_eq!(s.brand, None);
    assert_eq!(s.settings, SettingsSupport::CliOnly);
    assert_eq!(s.link, LinkState::Connected { since: ms(0) });
    assert_eq!(s.class, Some(DeviceClass::Earbuds));
    assert_eq!(s.parts, &[Part::Left, Part::Right, Part::Case]);
    assert_eq!(s.battery.len(), 3);
    assert_eq!(s.battery[2].reading, Reading::Error(ReadError::NotReported));
    let g = s.gfps.as_ref().unwrap();
    assert_eq!(
        g.noise_control,
        Reading::Value {
            value: WriteState::Confirmed(AncState::NoiseCancelling),
            freshness: Freshness::Snapshot { read_at: ms(60) },
        }
    );
    assert_eq!(
        g.model_id,
        Reading::Value {
            value: 0x00aa_bbcc,
            freshness: Freshness::Live {
                received_at: ms(20)
            },
        }
    );
}

#[tokio::test(start_paused = true)]
async fn protocol_header_is_gfps() {
    let transport = testing::recorded(BUDS, ReplayOptions::default()).unwrap();
    let mut h = start(transport);
    let s = h.first("listing", |_| true).await;
    assert_eq!(h.manager().protocol_header(&s.id), Some("gfps"));
}
