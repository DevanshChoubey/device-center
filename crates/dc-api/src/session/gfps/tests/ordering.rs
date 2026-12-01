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

fn noise(state: AncState) -> Setting {
    Setting::Gfps(GfpsSetting::NoiseControl(state))
}

/// `08 13` with version 1, toggles `toggles`, settable `e8` and the state bit `bit`.
fn notify(toggles: u8, bit: u8) -> Vec<u8> {
    let frame = Frame {
        group: 0x08,
        code: 0x13,
        payload: vec![0x01, toggles, 0xe8, bit],
    };
    encode(&frame).unwrap()
}

/// The `08 12` SET the session echoes: toggles from the last `08 13`, the target bit.
fn set_frame(toggles: u8, bit: u8) -> Vec<u8> {
    let frame = Frame {
        group: 0x08,
        code: 0x12,
        payload: vec![0x01, toggles, 0xe8, bit],
    };
    encode(&frame).unwrap()
}

fn get_frame() -> Vec<u8> {
    let frame = Frame {
        group: 0x08,
        code: 0x11,
        payload: Vec::new(),
    };
    encode(&frame).unwrap()
}

const NC: u8 = 0x08;
const TRANSPARENCY: u8 = 0x80;
const OFF: u8 = 0x20;

struct Rig {
    session: Session,
    device: mpsc::Sender<Vec<u8>>,
    wire: mpsc::Receiver<Vec<u8>>,
    state: watch::Receiver<DeviceSnapshot>,
}

/// A session past its init: the first battery arrived, its GET went out and the answer
/// (noise cancelling, toggles `e8`) was read.
async fn rig() -> Rig {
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
    let battery = encode(&Frame {
        group: 0x03,
        code: 0x03,
        payload: vec![0x52],
    })
    .unwrap();
    rig.session.receive(Some(battery)).await.unwrap();
    assert_eq!(rig.wire.try_recv().unwrap(), get_frame());
    rig.session.receive(Some(notify(0xe8, NC))).await.unwrap();
    rig
}

impl Rig {
    async fn set(&mut self, target: AncState) -> oneshot::Receiver<Result<WriteOutcome, ApiError>> {
        let (tx, rx) = oneshot::channel();
        self.session
            .command(SessionCommand::Set(noise(target), tx))
            .await
            .unwrap();
        rx
    }

    async fn receive(&mut self, bytes: Vec<u8>) {
        self.session.receive(Some(bytes)).await.unwrap();
        self.session.release_held().await.unwrap();
    }

    /// Time passes and the session's own timer handles what ran out.
    async fn wait(&mut self, ms: u64) {
        advance(Duration::from_millis(ms)).await;
        self.session.timer();
        self.session.release_held().await.unwrap();
    }

    fn sent(&mut self) -> Option<Vec<u8>> {
        self.wire.try_recv().ok()
    }

    fn noise_control(&self) -> Reading<WriteState<AncState>> {
        self.state
            .borrow()
            .gfps
            .as_ref()
            .unwrap()
            .noise_control
            .clone()
    }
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
// ends NotConfirmed (one spurious NotConfirmed); writes 2 and 3 are then normal, and nothing is
// owed any more. Amendment 2026-12-01: owed replies heal, they never lock the link.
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
    for (target, bit) in [(AncState::Off, OFF), (AncState::Transparency, TRANSPARENCY)] {
        let w = r.set(target).await;
        assert_eq!(r.sent(), Some(set_frame(0xe8, bit)));
        r.receive(notify(0xe8, bit)).await;
        assert_eq!(w.await.unwrap(), Ok(WriteOutcome::Confirmed));
        assert_eq!(r.session.owed.len(), 0);
    }
}

// review I1: a SET the device ignores (no reply) leaves one reply owed; the next write ends
// NotConfirmed on its own reply, and the one after is normal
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
    let w3 = r.set(AncState::Transparency).await;
    assert_eq!(r.sent(), Some(set_frame(0xe8, TRANSPARENCY)));
    r.receive(notify(0xe8, TRANSPARENCY)).await;
    assert_eq!(w3.await.unwrap(), Ok(WriteOutcome::Confirmed));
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
    assert_eq!(w.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(r.session.owed.len(), 0);
}

// Amendment 3: one reply is dropped, then the app polls every 20 s. Pay-off stays FIFO and the
// debt clock does not roll forward: the dropped request's 30 s deadline passes on to the entry
// that follows, so a write at about 40 s is decided by its own, immediate reply
#[tokio::test(start_paused = true)]
async fn polling_after_a_dropped_reply_does_not_keep_the_debt_alive() {
    let mut r = rig().await;
    r.session.refresh().await.unwrap(); // dropped: expires at 5 s, forgotten at 35 s
    assert_eq!(r.sent(), Some(get_frame()));
    r.wait(5_001).await;
    // every 20 s a refresh; the device answers each one, the first answer paying off the dropped one
    advance(Duration::from_secs(15)).await;
    r.session.refresh().await.unwrap();
    assert_eq!(r.sent(), Some(get_frame()));
    r.receive(notify(0xe8, NC)).await; // pays off the owed entry (the GET above stays open)
    r.wait(5_001).await; // the open GET expires unanswered: a new debt, deadline 30 s later
    advance(Duration::from_secs(10)).await;
    r.session.refresh().await.unwrap();
    assert_eq!(r.sent(), Some(get_frame()));
    r.receive(notify(0xe8, NC)).await; // pays off the second debt: the clock must not roll on
    // ~40 s since the first drop: the next write is decided by its own reply
    advance(Duration::from_secs(5)).await;
    let w = r.set(AncState::Transparency).await;
    assert_eq!(r.sent(), Some(set_frame(0xe8, TRANSPARENCY)));
    r.receive(notify(0xe8, TRANSPARENCY)).await;
    assert_eq!(w.await.unwrap(), Ok(WriteOutcome::Confirmed));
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
    assert_eq!(w.await.unwrap(), Ok(WriteOutcome::Confirmed));
}

// Amendment 3: the debt clock does not roll forward. A GET is dropped (owed, forgotten at 35 s),
// a SET at 10 s is ignored (owed, forgotten at 45 s on its own clock). A reply at 22 s pays off the
// first debt; the second now takes the earlier deadline (35 s). A write at 40 s answered at once
// is Confirmed; with a rolled-forward clock the second debt would still be owed until 45 s.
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
    advance(Duration::from_secs(18)).await; // ~40 s
    let w2 = r.set(AncState::Off).await;
    assert_eq!(r.sent(), Some(set_frame(0xe8, OFF)));
    r.receive(notify(0xe8, OFF)).await;
    assert_eq!(w2.await.unwrap(), Ok(WriteOutcome::Confirmed));
}
