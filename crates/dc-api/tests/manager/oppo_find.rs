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

use std::sync::{Arc, Mutex};

use dc_api::frames::{FrameDirection, FrameRecord, FrameSink};
use dc_api::oppo::{FIND_NEEDS_CONFIRMATION, FindAction, OppoSetting};
use dc_api::testing::{self, ReplayOptions};
use dc_api::{ApiError, Confirmation, DeviceSnapshot, FIND_EFFECT, FORGET_EFFECT, Setting};
use dc_core::DeviceId;
use dc_protocol::oppo::guard::FIND_CAPS_NOT_READ;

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
