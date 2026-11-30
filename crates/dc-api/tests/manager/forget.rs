//! Forget (unpair): needs a confirmation naming this device, and the device leaves the list only
//! once the transport has unpaired it (rules A4, A5).

use crate::helpers::*;

use std::sync::Arc;

use dc_api::{ApiError, Confirmation, DeviceSnapshot};
use dc_core::DeviceId;
use dc_transport::Transport;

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
