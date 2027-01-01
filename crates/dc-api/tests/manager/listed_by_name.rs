//! A paired device that is tried by its name is listed before any state has named its model: not
//! connected at start, through a check, after a disconnect, and until the system removes it.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration-test helpers outside #[test] functions"
)]

use crate::helpers::*;

use std::sync::Arc;
use std::sync::atomic::Ordering;

use dc_api::DeviceSnapshot;
use dc_core::{LinkState, ReadError, Reading};
use dc_protocol::model::SPP_UUID;
use dc_protocol::soundcore::frame::{Direction, Frame, encode};
use dc_transport::{BtAddr, PairedDevice, RecordedTransport, Transport, TransportEvent, parse};

// observed, second hand: the state of a Life Q30; the file says where it is from.
const Q30: &str = include_str!("../../../dc-protocol/src/soundcore/captures/a3028_05.19.txt");
const ADDR: BtAddr = BtAddr([2, 0, 0, 0, 0, 7]);

/// A paired device with the serial port, not connected, whose recording answers the state
/// request once it is connected.
fn away(name: &str) -> (RecordedTransport, Arc<Scripted>) {
    let device = PairedDevice {
        addr: ADDR,
        name: Some(name.to_owned()),
        modalias: None,
        uuids: vec![SPP_UUID],
        connected: false,
        identity_known: true,
    };
    let line = Q30.lines().find_map(|l| l.strip_prefix("< 0101 ")).unwrap();
    let body = line
        .split_whitespace()
        .map(|b| u8::from_str_radix(b, 16).unwrap())
        .collect();
    let frame = Frame {
        command: 0x0101,
        body,
    };
    let state: Vec<String> = encode(Direction::DeviceToHost, &frame)
        .unwrap()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let text = format!(
        "# provenance: observed\n100 out 08 ee 00 00 00 01 01 0a 00 02\n400 in {}\n",
        state.join(" ")
    );
    let recorded = RecordedTransport::new(device, parse(&text).unwrap());
    recorded.set_connected(false);
    let scripted = Arc::new(Scripted::new(recorded.clone(), 0));
    (recorded, scripted)
}

/// Listed, with its own name, and nothing of a model claimed.
fn only_the_name(s: &DeviceSnapshot) {
    assert!(s.listed(), "{s:?}");
    assert_eq!(s.name.as_deref(), Some("Soundcore Life Q30"));
    assert_eq!((s.model, s.brand, s.class), (None, None, None));
    assert!(!s.identified);
    assert!(s.battery.is_empty() && s.parts.is_empty());
    assert_eq!(s.soundcore, None);
    for reading in [
        matches!(s.firmware, Reading::Error(ReadError::NotReadYet)),
        matches!(s.listening, Reading::Error(ReadError::NotReadYet)),
        matches!(s.equalizer, Reading::Error(ReadError::NotReadYet)),
    ] {
        assert!(reading, "{s:?}");
    }
}

// our rule (the owner, 2027-01-01): a device Device Center can handle stays in the list when it
// is not connected at start. Only its name is known.
#[tokio::test(start_paused = true)]
async fn a_device_tried_by_name_is_listed_while_not_connected() {
    let (_, scripted) = away("Soundcore Life Q30");
    let mut h = start(Arc::clone(&scripted) as Arc<dyn Transport>);
    let s = h.first("listing", |_| true).await;
    only_the_name(&s);
    assert!(matches!(s.link, LinkState::NotConnected { .. }));
    assert_eq!(scripted.opens(), []);
}

// The names are the tables' own, letter for letter.
#[tokio::test(start_paused = true)]
async fn another_name_is_not_listed_by_name() {
    for name in ["Soundcore Life Q31", "my Soundcore Life Q30", "Speaker"] {
        let (_, scripted) = away(name);
        let mut h = start(scripted);
        let s = h.first("listing", |_| true).await;
        assert!(!s.listed(), "{name}");
    }
}

// One row with the same id from the first listing, through the check, the model, a disconnect.
#[tokio::test(start_paused = true)]
async fn it_connects_later_into_the_same_row_and_stays_after_a_disconnect() {
    let (recorded, scripted) = away("Soundcore Life Q30");
    let mut h = start(Arc::clone(&scripted) as Arc<dyn Transport>);
    let id = h.first("listing", |_| true).await.id;

    recorded.set_connected(true);
    scripted.inject(TransportEvent::Connected(ADDR)).await;
    let checking = h
        .first("the check", |s| s.link == LinkState::Connecting)
        .await;
    assert!(checking.listed(), "the row does not go while it is checked");
    let s = h.first("the state", |s| s.firmware.value().is_some()).await;
    assert_eq!((s.id, s.model), (id, Some("Life Q30 / Q30")));
    assert!(s.listed());
    assert_eq!(h.devices().len(), 1);

    recorded.set_connected(false);
    scripted.inject(TransportEvent::Disconnected(ADDR)).await;
    let s = h
        .first("the disconnect", |s| {
            matches!(
                s.link,
                LinkState::Lost { .. } | LinkState::NotConnected { .. }
            )
        })
        .await;
    assert_eq!((s.id, s.model), (id, Some("Life Q30 / Q30")));
    assert!(s.listed());
    assert_eq!(h.devices().len(), 1);
}

// Removed in the system: it goes, as any device does.
#[tokio::test(start_paused = true)]
async fn a_removed_device_goes() {
    let (_, scripted) = away("Soundcore Life Q30");
    let mut h = start(Arc::clone(&scripted) as Arc<dyn Transport>);
    h.first("listing", |_| true).await;
    scripted.listed.store(false, Ordering::SeqCst);
    scripted.inject(TransportEvent::Changed(ADDR)).await;
    h.until("the removal", <[_]>::is_empty).await;
}
