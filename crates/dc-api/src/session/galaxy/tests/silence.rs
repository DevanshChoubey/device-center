//! A quiet Galaxy Buds Pro is not judged: it is connected for as long as the link is up.
//!
//! The session used to send a 0x61 after 60 s with no frame and show the device as not answering
//! when no reply came. The Buds Pro never answer that request (see [`super::acks`]; observed
//! 2026-12-05, `buds_pro_writes_observed.txt`), and the owner's earbuds were shown as not
//! responding, with their controls off, whenever they had nothing to report (v0.1.5, 2026-12-05).
//!
//! Lockstep replay makes every request part of the expectation: anything sent is a mismatch.

use super::*;
use crate::Silence;

/// The noise-control push of the init fixture (`1000 in` line), to arrive at another time.
const NC_PUSH: &str = "fd 04 00 77 01 ef 81 dd";

/// observed: what a real pair sends from the connect until it goes quiet.
const OBSERVED: &str = include_str!("../../../../tests/fixtures/buds_pro_writes_observed.txt");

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
    /// At `t` ms the link is up, the device is not judged silent, and nothing else was sent.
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

// The bug of 0.1.5 on the owner's earbuds, from their own frames: the connect, then nothing.
#[tokio::test(start_paused = true)]
async fn real_earbuds_that_go_quiet_are_still_answering() {
    let connect: Vec<&str> = OBSERVED
        .lines()
        .take_while(|line| !line.starts_with("32726 "))
        .collect();
    // The capture predates our 0x26 request: `with_all_data` adds it, the rest is as captured.
    let mut h = start(&with_all_data(&connect.join("\n")), None).await;
    h.init_done().await;
    for t in [60_000, 64_600, 66_000, 70_000, 130_000, 400_000] {
        h.answering_at(t).await;
    }
}

#[tokio::test(start_paused = true)]
async fn a_quiet_device_keeps_its_readings_with_the_time_they_arrived() {
    let mut h = start(INIT, None).await;
    h.init_done().await;
    h.answering_at(59_000).await;
    h.answering_at(400_000).await;
    let s = h.state.borrow().clone();
    assert_eq!(left_freshness(&s.shown()), Some(live_at(900)));
}

#[tokio::test(start_paused = true)]
async fn a_frame_after_a_long_quiet_is_applied() {
    let text = format!("{INIT}300000 in {NC_PUSH}\n");
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.answering_at(299_000).await;
    h.answering_at(301_000).await;
    let s = h.state.borrow().clone();
    let g = s.galaxy.as_ref().unwrap();
    assert_eq!(
        g.noise_control,
        confirmed(
            dc_protocol::galaxy::messages::NoiseControl::NoiseReduction,
            live_at(300_000)
        )
    );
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
async fn a_quiet_link_that_drops_is_lost() {
    let mut h = start(INIT, Some(100_000)).await;
    h.init_done().await;
    h.answering_at(99_000).await;
    h.until("the drop", |s| {
        matches!(s.link, dc_core::LinkState::Lost { .. })
    })
    .await;
    let (s, _, _) = h.ended().await;
    assert_eq!(s.silence, Silence::Answering);
    assert!(matches!(s.link, dc_core::LinkState::Lost { .. }));
}

// A refresh sends its one 0x61; that nothing answers it says nothing about the device.
// derived-upstream bytes (OUT_STATUS, galaxyBudsSocket.js:220-222, c7d169b); times are ours.
#[tokio::test(start_paused = true)]
async fn an_unanswered_refresh_does_not_make_it_silent() {
    let text = format!("{INIT}58000 out {OUT_STATUS}\n");
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.at(58_000).await;
    h.refresh().await;
    h.answering_at(66_100).await;
    h.answering_at(300_000).await;
}
