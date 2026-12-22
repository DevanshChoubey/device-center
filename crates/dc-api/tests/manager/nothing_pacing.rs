//! The pauses of a Nothing session: between the first requests of a link, and between a change and
//! its read-back on the models known to need one.
//!
//! Provenance of every frame: derived-upstream, nothingBudsSocket.js (the noise control setter and
//! parsers), c7d169b; CRCs from an independent script. Not observed. The pauses are derived-doc,
//! from clients run on real CMF Buds Pro 2: `faustyu1/nothinx` `BudsConnection.swift` L64-66
//! (`fd7b9c3`, firmware 1.0.1.74: requests back to back are dropped, 150 ms) and
//! `Daaarlis/MuggleBuds` `CmfBudsHeadset.cs` L27-28 (`54a8b5e`: read back sooner than 300 ms after a
//! change, the old value can come).
//!
//! A replayed line matches a request whenever it is written, and an `in` line waits for the `out`
//! lines before it. So a reply marked with the time of the change is read at the time its request
//! went out.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration-test helpers outside #[test] functions"
)]

use crate::helpers::*;

use std::sync::Arc;

use dc_api::nothing::{NothingNoise, NothingSetting};
use dc_api::{ApiError, DeviceSnapshot, Setting, WriteOutcome};
use dc_core::{Freshness, Reading, WriteState};
use dc_protocol::nothing::models::NOTHING_UUID;
use dc_transport::{BtAddr, PairedDevice, RecordedTransport, parse};

/// 14 requests; the last reply is read at 520 ms.
const INIT: &str = include_str!("../fixtures/nothing_cmf_buds_pro_2_init_derived.txt");

const SET_HIGH: &str = "55 60 01 0f f0 03 00 0f 01 01 00 fb 3f";
const GET_1: &str = "55 60 01 1e c0 00 00 10 71 11";
const GET_2: &str = "55 60 01 1e c0 00 00 11 b0 d1";
const RET_1_OLD: &str = "55 60 01 1e 40 03 00 10 01 07 00 8e 40";
const RET_1_HIGH: &str = "55 60 01 1e 40 03 00 10 01 01 00 8d e0";
const RET_1_OFF: &str = "55 60 01 1e 40 03 00 10 01 05 00 8f 20";
const RET_2_OLD: &str = "55 60 01 1e 40 03 00 11 01 07 00 8f bc";
const RET_2_HIGH: &str = "55 60 01 1e 40 03 00 11 01 01 00 8c 1c";
const PUSH_HIGH: &str = "55 60 01 03 e0 03 00 30 01 01 00 e6 bf";
const PUSH_OLD: &str = "55 60 01 03 e0 03 00 30 01 07 00 e5 1f";
/// A second reply to the init's read (sequence number 9), with the value asked for.
const LATE_HIGH: &str = "55 60 01 1e 40 03 00 09 01 01 00 8a bc";

const HIGH: NothingSetting = NothingSetting::NoiseControl(NothingNoise::AncHigh);

struct Rig {
    h: Harness,
    transport: RecordedTransport,
}

/// The init, then `extra`, with the clock at 1 s.
async fn rig(extra: &[String]) -> Rig {
    let device = PairedDevice {
        addr: BtAddr([2, 0, 0, 0, 0, 0x22]),
        name: Some("Studio Buds".to_owned()),
        modalias: None,
        uuids: vec![NOTHING_UUID],
        connected: true,
        identity_known: true,
    };
    let mut text = INIT.to_owned();
    for line in extra {
        text.push_str(line);
        text.push('\n');
    }
    let transport = RecordedTransport::new(device, parse(&text).unwrap());
    let h = start(Arc::new(transport.clone()));
    h.at(1_000).await;
    Rig { h, transport }
}

impl Rig {
    fn now(&self) -> DeviceSnapshot {
        self.h.devices().remove(0)
    }

    async fn set_high(&self) -> Result<WriteOutcome, ApiError> {
        let id = self.now().id;
        let ticket = self.h.manager().set(&id, Setting::Nothing(HIGH));
        answer(&ticket).await
    }

    fn noise(&self) -> Reading<WriteState<NothingNoise>> {
        self.now().nothing.unwrap().noise_control
    }

    /// Nothing more is sent, and everything sent was expected.
    async fn ends_clean(&self) {
        self.h.at(9_000).await;
        assert_eq!(self.transport.mismatches(), Vec::<String>::new());
    }
}

fn snapshot(value: NothingNoise, at: i64) -> Reading<WriteState<NothingNoise>> {
    Reading::Value {
        value: WriteState::Confirmed(value),
        freshness: Freshness::Snapshot { read_at: ms(at) },
    }
}

/// The device answered the change to high noise cancelling with `value` (`WriteState::observe`).
fn kept(value: NothingNoise, at: i64) -> Reading<WriteState<NothingNoise>> {
    Reading::Value {
        value: WriteState::NotConfirmed {
            requested: NothingNoise::AncHigh,
            last_confirmed: value,
        },
        freshness: Freshness::Snapshot { read_at: ms(at) },
    }
}

// The model reply waits for the model request, the third of the link.
#[tokio::test(start_paused = true)]
async fn the_first_requests_of_a_link_are_150_ms_apart() {
    let rig = rig(&[]).await;
    let s = rig.now();
    assert_eq!(s.model, Some("CMF Buds Pro 2"));
    assert_eq!(
        s.nothing.unwrap().model_id,
        Reading::Value {
            value: "B172".to_owned(),
            freshness: Freshness::Snapshot { read_at: ms(300) },
        }
    );
    assert_eq!(rig.noise(), snapshot(NothingNoise::Transparency, 420));
    rig.ends_clean().await;
}

#[tokio::test(start_paused = true)]
async fn the_read_back_waits_after_the_change() {
    let rig = rig(&[
        format!("1000 out {SET_HIGH}"),
        format!("1000 out {GET_1}"),
        format!("1000 in {RET_1_HIGH}"),
    ])
    .await;
    assert_eq!(rig.set_high().await, Ok(WriteOutcome::Confirmed));
    assert_eq!(rig.noise(), snapshot(NothingNoise::AncHigh, 1_300));
    rig.ends_clean().await;
}

// The device said it itself: there is nothing left to read back.
#[tokio::test(start_paused = true)]
async fn a_push_in_the_pause_confirms_without_a_read() {
    let rig = rig(&[
        format!("1000 out {SET_HIGH}"),
        format!("1100 in {PUSH_HIGH}"),
    ])
    .await;
    assert_eq!(rig.set_high().await, Ok(WriteOutcome::Confirmed));
    assert_eq!(
        rig.noise(),
        Reading::Value {
            value: WriteState::Confirmed(NothingNoise::AncHigh),
            freshness: Freshness::Live {
                received_at: ms(1_100)
            },
        }
    );
    rig.ends_clean().await;
}

// A push that still has the old value does not decide the change: the read-back does.
#[tokio::test(start_paused = true)]
async fn an_old_value_pushed_in_the_pause_decides_nothing() {
    let rig = rig(&[
        format!("1000 out {SET_HIGH}"),
        format!("1100 in {PUSH_OLD}"),
        format!("1100 out {GET_1}"),
        format!("1320 in {RET_1_HIGH}"),
    ])
    .await;
    assert_eq!(rig.set_high().await, Ok(WriteOutcome::Confirmed));
    assert_eq!(rig.noise(), snapshot(NothingNoise::AncHigh, 1_320));
    rig.ends_clean().await;
}

// A reply to an earlier read cannot confirm, in the pause as after it.
#[tokio::test(start_paused = true)]
async fn a_late_reply_in_the_pause_confirms_nothing() {
    let rig = rig(&[
        format!("1000 out {SET_HIGH}"),
        format!("1100 in {LATE_HIGH}"),
        format!("1100 out {GET_1}"),
        format!("1320 in {RET_1_OFF}"),
    ])
    .await;
    assert_eq!(rig.set_high().await, Ok(WriteOutcome::NotConfirmed));
    // Neither the old value nor the one asked for: it decides at once, with no second read.
    assert_eq!(rig.noise(), kept(NothingNoise::Off, 1_320));
    rig.ends_clean().await;
}

// One more read, after another pause, and never the change again.
#[tokio::test(start_paused = true)]
async fn an_old_value_read_back_is_read_once_more() {
    let rig = rig(&[
        format!("1000 out {SET_HIGH}"),
        format!("1000 out {GET_1}"),
        format!("1320 in {RET_1_OLD}"),
        format!("1320 out {GET_2}"),
        format!("1320 in {RET_2_HIGH}"),
    ])
    .await;
    assert_eq!(rig.set_high().await, Ok(WriteOutcome::Confirmed));
    assert_eq!(rig.noise(), snapshot(NothingNoise::AncHigh, 1_620));
    rig.ends_clean().await;
}

#[tokio::test(start_paused = true)]
async fn a_second_old_value_is_not_confirmed_and_not_asked_again() {
    let rig = rig(&[
        format!("1000 out {SET_HIGH}"),
        format!("1000 out {GET_1}"),
        format!("1320 in {RET_1_OLD}"),
        format!("1320 out {GET_2}"),
        format!("1640 in {RET_2_OLD}"),
    ])
    .await;
    assert_eq!(rig.set_high().await, Ok(WriteOutcome::NotConfirmed));
    assert_eq!(rig.noise(), kept(NothingNoise::Transparency, 1_640));
    rig.ends_clean().await;
}

// While the second read is due the change still waits: nothing is shown as confirmed, and another
// change is refused.
#[tokio::test(start_paused = true)]
async fn the_change_waits_through_both_reads() {
    let rig = rig(&[
        format!("1000 out {SET_HIGH}"),
        format!("1000 out {GET_1}"),
        format!("1320 in {RET_1_OLD}"),
        format!("1320 out {GET_2}"),
        format!("1640 in {RET_2_HIGH}"),
    ])
    .await;
    let id = rig.now().id;
    let first = rig.h.manager().set(&id, Setting::Nothing(HIGH));
    for at in [1_200, 1_500] {
        rig.h.at(at).await;
        assert!(
            matches!(
                rig.noise().value(),
                Some(WriteState::Pending {
                    last_confirmed: NothingNoise::Transparency,
                    ..
                })
            ),
            "{at}: {:?}",
            rig.noise()
        );
        assert_eq!(rig.set_high().await, Err(ApiError::WritePending));
    }
    assert_eq!(answer(&first).await, Ok(WriteOutcome::Confirmed));
    rig.ends_clean().await;
}

// The 5 s run from the change, whatever the pauses.
#[tokio::test(start_paused = true)]
async fn no_reply_ends_the_change_after_5_s() {
    let rig = rig(&[format!("1000 out {SET_HIGH}"), format!("1000 out {GET_1}")]).await;
    assert_eq!(rig.set_high().await, Ok(WriteOutcome::NotConfirmed));
    assert!(
        (6_000..6_100).contains(&rig.h.now_ms()),
        "{}",
        rig.h.now_ms()
    );
    rig.ends_clean().await;
}
