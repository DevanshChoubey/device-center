//! The silence probe (60 s without a frame, one status request, 5 s for the reply), replayed in
//! lockstep. Lockstep makes the probe part of the expectation: the fixture holds exactly the
//! probes it expects, so an extra, missing or early request is a mismatch and closes the link.
//!
//! Provenance. The 60 s and the 5 s are the owner's approved behaviour (this change's brief),
//! not upstream. The bytes are upstream's, from [`INIT`]: the probe is the battery GET the init
//! sends (`sonySocketV1.js:_getCurrentState`, `10 00`, `60 out` of `xm4_init_derived.txt`), our
//! seq after the init is 1 (13 commands were sent), the device's ACK of it carries 0, the reply
//! is the init's battery reply (`11 00 48 00`, 72%, device seq 1) and our ACK of it carries 0
//! (`_encodeAck`); c7d169b. The last frame of [`INIT`] arrives at 240 ms, so the probe is due at
//! 60 240 ms.

use super::*;

/// Our battery GET (seq 1): the `60 out` line of the init fixture.
const PROBE_OUT: &str = "3e 0c 00 00 00 00 02 10 00 1e 3c";
/// The device's ACK of it, and its battery reply (device seq 1), and our ACK of that.
const PROBE_ACK_IN: &str = "3e 01 01 00 00 00 00 02 3c";
const PROBE_REPLY: &str = "3e 0c 00 00 00 00 04 11 00 48 00 69 3c";
const PROBE_REPLY_ACK_OUT: &str = "3e 01 01 00 00 00 00 02 3c";

// The second probe of a link: every seq has toggled, so ours is 0 (checksum 0x1e: 0c 00 00 00 00
// 02 10 00 summed, as `_encodeSonyMessage` does), the device's ACK of it carries 1, its reply
// is seq 0 (checksum 0x69) and our ACK of it carries 1.
const PROBE2_OUT: &str = "3e 0c 01 00 00 00 02 10 00 1f 3c";
const PROBE2_ACK_IN: &str = "3e 01 00 00 00 00 00 01 3c";
const PROBE2_REPLY: &str = "3e 0c 01 00 00 00 04 11 00 48 00 6a 3c";
const PROBE2_REPLY_ACK_OUT: &str = "3e 01 00 00 00 00 00 01 3c";

/// The exchange of the second probe sent at `t` ms and answered at once.
fn answered_again(t: u64) -> String {
    format!(
        "{t} out {PROBE2_OUT}\n{t} in {PROBE2_ACK_IN}\n{t} in {PROBE2_REPLY}\n{t} out {PROBE2_REPLY_ACK_OUT}\n"
    )
}

/// The exchange of one probe sent at `t` ms and answered at once.
fn answered(t: u64) -> String {
    format!(
        "{t} out {PROBE_OUT}\n{t} in {PROBE_ACK_IN}\n{t} in {PROBE_REPLY}\n{t} out {PROBE_REPLY_ACK_OUT}\n"
    )
}

/// A probe sent at `t` ms that nothing answers.
fn unanswered(t: u64) -> String {
    format!("{t} out {PROBE_OUT}\n")
}

pub(super) fn battery_freshness(s: &DeviceSnapshot) -> Option<Freshness> {
    match &s.battery.first()?.reading {
        Reading::Value { freshness, .. } => Some(*freshness),
        Reading::Unsupported { .. } | Reading::Error(_) => None,
    }
}

/// Runs the tasks that are ready.
pub(super) async fn settle() {
    for _ in 0..20 {
        tokio::task::yield_now().await;
    }
}

impl Harness {
    /// At `t` ms the link is still up and not judged silent, and nothing mismatched.
    pub(super) async fn answering_at(&self, t: u64) {
        self.at(t).await;
        settle().await;
        let s = self.state.borrow().clone();
        assert!(
            matches!(s.link, LinkState::Connected { .. }),
            "link at {t}: {:?}",
            s.link
        );
        assert_eq!(s.silence, Silence::Answering, "at {t}");
        assert_eq!(self.transport.mismatches(), Vec::<String>::new(), "at {t}");
    }

    pub(super) fn battery_freshness(&self) -> Option<Freshness> {
        battery_freshness(&self.state.borrow())
    }
}

#[tokio::test(start_paused = true)]
async fn no_probe_at_59_seconds_one_at_60() {
    let text = format!("{INIT}{}", answered(60_240));
    let mut h = start(&text, xm4(), None).await;
    h.init_done().await;
    // 59 s after the last frame (240): nothing has been asked, the init's reading stands.
    h.answering_at(59_240).await;
    assert_eq!(h.battery_freshness(), Some(snapshot_at(80)));
    // 60 s: exactly one request, answered at once (the reply is only delivered after the
    // request was written, so its time is the time the probe was sent).
    h.answering_at(61_000).await;
    assert_eq!(h.battery_freshness(), Some(snapshot_at(60_240)));
    // A reply inside the 5 s: never judged silent, and nothing more is sent for another 60 s
    // (a second request would be a mismatch).
    h.answering_at(66_000).await;
    h.answering_at(119_000).await;
}

#[tokio::test(start_paused = true)]
async fn each_silence_period_gets_one_probe() {
    let text = format!("{INIT}{}{}", answered(60_240), answered_again(120_240));
    let mut h = start(&text, xm4(), None).await;
    h.init_done().await;
    h.answering_at(121_000).await;
    assert_eq!(h.battery_freshness(), Some(snapshot_at(120_240)));
    // No third request before 180 240.
    h.answering_at(180_000).await;
}

#[tokio::test(start_paused = true)]
async fn no_reply_shows_silent_at_65_seconds_and_nothing_is_asked_again() {
    let text = format!("{INIT}{}", unanswered(60_240));
    let mut h = start(&text, xm4(), None).await;
    h.init_done().await;
    // The probe went out at 60 240; its 5 s end at 65 240.
    h.answering_at(65_000).await;
    h.at(65_300).await;
    settle().await;
    let s = h.state.borrow().clone();
    // The link is still up; the device is not answering, since its last frame at 240.
    assert!(matches!(s.link, LinkState::Connected { .. }));
    assert_eq!(
        s.silence,
        Silence::Silent {
            last_frame: ms(240)
        }
    );
    // A front end draws the readings stale as of the last frame, never as polled or live.
    assert_eq!(
        battery_freshness(&s.shown()),
        Some(Freshness::Stale { since: ms(240) })
    );
    // One probe per silence period: nothing more goes out however long it stays quiet (a
    // second request would be a mismatch).
    h.at(400_000).await;
    settle().await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
    assert_eq!(
        h.state.borrow().silence,
        Silence::Silent {
            last_frame: ms(240)
        }
    );
}

#[tokio::test(start_paused = true)]
async fn a_late_reply_and_any_later_frame_clear_it() {
    // The probe is unanswered; the device then pushes a battery notification at 70 s.
    let ntfy = NTFY_55.replace("2000", "70000");
    let text = format!("{INIT}{}{ntfy}", unanswered(60_240));
    let mut h = start(&text, xm4(), None).await;
    h.init_done().await;
    h.at(66_000).await;
    settle().await;
    assert_eq!(
        h.state.borrow().silence,
        Silence::Silent {
            last_frame: ms(240)
        }
    );
    h.answering_at(70_100).await;
    // The notification is live as of its arrival; the readings are not stale any more.
    assert_eq!(
        h.battery_freshness(),
        Some(Freshness::Live {
            received_at: ms(70_000)
        })
    );
}

#[tokio::test(start_paused = true)]
async fn traffic_resets_the_timer() {
    // A notification at 30 s: the probe is due 60 s after it, at 90 s, not at 60 s.
    let ntfy = NTFY_55.replace("2000", "30000");
    let text = format!("{INIT}{ntfy}{}", answered(90_000));
    let mut h = start(&text, xm4(), None).await;
    h.init_done().await;
    h.answering_at(89_900).await;
    assert_eq!(
        h.battery_freshness(),
        Some(Freshness::Live {
            received_at: ms(30_000)
        })
    );
    h.answering_at(91_000).await;
    assert_eq!(h.battery_freshness(), Some(snapshot_at(90_000)));
}

#[tokio::test(start_paused = true)]
async fn a_write_in_flight_is_traffic_and_no_probe_follows_it_early() {
    // A write at 50 s with its replies: the frames of its exchange are the last the device
    // sends (50 030), so the probe is due at 110 030, not at 60 240.
    let set = SET_AMBIENT_12
        .replace("1000 ", "50000 ")
        .replace("1010 ", "50010 ")
        .replace("1020 ", "50020 ");
    let ret = RET_AMBIENT_12.replace("1030 ", "50030 ");
    let text = format!("{INIT}{set}{ret}{}", answered(110_030));
    let mut h = start(&text, xm4(), None).await;
    h.init_done().await;
    h.at(50_000).await;
    let write = h.set(Setting::Listening(ambient_12())).await;
    assert_eq!(write.await.unwrap(), Ok(WriteOutcome::Confirmed));
    h.answering_at(109_000).await;
    h.answering_at(111_000).await;
    assert_eq!(h.battery_freshness(), Some(snapshot_at(110_030)));
}

#[tokio::test(start_paused = true)]
async fn nothing_is_asked_of_a_device_that_is_not_connected() {
    // The link drops at 30 s; the session is over and no timer outlives it.
    let mut h = start(INIT, xm4(), Some(30_000)).await;
    h.init_done().await;
    h.until("the drop", |s| matches!(s.link, LinkState::Lost { .. }))
        .await;
    h.at(200_000).await;
    settle().await;
    let (s, transport) = h.ended().await;
    assert!(matches!(s.link, LinkState::Lost { .. }));
    assert_eq!(s.silence, Silence::Answering);
    assert_eq!(transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn a_link_that_drops_while_silent_clears_the_verdict() {
    // Silent at 65 s, the link then drops at 100 s: the existing drop handling applies and the
    // snapshot says Lost, not silent.
    let text = format!("{INIT}{}", unanswered(60_240));
    let mut h = start(&text, xm4(), Some(100_000)).await;
    h.init_done().await;
    h.until("silent", |s| s.silence != Silence::Answering).await;
    h.until("the drop", |s| matches!(s.link, LinkState::Lost { .. }))
        .await;
    let (s, _) = h.ended().await;
    assert_eq!(s.silence, Silence::Answering);
    assert!(matches!(s.link, LinkState::Lost { .. }));
}

// A frame already waiting when the 60 s are up is handled first: the device just spoke, so it is
// not asked. The notification is delivered at the very instant of the deadline; the select can
// pick the timer first, so it is repeated to make that order certain to occur. Provenance as the
// test above (`NTFY_55`, times ours).
#[tokio::test(start_paused = true)]
async fn a_frame_waiting_at_the_deadline_is_heard_before_the_probe() {
    for round in 0..30 {
        // A device ACK at 1 s (a frame that needs no answer of ours) is the last frame; the
        // notification follows at 61 s, the instant the probe is due.
        let ntfy = NTFY_55.replace("2000", "61000");
        let text = format!("{INIT}1000 in {PROBE_ACK_IN}\n{ntfy}");
        let mut h = start(&text, xm4(), None).await;
        h.init_done().await;
        h.at(61_000).await;
        h.answering_at(62_000).await;
        // The probe is due 60 s after that frame (121 s), not at 61 s.
        h.answering_at(100_000).await;
        assert_eq!(
            h.transport.mismatches(),
            Vec::<String>::new(),
            "round {round}"
        );
    }
}
