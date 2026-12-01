//! The silence probe on a Galaxy Buds Pro: 60 s without a frame, one extended-status request
//! (0x61), 5 s for the reply. Lockstep replay makes the probe part of the expectation (an extra,
//! missing or early request is a mismatch).
//!
//! Provenance. The 60 s and 5 s are the owner's approved behaviour (this change's brief), not
//! upstream. The bytes are upstream's, from [`INIT`]: the probe is the 0x61 with an empty payload
//! (`galaxyBudsSocket.js:postConnectInitialization` :220-222, [`OUT_STATUS`]) and the reply is the
//! init's extended status ([`PRO_STATUS`]); c7d169b. The last frame of [`INIT`] is the
//! noise-control push at 1000 ms, so the probe is due at 61 000 ms.

use super::*;
use crate::Silence;

/// The noise-control push of the init fixture (`1000 in` line), to arrive at another time.
const NC_PUSH: &str = "fd 04 00 77 01 ef 81 dd";

async fn settle() {
    for _ in 0..20 {
        tokio::task::yield_now().await;
    }
}

fn left_freshness(s: &DeviceSnapshot) -> Option<Freshness> {
    match part_battery(s, Part::Left)? {
        Reading::Value { freshness, .. } => Some(*freshness),
        Reading::Unsupported { .. } | Reading::Error(_) => None,
    }
}

impl Harness {
    /// At `t` ms the link is up, not judged silent, and nothing mismatched.
    async fn answering_at(&self, t: u64) {
        self.at(t).await;
        settle().await;
        let s = self.state.borrow().clone();
        assert!(
            matches!(s.link, dc_core::LinkState::Connected { .. }),
            "link at {t}: {:?}",
            s.link
        );
        assert_eq!(s.silence, Silence::Answering, "at {t}");
        assert_eq!(self.transport.mismatches(), Vec::<String>::new(), "at {t}");
    }
}

#[tokio::test(start_paused = true)]
async fn no_probe_at_59_seconds_one_at_60_and_a_reply_keeps_it_answering() {
    let text = format!("{INIT}61000 out {OUT_STATUS}\n61000 in {PRO_STATUS}\n");
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.answering_at(60_000).await;
    // Still the push of 900 ms: nothing was asked yet.
    assert_eq!(left_freshness(&h.state.borrow()), Some(live_at(900)));
    h.answering_at(61_500).await;
    // The status is the reply to the probe, so it is a polled reading from the moment sent.
    assert_eq!(left_freshness(&h.state.borrow()), Some(snapshot_at(61_000)));
    // Answered inside 5 s: never silent, and nothing more is sent for another 60 s.
    h.answering_at(67_000).await;
    h.answering_at(120_000).await;
}

#[tokio::test(start_paused = true)]
async fn no_reply_shows_silent_at_66_seconds_and_nothing_is_asked_again() {
    let text = format!("{INIT}61000 out {OUT_STATUS}\n");
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.answering_at(65_900).await;
    h.at(66_100).await;
    settle().await;
    let s = h.state.borrow().clone();
    assert!(matches!(s.link, dc_core::LinkState::Connected { .. }));
    assert_eq!(
        s.silence,
        Silence::Silent {
            last_frame: ms(1000)
        }
    );
    // Readings are drawn stale as of the last frame, never live or polled.
    assert_eq!(
        left_freshness(&s.shown()),
        Some(Freshness::Stale { since: ms(1000) })
    );
    // One probe per silence period (a second 0x61 would be a mismatch).
    h.at(400_000).await;
    settle().await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
    assert_eq!(
        h.state.borrow().silence,
        Silence::Silent {
            last_frame: ms(1000)
        }
    );
}

#[tokio::test(start_paused = true)]
async fn any_later_frame_clears_it() {
    let text = format!("{INIT}61000 out {OUT_STATUS}\n70000 in {NC_PUSH}\n");
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.at(67_000).await;
    settle().await;
    assert_eq!(
        h.state.borrow().silence,
        Silence::Silent {
            last_frame: ms(1000)
        }
    );
    h.answering_at(70_100).await;
}

#[tokio::test(start_paused = true)]
async fn traffic_resets_the_timer() {
    // A push at 30 s: the probe is due at 90 s.
    let text = format!("{INIT}30000 in {NC_PUSH}\n90000 out {OUT_STATUS}\n90000 in {PRO_STATUS}\n");
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.answering_at(89_000).await;
    h.answering_at(91_000).await;
    assert_eq!(left_freshness(&h.state.borrow()), Some(snapshot_at(90_000)));
}

#[tokio::test(start_paused = true)]
async fn nothing_is_asked_of_a_device_that_is_not_connected() {
    let mut h = start(INIT, Some(30_000)).await;
    h.init_done().await;
    h.until("the drop", |s| {
        matches!(s.link, dc_core::LinkState::Lost { .. })
    })
    .await;
    h.at(200_000).await;
    settle().await;
    let (s, transport, _) = h.ended().await;
    assert_eq!(s.silence, Silence::Answering);
    assert_eq!(transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn a_link_that_drops_while_silent_clears_the_verdict() {
    // Silent at 66 s, the link then drops at 100 s: the existing drop handling applies and the
    // snapshot says Lost, not silent (a front end must never draw Reconnecting over Lost).
    let text = format!("{INIT}61000 out {OUT_STATUS}\n");
    let mut h = start(&text, Some(100_000)).await;
    h.init_done().await;
    h.until("silent", |s| s.silence != Silence::Answering).await;
    h.until("the drop", |s| {
        matches!(s.link, dc_core::LinkState::Lost { .. })
    })
    .await;
    let (s, _, _) = h.ended().await;
    assert_eq!(s.silence, Silence::Answering);
    assert!(matches!(s.link, dc_core::LinkState::Lost { .. }));
}

// One probe per silence period: a refresh whose 0x61 is in flight when the 60 s are up is the
// probe (a second 0x61 would be a mismatch, and an extra owed reply behind the refresh).
// derived-upstream bytes (OUT_STATUS, galaxyBudsSocket.js:220-222, c7d169b); times are ours.
#[tokio::test(start_paused = true)]
async fn a_status_request_in_flight_at_the_deadline_is_the_probe() {
    let text = format!("{INIT}58000 out {OUT_STATUS}\n");
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.at(58_000).await;
    h.refresh().await;
    // The 0x61 went out at 58 s; the probe is due at 61 s, and this one counts: silent 5 s later.
    h.answering_at(62_000).await;
    h.answering_at(65_900).await;
    h.at(66_100).await;
    settle().await;
    assert_eq!(
        h.state.borrow().silence,
        Silence::Silent {
            last_frame: ms(1000)
        }
    );
    h.at(300_000).await;
    settle().await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// A frame already waiting when the 60 s are up is handled first: the device just spoke, so it is
// not asked. The frame is delivered at the very instant of the deadline; the select can pick the
// timer first, so it is repeated to make that order certain to occur.
#[tokio::test(start_paused = true)]
async fn a_frame_waiting_at_the_deadline_is_heard_before_the_probe() {
    for round in 0..30 {
        let text = format!("{INIT}61000 in {NC_PUSH}\n");
        let mut h = start(&text, None).await;
        h.init_done().await;
        h.at(61_000).await;
        h.answering_at(62_000).await;
        h.at(100_000).await;
        settle().await;
        assert_eq!(
            h.transport.mismatches(),
            Vec::<String>::new(),
            "round {round}"
        );
        // The probe is due 60 s after the push (121 s), not at 61 s.
        h.at(120_000).await;
        settle().await;
        assert_eq!(h.transport.mismatches(), Vec::<String>::new());
    }
}
