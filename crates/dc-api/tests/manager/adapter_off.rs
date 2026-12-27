//! An adapter that is off must not leave a device shown connected (rule A1), and must not
//! overwrite what a supervisor already says about its own device.

use crate::helpers::*;

use std::sync::Arc;

use dc_api::ApiError;
use dc_core::{Freshness, LinkState};
use dc_transport::{Transport, TransportError, TransportEvent};

#[tokio::test(start_paused = true)]
async fn adapter_off_leaves_a_supervised_lost_device_lost() {
    // Same drop as `device_gone_after_drop_stays_lost`, but the OS also loses its adapter: the
    // listing fails from then on. The supervisor sees its link drop and the listing fail, ends,
    // and leaves `Lost` with the values dated at the drop. The manager's own listing must not
    // turn that into `NotConnected`.
    let transport = xm4(INIT);
    let scripted = Arc::new(Scripted::new(transport.clone(), 0));
    let mut h = start(Arc::clone(&scripted) as Arc<dyn Transport>);
    h.first("init", init_done).await;
    h.at(3000).await;
    *scripted.listing_error.lock().unwrap() = Some(TransportError::AdapterOff);
    transport.set_connected(false);
    let s = h
        .first("lost", |s| matches!(s.link, LinkState::Lost { .. }))
        .await;
    assert_eq!(s.link, LinkState::Lost { at: ms(3000) });
    // Let the manager list again, after the supervisor ended, while the adapter stays off.
    scripted.inject(TransportEvent::Changed(ADDR)).await;
    h.at(60_000).await;
    let s = h.devices().remove(0);
    assert_eq!(s.link, LinkState::Lost { at: ms(3000) });
    assert_eq!(s.battery, battery_72(Freshness::Stale { since: ms(3000) }));
}

#[tokio::test(start_paused = true)]
async fn switching_the_adapter_on_clears_the_listing_error() {
    // Carry M4b I2/n4 (rule A1): the app starts while the radio is off, so the first listing
    // fails. Nothing connects after the radio comes on, so no per-device event arrives; the
    // backend's addressless `Adapter` event must make the manager list again, and the error
    // `listed()` reports must be the latest listing's, not the first one's.
    let scripted = Arc::new(Scripted::new(xm4(INIT), 0));
    *scripted.listing_error.lock().unwrap() = Some(TransportError::AdapterOff);
    let mut h = start(Arc::clone(&scripted) as Arc<dyn Transport>);
    let first = answer(&h.manager().listed()).await;
    assert!(
        matches!(first, Err(ApiError::Transport(ref text)) if text.contains("switched off")),
        "{first:?}"
    );
    assert_eq!(h.devices().len(), 0);
    *scripted.listing_error.lock().unwrap() = None; // the user switched Bluetooth on
    scripted.inject(TransportEvent::Adapter).await;
    let s = h.first("init", init_done).await;
    assert_eq!(s.model, Some("WH-1000XM4"));
    assert_eq!(answer(&h.manager().listed()).await, Ok(()));
}

#[tokio::test(start_paused = true)]
async fn switching_the_adapter_off_reports_the_listing_error_again() {
    // The reverse: a `listed()` read after the radio went off must not answer with the old `Ok`.
    let scripted = Arc::new(Scripted::new(xm4(INIT), 0));
    let h = start(Arc::clone(&scripted) as Arc<dyn Transport>);
    assert_eq!(answer(&h.manager().listed()).await, Ok(()));
    *scripted.listing_error.lock().unwrap() = Some(TransportError::AdapterOff);
    scripted.inject(TransportEvent::Adapter).await;
    h.at(1_000).await;
    assert!(
        matches!(
            answer(&h.manager().listed()).await,
            Err(ApiError::Transport(_))
        ),
        "stale Ok after the radio went off"
    );
}

// The service of the system stops, and runs again later: the reason is the true one, and only as long as it is true.
#[tokio::test(start_paused = true)]
async fn a_service_that_does_not_run_is_said_until_it_does() {
    let scripted = Arc::new(Scripted::new(xm4(INIT), 0));
    let h = start(Arc::clone(&scripted) as Arc<dyn Transport>);
    assert_eq!(answer(&h.manager().listed()).await, Ok(()));
    assert!(!h.manager().service_gone());
    *scripted.listing_error.lock().unwrap() = Some(TransportError::ServiceGone);
    scripted.inject(TransportEvent::Adapter).await;
    h.at(1_000).await;
    let gone = answer(&h.manager().listed()).await;
    assert_eq!(gone, Err(ApiError::BluetoothServiceGone));
    assert!(h.manager().service_gone());
    *scripted.listing_error.lock().unwrap() = None;
    scripted.inject(TransportEvent::Adapter).await;
    h.at(2_000).await;
    assert!(!h.manager().service_gone());
}

#[tokio::test(start_paused = true)]
async fn a_changed_listing_error_asks_for_a_repaint() {
    // Review m12: a relist that changes only the listing error (no device is listed either way)
    // wakes no device event, so a front end drawing the error would stay stale unless the
    // manager asks for a repaint itself.
    let scripted = Arc::new(Scripted::new(xm4(INIT), 0));
    *scripted.listing_error.lock().unwrap() = Some(TransportError::AdapterOff);
    let h = start(Arc::clone(&scripted) as Arc<dyn Transport>);
    assert!(answer(&h.manager().listed()).await.is_err());
    let before = h.repaints.load(std::sync::atomic::Ordering::SeqCst);
    *scripted.listing_error.lock().unwrap() = Some(TransportError::AdapterMissing);
    scripted.inject(TransportEvent::Adapter).await;
    h.at(1_000).await;
    assert!(
        h.repaints.load(std::sync::atomic::Ordering::SeqCst) > before,
        "the listing error changed without a repaint"
    );
}

/// Noise control as the recorded headphones take it.
fn ambient_12() -> dc_api::NcAsmSetting {
    dc_api::NcAsmSetting {
        mode: dc_api::ListeningMode::Ambient,
        focus_on_voice: false,
        ambient_level: 12,
    }
}

// The Bluetooth service of the system can crash while a link is open. The link is a socket of ours: it carries on as long as the
// device answers on it, and what the device says over it is no old state.
#[tokio::test(start_paused = true)]
async fn an_open_link_carries_on_without_the_service_and_a_change_is_confirmed_by_the_device() {
    let transport = xm4(&format!("{INIT}{SET_AMBIENT_12}"));
    let scripted = Arc::new(Scripted::new(transport.clone(), 0));
    let mut h = start(Arc::clone(&scripted) as Arc<dyn Transport>);
    let s = h.first("init", init_done).await;
    h.at(900).await;
    *scripted.listing_error.lock().unwrap() = Some(TransportError::AdapterMissing);
    scripted.inject(TransportEvent::Adapter).await;
    h.at(1000).await;
    assert!(answer(&h.manager().listed()).await.is_err());
    let ticket = h
        .manager()
        .set(&s.id, dc_api::Setting::Listening(ambient_12()));
    let outcome = answer(&ticket).await;
    assert_eq!(outcome, Ok(dc_api::WriteOutcome::Confirmed));
    let s = h.devices().remove(0);
    assert!(
        matches!(s.link, LinkState::Connected { .. }),
        "{:?}",
        s.link
    );
}

// The link ends with the service, before the device answered a change: nothing says that it was made.
#[tokio::test(start_paused = true)]
async fn a_change_under_way_when_the_link_ends_too_is_not_confirmed() {
    let transport = xm4(INIT);
    let scripted = Arc::new(Scripted::new(transport.clone(), 0));
    let mut h = start(Arc::clone(&scripted) as Arc<dyn Transport>);
    let s = h.first("init", init_done).await;
    h.at(3000).await;
    let ticket = h
        .manager()
        .set(&s.id, dc_api::Setting::Listening(ambient_12()));
    *scripted.listing_error.lock().unwrap() = Some(TransportError::AdapterMissing);
    transport.set_connected(false);
    scripted.inject(TransportEvent::Adapter).await;
    let outcome = answer(&ticket).await;
    assert_eq!(outcome, Ok(dc_api::WriteOutcome::NotConfirmed));
    let s = h
        .first("lost", |s| matches!(s.link, LinkState::Lost { .. }))
        .await;
    assert_eq!(s.battery, battery_72(Freshness::Stale { since: ms(3000) }));
}
