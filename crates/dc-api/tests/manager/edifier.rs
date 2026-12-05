//! Edifier earbuds through the manager: LE discovery runs at most once per connection of the
//! classic device (owner ruling on #156: repeated discovery can disturb the audio).
//!
//! The device and its answers are made up (derived-doc): the tests are about what the manager
//! opens, not about frames.

use std::sync::Arc;

use dc_api::DeviceSnapshot;
use dc_core::{LinkState, Reading};
use dc_protocol::edifier::models::EDIFIER_UUID;
use dc_transport::{
    BtAddr, LinkProfile, PairedDevice, RecordedTransport, Transport, TransportError,
    TransportEvent, parse,
};

use crate::helpers::*;

const EDIFIER_ADDR: BtAddr = BtAddr([2, 0, 0, 0, 0, 1]);

fn edifier() -> RecordedTransport {
    let device = PairedDevice {
        addr: EDIFIER_ADDR,
        name: Some("Pocket Buds".to_owned()),
        modalias: None,
        uuids: vec![EDIFIER_UUID],
        connected: true,
        identity_known: true,
    };
    RecordedTransport::new(device, parse("# provenance: derived-doc\n").unwrap())
}

fn scripted(error: TransportError) -> Arc<Scripted> {
    let scripted = Arc::new(Scripted::new(edifier(), 0));
    *scripted.modalias.lock().unwrap() = None;
    *scripted.open_error.lock().unwrap() = Some(error);
    scripted
}

/// Whether each open was allowed to run LE discovery.
fn discovery(scripted: &Scripted) -> Vec<bool> {
    scripted
        .profiles()
        .into_iter()
        .map(|p| match p {
            LinkProfile::Gatt { discover, .. } => discover,
            LinkProfile::Rfcomm { .. } | LinkProfile::L2cap { .. } => panic!("{p:?}"),
        })
        .collect()
}

fn no_channel(s: &DeviceSnapshot) -> bool {
    matches!(
        s.battery.first().map(|p| &p.reading),
        Some(Reading::Unsupported { reason }) if reason.contains("reconnect")
    )
}

#[tokio::test(start_paused = true)]
async fn no_control_channel_means_one_discovery_until_the_earbuds_reconnect() {
    let scripted = scripted(TransportError::ServiceNotFound);
    let mut h = start(Arc::clone(&scripted) as Arc<dyn Transport>);
    let s = h.first("no channel", no_channel).await;
    assert!(
        matches!(s.link, LinkState::Connected { .. }),
        "{:?}",
        s.link
    );
    assert_eq!(
        s.battery[0].reading,
        Reading::Unsupported {
            reason: "no Edifier control channel found; reconnect the device to try again"
                .to_owned()
        }
    );
    // Nothing is opened again while the classic device stays connected.
    h.at(300_000).await;
    assert_eq!(discovery(&scripted), [true]);

    // A new connection of the classic device may discover once more.
    scripted.inner.set_connected(false);
    scripted.inject(TransportEvent::Changed(EDIFIER_ADDR)).await;
    h.at(310_000).await;
    assert!(!matches!(h.devices()[0].link, LinkState::Connected { .. }));
    scripted.inner.set_connected(true);
    scripted.inject(TransportEvent::Changed(EDIFIER_ADDR)).await;
    h.at(320_000).await;
    assert_eq!(discovery(&scripted), [true, true]);
    h.at(600_000).await;
    assert_eq!(discovery(&scripted), [true, true]);
}

#[tokio::test(start_paused = true)]
async fn a_failed_open_after_discovery_retries_without_discovering() {
    // The peer was found but the open failed: later attempts use the peer BlueZ now knows.
    let scripted = scripted(TransportError::Timeout);
    let h = start(Arc::clone(&scripted) as Arc<dyn Transport>);
    h.at(60_000).await;
    let opens = discovery(&scripted);
    assert!(opens.len() > 2, "{opens:?}");
    assert!(opens[0]);
    assert!(opens[1..].iter().all(|d| !d), "{opens:?}");
}
