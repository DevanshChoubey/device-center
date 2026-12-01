//! A touch write never starts while a read of its gesture is unanswered, a write not built from
//! readings may start while a read is out, and the frames already waiting are handled before a
//! write is built (the cross-brand rulings of fix rounds 1 to 3).
//!
//! The risk: the user changes one earbud's gesture in the maker's app, the device pushes 0x1680, and
//! a touch write for the other earbud rewrites the whole entry list from the entries read before.
//! That would put the old setting back on the device and report success.
//!
//! Frames are laid out per the upstream parsers and setters (`cambridgeBudsSocket.js` :100-265,
//! :304-309; commands in `cambridgeBudsConfig.js` :23-81), c7d169b, with lengths counted by hand.
//! The gesture entries are those of the init fixture: the double tap (gesture 05) is `80 82 40 83`,
//! the left earbud's Next and the right earbud's Previous (`touch.rs` encoding, config :146-167).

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

/// The out lines of a refresh: the init's 17 GETs, one frame per 100 ms from 3100 ms, and the
/// time after the last one.
fn refresh_outs() -> (String, usize) {
    let mut tail = String::new();
    let mut i = 0;
    for line in INIT.lines().filter(|l| l.contains(" out ")) {
        let Some((time, rest)) = line.split_once(' ') else {
            continue;
        };
        if time.parse::<u32>().is_ok_and(|t| t >= 1_100) {
            let _ = writeln!(
                tail,
                "{} {rest}",
                3_100_usize.saturating_add(100_usize.saturating_mul(i))
            );
            i = i.saturating_add(1);
        }
    }
    (
        tail,
        3_100_usize.saturating_add(100_usize.saturating_mul(i)),
    )
}

// derived-upstream: the read requests of the init (postConnectInitialization :37-63), re-sent by a
// refresh; the init fixture's GET frames; noise control SET 0x000e, GET 0x000d, reply 0x010d (config
// :60-96), c7d169b. The noise control GET of the refresh is out and unanswered when the write is
// asked for at 5000 ms. A noise control write is built from the value asked for alone, so the owed
// reply does not refuse it (exec brief, Amendment 2): the SET goes out, the owed reply (the old
// mode) is paid off first, and the write is decided by the reply after it.
#[tokio::test(start_paused = true)]
async fn a_write_not_built_from_readings_is_sent_while_a_read_is_out() {
    let (mut tail, at) = refresh_outs();
    let _ = write!(
        tail,
        "{at} out ff 04 00 01 0b 9e 00 0e 01\n\
         {} out ff 04 00 00 0b 9e 00 0d\n\
         {} in ff 04 00 01 0b 9e 01 0d 02\n\
         {} in ff 04 00 01 0b 9e 01 0d 01\n",
        at + 100,
        at + 150,
        at + 200,
    );
    let text = init_then(&tail);
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.at(3_100).await;
    h.refresh().await;
    h.at(5_000).await;
    let outcome = h
        .set(CambridgeSetting::NoiseControl(NoiseControl::Anc))
        .await;
    assert_eq!(outcome.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(
        c(&h.snapshot()).noise_control.value().map(|w| *w.shown()),
        Some(NoiseControl::Anc)
    );
    h.at(9_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-upstream: as `a_write_not_built_from_readings_is_sent_while_a_read_is_out` (refresh GETs,
// noise control SET 0x000e, GET 0x000d, reply 0x010d; config :60-96), c7d169b; from the re-review of
// fix round 3 (m-1). The refresh's noise control GET is out when the write is asked for, and its
// reply is lost. The device answers the write's GET with Anc (01): that reply is paid to the read
// (oldest first), so it does not confirm the write, but it is what the device reported (exec brief,
// Amendment 2 (a)): the reading keeps it as the last confirmed value, not the older Transparency.
#[tokio::test(start_paused = true)]
async fn a_reply_paid_to_a_read_updates_the_reading_while_a_write_is_pending() {
    let (mut tail, at) = refresh_outs();
    let _ = write!(
        tail,
        "{at} out ff 04 00 01 0b 9e 00 0e 01\n\
         {} out ff 04 00 00 0b 9e 00 0d\n\
         {} in ff 04 00 01 0b 9e 01 0d 01\n",
        at + 100,
        at + 150,
    );
    let text = init_then(&tail);
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.at(3_100).await;
    h.refresh().await;
    h.at(5_000).await;
    let outcome = h
        .set(CambridgeSetting::NoiseControl(NoiseControl::Anc))
        .await;
    assert_eq!(outcome.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    let snapshot = h.snapshot();
    let Reading::Value {
        value:
            WriteState::NotConfirmed {
                requested,
                last_confirmed,
            },
        freshness,
    } = &c(&snapshot).noise_control
    else {
        panic!("{:?}", c(&snapshot).noise_control);
    };
    assert_eq!(*requested, NoiseControl::Anc);
    assert_eq!(*last_confirmed, NoiseControl::Anc);
    assert!(
        matches!(freshness, Freshness::Snapshot { read_at } if read_at.as_millis() > 4_000),
        "{freshness:?}"
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-upstream: as `touch_write_is_refused_while_the_gesture_is_being_reread`; the 0x1680
// notification at 3000 and again at 9000, c7d169b. The first re-read gets no reply and runs out
// at 8000 (NoReply). The second is answered at 9050, which pays off the first (late, applied Live).
// The second GET runs out at 14000: the reading was answered after it was sent, so it stays a value
// and a touch write at 14200 is not refused (exec brief, Amendment 2 (a)).
#[tokio::test(start_paused = true)]
async fn a_reading_answered_after_a_get_was_sent_is_not_failed_by_its_expiry() {
    let text = init_then(
        "3000 in ff 04 00 01 00 1d 16 80 05\n\
         3000 out ff 04 00 02 00 1d 16 04 05 00\n\
         9000 in ff 04 00 01 00 1d 16 80 05\n\
         9000 out ff 04 00 02 00 1d 16 04 05 00\n\
         9050 in ff 04 00 05 00 1d 17 04 05 80 82 40 82\n\
         14200 out ff 04 00 06 00 1d 16 05 05 00 40 82 80 10\n\
         14300 out ff 04 00 02 00 1d 16 04 05 00\n\
         14320 in ff 04 00 05 00 1d 17 04 05 40 82 80 10\n",
    );
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.until("the first re-read to run out", |s| {
        c(s).touch
            .iter()
            .any(|t| t.gesture == Gesture::Double && t.action.value().is_none())
    })
    .await;
    h.until("the late reply", |s| {
        right_double(s) == Some(TouchAction::Next)
    })
    .await;
    h.at(14_100).await;
    assert_eq!(right_double(&h.snapshot()), Some(TouchAction::Next));
    // not refused for want of a reading. The reply to the second GET paid off the first, so the
    // second is still owed when the write's GET goes out: the write's reply pays that off, and
    // the write ends NotConfirmed (never Confirmed). It heals 30 s after the last expiry.
    let outcome = h.set(LEFT_VOLUME_UP).await;
    assert_eq!(outcome.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    assert_eq!(right_double(&h.snapshot()), Some(TouchAction::Next));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-upstream: as the test above (0x1680 notification, GET 0x1604, reply 0x1704; config QcNtf
// and QcRsp, c7d169b), with a third notification at 11000, from the re-review of fix round 3
// (N-1). The second GET is still out at 11000, so the notification is folded into it and no GET
// leaves. The device has said at 11000 that the entries changed again, and nothing has been read
// since: when the second GET runs out at 14000 the reading is "no reply", and the touch write at
// 14100 is refused (`StateUnknown`) instead of rewriting the right earbud from the old entries.
#[tokio::test(start_paused = true)]
async fn a_change_folded_into_a_get_in_flight_still_fails_it_when_it_runs_out() {
    let text = init_then(
        "3000 in ff 04 00 01 00 1d 16 80 05\n\
         3000 out ff 04 00 02 00 1d 16 04 05 00\n\
         9000 in ff 04 00 01 00 1d 16 80 05\n\
         9000 out ff 04 00 02 00 1d 16 04 05 00\n\
         9050 in ff 04 00 05 00 1d 17 04 05 80 82 40 82\n\
         11000 in ff 04 00 01 00 1d 16 80 05\n",
    );
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.until("the late reply", |s| {
        right_double(s) == Some(TouchAction::Next)
    })
    .await;
    h.until("the second re-read to run out", |s| {
        c(s).touch
            .iter()
            .any(|t| t.gesture == Gesture::Double && t.action.value().is_none())
    })
    .await;
    h.at(14_100).await;
    assert_eq!(right_double(&h.snapshot()), None);
    let outcome = h.set(LEFT_VOLUME_UP).await;
    assert!(matches!(
        outcome.await.unwrap(),
        Err(ApiError::StateUnknown { .. })
    ));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-upstream: the display half of the same case for the equalizer: the 0x0A82 notification
// (QcNtf :44-47), the bands GET 0x0a05 [00 06] and reply, c7d169b; the init fixture's bands reply
// (`eq_reply`). An equalizer write carries no bands back, so only the reading is at stake: after
// the notification at 11000 the reading must not stay a value when the re-read runs out.
#[tokio::test(start_paused = true)]
async fn a_change_folded_into_a_bands_read_in_flight_still_fails_it_when_it_runs_out() {
    let text = init_then(&format!(
        "3000 in ff 04 00 00 00 1d 0a 82\n\
         3000 out ff 04 00 02 00 1d 0a 05 00 06\n\
         9000 in ff 04 00 00 00 1d 0a 82\n\
         9000 out ff 04 00 02 00 1d 0a 05 00 06\n\
         9050 in {}\n\
         11000 in ff 04 00 00 00 1d 0a 82\n",
        eq_reply([0; 7])
    ));
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.until("the first read to run out", |s| c(s).eq.value().is_none())
        .await;
    h.until("the late reply", |s| c(s).eq.value().is_some())
        .await;
    h.until("the second read to run out", |s| c(s).eq.value().is_none())
        .await;
    assert!(h.snapshot().cambridge.is_some());
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-upstream: as `a_reading_answered_after_a_get_was_sent_is_not_failed_by_its_expiry`
// (0x1680 notification, GET 0x1604, reply 0x1704, the SET 0x1605; config QcNtf, QcRsp, :190-195),
// c7d169b; exec brief Amendments 3 and 3b. The first re-read (3000) is lost and runs out at 8000.
// The next one (23000) is answered at once, which pays off the first, so the one after is owed: it
// is not forgotten 30 s after its own expiry (28000) but together with the first, 30 s after
// 8000 (Amendment 3). Forgetting it early makes it a ghost until its natural forget time (58000,
// Amendment 3b): the write at 40000 is answered at once but ends NotConfirmed (it was Confirmed
// before 3b: this outcome is stricter, never looser), and the write at 60000, after the ghost has
// lapsed, is Confirmed.
#[tokio::test(start_paused = true)]
async fn one_dropped_reply_is_forgotten_30_s_after_its_expiry_however_often_the_app_reads() {
    let text = init_then(
        "3000 in ff 04 00 01 00 1d 16 80 05\n\
         3000 out ff 04 00 02 00 1d 16 04 05 00\n\
         23000 in ff 04 00 01 00 1d 16 80 05\n\
         23000 out ff 04 00 02 00 1d 16 04 05 00\n\
         23050 in ff 04 00 05 00 1d 17 04 05 80 82 40 82\n\
         40000 out ff 04 00 06 00 1d 16 05 05 00 40 82 80 10\n\
         40100 out ff 04 00 02 00 1d 16 04 05 00\n\
         40120 in ff 04 00 05 00 1d 17 04 05 40 82 80 10\n\
         60000 out ff 04 00 06 00 1d 16 05 05 00 40 82 80 11\n\
         60100 out ff 04 00 02 00 1d 16 04 05 00\n\
         60120 in ff 04 00 05 00 1d 17 04 05 40 82 80 11\n",
    );
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.until("the late reply", |s| {
        right_double(s) == Some(TouchAction::Next)
    })
    .await;
    h.at(40_000).await;
    let outcome = h.set(LEFT_VOLUME_UP).await;
    assert_eq!(outcome.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(60_000).await;
    let outcome = h.set(LEFT_VOLUME_DOWN).await;
    assert_eq!(outcome.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

const LEFT_VOLUME_DOWN: CambridgeSetting = CambridgeSetting::Touch {
    side: Side::Left,
    gesture: Gesture::Double,
    action: TouchAction::VolumeDown,
};

// derived-upstream: as above; the frames of `touch_write_is_refused_while_the_gesture_is_being_reread`
// (0x1680 05, GET 0x1604, reply 0x1704, SET 0x1605), c7d169b; exec brief Amendments 3a and 3b
// (G4, route 1: the hand-over to the entry still in flight). The first re-read (3000) is late, not
// lost: it runs out at 8000 and its own reply comes at 30050, which pays it off and hands its
// forget time (38000) to the second (sent 30000, runs out 35000). The second is not really owed,
// and its own reply is late too. The write at 38050 goes out after it was forgotten; that reply,
// equal to the target, arrives before the device's refusal. It must not confirm the write: a ghost
// is live until the second's natural forget time (65000). It was Confirmed on c2e3fe7.
#[tokio::test(start_paused = true)]
async fn g4_a_late_reply_after_the_hand_over_does_not_confirm_a_write_in_flight_route() {
    let text = init_then(
        "3000 in ff 04 00 01 00 1d 16 80 05\n\
         3000 out ff 04 00 02 00 1d 16 04 05 00\n\
         30000 in ff 04 00 01 00 1d 16 80 05\n\
         30000 out ff 04 00 02 00 1d 16 04 05 00\n\
         30050 in ff 04 00 05 00 1d 17 04 05 80 82 40 82\n\
         38050 out ff 04 00 06 00 1d 16 05 05 00 40 82 80 10\n\
         38150 out ff 04 00 02 00 1d 16 04 05 00\n\
         38250 in ff 04 00 05 00 1d 17 04 05 40 82 80 10\n\
         38300 in ff 04 00 05 00 1d 17 04 05 80 82 40 82\n",
    );
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.until("the first late reply", |s| {
        right_double(s) == Some(TouchAction::Next)
    })
    .await;
    h.at(38_050).await;
    let outcome = h.set(LEFT_VOLUME_UP).await;
    assert_eq!(outcome.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.until("the refusal", |s| {
        right_double(s) == Some(TouchAction::Next)
    })
    .await;
    h.at(39_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-upstream: as above; exec brief Amendments 3a and 3b (G4, route 2: the hand-over to a
// lapsed entry). Two re-reads (3000, 13000) are both late, not lost. The first one's reply (23000)
// pays it off and pulls the second's forget time back from 48000 to 38000. The write at 38050 then
// sees the second's own late reply (equal to the target) before the device's refusal. A ghost is
// live until 48000, so the write ends NotConfirmed. It was Confirmed on c2e3fe7.
#[tokio::test(start_paused = true)]
async fn g4_a_late_reply_after_the_hand_over_does_not_confirm_a_write_lapsed_route() {
    let text = init_then(
        "3000 in ff 04 00 01 00 1d 16 80 05\n\
         3000 out ff 04 00 02 00 1d 16 04 05 00\n\
         13000 in ff 04 00 01 00 1d 16 80 05\n\
         13000 out ff 04 00 02 00 1d 16 04 05 00\n\
         23000 in ff 04 00 05 00 1d 17 04 05 80 82 40 82\n\
         38050 out ff 04 00 06 00 1d 16 05 05 00 40 82 80 10\n\
         38150 out ff 04 00 02 00 1d 16 04 05 00\n\
         38250 in ff 04 00 05 00 1d 17 04 05 40 82 80 10\n\
         38300 in ff 04 00 05 00 1d 17 04 05 80 82 40 82\n",
    );
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.until("the first late reply", |s| {
        right_double(s) == Some(TouchAction::Next)
    })
    .await;
    h.at(38_050).await;
    let outcome = h.set(LEFT_VOLUME_UP).await;
    assert_eq!(outcome.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(39_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-upstream: as above; exec brief Amendment 3b (G5). The script of the route 1 test, but the
// second re-read's late reply differs from the target (the device applied the SET: its own reply,
// at 38300, is the target). Inside the ghost (until 65000) the write is NotConfirmed whatever the
// reply says. After it has lapsed, a write is decided by its own reply alone: Confirmed.
#[tokio::test(start_paused = true)]
async fn g5_a_write_inside_a_ghost_is_not_confirmed_and_after_it_is() {
    let text = init_then(
        "3000 in ff 04 00 01 00 1d 16 80 05\n\
         3000 out ff 04 00 02 00 1d 16 04 05 00\n\
         30000 in ff 04 00 01 00 1d 16 80 05\n\
         30000 out ff 04 00 02 00 1d 16 04 05 00\n\
         30050 in ff 04 00 05 00 1d 17 04 05 80 82 40 82\n\
         38050 out ff 04 00 06 00 1d 16 05 05 00 40 82 80 10\n\
         38150 out ff 04 00 02 00 1d 16 04 05 00\n\
         38250 in ff 04 00 05 00 1d 17 04 05 80 82 40 82\n\
         38300 in ff 04 00 05 00 1d 17 04 05 40 82 80 10\n\
         66000 out ff 04 00 06 00 1d 16 05 05 00 40 82 80 11\n\
         66100 out ff 04 00 02 00 1d 16 04 05 00\n\
         66120 in ff 04 00 05 00 1d 17 04 05 40 82 80 11\n",
    );
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.until("the first late reply", |s| {
        right_double(s) == Some(TouchAction::Next)
    })
    .await;
    h.at(38_050).await;
    let inside = h.set(LEFT_VOLUME_UP).await;
    assert_eq!(inside.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(66_000).await;
    let after = h.set(LEFT_VOLUME_DOWN).await;
    assert_eq!(after.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-upstream: the noise control SET 0x000e / GET 0x000d / reply 0x010d (config :60-96),
// c7d169b; exec brief Amendments 2 (a), 3 and 3b. The first write's GET (3200) gets no reply and
// runs out at 8200. The write at 10000 is answered at once (Anc): that reply pays off the lapsed
// GET (a late reply), so it is applied as a report, `Live`, and does not confirm the write, which
// ends NotConfirmed with that report as its last confirmed value (this kills the late-reply
// `Report` arm). The write's own GET inherits the forget time 8200 and is a ghost until 45100: a
// write at 46000 is Confirmed.
#[tokio::test(start_paused = true)]
async fn after_one_dropped_reply_a_write_is_not_confirmed_then_a_later_write_is() {
    let text = init_then(
        "3100 out ff 04 00 01 0b 9e 00 0e 01\n\
         3200 out ff 04 00 00 0b 9e 00 0d\n\
         10000 out ff 04 00 01 0b 9e 00 0e 01\n\
         10100 out ff 04 00 00 0b 9e 00 0d\n\
         10150 in ff 04 00 01 0b 9e 01 0d 01\n\
         46000 out ff 04 00 01 0b 9e 00 0e 01\n\
         46100 out ff 04 00 00 0b 9e 00 0d\n\
         46150 in ff 04 00 01 0b 9e 01 0d 01\n",
    );
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.at(3_100).await;
    let dropped = h
        .set(CambridgeSetting::NoiseControl(NoiseControl::Anc))
        .await;
    assert_eq!(dropped.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(10_000).await;
    let first = h
        .set(CambridgeSetting::NoiseControl(NoiseControl::Anc))
        .await;
    assert_eq!(first.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    let snapshot = h.snapshot();
    let Reading::Value {
        value:
            WriteState::NotConfirmed {
                requested,
                last_confirmed,
            },
        freshness,
    } = &c(&snapshot).noise_control
    else {
        panic!("{:?}", c(&snapshot).noise_control);
    };
    assert_eq!(*requested, NoiseControl::Anc);
    assert_eq!(*last_confirmed, NoiseControl::Anc);
    assert!(
        matches!(freshness, Freshness::Live { received_at } if received_at.as_millis() == 10_150),
        "{freshness:?}"
    );
    h.at(46_000).await;
    let second = h
        .set(CambridgeSetting::NoiseControl(NoiseControl::Anc))
        .await;
    assert_eq!(second.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-upstream: the noise control SET 0x000e / GET 0x000d / reply 0x010d (config :60-96),
// c7d169b; exec brief Ruling 3b-c. The first write's GET (3200) is dropped and runs out at 8200.
// Writes every 15 s from 35 s are each answered at once. The first pays off the lapsed GET (a late
// reply) and its own GET becomes a ghost until 70200. The quarantine blocks deciding only: the
// writes at 50 s and 65 s are NotConfirmed, and a write whose reply was quarantined owes no new
// debt, so they spawn no further ghosts. The write at 80 s, after the ghost has lapsed, is
// Confirmed.
#[tokio::test(start_paused = true)]
async fn writes_every_15_s_after_a_dropped_reply_heal_once_the_ghost_lapses() {
    let mut tail = String::from(
        "3100 out ff 04 00 01 0b 9e 00 0e 01\n\
         3200 out ff 04 00 00 0b 9e 00 0d\n",
    );
    for t in [35_000, 50_000, 65_000, 80_000] {
        let _ = write!(
            tail,
            "{t} out ff 04 00 01 0b 9e 00 0e 01\n\
             {} out ff 04 00 00 0b 9e 00 0d\n\
             {} in ff 04 00 01 0b 9e 01 0d 01\n",
            t + 100,
            t + 150
        );
    }
    let text = init_then(&tail);
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.at(3_100).await;
    let dropped = h
        .set(CambridgeSetting::NoiseControl(NoiseControl::Anc))
        .await;
    assert_eq!(dropped.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    let mut outcomes = Vec::new();
    for t in [35_000, 50_000, 65_000, 80_000] {
        h.at(t).await;
        let rx = h
            .set(CambridgeSetting::NoiseControl(NoiseControl::Anc))
            .await;
        outcomes.push(rx.await.unwrap().unwrap());
    }
    assert_eq!(
        outcomes,
        vec![
            WriteOutcome::NotConfirmed,
            WriteOutcome::NotConfirmed,
            WriteOutcome::NotConfirmed,
            WriteOutcome::Confirmed
        ]
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-upstream: as `touch_write_is_refused_while_the_gesture_is_being_reread`, c7d169b; from the
// re-review of fix round 4 (I-2). LEFT_VOLUME_UP goes out (the right earbud's entry `40 83` is
// sent back unchanged), 30 ms after its GET a 0x1680 05 arrives (the double tap changed), and the
// write's GET gets no reply. The notification is folded into that GET, so when the GET runs out
// (8200) the re-read must go out. Until it is answered, a touch write is not built from the entries
// read before the change (it is refused, `WritePending`, and no SET leaves); when the re-read is
// lost too (13200) the entries are unknown.
#[tokio::test(start_paused = true)]
async fn a_change_folded_into_a_writes_own_get_is_read_again_when_it_runs_out() {
    let text = init_then(
        "3100 out ff 04 00 06 00 1d 16 05 05 00 40 83 80 10\n\
         3200 out ff 04 00 02 00 1d 16 04 05 00\n\
         3230 in ff 04 00 01 00 1d 16 80 05\n\
         8200 out ff 04 00 02 00 1d 16 04 05 00\n",
    );
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.at(3_100).await;
    let first = h.set(LEFT_VOLUME_UP).await;
    assert_eq!(first.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(8_300).await;
    let second = h.set(LEFT_VOLUME_DOWN).await;
    assert!(matches!(second.await.unwrap(), Err(ApiError::WritePending)));
    h.at(13_300).await;
    assert_eq!(right_double(&h.snapshot()), None);
    let third = h.set(LEFT_VOLUME_DOWN).await;
    assert!(matches!(
        third.await.unwrap(),
        Err(ApiError::StateUnknown { .. })
    ));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-upstream: the noise control SET 0x000e / GET 0x000d / reply 0x010d (config :60-96),
// c7d169b; exec brief Rulings 3b-c and 3b-e. The first write's GET (3200) is dropped (runs out at
// 8200). Writes every 8 s, and every 6 s, from 35 s are each answered at once with the target. The
// first pays the drop off and leaves the ghost (until 70200). A write held by that ghost leaves a
// short ghost; a write held only by another write's short ghost leaves none, so short ghosts do not
// chain: the first Confirmed comes at 83 s (every 8 s) and 77 s (every 6 s), within 85 s of the
// drop.
#[tokio::test(start_paused = true)]
async fn writes_every_8_s_and_every_6_s_heal_within_85_s_of_the_drop() {
    for (period, first_confirmed) in [(8_000_u64, 83_000_u64), (6_000, 77_000)] {
        let times: Vec<u64> = (0..20)
            .map(|i| 35_000 + period * i)
            .take_while(|t| *t <= 85_000)
            .collect();
        let mut tail = String::from(
            "3100 out ff 04 00 01 0b 9e 00 0e 01\n\
             3200 out ff 04 00 00 0b 9e 00 0d\n",
        );
        for t in &times {
            let _ = write!(
                tail,
                "{t} out ff 04 00 01 0b 9e 00 0e 01\n\
                 {} out ff 04 00 00 0b 9e 00 0d\n\
                 {} in ff 04 00 01 0b 9e 01 0d 01\n",
                t + 100,
                t + 150
            );
        }
        let text = init_then(&tail);
        let mut h = start(&text, None).await;
        h.init_done().await;
        h.at(3_100).await;
        let dropped = h
            .set(CambridgeSetting::NoiseControl(NoiseControl::Anc))
            .await;
        assert_eq!(dropped.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
        let mut healed = None;
        for t in times {
            h.at(t).await;
            let rx = h
                .set(CambridgeSetting::NoiseControl(NoiseControl::Anc))
                .await;
            if rx.await.unwrap().unwrap() == WriteOutcome::Confirmed {
                healed = Some(t);
                break;
            }
        }
        assert_eq!(healed, Some(first_confirmed), "every {period} ms");
        assert_eq!(h.transport.mismatches(), Vec::<String>::new());
    }
}

// derived-upstream: as `a_change_folded_into_a_writes_own_get_is_read_again_when_it_runs_out`
// (0x1680 05, GET 0x1604, SET 0x1605; config QcNtf, QcRsp), c7d169b; from the re-review of fix
// round 5 (I-2b). The SET leaves at once and the GET one 100 ms later: the notification that
// arrives between them is folded into the queued GET. It is a change after the write started, so
// when that GET runs out the re-read goes out, and the next touch write is not built on the
// right earbud's old entry (`40 83`).
#[tokio::test(start_paused = true)]
async fn a_change_between_a_writes_set_and_its_get_is_read_again_when_it_runs_out() {
    let text = init_then(
        "3100 out ff 04 00 06 00 1d 16 05 05 00 40 83 80 10\n\
         3130 in ff 04 00 01 00 1d 16 80 05\n\
         3200 out ff 04 00 02 00 1d 16 04 05 00\n\
         8200 out ff 04 00 02 00 1d 16 04 05 00\n",
    );
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.at(3_100).await;
    let first = h.set(LEFT_VOLUME_UP).await;
    assert_eq!(first.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(8_300).await;
    let second = h.set(LEFT_VOLUME_DOWN).await;
    assert!(matches!(second.await.unwrap(), Err(ApiError::WritePending)));
    h.at(13_300).await;
    let third = h.set(LEFT_VOLUME_DOWN).await;
    assert!(matches!(
        third.await.unwrap(),
        Err(ApiError::StateUnknown { .. })
    ));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-upstream: the frames of `g4_a_late_reply_after_the_hand_over_does_not_confirm_a_write_in_flight_route`,
// c7d169b; exec brief Ruling 3b-d. The write at 64500 is inside the ghost (until 65000): the ghost's
// late reply (64650) is quarantined and the write ends NotConfirmed, owing no debt. Its own reply
// has not come, and the write leaves a short ghost of its own until its window end (69600) plus one
// reply timeout (74600). A retry of the same mode must not be confirmed by that write's own reply,
// whether it comes on time (1.25 s after the GET, at 65850) or late (73600, 4 s past the window).
// Residuals, documented: an own reply later than the window end plus 5 s; retries less than that
// apart extend the quarantine (errs safe).
#[tokio::test(start_paused = true)]
async fn a_quarantined_writes_own_reply_does_not_confirm_the_retry() {
    for (retry_at, own_reply_at) in [(65_500_u64, 65_850_u64), (73_400, 73_600)] {
        let text = init_then(&format!(
            "3000 in ff 04 00 01 00 1d 16 80 05\n\
             3000 out ff 04 00 02 00 1d 16 04 05 00\n\
             30000 in ff 04 00 01 00 1d 16 80 05\n\
             30000 out ff 04 00 02 00 1d 16 04 05 00\n\
             30050 in ff 04 00 05 00 1d 17 04 05 80 82 40 82\n\
             64500 out ff 04 00 06 00 1d 16 05 05 00 40 82 80 10\n\
             64600 out ff 04 00 02 00 1d 16 04 05 00\n\
             64650 in ff 04 00 05 00 1d 17 04 05 80 82 40 82\n\
             {retry_at} out ff 04 00 06 00 1d 16 05 05 00 40 82 80 10\n\
             {} out ff 04 00 02 00 1d 16 04 05 00\n\
             {own_reply_at} in ff 04 00 05 00 1d 17 04 05 40 82 80 10\n",
            retry_at + 100
        ));
        let mut h = start(&text, None).await;
        h.init_done().await;
        h.until("the first late reply", |s| {
            right_double(s) == Some(TouchAction::Next)
        })
        .await;
        h.at(64_500).await;
        let inside = h.set(LEFT_VOLUME_UP).await;
        assert_eq!(inside.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
        h.at(retry_at).await;
        let retry = h.set(LEFT_VOLUME_UP).await;
        assert_eq!(
            retry.await.unwrap(),
            Ok(WriteOutcome::NotConfirmed),
            "own reply at {own_reply_at}"
        );
        assert_eq!(h.transport.mismatches(), Vec::<String>::new());
    }
}

// derived-upstream: as `a_change_folded_into_a_get_in_flight_still_fails_it_when_it_runs_out`, from
// the re-review of fix round 4 (m-3). The late reply and the next 0x1680 05 arrive in one read and
// are handled at the same instant. The notification is after the answer in the order the device
// sent them, so a tie must not count as answered after the change: when the second GET runs out the
// reading is "no reply" and the write is refused.
#[tokio::test(start_paused = true)]
async fn a_reply_and_a_change_handled_at_the_same_instant_do_not_count_as_answered() {
    let text = init_then(
        "3000 in ff 04 00 01 00 1d 16 80 05\n\
         3000 out ff 04 00 02 00 1d 16 04 05 00\n\
         9000 in ff 04 00 01 00 1d 16 80 05\n\
         9000 out ff 04 00 02 00 1d 16 04 05 00\n\
         11000 in ff 04 00 05 00 1d 17 04 05 80 82 40 82\n\
         11000 in ff 04 00 01 00 1d 16 80 05\n",
    );
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.until("the late reply", |s| {
        right_double(s) == Some(TouchAction::Next)
    })
    .await;
    h.until("the second re-read to run out", |s| {
        c(s).touch
            .iter()
            .any(|t| t.gesture == Gesture::Double && t.action.value().is_none())
    })
    .await;
    h.at(14_100).await;
    let outcome = h.set(LEFT_VOLUME_UP).await;
    assert!(matches!(
        outcome.await.unwrap(),
        Err(ApiError::StateUnknown { .. })
    ));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-upstream: the 0x0A82 notification, the bands GET 0x0a05 [00 06], the bands SET 0x0a04 and
// their frames (config QcNtf :44-47; the init fixture's bands reply; `writes.rs` EQ write), c7d169b;
// from the re-review of fix round 4 (m-5) and exec brief Amendment 3b. The first bands read (3000)
// is lost (expires 8000). The second (15000) is answered at 15050, which pays the first off, so
// the second is owed with the first's forget time; a bands write at 15100 has its reply taken by
// the second (oldest first), and its own GET runs out (20200) still carrying the time 8000. The
// write at 40000 is inside the ghost (until 50200): NotConfirmed; the write at 52000 is Confirmed.
#[tokio::test(start_paused = true)]
async fn the_debt_clock_does_not_roll_forward_when_a_write_reply_takes_the_owed_read() {
    use super::writes::{FLAT, GET_BANDS, ROCK, SET_BANDS_FLAT, SET_BANDS_ROCK};
    let text = init_then(&format!(
        "3000 in ff 04 00 00 00 1d 0a 82\n\
         3000 out {GET_BANDS}\n\
         15000 in ff 04 00 00 00 1d 0a 82\n\
         15000 out {GET_BANDS}\n\
         15050 in {rock}\n\
         15100 out {SET_BANDS_FLAT}\n\
         15200 out {GET_BANDS}\n\
         15250 in {flat}\n\
         40000 out {SET_BANDS_ROCK}\n\
         40100 out {GET_BANDS}\n\
         40120 in {rock}\n\
         52000 out {SET_BANDS_FLAT}\n\
         52100 out {GET_BANDS}\n\
         52120 in {flat}\n",
        rock = eq_reply([84, 288, 66, 24, 84, 48, -102]),
        flat = eq_reply([0; 7]),
    ));
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.at(15_100).await;
    let first = h.set(CambridgeSetting::EqBands(FLAT)).await;
    assert_eq!(first.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(40_000).await;
    let inside = h.set(CambridgeSetting::EqBands(ROCK)).await;
    assert_eq!(inside.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(52_000).await;
    let after = h.set(CambridgeSetting::EqBands(FLAT)).await;
    assert_eq!(after.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-upstream: the 0x0A82 notification and the bands GET/reply (cambridgeBudsSocket.js, config
// QcNtf :44-47, QcRsp :36-42; the init fixture's bands reply), c7d169b. A device that keeps pushing
// the notification keeps the send queue from emptying: the write asked for meanwhile is held, and
// after 5 s it ends with `TooManyRequests`; its SET is never sent.
#[tokio::test(start_paused = true)]
async fn a_held_write_ends_in_a_typed_result_at_its_deadline() {
    let mut h = hand_session().await;
    let bands = hex_bytes(&eq_reply([84, 288, 66, 24, 84, 48, -102]));
    let get_bands = hex_bytes("ff 04 00 02 00 1d 0a 05 00 06");
    let notification = hex_bytes("ff 04 00 00 00 1d 0a 82");
    h.to_session.send(notification.clone()).await.unwrap();
    tokio::task::yield_now().await;
    let started = Instant::now();
    let (tx, mut result) = oneshot::channel();
    h.commands
        .send(SessionCommand::Set(
            Setting::Cambridge(CambridgeSetting::NoiseControl(NoiseControl::Anc)),
            tx,
        ))
        .await
        .unwrap();
    // bounded, so that a write that is never answered fails the assertion below, not the runner
    let outcome = tokio::time::timeout(Duration::from_secs(8), async {
        loop {
            h.to_session.send(notification.clone()).await.unwrap();
            tokio::select! {
                frame = h.from_session.recv() => {
                    assert_eq!(frame.unwrap(), get_bands, "only the re-read is ever sent");
                    h.to_session.send(bands.clone()).await.unwrap();
                }
                outcome = &mut result => break outcome.unwrap(),
                () = tokio::time::sleep(Duration::from_millis(40)) => {}
            }
        }
    })
    .await;
    let Ok(outcome) = outcome else {
        panic!("the held write had no result within 8 s");
    };
    assert!(matches!(outcome, Err(ApiError::TooManyRequests)));
    assert!(started.elapsed() >= Duration::from_secs(5));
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
