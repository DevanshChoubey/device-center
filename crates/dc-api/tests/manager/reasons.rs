//! Why a connected device cannot be read, while the opens are retried.

use crate::helpers::*;

use std::sync::Arc;

use dc_api::ApiError;
use dc_core::{LinkState, ReadError, Reading};
use dc_transport::{Transport, TransportError};

const NOT_OPENED: &str = "the device's control channel could not be opened";

fn why<T>(reading: &Reading<T>) -> Option<&str> {
    match reading {
        Reading::Unsupported { reason } => Some(reason),
        Reading::Value { .. } | Reading::Error(_) => None,
    }
}

fn failing(error: TransportError) -> (Arc<Scripted>, Harness) {
    let scripted = Arc::new(Scripted::new(xm4(INIT), 0));
    *scripted.open_error.lock().unwrap() = Some(error);
    let h = start(Arc::clone(&scripted) as Arc<dyn Transport>);
    (scripted, h)
}

#[tokio::test(start_paused = true)]
async fn a_device_that_never_answers_says_so_after_the_first_round() {
    // Behaviour defined here. The default schedule is 1, 2, 5, 10 and 30 s: the fifth attempt is
    // at 18 s, and the later ones go on 30 s apart.
    let (scripted, h) = failing(TransportError::Timeout);
    h.at(17_000).await;
    assert_eq!(h.devices()[0].link, LinkState::Connecting);
    h.at(19_000).await;
    let s = h.devices().remove(0);
    assert!(
        matches!(s.link, LinkState::Connected { .. }),
        "{:?}",
        s.link
    );
    assert_eq!(s.firmware, Reading::Error(ReadError::NoReply));
    h.at(79_000).await;
    assert_eq!(
        scripted.opens(),
        vec![0, 1000, 3000, 8000, 18_000, 48_000, 78_000]
    );

    // It answers at last: nothing keeps the old reason.
    *scripted.open_error.lock().unwrap() = None;
    h.at(110_000).await;
    let s = h.devices().remove(0);
    assert!(init_done(&s), "{s:?}");
    assert_ne!(s.firmware, Reading::Error(ReadError::NoReply));
}

#[tokio::test(start_paused = true)]
async fn another_failure_than_silence_is_not_called_silence() {
    // Behaviour defined here: a refusal is an answer, so "did not reply" would be untrue. Until
    // 2026-12-22 this expected `Connecting` for good, with no reason. That hid opens that fail for
    // as long as the device is connected: a service `BlueZ` remembers but the device no longer has
    // (bluez `fc302ab` src/profile.c `record_cb`, -ENOTSUP) and a missing link key both end as
    // `Os`, a profile newer `BlueZ` does not find as `ServiceNotFound`.
    for error in [
        TransportError::Os("br-connection-key-missing".to_owned()),
        TransportError::ServiceNotFound,
    ] {
        let (scripted, mut h) = failing(error);
        h.at(17_000).await;
        assert_eq!(h.devices()[0].link, LinkState::Connecting);
        h.at(19_000).await;
        let s = h.devices().remove(0);
        assert!(
            matches!(s.link, LinkState::Connected { .. }),
            "{:?}",
            s.link
        );
        assert_eq!(why(&s.firmware), Some(NOT_OPENED));
        let ticket = h.manager().refresh(&s.id);
        assert_eq!(
            answer(&ticket).await,
            Err(ApiError::Transport(NOT_OPENED.to_owned()))
        );
        // It is still tried, and nothing keeps the old reason.
        *scripted.open_error.lock().unwrap() = None;
        let devices = h.until("the link", |d| d.iter().any(init_done)).await;
        assert_ne!(why(&devices[0].firmware), Some(NOT_OPENED));
    }
}

#[tokio::test(start_paused = true)]
async fn failures_that_alternate_never_go_back_to_connecting() {
    // Behaviour defined here: the newest reason is shown.
    let (scripted, h) = failing(TransportError::Timeout);
    h.at(20_000).await;
    assert_eq!(h.devices()[0].firmware, Reading::Error(ReadError::NoReply));
    *scripted.open_error.lock().unwrap() = Some(TransportError::Os("page timeout".to_owned()));
    h.at(50_000).await;
    let s = h.devices().remove(0);
    assert!(
        matches!(s.link, LinkState::Connected { .. }),
        "{:?}",
        s.link
    );
    assert_eq!(why(&s.firmware), Some(NOT_OPENED));
    *scripted.open_error.lock().unwrap() = Some(TransportError::Timeout);
    h.at(80_000).await;
    assert_eq!(h.devices()[0].firmware, Reading::Error(ReadError::NoReply));
}

#[tokio::test(start_paused = true)]
async fn a_channel_held_by_the_system_names_the_system() {
    // Behaviour defined here: as for a busy channel, with the holder named, and still retried.
    let (scripted, mut h) = failing(TransportError::HeldBySystem);
    h.at(2000).await;
    let s = h.devices().remove(0);
    assert!(
        matches!(s.link, LinkState::Connected { .. }),
        "{:?}",
        s.link
    );
    assert_eq!(s.firmware, Reading::Error(ReadError::HeldBySystem));
    let ticket = h.manager().refresh(&s.id);
    assert_eq!(answer(&ticket).await, Err(ApiError::HeldBySystem));
    *scripted.open_error.lock().unwrap() = None;
    h.until("the link", |d| d.iter().any(init_done)).await;
}

#[tokio::test(start_paused = true)]
async fn a_device_that_refuses_says_so_after_the_first_round() {
    // Behaviour defined here: as for a silent device, with its own reason, and the newest one.
    let (scripted, mut h) = failing(TransportError::ConnectionRefused);
    h.at(17_000).await;
    assert_eq!(h.devices()[0].link, LinkState::Connecting);
    h.at(19_000).await;
    let s = h.devices().remove(0);
    assert!(
        matches!(s.link, LinkState::Connected { .. }),
        "{:?}",
        s.link
    );
    assert_eq!(s.firmware, Reading::Error(ReadError::ConnectionRefused));
    let ticket = h.manager().refresh(&s.id);
    assert_eq!(answer(&ticket).await, Err(ApiError::ConnectionRefused));
    *scripted.open_error.lock().unwrap() = Some(TransportError::Timeout);
    h.at(50_000).await;
    assert_eq!(h.devices()[0].firmware, Reading::Error(ReadError::NoReply));
    *scripted.open_error.lock().unwrap() = None;
    h.until("the link", |d| d.iter().any(init_done)).await;
}
