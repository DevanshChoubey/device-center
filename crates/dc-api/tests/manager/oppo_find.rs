//! Find my earbuds through the device manager: a start needs a confirmation naming the device and
//! [`FIND_EFFECT`] (rule A4); `set` never starts it, so neither does the control channel, which
//! hands its writes to `set` (`control/server.rs`, `Call::Set`).
//!
//! The device is the Air 7 of `fixtures/oppo_air7_init_derived.txt`; its owner line names find
//! my earbuds (derived-private: PN-OPPO-252). Its handshake answer has no bitmap, so a start that
//! reaches the session is refused there with `FIND_CAPS_NOT_READ` before any byte: which refusal comes
//! back says how far the start got. Every frame is counted by a frame sink.

#![allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "integration-test helpers outside #[test] functions"
)]

use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use dc_api::frames::{FrameDirection, FrameRecord, FrameSink};
use dc_api::oppo::{FIND_NEEDS_CONFIRMATION, FindAction, OppoSetting};
use dc_api::testing::{self, ReplayOptions};
use dc_api::{
    ApiError, Confirmation, DeviceSnapshot, FIND_EFFECT, FORGET_EFFECT, FindSound, Setting,
    WriteOutcome,
};
use dc_core::DeviceId;
use dc_protocol::model::OPPO_UUID;
use dc_protocol::oppo::guard::FIND_CAPS_NOT_READ;
use dc_transport::{PairedDevice, RecordedTransport, parse};
use tokio::time::sleep;

use super::helpers::*;

const AIR7: &str = include_str!("../fixtures/oppo_air7_init_derived.txt");

async fn air7() -> (Harness, Arc<Mutex<Vec<FrameRecord>>>) {
    let records = Arc::new(Mutex::new(Vec::new()));
    let into = Arc::clone(&records);
    let sink = FrameSink::new(move |r: &FrameRecord| into.lock().unwrap().push(r.clone()));
    let config = dc_api::ManagerConfig {
        frames: Some(sink),
        ..dc_api::ManagerConfig::new([7; 32])
    };
    let h = start_with(
        testing::recorded(AIR7, ReplayOptions::default()).unwrap(),
        config,
    );
    // The init and its pushes are over by 600 ms (the fixture's last line).
    h.at(1000).await;
    (h, records)
}

fn sent(records: &Mutex<Vec<FrameRecord>>) -> usize {
    records
        .lock()
        .unwrap()
        .iter()
        .filter(|r| r.direction == FrameDirection::ToDevice)
        .count()
}

fn start_setting() -> Setting {
    Setting::Oppo(OppoSetting::Find(FindAction::Start))
}

// `set` refuses a start before it reaches the session, whatever the device; a stop is handed on
// (and refused by the session on this link, as there is no bitmap).
#[tokio::test(start_paused = true)]
async fn set_never_starts_find() {
    let (h, records) = air7().await;
    let s = h.devices()[0].clone();
    let before = sent(&records);
    assert!(before > 0);
    assert_eq!(
        h.manager().set(&s.id, start_setting()).poll(),
        Some(Err(ApiError::NotSupported {
            reason: FIND_NEEDS_CONFIRMATION
        }))
    );
    let unknown = DeviceId::from_bytes([9; 16]);
    assert_eq!(
        h.manager().set(&unknown, start_setting()).poll(),
        Some(Err(ApiError::NotSupported {
            reason: FIND_NEEDS_CONFIRMATION
        }))
    );
    let stop = h
        .manager()
        .set(&s.id, Setting::Oppo(OppoSetting::Find(FindAction::Stop)));
    assert_eq!(
        answer(&stop).await,
        Err(ApiError::NotSupported {
            reason: FIND_CAPS_NOT_READ
        })
    );
    h.at(3000).await;
    assert_eq!(sent(&records), before);
}

// A confirmation for another device or another effect is refused before anything; the right one
// reaches the session (whose own refusal comes back) and is used up.
#[tokio::test(start_paused = true)]
async fn find_earbuds_needs_a_confirmation_for_this_device_and_find() {
    let (h, records) = air7().await;
    let s = h.devices()[0].clone();
    let before = sent(&records);
    let other = DeviceSnapshot {
        id: DeviceId::from_bytes([9; 16]),
        ..s.clone()
    };
    let invalid = Some(Err(ApiError::InvalidValue {
        what: "confirmation",
    }));
    let for_other = Confirmation::shown(&other, FIND_EFFECT);
    assert_eq!(h.manager().find_earbuds(&s.id, for_other).poll(), invalid);
    let forget = Confirmation::shown(&s, FORGET_EFFECT);
    assert_eq!(h.manager().find_earbuds(&s.id, forget).poll(), invalid);
    let confirmed = Confirmation::shown(&s, FIND_EFFECT);
    assert_eq!(
        answer(&h.manager().find_earbuds(&s.id, confirmed)).await,
        Err(ApiError::NotSupported {
            reason: FIND_CAPS_NOT_READ
        })
    );
    h.at(3000).await;
    assert_eq!(sent(&records), before);
}

// ---- the app drops the link itself: the sound is stopped first ----

/// The Air 7's handshake answer with a command bitmap: bits 3 (the gesture table) and 5 (find my
/// earbuds, derived-private: PN-OPPO-421). Synthetic; no Air 7 bitmap is published.
const WITH_BITMAP: &str = "10 in aa 09 00 00 00 81 01 02 00 00 28\n";
/// The start and the stop with their acknowledgements (derived-private: PN-OPPO-420; see
/// `session/oppo/tests/find.rs`), numbered after the init's nine requests.
const START_AND_STOP: &str = "1000 out aa 08 00 00 00 04 0a 01 00 01\n\
1010 in aa 08 00 00 00 84 0a 01 00 00\n\
2000 out aa 08 00 00 00 04 0b 01 00 00\n\
2100 in aa 08 00 00 00 84 0b 01 00 00\n";

/// Those earbuds on a transport that says what the manager asked the OS for.
fn earbuds() -> Arc<Scripted> {
    earbuds_that(START_AND_STOP)
}

fn earbuds_that(tail: &str) -> Arc<Scripted> {
    let device = PairedDevice {
        addr: ADDR,
        name: Some("Studio Cans".to_owned()),
        modalias: None,
        uuids: vec![OPPO_UUID],
        connected: true,
        identity_known: true,
    };
    let plain = "10 in aa 08 00 00 00 81 01 01 00 00\n";
    assert!(AIR7.contains(plain));
    let text = format!("{}{tail}", AIR7.replace(plain, WITH_BITMAP));
    let scripted = Scripted::new(RecordedTransport::new(device, parse(&text).unwrap()), 0);
    *scripted.modalias.lock().unwrap() = None;
    Arc::new(scripted)
}

/// A manager whose earbuds accepted a start at 1010 ms, at 2000 ms.
async fn ringing(t: &Arc<Scripted>) -> (Harness, DeviceSnapshot) {
    let h = start(t.clone());
    h.at(1000).await;
    let s = h.devices()[0].clone();
    let confirmed = Confirmation::shown(&s, FIND_EFFECT);
    assert_eq!(
        answer(&h.manager().find_earbuds(&s.id, confirmed)).await,
        Ok(WriteOutcome::Confirmed)
    );
    assert!(matches!(
        h.devices()[0].find_sound(),
        FindSound::Accepted { .. }
    ));
    h.at(2000).await;
    (h, s)
}

// `Quiet` needs the acknowledgement of the stop, which the replay gives only after the one stop was
// written.
#[tokio::test(start_paused = true)]
async fn a_disconnect_stops_the_sound_first() {
    let t = earbuds();
    let (h, s) = ringing(&t).await;
    let _ticket = h.manager().disconnect(&s.id);
    for _ in 0..3000 {
        if !t.link_calls().is_empty() {
            break;
        }
        sleep(Duration::from_millis(1)).await;
    }
    assert_eq!(t.link_calls().len(), 1, "the OS was asked once");
    assert!(h.now_ms() < 3100, "within a second: {}", h.now_ms());
    assert_eq!(h.devices()[0].find_sound(), FindSound::Quiet);
    assert_eq!(t.inner.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn a_forget_stops_the_sound_first() {
    let t = earbuds();
    let (h, s) = ringing(&t).await;
    let _ticket = h
        .manager()
        .forget(&s.id, Confirmation::shown(&s, FORGET_EFFECT));
    for _ in 0..3000 {
        if t.forget_calls.load(Ordering::SeqCst) > 0 {
            break;
        }
        sleep(Duration::from_millis(1)).await;
    }
    assert_eq!(t.forget_calls.load(Ordering::SeqCst), 1);
    // The answer to the stop came first, at 2100 ms.
    assert!(h.now_ms() >= 2100, "{}", h.now_ms());
    assert_eq!(t.inner.mismatches(), Vec::<String>::new());
}

// Quitting the app: the session stops them as it closes.
#[tokio::test(start_paused = true)]
async fn a_shutdown_stops_the_sound_first() {
    let t = earbuds();
    let (mut h, _) = ringing(&t).await;
    let manager = h.manager.take().unwrap();
    assert_eq!(answer(&manager.shutdown()).await, Ok(()));
    let now = h.now_ms();
    assert!((2100..3100).contains(&now), "{now}");
    assert_eq!(t.inner.mismatches(), Vec::<String>::new());
}

// The last chance to stop them: a disconnect, a forget and a quit each send one more stop after one
// that was not confirmed. The replay answers only that one.
// provenance: the coordinator's ruling of 2026-12-21; the frames are those above.
#[tokio::test(start_paused = true)]
async fn a_stop_that_was_not_confirmed_is_sent_once_more_before_the_link_goes() {
    for action in ["disconnect", "forget", "quit"] {
        let t = earbuds_that(&START_AND_STOP.replace(
            "2100 in aa 08 00 00 00 84 0b 01 00 00",
            "10000 out aa 08 00 00 00 04 0c 01 00 00\n10100 in aa 08 00 00 00 84 0c 01 00 00",
        ));
        let (mut h, s) = ringing(&t).await;
        let stop = h
            .manager()
            .set(&s.id, Setting::Oppo(OppoSetting::Find(FindAction::Stop)));
        assert_eq!(answer(&stop).await, Ok(WriteOutcome::NotConfirmed));
        assert!(matches!(
            h.devices()[0].find_sound(),
            FindSound::StopNotConfirmed { .. }
        ));
        h.at(10_000).await;
        match action {
            "disconnect" => {
                let _ticket = h.manager().disconnect(&s.id);
                h.at(11_500).await;
                assert_eq!(t.link_calls().len(), 1);
                assert_eq!(h.devices()[0].find_sound(), FindSound::Quiet);
            }
            "forget" => {
                let forget = Confirmation::shown(&s, FORGET_EFFECT);
                let _ticket = h.manager().forget(&s.id, forget);
                h.at(10_050).await;
                assert_eq!(t.forget_calls.load(Ordering::SeqCst), 0, "it waits first");
                h.at(11_500).await;
                assert_eq!(t.forget_calls.load(Ordering::SeqCst), 1);
            }
            _ => {
                let manager = h.manager.take().unwrap();
                assert_eq!(answer(&manager.shutdown()).await, Ok(()));
                let now = h.now_ms();
                assert!((10_100..11_000).contains(&now), "{now}");
            }
        }
        assert_eq!(t.inner.mismatches(), Vec::<String>::new(), "{action}");
    }
}
