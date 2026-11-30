//! A write never starts while a read of the same setting is unanswered, and the frames already
//! waiting are handled before a write is built (the cross-brand rulings of fix round 1).
//!
//! The risk: the user changes one earbud's gesture in the maker's app, the device pushes 0x1680, and
//! a touch write for the other earbud rewrites the whole entry list from the entries read before.
//! That would put the old setting back on the device and report success.
//!
//! Frames are laid out per the upstream parsers and setters (`cambridgeBudsSocket.js` :100-265,
//! :304-309; commands in `cambridgeBudsConfig.js` :23-81), c7d169b, with lengths counted by hand.
//! The gesture entries are those of the init fixture: the double tap (gesture 05) is `80 82 40 83`,
//! the left earbud's Next and the right earbud's Previous (`touch.rs` encoding, config :146-167).

use dc_core::WriteState;
use dc_protocol::cambridge::values::{Gesture, NoiseControl, Side, TouchAction};
use dc_transport::{Dir, Link};

use super::*;
use crate::cambridge_snapshot::{CambridgeReadings, CambridgeSetting};

fn c(s: &DeviceSnapshot) -> &CambridgeReadings {
    s.cambridge.as_ref().unwrap()
}

fn right_double(s: &DeviceSnapshot) -> Option<TouchAction> {
    c(s).touch
        .iter()
        .find(|t| t.side == Side::Right && t.gesture == Gesture::Double)
        .and_then(|t| t.action.value().map(|w| *w.shown()))
}

const LEFT_VOLUME_UP: CambridgeSetting = CambridgeSetting::Touch {
    side: Side::Left,
    gesture: Gesture::Double,
    action: TouchAction::VolumeUp,
};

// derived-upstream: the 0x1680 notification [gesture] (cambridgeBudsSocket.js :143-265 reads
// gestures, config QcNtf) for the double tap (05), the GET 0x1604 [05 00], and the reply 0x1704
// [05, entries] with the right earbud now on Next (0x4082 = right, context 1, id 2; config
// :146-167); then the SET 0x1605 with the other side's entries first (`applyTouchAction`, config
// :190-195), c7d169b; hand-built.
#[tokio::test(start_paused = true)]
async fn touch_write_is_refused_while_the_gesture_is_being_reread() {
    let text = init_then(
        "3000 in ff 04 00 01 00 1d 16 80 05\n\
         3000 out ff 04 00 02 00 1d 16 04 05 00\n\
         3500 in ff 04 00 05 00 1d 17 04 05 80 82 40 82\n\
         3600 out ff 04 00 06 00 1d 16 05 05 00 40 82 80 10\n\
         3700 out ff 04 00 02 00 1d 16 04 05 00\n\
         3720 in ff 04 00 05 00 1d 17 04 05 40 82 80 10\n",
    );
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.at(3_100).await;
    // the re-read is out and unanswered: the entries held are the ones read before the change
    let refused = h.set(LEFT_VOLUME_UP).await;
    assert!(matches!(
        refused.await.unwrap(),
        Err(ApiError::WritePending)
    ));
    let s = h
        .until("the re-read", |s| {
            right_double(s) == Some(TouchAction::Next)
        })
        .await;
    assert_eq!(right_double(&s), Some(TouchAction::Next));
    // built on the entries read after the change, the right earbud keeps its new action
    let outcome = h.set(LEFT_VOLUME_UP).await;
    assert_eq!(outcome.await.unwrap(), Ok(WriteOutcome::Confirmed));
    let s = h.snapshot();
    assert_eq!(right_double(&s), Some(TouchAction::Next));
    h.at(9_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-upstream: the read requests of the init (postConnectInitialization :37-63), re-sent by a
// refresh; the init fixture's GET frames, c7d169b. The noise control GET is in flight at 5000 ms
// (the 11th read, one frame per 100 ms from 3100 ms) and gets no reply.
#[tokio::test(start_paused = true)]
async fn write_is_refused_while_a_refresh_read_of_it_is_unanswered() {
    let mut tail = String::new();
    for (i, line) in INIT.lines().filter(|l| l.contains(" out ")).enumerate() {
        let Some((time, rest)) = line.split_once(' ') else {
            continue;
        };
        if time.parse::<u32>().is_ok_and(|t| t >= 1_100) {
            let _ = writeln!(tail, "{} {rest}", 3_100 + 100 * i);
        }
    }
    let text = init_then(&tail);
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.at(3_100).await;
    h.refresh().await;
    h.at(5_000).await;
    let refused = h
        .set(CambridgeSetting::NoiseControl(NoiseControl::Anc))
        .await;
    assert!(matches!(
        refused.await.unwrap(),
        Err(ApiError::WritePending)
    ));
    // nothing but the refresh reads went out, and the reading is not pending
    assert!(!matches!(
        c(&h.snapshot()).noise_control.value(),
        Some(WriteState::Pending { .. })
    ));
    h.at(8_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

/// A session on a hand-built link, brought through the init exchange of [`INIT`].
struct Hand {
    to_session: mpsc::Sender<Vec<u8>>,
    from_session: mpsc::Receiver<Vec<u8>>,
    state: watch::Receiver<DeviceSnapshot>,
    commands: mpsc::Sender<SessionCommand>,
    _task: JoinHandle<SessionEnd>,
}

async fn hand_session() -> Hand {
    let (to_session, rx) = mpsc::channel(8);
    let (tx, mut from_session) = mpsc::channel(64);
    let start = Instant::now();
    let (state_tx, mut state) = watch::channel(seed());
    let (commands, command_rx) = mpsc::channel(COMMAND_CAPACITY);
    let task = tokio::spawn(run_cambridge(
        Link { rx, tx },
        a100(),
        clock_from(start),
        state_tx,
        command_rx,
    ));
    for line in parse(INIT).unwrap().lines {
        match line.dir {
            Dir::Out => assert_eq!(from_session.recv().await.unwrap(), line.bytes),
            Dir::In => to_session.send(line.bytes).await.unwrap(),
        }
    }
    state
        .wait_for(|s| c(s).ldac.value().is_some())
        .await
        .unwrap();
    Hand {
        to_session,
        from_session,
        state,
        commands,
        _task: task,
    }
}

fn hex_bytes(text: &str) -> Vec<u8> {
    text.split_whitespace()
        .map(|b| u8::from_str_radix(b, 16).unwrap())
        .collect()
}

// derived-upstream: as above. The notification and the write command are queued for the session
// in the same tick, so `select!` may see the write first; whatever it sees, the notification must
// be handled before the write is built. Repeated because `select!` picks at random.
#[tokio::test(start_paused = true)]
async fn waiting_frames_are_handled_before_a_write_is_built() {
    for round in 0..16 {
        let mut h = hand_session().await;
        h.to_session
            .send(hex_bytes("ff 04 00 01 00 1d 16 80 05"))
            .await
            .unwrap();
        let (tx, refused) = oneshot::channel();
        h.commands
            .send(SessionCommand::Set(Setting::Cambridge(LEFT_VOLUME_UP), tx))
            .await
            .unwrap();
        // the first frame out is the re-read, never the write built on the old entries
        assert_eq!(
            h.from_session.recv().await.unwrap(),
            hex_bytes("ff 04 00 02 00 1d 16 04 05 00"),
            "round {round}"
        );
        assert!(
            matches!(refused.await.unwrap(), Err(ApiError::WritePending)),
            "round {round}"
        );
        h.to_session
            .send(hex_bytes("ff 04 00 05 00 1d 17 04 05 80 82 40 82"))
            .await
            .unwrap();
        h.state
            .wait_for(|s| right_double(s) == Some(TouchAction::Next))
            .await
            .unwrap();
        let (tx, _outcome) = oneshot::channel();
        h.commands
            .send(SessionCommand::Set(Setting::Cambridge(LEFT_VOLUME_UP), tx))
            .await
            .unwrap();
        assert_eq!(
            h.from_session.recv().await.unwrap(),
            hex_bytes("ff 04 00 06 00 1d 16 05 05 00 40 82 80 10"),
            "round {round}"
        );
    }
}

// derived-upstream: the 0x0A82 notification (EQ bands changed) makes upstream read the bands again
// (cambridgeBudsSocket.js, QcNtf in config :44-47), so a frame has just left and the next may not
// leave for 100 ms (TX_INTERVAL_MS :15); the 0x1680 gesture notification and the SET/GET of
// `touch_write_is_refused_while_the_gesture_is_being_reread`, c7d169b. A touch write asked for in
// that gap is built when its SET can leave, from what was received up to then: the notification
// that arrives in the gap makes it refuse, and the re-read goes out instead of the SET.
#[tokio::test(start_paused = true)]
async fn a_notification_in_the_send_gap_stops_the_write_before_its_set_leaves() {
    for round in 0..16 {
        let mut h = hand_session().await;
        h.to_session
            .send(hex_bytes("ff 04 00 00 00 1d 0a 82"))
            .await
            .unwrap();
        assert_eq!(
            h.from_session.recv().await.unwrap(),
            hex_bytes("ff 04 00 02 00 1d 0a 05 00 06"),
            "round {round}"
        );
        // inside the 100 ms gap after that frame
        let (tx, refused) = oneshot::channel();
        h.commands
            .send(SessionCommand::Set(Setting::Cambridge(LEFT_VOLUME_UP), tx))
            .await
            .unwrap();
        // the session takes the command, and waits out the gap
        tokio::task::yield_now().await;
        h.to_session
            .send(hex_bytes("ff 04 00 01 00 1d 16 80 05"))
            .await
            .unwrap();
        assert_eq!(
            h.from_session.recv().await.unwrap(),
            hex_bytes("ff 04 00 02 00 1d 16 04 05 00"),
            "round {round}"
        );
        assert!(
            matches!(refused.await.unwrap(), Err(ApiError::WritePending)),
            "round {round}"
        );
    }
}

// derived-upstream: the noise control SET 0x000e / GET 0x000d and reply 0x010d (config :60-96,
// handlers :143-265), c7d169b; plan call 7 (a GET not answered within 5 s fails). The first write's
// GET gets no reply and times out; the user asks for the same mode again; the first GET's reply
// (Anc) arrives while the second GET is out. It answered the old GET: the second write is
// confirmed only by its own reply (Transparency here), so it is not confirmed.
#[tokio::test(start_paused = true)]
async fn a_late_reply_to_an_expired_get_does_not_settle_a_later_write() {
    let text = init_then(
        "3100 out ff 04 00 01 0b 9e 00 0e 01\n\
         3200 out ff 04 00 00 0b 9e 00 0d\n\
         8300 out ff 04 00 01 0b 9e 00 0e 01\n\
         8400 out ff 04 00 00 0b 9e 00 0d\n\
         8450 in ff 04 00 01 0b 9e 01 0d 01\n\
         8500 in ff 04 00 01 0b 9e 01 0d 02\n",
    );
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.at(3_100).await;
    let first = h
        .set(CambridgeSetting::NoiseControl(NoiseControl::Anc))
        .await;
    assert_eq!(first.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(8_250).await;
    let second = h
        .set(CambridgeSetting::NoiseControl(NoiseControl::Anc))
        .await;
    assert_eq!(second.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    assert_eq!(
        c(&h.snapshot()).noise_control.value().map(|w| *w.shown()),
        Some(NoiseControl::Transparency)
    );
    h.at(12_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}
