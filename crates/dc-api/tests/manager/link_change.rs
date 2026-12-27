//! Connecting and disconnecting a paired device.
//!
//! Expected values are our own rules (A1, A5: nothing counts until the OS reports it).

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use dc_api::{ApiError, DeviceSnapshot, LinkChange, ManagerConfig, Ticket};
use dc_core::LinkState;
use dc_transport::{BtAddr, Transport, TransportError, TransportEvent};
use tokio::time::sleep;

use super::helpers::*;

fn scripted() -> Arc<Scripted> {
    Arc::new(Scripted::new(xm4(INIT), 0))
}

fn connected(s: &DeviceSnapshot) -> bool {
    matches!(s.link, LinkState::Connected { .. })
}

fn not_connected(s: &DeviceSnapshot) -> bool {
    matches!(s.link, LinkState::NotConnected { .. })
}

/// The OS reports the device connected or not: first its listing, then its event.
async fn os_reports(t: &Scripted, connected: bool) {
    t.inner.set_connected(connected);
    t.inject(if connected {
        TransportEvent::Connected(ADDR)
    } else {
        TransportEvent::Disconnected(ADDR)
    })
    .await;
}

/// Lets the request reach the transport.
async fn asked(t: &Scripted) {
    for _ in 0..1000 {
        if !t.link_calls().is_empty() {
            return;
        }
        sleep(Duration::from_millis(1)).await;
    }
    panic!("the transport was not asked");
}

fn unanswered(ticket: &Ticket<LinkChange>) -> bool {
    ticket.poll().is_none()
}

#[tokio::test(start_paused = true)]
async fn only_the_os_event_confirms_a_disconnect() {
    let t = scripted();
    let mut h = start(t.clone());
    let s = h.first("init", init_done).await;
    let ticket = h.manager().disconnect(&s.id);
    asked(&t).await;
    sleep(Duration::from_secs(2)).await;
    // The call answered Ok, but the OS has reported nothing: still connected, still live.
    assert!(unanswered(&ticket));
    assert!(connected(&h.devices()[0]));
    // Another device's event says nothing about this one.
    t.inject(TransportEvent::Disconnected(BtAddr([9; 6]))).await;
    // Nor does this device's event while the OS still lists it connected.
    t.inject(TransportEvent::Disconnected(ADDR)).await;
    sleep(Duration::from_secs(1)).await;
    assert!(unanswered(&ticket));
    os_reports(&t, false).await;
    assert_eq!(answer(&ticket).await, Ok(LinkChange::Changed));
    let s = h.first("not connected", not_connected).await;
    assert!(not_connected(&s));
    assert_eq!(t.link_calls(), vec![(false, 0)]);
}

// Ruling 2026-12-05: a listing is also a report from the OS, so a lost event is not a failed change.
#[tokio::test(start_paused = true)]
async fn a_listing_read_5_s_after_the_call_confirms_when_the_event_is_lost() {
    let t = scripted();
    let mut h = start(t.clone());
    let s = h.first("init", init_done).await;
    let ticket = h.manager().disconnect(&s.id);
    asked(&t).await;
    t.inner.set_connected(false);
    t.inject(TransportEvent::Changed(ADDR)).await;
    sleep(Duration::from_millis(4500)).await;
    assert!(unanswered(&ticket));
    sleep(Duration::from_millis(1000)).await;
    assert_eq!(ticket.poll(), Some(Ok(LinkChange::Changed)));
    assert!(not_connected(&h.devices()[0]), "{:?}", h.devices()[0].link);
    assert_eq!(t.opens().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn after_that_listing_only_the_event_confirms() {
    let t = scripted();
    let mut h = start(t.clone());
    let s = h.first("init", init_done).await;
    let ticket = h.manager().disconnect(&s.id);
    asked(&t).await;
    sleep(Duration::from_secs(8)).await;
    assert!(unanswered(&ticket));
    t.inner.set_connected(false);
    t.inject(TransportEvent::Changed(ADDR)).await;
    assert_eq!(
        answer(&ticket).await,
        Err(ApiError::LinkNotConfirmed { connected: false })
    );
}

#[tokio::test(start_paused = true)]
async fn a_listing_read_before_the_call_does_not_confirm() {
    let t = scripted();
    *t.modalias.lock().unwrap() = None;
    let mut h = start(t.clone());
    let s = h.until("listed", |d| d.len() == 1).await.remove(0);
    // The manager reads "not connected" now and gets it in 7 s, after the 5 s wait is over.
    t.inner.set_connected(false);
    t.listing_delay_ms.store(7000, Ordering::SeqCst);
    t.inject(TransportEvent::Changed(ADDR)).await;
    sleep(Duration::from_millis(100)).await;
    t.listing_delay_ms.store(0, Ordering::SeqCst);
    t.inner.set_connected(true);
    let ticket = h.manager().disconnect(&s.id);
    asked(&t).await;
    sleep(Duration::from_secs(10)).await;
    assert!(unanswered(&ticket), "{:?}", ticket.poll());
    assert_eq!(
        answer(&ticket).await,
        Err(ApiError::LinkNotConfirmed { connected: false })
    );
}

#[tokio::test(start_paused = true)]
async fn a_disconnect_stops_our_reconnect_until_the_device_connects_again() {
    // The control channel drops first, while the OS still lists the device connected: the moment
    // the manager would open it again (and BlueZ would bring the device back).
    let t = Arc::new(Scripted::new(xm4(INIT).disconnect_at(5000), 0));
    let mut h = start(t.clone());
    let s = h.first("init", init_done).await;
    let ticket = h.manager().disconnect(&s.id);
    asked(&t).await;
    h.at(12_000).await;
    assert_eq!(t.opens().len(), 1, "{:?}", t.opens());
    assert!(unanswered(&ticket));
    os_reports(&t, false).await;
    assert_eq!(answer(&ticket).await, Ok(LinkChange::Changed));
    sleep(Duration::from_secs(300)).await;
    assert_eq!(t.opens().len(), 1, "{:?}", t.opens());
    // Asked for, so not a lost connection.
    assert!(not_connected(&h.devices()[0]), "{:?}", h.devices()[0].link);
    os_reports(&t, true).await;
    h.first("connected again", connected).await;
    assert_eq!(t.opens().len(), 2);
}

#[tokio::test(start_paused = true)]
async fn a_lost_link_nobody_asked_for_still_reconnects() {
    let t = Arc::new(Scripted::new(xm4(INIT).disconnect_at(5000), 0));
    let mut h = start(t.clone());
    h.first("init", init_done).await;
    h.at(12_000).await;
    assert!(t.opens().len() > 1);
}

#[tokio::test(start_paused = true)]
async fn an_open_in_flight_ends_before_the_os_is_asked_to_disconnect() {
    let t = scripted();
    t.open_delay_ms.store(60_000, Ordering::SeqCst);
    let mut h = start(t.clone());
    let s = h.until("listed", |d| d.len() == 1).await.remove(0);
    sleep(Duration::from_millis(100)).await;
    assert_eq!(t.opening.load(Ordering::SeqCst), 1);
    let ticket = h.manager().disconnect(&s.id);
    asked(&t).await;
    assert_eq!(t.link_calls(), vec![(false, 0)]);
    sleep(Duration::from_secs(5)).await;
    assert_eq!(t.opens().len(), 1);
    os_reports(&t, false).await;
    assert_eq!(answer(&ticket).await, Ok(LinkChange::Changed));
}

#[tokio::test(start_paused = true)]
async fn a_refused_disconnect_leaves_the_session_running_and_is_not_retried() {
    let t = scripted();
    *t.link_error.lock().unwrap() = Some(TransportError::AdapterOff);
    let mut h = start(t.clone());
    let s = h.first("init", init_done).await;
    let answered = answer(&h.manager().disconnect(&s.id)).await;
    assert_eq!(answered, Err(ApiError::BluetoothOff));
    // Within the recording: later the session writes what the fixture does not have.
    sleep(Duration::from_secs(20)).await;
    assert!(connected(&h.devices()[0]));
    assert_eq!(t.opens().len(), 1, "{:?}", t.opens());
    assert_eq!(t.link_calls().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn an_unconfirmed_disconnect_lifts_the_hold() {
    let t = Arc::new(Scripted::new(xm4(INIT).disconnect_at(5000), 0));
    let mut h = start(t.clone());
    let s = h.first("init", init_done).await;
    let ticket = h.manager().disconnect(&s.id);
    assert_eq!(
        answer(&ticket).await,
        Err(ApiError::LinkNotConfirmed { connected: false })
    );
    assert_eq!(t.opens().len(), 1);
    // Still connected as far as the OS says, so the session comes back.
    h.first("session back", connected).await;
    assert_eq!(t.opens().len(), 2);
}

#[tokio::test(start_paused = true)]
async fn only_the_os_event_confirms_a_connect() {
    let t = scripted();
    t.inner.set_connected(false);
    let mut h = start(t.clone());
    let s = h.until("listed", |d| d.len() == 1).await.remove(0);
    let ticket = h.manager().connect(&s.id);
    asked(&t).await;
    sleep(Duration::from_secs(2)).await;
    assert!(unanswered(&ticket));
    assert!(not_connected(&h.devices()[0]));
    os_reports(&t, true).await;
    assert_eq!(answer(&ticket).await, Ok(LinkChange::Changed));
    h.first("init", init_done).await;
    assert_eq!(t.link_calls(), vec![(true, 0)]);
}

// Coordinator ruling (b), point 3: the call's success (Windows: the driver "made an attempt";
// macOS: openConnection returned) is never the confirmation. With no event and a listing that
// still says not connected, the request ends unconfirmed at the manager's limit.
#[tokio::test(start_paused = true)]
async fn a_connect_the_os_accepted_but_never_reported_is_not_confirmed() {
    let t = scripted();
    t.inner.set_connected(false);
    let mut h = start(t.clone());
    let s = h.until("listed", |d| d.len() == 1).await.remove(0);
    let ticket = h.manager().connect(&s.id);
    asked(&t).await;
    sleep(Duration::from_secs(29)).await;
    assert!(unanswered(&ticket));
    assert_eq!(
        answer(&ticket).await,
        Err(ApiError::LinkNotConfirmed { connected: true })
    );
    assert!(not_connected(&h.devices()[0]));
    assert_eq!(t.link_calls(), vec![(true, 0)]);
}

// Ruling (b), point 2: a call that is still running at the manager's limit (macOS
// `openConnection` blocks) ends the request unconfirmed; nothing waits past it.
#[tokio::test(start_paused = true)]
async fn a_connect_call_still_running_at_the_limit_is_not_confirmed() {
    let t = scripted();
    t.inner.set_connected(false);
    t.link_hangs.store(true, Ordering::SeqCst);
    let mut h = start(t.clone());
    let s = h.until("listed", |d| d.len() == 1).await.remove(0);
    let ticket = h.manager().connect(&s.id);
    asked(&t).await;
    sleep(Duration::from_secs(29)).await;
    assert!(unanswered(&ticket));
    assert_eq!(
        answer(&ticket).await,
        Err(ApiError::LinkNotConfirmed { connected: true })
    );
    assert!(not_connected(&h.devices()[0]));
}

// G119: Windows refuses a device that is not an audio device, for connect and disconnect alike,
// with the reason the app keys its banner on.
#[tokio::test(start_paused = true)]
async fn a_device_windows_will_not_connect_is_refused_with_its_reason() {
    for connect in [true, false] {
        let t = scripted();
        t.inner.set_connected(!connect);
        *t.link_error.lock().unwrap() = Some(TransportError::Unsupported {
            reason: dc_api::AUDIO_ONLY,
        });
        let mut h = start(t.clone());
        let s = h.until("listed", |d| d.len() == 1).await.remove(0);
        let ticket = if connect {
            h.manager().connect(&s.id)
        } else {
            h.manager().disconnect(&s.id)
        };
        assert_eq!(
            answer(&ticket).await,
            Err(ApiError::NotSupported {
                reason: "Windows lets apps connect only Bluetooth audio devices"
            })
        );
    }
}

#[tokio::test(start_paused = true)]
async fn a_connect_the_os_cannot_make_says_so() {
    let t = scripted();
    t.inner.set_connected(false);
    *t.link_error.lock().unwrap() = Some(TransportError::Os("page timeout".to_owned()));
    let mut h = start(t.clone());
    let s = h.until("listed", |d| d.len() == 1).await.remove(0);
    assert_eq!(
        answer(&h.manager().connect(&s.id)).await,
        Err(ApiError::ConnectFailed)
    );
    assert!(not_connected(&h.devices()[0]));
    assert_eq!(t.link_calls().len(), 1);
}

// The app tells the user to turn Bluetooth on only when it is off, and never when there is no
// adapter (design/mock/index.html `connect-btoff`).
#[tokio::test(start_paused = true)]
async fn a_connect_without_bluetooth_says_whether_it_is_off_or_missing() {
    for (error, refusal) in [
        (TransportError::AdapterOff, ApiError::BluetoothOff),
        (TransportError::AdapterMissing, ApiError::NoBluetoothAdapter),
        (TransportError::ServiceGone, ApiError::BluetoothServiceGone),
    ] {
        let t = scripted();
        t.inner.set_connected(false);
        *t.link_error.lock().unwrap() = Some(error);
        let mut h = start(t.clone());
        let s = h.until("listed", |d| d.len() == 1).await.remove(0);
        assert_eq!(answer(&h.manager().connect(&s.id)).await, Err(refusal));
        assert!(not_connected(&h.devices()[0]));
    }
}

// Owner ruling after #159: a connect or disconnect the system refuses for want of permission is a
// typed refusal that says how to try again, not a plain Bluetooth error.
#[tokio::test(start_paused = true)]
async fn a_connect_or_disconnect_without_permission_says_so_and_how_to_retry() {
    for connect in [true, false] {
        let t = scripted();
        t.inner.set_connected(!connect);
        *t.link_error.lock().unwrap() = Some(TransportError::PermissionDenied);
        let mut h = start(t.clone());
        let s = h.until("listed", |d| d.len() == 1).await.remove(0);
        let ticket = if connect {
            h.manager().connect(&s.id)
        } else {
            h.manager().disconnect(&s.id)
        };
        let answer = answer(&ticket).await;
        assert_eq!(
            answer,
            Err(ApiError::PermissionDenied),
            "connect: {connect}"
        );
        assert_eq!(
            answer.unwrap_err().to_string(),
            format!(
                "{}. {}",
                dc_transport::PERMISSION_DENIED,
                dc_api::REFUSAL_RETRY_HINT
            )
        );
    }
}

#[tokio::test(start_paused = true)]
async fn a_system_that_cannot_connect_devices_says_so() {
    let t = scripted();
    *t.link_error.lock().unwrap() = Some(TransportError::NotOnThisPlatform);
    let mut h = start(t.clone());
    let s = h.first("init", init_done).await;
    assert!(matches!(
        answer(&h.manager().disconnect(&s.id)).await,
        Err(ApiError::NotSupported { .. })
    ));
}

#[tokio::test(start_paused = true)]
async fn a_device_already_there_is_not_asked_again() {
    let t = scripted();
    let mut h = start(t.clone());
    let s = h.first("init", init_done).await;
    assert_eq!(
        answer(&h.manager().connect(&s.id)).await,
        Ok(LinkChange::Already)
    );
    os_reports(&t, false).await;
    h.first("gone", |s| !connected(s)).await;
    assert_eq!(
        answer(&h.manager().disconnect(&s.id)).await,
        Ok(LinkChange::Already)
    );
    assert_eq!(t.link_calls(), Vec::new());
}

#[tokio::test(start_paused = true)]
async fn a_second_request_waits_for_the_first() {
    let t = scripted();
    let mut h = start(t.clone());
    let s = h.first("init", init_done).await;
    let first = h.manager().disconnect(&s.id);
    assert_eq!(
        h.manager().connect(&s.id).poll(),
        Some(Err(ApiError::WritePending))
    );
    asked(&t).await;
    os_reports(&t, false).await;
    assert_eq!(answer(&first).await, Ok(LinkChange::Changed));
    // Answered, so the next one goes out.
    let second = h.manager().connect(&s.id);
    sleep(Duration::from_secs(1)).await;
    os_reports(&t, true).await;
    assert_eq!(answer(&second).await, Ok(LinkChange::Changed));
    assert_eq!(t.link_calls(), vec![(false, 0), (true, 0)]);
}

#[tokio::test(start_paused = true)]
async fn a_device_without_a_session_connects_and_disconnects() {
    let t = scripted();
    *t.modalias.lock().unwrap() = None;
    let mut h = start(t.clone());
    let s = h.until("listed", |d| d.len() == 1).await.remove(0);
    let ticket = h.manager().disconnect(&s.id);
    asked(&t).await;
    os_reports(&t, false).await;
    assert_eq!(answer(&ticket).await, Ok(LinkChange::Changed));
    assert!(not_connected(&h.devices()[0]));
}

#[tokio::test(start_paused = true)]
async fn a_device_removed_meanwhile_is_unknown() {
    let t = scripted();
    let mut h = start(t.clone());
    let s = h.first("init", init_done).await;
    let ticket = h.manager().disconnect(&s.id);
    asked(&t).await;
    t.listed.store(false, Ordering::SeqCst);
    t.inject(TransportEvent::Changed(ADDR)).await;
    assert_eq!(answer(&ticket).await, Err(ApiError::DeviceUnknown));
    assert_eq!(
        h.manager().connect(&s.id).poll(),
        Some(Err(ApiError::DeviceUnknown))
    );
}

#[tokio::test(start_paused = true)]
async fn a_shutdown_answers_the_request() {
    let t = scripted();
    let mut h = start(t.clone());
    let s = h.first("init", init_done).await;
    let ticket = h.manager().disconnect(&s.id);
    asked(&t).await;
    let stopped = h.manager.take().unwrap().shutdown();
    assert_eq!(answer(&ticket).await, Err(ApiError::Shutdown));
    assert_eq!(answer(&stopped).await, Ok(()));
}

#[tokio::test(start_paused = true)]
async fn a_listing_that_never_answers_ends_the_request() {
    let t = scripted();
    let mut h = start(t.clone());
    let s = h.first("init", init_done).await;
    t.listing_hangs.store(true, Ordering::SeqCst);
    assert_eq!(
        answer(&h.manager().disconnect(&s.id)).await,
        Err(ApiError::LinkNotConfirmed { connected: false })
    );
    assert_eq!(t.link_calls(), Vec::new());
}

#[tokio::test(start_paused = true)]
async fn a_replayed_device_disconnects_and_connects_while_frames_are_recorded() {
    // The frame tap wraps the transport; it must pass both calls on.
    let transport = xm4(INIT);
    let mut config = ManagerConfig::new([7; 32]);
    config.frames = Some(dc_api::frames::FrameSink::new(|_| {}));
    let mut h = start_with(Arc::new(transport.clone()), config);
    let s = h.first("init", init_done).await;
    assert_eq!(
        answer(&h.manager().disconnect(&s.id)).await,
        Ok(LinkChange::Changed)
    );
    assert!(!transport.paired_devices().await.unwrap()[0].connected);
    h.first("not connected", not_connected).await;
    assert_eq!(
        answer(&h.manager().connect(&s.id)).await,
        Ok(LinkChange::Changed)
    );
    h.first("connected", connected).await;
}

// Coordinator ruling 2026-12-06 (Shortcuts, point 3): the headphones used last are the ones a
// connect the OS confirmed was asked for; a device seen connected, an unconfirmed connect and a
// disconnect leave it as it was.
#[tokio::test(start_paused = true)]
async fn only_a_confirmed_connect_makes_a_device_the_one_used_last() {
    let t = scripted();
    t.inner.set_connected(false);
    let mut h = start(t.clone());
    let s = h.until("listed", |d| d.len() == 1).await.remove(0);
    assert_eq!(h.manager().last_connected(), None);
    let unconfirmed = h.manager().connect(&s.id);
    asked(&t).await;
    sleep(Duration::from_secs(31)).await;
    assert!(answer(&unconfirmed).await.is_err());
    assert_eq!(h.manager().last_connected(), None);
    // Connected by someone else: seen, not asked for here.
    os_reports(&t, true).await;
    h.first("init", init_done).await;
    assert_eq!(h.manager().last_connected(), None);
    let off = h.manager().disconnect(&s.id);
    // The request reaches the transport before the OS reports.
    sleep(Duration::from_secs(1)).await;
    os_reports(&t, false).await;
    assert_eq!(answer(&off).await, Ok(LinkChange::Changed));
    assert_eq!(h.manager().last_connected(), None);
    let on = h.manager().connect(&s.id);
    sleep(Duration::from_secs(1)).await;
    os_reports(&t, true).await;
    assert_eq!(answer(&on).await, Ok(LinkChange::Changed));
    assert_eq!(h.manager().last_connected(), Some(s.id));
    assert_eq!(t.link_calls().len(), 3);
}
