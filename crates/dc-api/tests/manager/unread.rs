//! A paired device the OS fails to describe, next to one it describes.

use crate::helpers::*;

use std::sync::Arc;

use dc_api::DeviceSnapshot;
use dc_core::{LinkState, Reading};
use dc_transport::{BtAddr, Transport, TransportError, TransportEvent, Unread};

fn unread(addr: BtAddr) -> Unread {
    Unread {
        addr,
        name: Some("Pocket Buds".to_owned()),
        connected: true,
        error: TransportError::Timeout,
    }
}

fn says_why(s: &DeviceSnapshot) -> bool {
    let error = TransportError::Timeout.to_string();
    matches!(&s.firmware, Reading::Unsupported { reason } if reason.contains(&error))
}

#[tokio::test(start_paused = true)]
async fn a_device_that_cannot_be_read_is_listed_with_its_error_next_to_the_others() {
    // Behaviour defined here.
    let scripted = Arc::new(Scripted::new(xm4(INIT), 0));
    *scripted.unread.lock().unwrap() = vec![unread(BtAddr([2, 0, 0, 0, 0, 0x99]))];
    let h = start(Arc::clone(&scripted) as Arc<dyn Transport>);
    h.at(2000).await;
    let devices = h.devices();
    assert_eq!(devices.len(), 2);
    let good = devices.iter().find(|d| init_done(d));
    assert!(good.is_some(), "the other device is read as ever");
    let bad = devices
        .iter()
        .find(|d| d.name.as_deref() == Some("Pocket Buds"))
        .unwrap();
    assert!(says_why(bad), "{:?}", bad.firmware);
}

#[tokio::test(start_paused = true)]
async fn a_device_that_can_be_read_again_opens_without_an_event() {
    // Behaviour defined here: the devices are listed again 30 s after one could not be read.
    let scripted = Arc::new(Scripted::new(xm4(INIT), 0));
    *scripted.unread.lock().unwrap() = vec![unread(xm4_device().addr)];
    let h = start(Arc::clone(&scripted) as Arc<dyn Transport>);
    h.at(2000).await;
    assert!(says_why(&h.devices()[0]));
    assert!(scripted.opens().is_empty());
    scripted.unread.lock().unwrap().clear();
    h.at(40_000).await;
    assert_eq!(scripted.opens(), vec![30_000]);
    let devices = h.devices();
    assert_eq!(devices.len(), 1);
    assert!(init_done(&devices[0]), "{:?}", devices[0]);
}

#[tokio::test(start_paused = true)]
async fn an_open_link_outlives_a_failed_read_of_the_device() {
    // Behaviour defined here: a failed read is no evidence of a disconnect.
    let scripted = Arc::new(Scripted::new(xm4(INIT), 0));
    let mut h = start(Arc::clone(&scripted) as Arc<dyn Transport>);
    h.until("the link", |d| d.iter().any(init_done)).await;
    let addr = xm4_device().addr;
    *scripted.unread.lock().unwrap() = vec![unread(addr)];
    scripted.inject(TransportEvent::Adapter).await;
    h.at(5000).await;
    let devices = h.devices();
    assert_eq!(devices.len(), 1);
    assert!(matches!(devices[0].link, LinkState::Connected { .. }));
    assert!(init_done(&devices[0]) && !says_why(&devices[0]));
    assert_eq!(scripted.opens().len(), 1);
}
