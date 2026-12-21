//! A Nothing ear (1) through the device manager: its replies announce a CRC and carry none.
//!
//! Provenance of every frame: the header of `fixtures/nothing_ear1_init_no_crc.txt`.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration-test helpers outside #[test] functions"
)]

use crate::helpers::*;

use std::sync::Arc;

use dc_api::nothing::NothingNoise;
use dc_core::{Freshness, Part, Reading, WriteState};
use dc_protocol::nothing::models::{EqPreset, NOTHING_UUID};
use dc_transport::{BtAddr, PairedDevice, RecordedTransport, parse};

const INIT: &str = include_str!("../fixtures/nothing_ear1_init_no_crc.txt");

#[tokio::test(start_paused = true)]
async fn replies_without_their_crc_are_read() {
    let device = PairedDevice {
        addr: BtAddr([2, 0, 0, 0, 0, 0x31]),
        name: Some("Nothing ear (1)".to_owned()),
        modalias: None,
        uuids: vec![NOTHING_UUID],
        connected: true,
        identity_known: true,
    };
    let transport = RecordedTransport::new(device, parse(INIT).unwrap());
    let h = start(Arc::new(transport.clone()));
    h.at(2_900).await;
    let s = h.devices().remove(0);
    assert_eq!(transport.mismatches(), Vec::<String>::new());
    assert_eq!(s.model, Some("Nothing ear (1)"));
    assert_eq!(s.firmware.value().map(String::as_str), Some("0.6700.1.88"));
    for part in [Part::Left, Part::Right] {
        let shown = s.battery.iter().find(|p| p.part == part).unwrap();
        assert_eq!(shown.reading.value().unwrap().percent.get(), 90);
    }
    let n = s.nothing.unwrap();
    assert_eq!(
        n.eq_preset.value(),
        Some(&WriteState::Confirmed(EqPreset::Balanced))
    );
    assert_eq!(n.low_latency.value(), Some(&WriteState::Confirmed(true)));
    assert_eq!(
        n.noise_control.value(),
        Some(&WriteState::Confirmed(NothingNoise::Off))
    );

    // the push that follows is read too: nothing of the last reply is left in its way
    h.at(3_100).await;
    let s = h.devices().remove(0);
    let left = s.battery.iter().find(|p| p.part == Part::Left).unwrap();
    assert!(matches!(
        left.reading,
        Reading::Value {
            freshness: Freshness::Live { .. },
            ..
        }
    ));
}
