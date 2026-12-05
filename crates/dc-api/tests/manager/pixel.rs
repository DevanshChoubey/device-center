//! Pixel Buds through the device manager, over the derived init exchange
//! (`fixtures/pixel_buds_init_derived.txt` says where its frames come from).

#![allow(
    clippy::unwrap_used,
    reason = "integration-test helpers outside #[test] functions"
)]

use crate::helpers::*;

use std::sync::Arc;

use dc_api::DeviceSnapshot;
use dc_core::{Freshness, LinkState, Reading};
use dc_protocol::model::GOOGLE_MAESTRO_UUID;
use dc_transport::{BtAddr, PairedDevice, RecordedTransport, parse};

const INIT: &str = include_str!("../fixtures/pixel_buds_init_derived.txt");

fn init_done(s: &DeviceSnapshot) -> bool {
    s.pixel.as_ref().is_some_and(|p| {
        matches!(&p.last_saved_eq, Reading::Value { freshness, .. }
            if !matches!(freshness, Freshness::Stale { .. }))
    })
}

// Real buds close the Maestro channel while the Bluetooth link stays up, for example when a bud is taken
// out (the notes on the captures named in docs/pixel-id-audit.md). The channel is opened again.
#[tokio::test(start_paused = true)]
async fn the_channel_is_reopened_when_only_it_closes() {
    let device = PairedDevice {
        addr: BtAddr([2, 0, 0, 0, 0, 1]),
        name: Some("Pocket Buds".to_owned()),
        modalias: None,
        uuids: vec![GOOGLE_MAESTRO_UUID],
        connected: true,
        identity_known: true,
    };
    let transport = RecordedTransport::new(device, parse(INIT).unwrap()).disconnect_at(3000);
    let mut h = start(Arc::new(transport.clone()));
    h.first("init", init_done).await;
    let s = h
        .first("reconnecting", |s| {
            matches!(s.link, LinkState::Reconnecting { .. })
        })
        .await;
    assert!(!init_done(&s), "old values are stale");
    let s = h.first("read again", init_done).await;
    assert_eq!(s.link, LinkState::Connected { since: ms(4000) });
    assert_eq!(transport.mismatches(), Vec::<String>::new());
}
