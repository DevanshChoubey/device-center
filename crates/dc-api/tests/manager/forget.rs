//! Forget (unpair): needs a confirmation naming this device, and the device leaves the list only
//! once the transport has unpaired it (rules A4, A5).

use crate::helpers::*;

use std::sync::Arc;
use std::sync::atomic::Ordering;

use dc_api::{ApiError, Confirmation, DeviceSnapshot};
use dc_core::DeviceId;
use dc_transport::{Transport, TransportError};

// derived-doc: design/mock/index.html:830 (the Forget dialog's Effect fact), commit 2428585.
const EFFECT: &str = "Unpaired from this computer only";

#[tokio::test(start_paused = true)]
async fn forget_needs_matching_confirmation() {
    let transport = xm4(INIT);
    let mut h = start(Arc::new(transport.clone()));
    let s = h.first("init", init_done).await;
    // our rule A4: a confirmation shown for another device is refused and nothing is unpaired
    let other = DeviceSnapshot {
        id: DeviceId::from_bytes([9; 16]),
        ..s.clone()
    };
    let wrong = Confirmation::shown(&other, EFFECT);
    assert_eq!(
        h.manager().forget(&s.id, wrong).poll(),
        Some(Err(ApiError::InvalidValue {
            what: "confirmation"
        }))
    );
    assert_eq!(transport.forgets(), 0);
    assert_eq!(h.devices().len(), 1);
    // a device that is not listed is unknown, whatever the confirmation names
    let unknown = DeviceId::from_bytes([9; 16]);
    let for_unknown = Confirmation::shown(&other, EFFECT);
    assert_eq!(
        answer(&h.manager().forget(&unknown, for_unknown)).await,
        Err(ApiError::DeviceUnknown)
    );
    assert_eq!(transport.forgets(), 0);
}

#[tokio::test(start_paused = true)]
async fn forget_removes_device() {
    let transport = xm4(INIT);
    let mut h = start(Arc::new(transport.clone()));
    let s = h.first("init", init_done).await;
    let confirmation = Confirmation::shown(&s, EFFECT);
    assert_eq!(confirmation.device(), s.id);
    assert_eq!(confirmation.model(), Some("WH-1000XM4"));
    assert_eq!(confirmation.effect(), EFFECT);
    assert_eq!(
        answer(&h.manager().forget(&s.id, confirmation)).await,
        Ok(())
    );
    assert_eq!(transport.forgets(), 1);
    // the transport reports the device gone; the list follows, never showing it as live
    let left = h
        .until("the device left the list", <[DeviceSnapshot]>::is_empty)
        .await;
    assert_eq!(left, Vec::new());
    assert_eq!(transport.paired_devices().await.unwrap(), Vec::new());
}

#[tokio::test(start_paused = true)]
async fn forget_refuses_a_confirmation_for_another_effect() {
    let transport = xm4(INIT);
    let mut h = start(Arc::new(transport.clone()));
    let s = h.first("init", init_done).await;
    // our rule A4: a token is for one effect. A dialog that named another sentence (a ring, a
    // reset) is no confirmation of an unpair, even for this device.
    let other_effect = Confirmation::shown(&s, "Plays a loud sound");
    assert_eq!(
        h.manager().forget(&s.id, other_effect).poll(),
        Some(Err(ApiError::InvalidValue {
            what: "confirmation"
        }))
    );
    assert_eq!(transport.forgets(), 0);
    assert_eq!(h.devices().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn a_forgotten_device_leaves_the_list_even_if_the_os_event_is_lost() {
    // `Scripted` forwards only injected events, so the recorded transport's change event after
    // the unpair never reaches the manager: the case of a lost BlueZ removal event. A device the
    // app has no session with (its model is not recognised) has no supervisor whose end would
    // make the manager list again, so only the forget itself can.
    let scripted = Arc::new(Scripted::new(xm4(INIT), 0));
    *scripted.modalias.lock().unwrap() = None;
    let mut h = start(scripted.clone());
    let s = h
        .until("the device is listed", |d| d.len() == 1)
        .await
        .remove(0);
    let confirmation = Confirmation::shown(&s, EFFECT);
    assert_eq!(
        answer(&h.manager().forget(&s.id, confirmation)).await,
        Ok(())
    );
    assert_eq!(scripted.inner.forgets(), 1);
    let left = h
        .until("the device left the list", <[DeviceSnapshot]>::is_empty)
        .await;
    assert_eq!(left, Vec::new());
}

#[tokio::test(start_paused = true)]
async fn an_unpair_the_os_refuses_leaves_the_device_listed_and_is_not_retried() {
    let scripted = Arc::new(Scripted::new(xm4(INIT), 0));
    *scripted.forget_error.lock().unwrap() = Some(TransportError::AdapterOff);
    let mut h = start(scripted.clone());
    let s = h.first("init", init_done).await;
    let confirmation = Confirmation::shown(&s, EFFECT);
    let answered = answer(&h.manager().forget(&s.id, confirmation)).await;
    assert!(
        matches!(answered, Err(ApiError::Transport(_))),
        "{answered:?}"
    );
    // Nothing was unpaired and nothing is asked again; the device is still the device it was.
    // `forget_calls` counts what reaches the transport, so a retry would make it 2.
    assert_eq!(scripted.inner.forgets(), 0);
    assert_eq!(scripted.forget_calls.load(Ordering::SeqCst), 1);
    tokio::time::sleep(std::time::Duration::from_secs(120)).await;
    let now = h.devices();
    assert_eq!(now.len(), 1);
    assert_eq!(now[0].id, s.id);
    assert!(matches!(now[0].link, dc_core::LinkState::Connected { .. }));
    assert_eq!(scripted.inner.forgets(), 0);
    assert_eq!(scripted.forget_calls.load(Ordering::SeqCst), 1);
}

#[tokio::test(start_paused = true)]
async fn a_device_the_os_already_dropped_leaves_the_list_when_forget_says_not_paired() {
    // The OS no longer has the device (`listed` is false) but its removal event never reached
    // the manager. The transport answers `NotPaired`; that answer is a reason to list again, so
    // the device does not stay listed. A device with no session has no supervisor whose end
    // would list again, so only the forget can.
    let scripted = Arc::new(Scripted::new(xm4(INIT), 0));
    *scripted.modalias.lock().unwrap() = None;
    let mut h = start(scripted.clone());
    let s = h
        .until("the device is listed", |d| d.len() == 1)
        .await
        .remove(0);
    scripted.listed.store(false, Ordering::SeqCst);
    *scripted.forget_error.lock().unwrap() = Some(TransportError::NotPaired);
    let confirmation = Confirmation::shown(&s, EFFECT);
    assert_eq!(
        answer(&h.manager().forget(&s.id, confirmation)).await,
        Err(ApiError::DeviceUnknown)
    );
    let left = h
        .until("the device left the list", <[DeviceSnapshot]>::is_empty)
        .await;
    assert_eq!(left, Vec::new());
}

#[tokio::test(start_paused = true)]
async fn forget_unsupported_is_not_supported_and_keeps_the_device() {
    const REASON: &str =
        "macOS does not let apps unpair a device; remove it in System Settings > Bluetooth";
    let scripted = Arc::new(Scripted::new(xm4(INIT), 0));
    *scripted.forget_error.lock().unwrap() = Some(TransportError::Unsupported { reason: REASON });
    let mut h = start(scripted.clone());
    let s = h.first("init", init_done).await;
    let confirmation = Confirmation::shown(&s, EFFECT);
    assert_eq!(
        answer(&h.manager().forget(&s.id, confirmation)).await,
        Err(ApiError::NotSupported { reason: REASON })
    );
    assert_eq!(scripted.forget_calls.load(Ordering::SeqCst), 1);
    assert_eq!(h.devices().len(), 1);
}
