//! Write ordering: a write drains what was received first, waits for any GET in flight, and
//! its confirmation is never a late reply to something else.
//!
//! These tests drive a [`Session`] by hand over plain channels so that "already received" and
//! "arrives later" are exact: no scheduler decides which of a frame and a command comes first.
//! The frames are laid out per the upstream parsers (`gfpsSocket.js` `_parseData` :129-149, SET
//! `sendAncState` :167-188, c7d169b); the levels and states are our synthetic inputs.

use dc_transport::Link;
use tokio::time::advance;

use super::*;
use crate::GfpsSetting;
use crate::session::gfps::{Session, Stop};

pub(super) fn noise(state: AncState) -> Setting {
    Setting::Gfps(GfpsSetting::NoiseControl(state))
}

/// `08 13` with version 1, toggles `toggles`, settable `e8` and the state bit `bit`.
pub(super) fn notify(toggles: u8, bit: u8) -> Vec<u8> {
    let frame = Frame {
        group: 0x08,
        code: 0x13,
        payload: vec![0x01, toggles, 0xe8, bit],
    };
    raw(&frame)
}

/// The `08 12` SET the session echoes: toggles from the last `08 13`, the target bit.
/// The 16 reserved bytes are observed (`dc-protocol` `gfps/captures/noise_control.txt`).
pub(super) fn set_frame(toggles: u8, bit: u8) -> Vec<u8> {
    let mut payload = vec![0x01, toggles, 0xe8, bit];
    payload.resize(20, 0);
    let frame = Frame {
        group: 0x08,
        code: 0x12,
        payload,
    };
    raw(&frame)
}

pub(super) fn get_frame() -> Vec<u8> {
    let frame = Frame {
        group: 0x08,
        code: 0x11,
        payload: Vec::new(),
    };
    raw(&frame)
}

pub(super) const NC: u8 = 0x08;
pub(super) const TRANSPARENCY: u8 = 0x80;
pub(super) const OFF: u8 = 0x20;

pub(super) struct Rig {
    session: Session,
    device: mpsc::Sender<Vec<u8>>,
    wire: mpsc::Receiver<Vec<u8>>,
    state: watch::Receiver<DeviceSnapshot>,
}

/// A session past its init: the first battery arrived, its GET went out and the answer
/// (noise cancelling, toggles `e8`) was read.
pub(super) async fn rig() -> Rig {
    let (device, rx) = mpsc::channel(16);
    let (tx, wire) = mpsc::channel(16);
    let start = Instant::now();
    let clock = Clock::from_source(Arc::new(move || {
        Timestamp::from_millis(i64::try_from(start.elapsed().as_millis()).unwrap())
    }));
    let seed = gfps_snapshot(DeviceId::from_bytes(ID), Some("Trail Buds".to_owned()));
    let (state_tx, state) = watch::channel(seed);
    let (_commands, command_rx) = mpsc::channel(COMMAND_CAPACITY);
    let mut session = Session::new(Link { rx, tx }, clock, state_tx, command_rx);
    session.start();
    let mut rig = Rig {
        session,
        device,
        wire,
        state,
    };
    // a single-battery headphone message, then the answer to the GET it releases
    let battery = raw(&Frame {
        group: 0x03,
        code: 0x03,
        payload: vec![0x52],
    });
    rig.session.receive(Some(battery)).await.unwrap();
    assert_eq!(rig.wire.try_recv().unwrap(), get_frame());
    rig.session.receive(Some(notify(0xe8, NC))).await.unwrap();
    rig
}

impl Rig {
    pub(super) async fn set(
        &mut self,
        target: AncState,
    ) -> oneshot::Receiver<Result<WriteOutcome, ApiError>> {
        let (tx, rx) = oneshot::channel();
        self.session
            .command(SessionCommand::Set(noise(target), tx))
            .await
            .unwrap();
        rx
    }

    pub(super) async fn receive(&mut self, bytes: Vec<u8>) {
        self.session.receive(Some(bytes)).await.unwrap();
        self.session.release_held().await.unwrap();
    }

    /// Time passes and the session's own timer handles what ran out.
    pub(super) async fn wait(&mut self, ms: u64) {
        advance(Duration::from_millis(ms)).await;
        self.session.timer();
        self.session.release_held().await.unwrap();
    }

    pub(super) fn sent(&mut self) -> Option<Vec<u8>> {
        self.wire.try_recv().ok()
    }

    pub(super) fn snapshot(&self) -> DeviceSnapshot {
        self.state.borrow().clone()
    }

    pub(super) fn noise_control(&self) -> Reading<WriteState<AncState>> {
        self.state
            .borrow()
            .gfps
            .as_ref()
            .unwrap()
            .noise_control
            .clone()
    }
}

/// The outcome if the write is already settled; never waits (a test that never settles fails
/// at once instead of hanging to the nextest kill).
pub(super) fn settled(
    mut rx: oneshot::Receiver<Result<WriteOutcome, ApiError>>,
) -> Option<Result<WriteOutcome, ApiError>> {
    rx.try_recv().ok()
}

// audit F1 / parked Minor 4: the refresh GET went out before the SET and its answer is the
// first `08 13`. The write waits for it, so that answer cannot settle the write.
#[tokio::test(start_paused = true)]
async fn refresh_get_reply_before_the_set_does_not_settle_the_write() {
    let mut r = rig().await;
    r.session.refresh().await.unwrap();
    assert_eq!(r.sent(), Some(get_frame()));
    let mut write = r.set(AncState::Transparency).await;
    // held: the SET is not on the wire yet and nothing is marked pending
    assert_eq!(r.sent(), None);
    assert!(matches!(
        r.noise_control().value(),
        Some(WriteState::Confirmed(AncState::NoiseCancelling))
    ));
    // the GET's answer (still noise cancelling) arrives: only now does the SET go out
    r.receive(notify(0xe8, NC)).await;
    assert_eq!(r.sent(), Some(set_frame(0xe8, TRANSPARENCY)));
    assert!(
        write.try_recv().is_err(),
        "the GET's answer settled the write"
    );
    r.receive(notify(0xe8, TRANSPARENCY)).await;
    assert_eq!(write.await.unwrap(), Ok(WriteOutcome::Confirmed));
}

// audit F1: a GET whose 5 s ran out is answered late; that answer is not the write's
#[tokio::test(start_paused = true)]
async fn late_reply_to_an_expired_get_does_not_settle_the_write() {
    let mut r = rig().await;
    r.session.refresh().await.unwrap();
    assert_eq!(r.sent(), Some(get_frame()));
    r.wait(5_001).await;
    let mut write = r.set(AncState::Transparency).await;
    assert_eq!(r.sent(), Some(set_frame(0xe8, TRANSPARENCY)));
    // the late answer to the GET, still the old state
    r.receive(notify(0xe8, NC)).await;
    assert!(
        write.try_recv().is_err(),
        "the late GET answer settled the write"
    );
    // and it did not turn the pending write into something else
    assert!(matches!(
        r.noise_control().value(),
        Some(WriteState::Pending {
            requested: AncState::Transparency,
            last_confirmed: AncState::NoiseCancelling,
            ..
        })
    ));
    r.receive(notify(0xe8, TRANSPARENCY)).await;
    assert_eq!(write.await.unwrap(), Ok(WriteOutcome::Confirmed));
}

// audit F1: the reply to an earlier write that ran out is not the next write's confirmation
#[tokio::test(start_paused = true)]
async fn late_reply_to_an_earlier_write_does_not_settle_the_next_write() {
    let mut r = rig().await;
    let first = r.set(AncState::Transparency).await;
    assert_eq!(r.sent(), Some(set_frame(0xe8, TRANSPARENCY)));
    r.wait(5_001).await;
    assert_eq!(first.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    let mut second = r.set(AncState::Off).await;
    assert_eq!(r.sent(), Some(set_frame(0xe8, OFF)));
    // the first write's reply arrives now: it reports transparency, not what the second asked
    r.receive(notify(0xe8, TRANSPARENCY)).await;
    assert!(
        second.try_recv().is_err(),
        "the earlier write's reply settled this one"
    );
    r.receive(notify(0xe8, OFF)).await;
    assert_eq!(second.await.unwrap(), Ok(WriteOutcome::Confirmed));
}

// audit R / rule 4: an `08 13` already received (still in `rx`) that changes the toggles is
// handled before the SET is built, so the SET carries the new toggles and nothing reverts them
#[tokio::test(start_paused = true)]
async fn notification_in_rx_before_the_write_is_in_the_set() {
    let mut r = rig().await;
    r.device.send(notify(0xc8, NC)).await.unwrap();
    let write = r.set(AncState::Transparency).await;
    assert_eq!(r.sent(), Some(set_frame(0xc8, TRANSPARENCY)));
    r.receive(notify(0xc8, TRANSPARENCY)).await;
    assert_eq!(write.await.unwrap(), Ok(WriteOutcome::Confirmed));
}

// a GET is never sent after the SET while it is pending (its answer would settle the write)
#[tokio::test(start_paused = true)]
async fn refresh_is_skipped_while_a_write_is_pending() {
    let mut r = rig().await;
    let _write = r.set(AncState::Transparency).await;
    assert_eq!(r.sent(), Some(set_frame(0xe8, TRANSPARENCY)));
    r.session.refresh().await.unwrap();
    assert_eq!(r.sent(), None, "a GET went out after the SET");
}

// a held write is refused when the link ends, never dropped silently
#[tokio::test(start_paused = true)]
async fn held_write_is_refused_when_the_link_ends() {
    let mut r = rig().await;
    r.session.refresh().await.unwrap();
    let held = r.set(AncState::Transparency).await;
    let second = r.set(AncState::Off).await;
    assert_eq!(second.await.unwrap(), Err(ApiError::WritePending));
    r.session.finish(Stop::LinkLost);
    assert_eq!(held.await.unwrap(), Err(ApiError::NotConnected));
}

// review I1: one refresh GET is never answered. Write 1 pays that debt with its own reply and
// ends NotConfirmed (one spurious NotConfirmed). Amendment 3b (changed from the Amendment 1 pin
// "then normal"): write 1's own reply may still be on its way and no debt records it, so a ghost
// lives until its natural forget time and a write inside it is NotConfirmed; once it lapses
// writes are normal again and nothing is owed.
#[tokio::test(start_paused = true)]
async fn dropped_reply_costs_one_write_then_heals() {
    let mut r = rig().await;
    r.session.refresh().await.unwrap();
    assert_eq!(r.sent(), Some(get_frame()));
    r.wait(5_001).await; // the GET is never answered
    let w1 = r.set(AncState::Transparency).await;
    assert_eq!(r.sent(), Some(set_frame(0xe8, TRANSPARENCY)));
    r.receive(notify(0xe8, TRANSPARENCY)).await;
    r.wait(5_001).await;
    assert_eq!(w1.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    assert_eq!(r.session.owed.len(), 0);
    // inside the ghost: even a reply that matches is not a confirmation
    let mut inside = r.set(AncState::Off).await;
    assert_eq!(r.sent(), Some(set_frame(0xe8, OFF)));
    r.receive(notify(0xe8, OFF)).await;
    assert!(
        inside.try_recv().is_err(),
        "a frame inside a ghost decided a write"
    );
    r.wait(5_001).await;
    assert_eq!(inside.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    // after the ghost and the short ghost that quarantined write left have lapsed
    advance(Duration::from_secs(31)).await;
    for (target, bit) in [(AncState::Off, OFF), (AncState::Transparency, TRANSPARENCY)] {
        let w = r.set(target).await;
        assert_eq!(r.sent(), Some(set_frame(0xe8, bit)));
        r.receive(notify(0xe8, bit)).await;
        assert_eq!(settled(w), Some(Ok(WriteOutcome::Confirmed)));
        assert_eq!(r.session.owed.len(), 0);
    }
}

// review I1: a SET the device ignores (no reply) leaves one reply owed; the next write ends
// NotConfirmed on its own reply. Amendment 3b (changed from the Amendment 1 pin "the one after is
// normal"): that write's own reply was not the one owed, so it may still be coming; a ghost
// lives until its natural forget time and the write after it is NotConfirmed too, then normal.
#[tokio::test(start_paused = true)]
async fn ignored_set_costs_one_write_then_heals() {
    let mut r = rig().await;
    let w1 = r.set(AncState::Transparency).await;
    assert_eq!(r.sent(), Some(set_frame(0xe8, TRANSPARENCY)));
    r.wait(5_001).await;
    assert_eq!(w1.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    assert_eq!(r.session.owed.len(), 1);
    let w2 = r.set(AncState::Off).await;
    assert_eq!(r.sent(), Some(set_frame(0xe8, OFF)));
    r.receive(notify(0xe8, OFF)).await;
    r.wait(5_001).await;
    assert_eq!(w2.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    assert_eq!(r.session.owed.len(), 0);
    // inside the ghost
    let mut w3 = r.set(AncState::Transparency).await;
    assert_eq!(r.sent(), Some(set_frame(0xe8, TRANSPARENCY)));
    r.receive(notify(0xe8, TRANSPARENCY)).await;
    assert!(w3.try_recv().is_err());
    r.wait(5_001).await;
    assert_eq!(w3.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    // after the ghost and the short ghost w3 left have lapsed
    advance(Duration::from_secs(31)).await;
    let w4 = r.set(AncState::Off).await;
    assert_eq!(r.sent(), Some(set_frame(0xe8, OFF)));
    r.receive(notify(0xe8, OFF)).await;
    assert_eq!(settled(w4), Some(Ok(WriteOutcome::Confirmed)));
}

// a held write is released by the GET running out, not only by its answer; the late answer is
// then owed and does not settle the write
#[tokio::test(start_paused = true)]
async fn held_write_is_released_when_the_get_runs_out() {
    let mut r = rig().await;
    r.session.refresh().await.unwrap();
    assert_eq!(r.sent(), Some(get_frame()));
    let mut write = r.set(AncState::Transparency).await;
    assert_eq!(r.sent(), None);
    r.wait(4_000).await;
    assert_eq!(r.sent(), None, "released before the GET ran out");
    r.wait(1_001).await;
    assert_eq!(r.sent(), Some(set_frame(0xe8, TRANSPARENCY)));
    r.receive(notify(0xe8, NC)).await; // the GET's late answer
    assert!(write.try_recv().is_err());
    r.receive(notify(0xe8, TRANSPARENCY)).await;
    assert_eq!(write.await.unwrap(), Ok(WriteOutcome::Confirmed));
}

// review M2: a link found closed while a write waits is a disconnect, not a shutdown
#[tokio::test(start_paused = true)]
async fn closed_link_found_by_the_drain_answers_not_connected() {
    let r = rig().await;
    let Rig {
        mut session,
        device,
        ..
    } = r;
    drop(device);
    let (tx, rx) = oneshot::channel();
    let end = session
        .command(SessionCommand::Set(noise(AncState::Transparency), tx))
        .await;
    assert!(matches!(end, Err(Stop::LinkLost)));
    assert_eq!(rx.await.unwrap(), Err(ApiError::NotConnected));
}

// Amendment 2: a reply owed for 30 s is forgotten (a quiet device), so a later write is decided
// by its own reply
#[tokio::test(start_paused = true)]
async fn owed_reply_is_forgotten_after_thirty_seconds() {
    let mut r = rig().await;
    r.session.refresh().await.unwrap();
    assert_eq!(r.sent(), Some(get_frame()));
    r.wait(5_001).await;
    assert_eq!(r.session.owed.len(), 1);
    advance(Duration::from_secs(31)).await;
    let w = r.set(AncState::Transparency).await;
    assert_eq!(r.sent(), Some(set_frame(0xe8, TRANSPARENCY)));
    r.receive(notify(0xe8, TRANSPARENCY)).await;
    assert_eq!(settled(w), Some(Ok(WriteOutcome::Confirmed)));
    assert_eq!(r.session.owed.len(), 0);
}

// Amendment 2 under polling (renamed from `polling_after_a_dropped_reply_does_not_keep_the_debt_alive`:
// in Fast Pair an answered GET is matched to itself and pays nothing, so polling never reaches
// the Amendment 3 hand-over, which `paying_off_a_debt_hands_its_deadline_to_the_next` pins).
// One reply is dropped (expires at 5 s, forgotten at 35 s); the app polls every 20 s and the
// device answers each GET. The dropped debt is forgotten on its own clock, so a write at ~41 s
// is decided by its own, immediate reply.
#[tokio::test(start_paused = true)]
async fn polling_after_a_dropped_reply_heals_at_the_forget_time() {
    let mut r = rig().await;
    r.session.refresh().await.unwrap(); // dropped: expires at 5 s, forgotten at 35 s
    assert_eq!(r.sent(), Some(get_frame()));
    r.wait(5_001).await;
    assert_eq!(r.session.owed.len(), 1);
    advance(Duration::from_secs(15)).await; // 20 s
    r.session.refresh().await.unwrap();
    assert_eq!(r.sent(), Some(get_frame()));
    r.receive(notify(0xe8, NC)).await; // the open GET's own answer: pays nothing
    assert_eq!(
        r.session.owed.len(),
        1,
        "an answered GET paid the dropped debt"
    );
    advance(Duration::from_secs(20)).await; // 40 s
    r.session.refresh().await.unwrap();
    assert_eq!(r.sent(), Some(get_frame()));
    r.receive(notify(0xe8, NC)).await;
    advance(Duration::from_secs(1)).await; // 41 s: the dropped debt was forgotten at 35 s
    let w = r.set(AncState::Transparency).await;
    assert_eq!(r.sent(), Some(set_frame(0xe8, TRANSPARENCY)));
    r.receive(notify(0xe8, TRANSPARENCY)).await;
    assert_eq!(settled(w), Some(Ok(WriteOutcome::Confirmed)));
}

// the owed list has no cap that drops a debt; at the memory bound nothing is dropped silently:
// a write sent while it is full (or after a debt could not be recorded) is never Confirmed
#[tokio::test(start_paused = true)]
async fn write_sent_with_the_owed_list_full_is_never_confirmed() {
    let mut r = rig().await;
    for _ in 0..crate::session::gfps::MAX_OWED {
        r.session.add_owed();
    }
    assert_eq!(r.session.owed.len(), crate::session::gfps::MAX_OWED);
    r.session.add_owed(); // cannot be recorded
    assert_eq!(r.session.owed.len(), crate::session::gfps::MAX_OWED);
    // the recorded debts are all paid off, the unrecorded one is not tracked
    r.session.owed.clear();
    let w = r.set(AncState::Transparency).await;
    assert_eq!(r.sent(), Some(set_frame(0xe8, TRANSPARENCY)));
    r.receive(notify(0xe8, TRANSPARENCY)).await;
    r.wait(5_001).await;
    assert_eq!(w.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
}

// the old cap of 2 let a third debt push out the oldest, so its reply could decide a write
#[tokio::test(start_paused = true)]
async fn three_owed_replies_are_all_paid_before_a_write_is_decided() {
    let mut r = rig().await;
    for _ in 0..3 {
        r.session.add_owed();
    }
    let mut w = r.set(AncState::Transparency).await;
    assert_eq!(r.sent(), Some(set_frame(0xe8, TRANSPARENCY)));
    for _ in 0..3 {
        r.receive(notify(0xe8, TRANSPARENCY)).await;
        assert!(w.try_recv().is_err());
    }
    r.receive(notify(0xe8, TRANSPARENCY)).await;
    assert_eq!(settled(w), Some(Ok(WriteOutcome::Confirmed)));
}

// Amendment 3: the debt clock does not roll forward. A GET is dropped (owed, forgotten at 35 s),
// a SET at 10 s is ignored (owed, forgotten at 45 s on its own clock). A reply at 22 s pays off the
// first debt; the second now takes the earlier deadline (35 s). With a rolled-forward clock the
// second debt would still be owed until 45 s and a write at 36 s could not be answered at once.
// Amendment 3b (changed from the Amendment 3 pin "a write at 40 s is Confirmed"): the hand-over
// forgot the second debt early, so a ghost lives until its natural time (45 s) and a write
// inside it is NotConfirmed; a write after it has lapsed is Confirmed.
#[tokio::test(start_paused = true)]
async fn paying_off_a_debt_hands_its_deadline_to_the_next() {
    let mut r = rig().await;
    r.session.refresh().await.unwrap();
    assert_eq!(r.sent(), Some(get_frame()));
    r.wait(5_001).await; // dropped GET: owed, deadline ~35 s
    advance(Duration::from_secs(5)).await; // ~10 s
    let w1 = r.set(AncState::Transparency).await;
    assert_eq!(r.sent(), Some(set_frame(0xe8, TRANSPARENCY)));
    r.wait(5_001).await; // ignored SET: NotConfirmed, owed, deadline ~45 s
    assert_eq!(w1.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    assert_eq!(r.session.owed.len(), 2);
    advance(Duration::from_secs(7)).await; // ~22 s
    r.receive(notify(0xe8, NC)).await; // pays off the first debt
    assert_eq!(r.session.owed.len(), 1);
    advance(Duration::from_secs(14)).await; // ~36 s: the handed-over deadline (35 s) passed
    let mut w2 = r.set(AncState::Off).await;
    assert_eq!(r.sent(), Some(set_frame(0xe8, OFF)));
    assert_eq!(
        r.session.owed.len(),
        0,
        "the handed-over deadline did not apply"
    );
    r.receive(notify(0xe8, OFF)).await;
    // inside the ghost (until ~45 s): not a confirmation
    assert!(w2.try_recv().is_err());
    r.wait(5_001).await;
    assert_eq!(settled(w2), Some(Ok(WriteOutcome::NotConfirmed)));
    // after the ghost and the short ghost w2 left (until ~46 s) have lapsed
    advance(Duration::from_secs(31)).await;
    let w3 = r.set(AncState::Off).await;
    assert_eq!(r.sent(), Some(set_frame(0xe8, OFF)));
    r.receive(notify(0xe8, OFF)).await;
    assert_eq!(settled(w3), Some(Ok(WriteOutcome::Confirmed)));
}

// ---- Amendment 3b (ghost quarantine) -------------------------------------------------------
//
// Fast Pair has no request ids: the SET's own `08 13` is its only confirmation. When an owed
// entry is forgotten earlier than its natural time (expiry + 30 s) its reply may still come, so
// a ghost lives until that natural time and no frame confirms a write while one is live.

/// Path 1 (the hand-over). Two GETs expire unanswered: GET1 at 5 s (forgotten at 35 s), GET2 at
/// 11 s (natural forget time 41 s). GET1's late reply at 12 s pays entry 1 and entry 2 inherits
/// 35 s: the list is empty at 36 s while GET2's reply may still come until 41 s. Returns at 36 s.
async fn handover_ghost() -> Rig {
    let mut r = rig().await;
    r.session.refresh().await.unwrap();
    assert_eq!(r.sent(), Some(get_frame()));
    r.wait(5_001).await; // GET1 expired, owed until ~35 s
    advance(Duration::from_millis(999)).await; // ~6 s
    r.session.refresh().await.unwrap();
    assert_eq!(r.sent(), Some(get_frame()));
    r.wait(5_001).await; // GET2 expired at ~11 s, owed until ~41 s
    assert_eq!(r.session.owed.len(), 2);
    advance(Duration::from_millis(999)).await; // ~12 s
    r.receive(notify(0xe8, NC)).await; // GET1's late reply pays entry 1; entry 2 inherits ~35 s
    assert_eq!(r.session.owed.len(), 1);
    advance(Duration::from_secs(24)).await; // ~36 s: the owed list is empty
    r.session.prune_owed();
    assert_eq!(r.session.owed.len(), 0);
    r
}

/// Path 2 (the I1 heal rule). GET1 expires at ~5 s (owed until ~35 s). W1 (Transparency) is sent
/// and GET1's late reply at ~6 s pays off in its window, so W1's timeout at ~10 s adds no debt
/// while W1's own reply may still come until ~40 s. Returns at ~10.1 s, W1 `NotConfirmed`.
async fn i1_ghost() -> Rig {
    let mut r = rig().await;
    r.session.refresh().await.unwrap();
    assert_eq!(r.sent(), Some(get_frame()));
    r.wait(5_001).await; // GET1 expired, owed
    let w1 = r.set(AncState::Transparency).await;
    assert_eq!(r.sent(), Some(set_frame(0xe8, TRANSPARENCY)));
    advance(Duration::from_secs(1)).await;
    r.receive(notify(0xe8, NC)).await; // GET1's late reply: pays off, not W1's
    r.wait(4_001).await; // W1 times out; its own reply may still come
    assert_eq!(settled(w1), Some(Ok(WriteOutcome::NotConfirmed)));
    assert_eq!(
        r.session.owed.len(),
        0,
        "I1: a paid-window timeout adds no debt"
    );
    advance(Duration::from_millis(100)).await;
    r
}

/// Sends `target` as a write, delivers `frames` one second apart and returns the write's outcome
/// after its window closed (never waits unbounded).
async fn write_with_frames(
    r: &mut Rig,
    target: AncState,
    bit: u8,
    frames: &[Vec<u8>],
) -> Option<Result<WriteOutcome, ApiError>> {
    let w = r.set(target).await;
    assert_eq!(r.sent(), Some(set_frame(0xe8, bit)));
    for frame in frames {
        advance(Duration::from_secs(1)).await;
        r.receive(frame.clone()).await;
    }
    r.wait(5_001).await;
    settled(w)
}

// Amendment 3b, G4 via path 1: GET2's late reply (Transparency) arrives while the SET is out;
// the device refused the SET. Inside the ghost it is not a confirmation.
#[tokio::test(start_paused = true)]
async fn g4_handover_late_reply_equal_to_the_target_is_not_confirmation() {
    let mut r = handover_ghost().await;
    let out = write_with_frames(
        &mut r,
        AncState::Transparency,
        TRANSPARENCY,
        &[notify(0xe8, TRANSPARENCY)],
    )
    .await;
    assert_eq!(out, Some(Ok(WriteOutcome::NotConfirmed)));
}

// Amendment 3b, G4 via path 2: W1's late reply equals W2's target (a retry of the same mode) and
// the device refused W2. Inside the ghost it is not a confirmation.
#[tokio::test(start_paused = true)]
async fn g4_i1_late_reply_to_the_earlier_write_is_not_confirmation() {
    let mut r = i1_ghost().await;
    let out = write_with_frames(
        &mut r,
        AncState::Transparency,
        TRANSPARENCY,
        &[notify(0xe8, TRANSPARENCY)],
    )
    .await;
    assert_eq!(out, Some(Ok(WriteOutcome::NotConfirmed)));
}

// Amendment 3b, G5 inside a ghost (both paths): the late reply differs and the device applies
// the SET, but a ghost is live, so the write is NotConfirmed (stricter than Amendment 3a).
#[tokio::test(start_paused = true)]
async fn g5_inside_a_ghost_is_not_confirmed() {
    for name in ["hand-over", "I1"] {
        // built one at a time: both helpers move the paused clock on
        let mut r = if name == "hand-over" {
            handover_ghost().await
        } else {
            i1_ghost().await
        };
        let out = write_with_frames(
            &mut r,
            AncState::Transparency,
            TRANSPARENCY,
            &[notify(0xe8, NC), notify(0xe8, TRANSPARENCY)],
        )
        .await;
        assert_eq!(out, Some(Ok(WriteOutcome::NotConfirmed)), "{name}");
    }
}

// Amendment 3b, G5 after the ghost lapsed (both paths): the reply is the SET's own again.
#[tokio::test(start_paused = true)]
async fn g5_after_the_ghost_lapses_is_confirmed() {
    for name in ["hand-over", "I1"] {
        // built one at a time: both helpers move the paused clock on
        let mut r = if name == "hand-over" {
            handover_ghost().await
        } else {
            i1_ghost().await
        };
        advance(Duration::from_secs(31)).await; // past every natural forget time (41 s, 40 s)
        let w = r.set(AncState::Transparency).await;
        assert_eq!(r.sent(), Some(set_frame(0xe8, TRANSPARENCY)), "{name}");
        r.receive(notify(0xe8, TRANSPARENCY)).await;
        assert_eq!(settled(w), Some(Ok(WriteOutcome::Confirmed)), "{name}");
    }
}

// review m6: a debt that expires between the SET going out and its reply is dropped by the
// pay-off, so the reply is the SET's own (without the prune in `apply_anc` it pays the dead debt)
#[tokio::test(start_paused = true)]
async fn debt_expiring_inside_the_write_window_is_not_paid_by_its_reply() {
    let mut r = rig().await;
    r.session.refresh().await.unwrap();
    assert_eq!(r.sent(), Some(get_frame()));
    r.wait(5_001).await; // owed until ~35 s
    advance(Duration::from_millis(29_800)).await; // ~34.8 s: still owed
    let w = r.set(AncState::Transparency).await;
    assert_eq!(r.sent(), Some(set_frame(0xe8, TRANSPARENCY)));
    assert_eq!(r.session.owed.len(), 1);
    advance(Duration::from_millis(500)).await; // ~35.3 s: the debt is forgotten
    r.receive(notify(0xe8, TRANSPARENCY)).await;
    assert_eq!(settled(w), Some(Ok(WriteOutcome::Confirmed)));
}

// review m6: forgotten debts are dropped before a write is built; a full list of forgotten debts
// does not make the write undecidable (without the prune in `set` it would end NotConfirmed)
#[tokio::test(start_paused = true)]
async fn forgotten_debts_do_not_fill_the_list_for_a_write() {
    let mut r = rig().await;
    for _ in 0..crate::session::gfps::MAX_OWED {
        r.session.add_owed();
    }
    assert_eq!(r.session.owed.len(), crate::session::gfps::MAX_OWED);
    advance(Duration::from_secs(31)).await; // every debt is forgotten
    let w = r.set(AncState::Transparency).await;
    assert_eq!(r.sent(), Some(set_frame(0xe8, TRANSPARENCY)));
    r.receive(notify(0xe8, TRANSPARENCY)).await;
    assert_eq!(settled(w), Some(Ok(WriteOutcome::Confirmed)));
}

// review m5: a debt that could not be recorded blinds writes only until it would have been
// forgotten; after that a write is decided by its own reply again
#[tokio::test(start_paused = true)]
async fn blind_period_ends_when_the_debt_would_have_been_forgotten() {
    let mut r = rig().await;
    for _ in 0..=crate::session::gfps::MAX_OWED {
        r.session.add_owed(); // the last one cannot be recorded
    }
    r.session.owed.clear();
    advance(Duration::from_secs(31)).await;
    let w = r.set(AncState::Transparency).await;
    assert_eq!(r.sent(), Some(set_frame(0xe8, TRANSPARENCY)));
    r.receive(notify(0xe8, TRANSPARENCY)).await;
    assert_eq!(settled(w), Some(Ok(WriteOutcome::Confirmed)));
}

/// A second link over the state the first one left: a new `Session`, started.
fn next_link(r: Rig) -> Rig {
    let state_tx = r.session.state;
    let state = state_tx.subscribe();
    let (device, rx) = mpsc::channel(16);
    let (tx, wire) = mpsc::channel(16);
    let start = Instant::now();
    let clock = Clock::from_source(Arc::new(move || {
        Timestamp::from_millis(i64::try_from(start.elapsed().as_millis()).unwrap())
    }));
    let (_commands, command_rx) = mpsc::channel(COMMAND_CAPACITY);
    let mut session = Session::new(Link { rx, tx }, clock, state_tx, command_rx);
    session.start();
    Rig {
        session,
        device,
        wire,
        state,
    }
}

fn battery_frame(levels: &[u8]) -> Vec<u8> {
    raw(&Frame {
        group: 0x03,
        code: 0x03,
        payload: levels.to_vec(),
    })
}

// review m3 (recurring-defect rule): firmware and model ID of the last link are not shown as
// Stale values for the whole next link; at the link start they are "not read yet" again, and
// they settle to NotReported when init settles without a push
#[tokio::test(start_paused = true)]
async fn firmware_and_model_id_of_the_last_link_do_not_stay_stale() {
    let mut r = rig().await;
    let firmware = raw(&Frame {
        group: 0x03,
        code: 0x09,
        payload: b"1.2.3".to_vec(),
    });
    let model = raw(&Frame {
        group: 0x03,
        code: 0x01,
        payload: vec![0xaa, 0xbb, 0xcc],
    });
    r.receive(firmware).await;
    r.receive(model).await;
    assert!(r.state.borrow().firmware.value().is_some());
    r.session.finish(Stop::LinkLost);
    let mut r = next_link(r);
    let s = r.state.borrow().clone();
    assert_eq!(s.firmware, Reading::Error(ReadError::NotReadYet));
    assert_eq!(
        s.gfps.unwrap().model_id,
        Reading::Error(ReadError::NotReadYet)
    );
    // the first battery releases the GET; its answer settles init without a push
    r.receive(battery_frame(&[0x52])).await;
    assert_eq!(r.sent(), Some(get_frame()));
    r.receive(notify(0xe8, NC)).await;
    let s = r.state.borrow().clone();
    assert_eq!(s.firmware, Reading::Error(ReadError::NotReported));
    assert_eq!(
        s.gfps.unwrap().model_id,
        Reading::Error(ReadError::NotReported)
    );
}

// review m4: a battery level the device did not report (0x7f) is NotReported on the link that
// said so; on the next link it is "not read yet" until that link's message arrives
#[tokio::test(start_paused = true)]
async fn not_reported_battery_is_not_read_yet_on_the_next_link() {
    let mut r = rig().await;
    r.receive(battery_frame(&[0xff])).await;
    assert_eq!(
        r.state.borrow().battery[0].reading,
        Reading::Error(ReadError::NotReported)
    );
    r.session.finish(Stop::LinkLost);
    let r = next_link(r);
    assert_eq!(
        r.state.borrow().battery[0].reading,
        Reading::Error(ReadError::NotReadYet)
    );
}

// Ruling 3b-c: the quarantine blocks deciding only, never accounting. A write that ends
// NotConfirmed because its reply was received and quarantined owes no new debt, so retried
// writes do not keep spawning ghosts. One GET is dropped (owed until ~35 s) and W1 at ~5 s pays
// it, leaving a ghost until ~40 s. Writes every 15 s from 35 s: the one at 35 s is inside the
// ghost (NotConfirmed), the one at 50 s is after it and is Confirmed (the first write after the
// ghost lapses heals, at most ~80 s after a drop).
#[tokio::test(start_paused = true)]
async fn writes_every_fifteen_seconds_heal_once_the_ghost_lapses() {
    let mut r = i1_ghost().await; // ~10.1 s, W1 NotConfirmed, ghost until ~40 s
    advance(Duration::from_millis(24_900)).await; // 35 s
    let mut inside = r.set(AncState::Transparency).await;
    assert_eq!(r.sent(), Some(set_frame(0xe8, TRANSPARENCY)));
    r.receive(notify(0xe8, TRANSPARENCY)).await;
    assert!(
        inside.try_recv().is_err(),
        "a frame inside the ghost decided the write"
    );
    r.wait(5_001).await; // ~40 s
    assert_eq!(settled(inside), Some(Ok(WriteOutcome::NotConfirmed)));
    assert_eq!(r.session.owed.len(), 0, "a quarantined reply left a debt");
    advance(Duration::from_secs(10)).await; // ~50 s: the ghost has lapsed
    let w = r.set(AncState::Off).await;
    assert_eq!(r.sent(), Some(set_frame(0xe8, OFF)));
    r.receive(notify(0xe8, OFF)).await;
    assert_eq!(settled(w), Some(Ok(WriteOutcome::Confirmed)));
}

// Ruling 3b-d: a write whose reply was quarantined owes no debt (3b-c) but leaves a short ghost of
// its own until its window end + 5 s, so its own slightly late reply cannot decide the next write.
// W (Off) goes out at ~36 s inside W1's ghost (until ~40 s); W1's late reply at ~37 s is
// quarantined; W times out at ~41 s. The same-mode retry W2 goes out at ~42 s and the device
// refuses it; W's own reply (Off) arrives at ~45.5 s, 9.5 s after W was sent, inside W2's window.
// Residual (documented): W's own reply later than 10 s after it was sent, behind a late ghost reply.
#[tokio::test(start_paused = true)]
async fn quarantined_write_own_late_reply_does_not_decide_the_retry() {
    let mut r = i1_ghost().await; // ~10.1 s, W1's ghost until ~40 s
    advance(Duration::from_millis(25_900)).await; // ~36 s
    let w = r.set(AncState::Off).await;
    assert_eq!(r.sent(), Some(set_frame(0xe8, OFF)));
    advance(Duration::from_secs(1)).await; // ~37 s
    r.receive(notify(0xe8, TRANSPARENCY)).await; // W1's late reply: quarantined
    r.wait(4_001).await; // ~41 s: W times out, no debt
    assert_eq!(settled(w), Some(Ok(WriteOutcome::NotConfirmed)));
    assert_eq!(r.session.owed.len(), 0);
    advance(Duration::from_millis(900)).await; // ~42 s
    let w2 = r.set(AncState::Off).await;
    assert_eq!(r.sent(), Some(set_frame(0xe8, OFF)));
    advance(Duration::from_millis(3_500)).await; // ~45.5 s
    r.receive(notify(0xe8, OFF)).await; // W's own late reply; the device refused W2
    r.wait(2_000).await; // W2's window closes
    assert_eq!(settled(w2), Some(Ok(WriteOutcome::NotConfirmed)));
}

// Amendment 3b, G4 in its old-value refusal form (both paths): the ghost's late reply equals the
// target, then the device answers the refused SET with the old state. Never Confirmed.
#[tokio::test(start_paused = true)]
async fn g4_old_value_refusal_is_not_confirmed_on_both_paths() {
    for name in ["hand-over", "I1"] {
        // built one at a time: both helpers move the paused clock on
        let mut r = if name == "hand-over" {
            handover_ghost().await
        } else {
            i1_ghost().await
        };
        let out = write_with_frames(
            &mut r,
            AncState::Transparency,
            TRANSPARENCY,
            &[notify(0xe8, TRANSPARENCY), notify(0xe8, NC)],
        )
        .await;
        assert_eq!(out, Some(Ok(WriteOutcome::NotConfirmed)), "{name}");
    }
}

/// Ruling 3b-e: one reply is dropped and W1 leaves a ghost until ~40 s; writes then go out every
/// `cadence_ms` from 35 s, each one answered at once with its own target (the device applied it).
/// Returns the send times (seconds after the drop) and outcomes of the first `count` writes.
async fn writes_at_a_cadence(cadence_ms: u64, count: usize) -> Vec<(u64, WriteOutcome)> {
    let mut r = i1_ghost().await; // ~10.1 s
    advance(Duration::from_millis(24_900)).await; // 35 s
    let mut out = Vec::new();
    let mut at_ms: u64 = 35_000;
    for i in 0..count {
        let (target, bit) = if i % 2 == 0 {
            (AncState::Transparency, TRANSPARENCY)
        } else {
            (AncState::Off, OFF)
        };
        let w = r.set(target).await;
        assert_eq!(r.sent(), Some(set_frame(0xe8, bit)), "write {i}");
        r.receive(notify(0xe8, bit)).await;
        r.wait(5_001).await; // the window closes if the reply was quarantined
        out.push((
            at_ms / 1000,
            settled(w).expect("settled").expect("no error"),
        ));
        advance(Duration::from_millis(cadence_ms.saturating_sub(5_001))).await;
        at_ms = at_ms.saturating_add(cadence_ms);
    }
    out
}

// Ruling 3b-e: short ghosts never chain. Writes every 8 s (and every 6 s) from 35 s, each applied
// by the device: NotConfirmed while a ghost is live, and a Confirmed within ~85 s of the drop.
// Without 3b-e each quarantined write left a short ghost that covered the next write, for ever.
#[tokio::test(start_paused = true)]
async fn writes_every_eight_seconds_heal_within_eighty_five_seconds() {
    let out = writes_at_a_cadence(8_000, 7).await;
    assert_eq!(out[0].1, WriteOutcome::NotConfirmed, "{out:?}");
    let first = out
        .iter()
        .find(|(_, o)| *o == WriteOutcome::Confirmed)
        .unwrap_or_else(|| panic!("never confirmed: {out:?}"));
    assert!(first.0 <= 85, "first Confirmed at {} s: {out:?}", first.0);
}

#[tokio::test(start_paused = true)]
async fn writes_every_six_seconds_heal_within_eighty_five_seconds() {
    let out = writes_at_a_cadence(6_000, 9).await;
    assert_eq!(out[0].1, WriteOutcome::NotConfirmed, "{out:?}");
    let first = out
        .iter()
        .find(|(_, o)| *o == WriteOutcome::Confirmed)
        .unwrap_or_else(|| panic!("never confirmed: {out:?}"));
    assert!(first.0 <= 85, "first Confirmed at {} s: {out:?}", first.0);
}
