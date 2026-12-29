//! Find my earbuds: `0400 01` (start) or `0400 00` (stop), both buds, sent once; the earbuds'
//! acknowledgement `8400 00` confirms it, another status refuses it, and no answer leaves it not
//! confirmed. Nothing is sent again.
//!
//! The frame and its acknowledgement are derived-private: PN-OPPO-420 (`[CAPTURE]` of the reply);
//! the payload also `PairFree` `docs/oneplus/PROTOCOL.md` L122 ("one boolean byte", 46e760b) and
//! BudsLink `setFindBuds` (opoBudsSocket.js:987-994, c7d169b). Bit 5 is PN-OPPO-421
//! (realme-buds-control protocol.py L108). The bitmaps are captures used for the bits they carry
//! (see `nord3`); the scripts are synthetic.

use dc_protocol::oppo::guard::{FIND_CAPS_NOT_READ, FIND_NOT_NAMED, NO_FIND};

use super::nord3::{AIR7_PRO_BITMAP, BUDS4_BITMAP, nord3_with};
use super::*;
use crate::find_sound::FindSound;
use crate::oppo::{FindAction, OppoSetting};

fn set_at(command: u16, payload: &[u8], ack: &[u8], at: u64) -> Step {
    let mut s = step(command, payload, ack);
    s.at = Some(at);
    s
}

async fn find(script: &Script, action: FindAction) -> (Harness, Result<WriteOutcome, ApiError>) {
    let mut h = start(&script.text(), None).await;
    h.init_done().await;
    h.at(1000).await;
    let outcome = h
        .set(Setting::Oppo(OppoSetting::Find(action)))
        .await
        .await
        .unwrap();
    (h, outcome)
}

// The Nord Buds 3's owner line names find my earbuds (PN-OPPO-9); the Air7 Pro's capture has bit 5.
// Start and stop each go out once and the acknowledgement confirms them.
#[tokio::test(start_paused = true)]
async fn start_and_stop_are_confirmed_by_the_acknowledgement() {
    for (action, byte) in [(FindAction::Start, 0x01), (FindAction::Stop, 0x00)] {
        let script = nord3_with(&AIR7_PRO_BITMAP).push_step(set_at(0x0400, &[byte], &[0x00], 1000));
        let text = script.text();
        // `0400`, seq 0e (after the init's thirteen requests), one byte.
        assert!(
            text.contains(&format!("1000 out aa 08 00 00 00 04 0e 01 00 {byte:02x}\n")),
            "{text}"
        );
        let (h, outcome) = find(&script, action).await;
        assert_eq!(outcome, Ok(WriteOutcome::Confirmed), "{action:?}");
        h.at(9000).await;
        assert_eq!(h.transport.mismatches(), Vec::<String>::new());
    }
}

// Another status is a refusal; no answer leaves it not confirmed. Neither is sent again: the
// lockstep replay would see a second `0400` as a mismatch.
#[tokio::test(start_paused = true)]
async fn a_refusal_or_no_answer_is_said_and_nothing_is_sent_again() {
    let script = nord3_with(&AIR7_PRO_BITMAP).push_step(set_at(0x0400, &[0x01], &[0x01], 1000));
    let (h, outcome) = find(&script, FindAction::Start).await;
    assert!(
        matches!(&outcome, Err(ApiError::Refused { reason }) if reason.contains("refused")),
        "{outcome:?}"
    );
    h.at(9000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());

    let mut script = nord3_with(&AIR7_PRO_BITMAP).push_step(set_at(0x0400, &[0x01], &[0x00], 1000));
    script.no_reply(0x0400);
    let (h, outcome) = find(&script, FindAction::Start).await;
    assert_eq!(outcome, Ok(WriteOutcome::NotConfirmed));
    h.at(20_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// Only an explicit status `00` confirms: an acknowledgement with no status byte says nothing, so
// the start is not confirmed (and not sent again). The empty answer is synthetic.
#[tokio::test(start_paused = true)]
async fn an_acknowledgement_without_a_status_does_not_confirm() {
    let script = nord3_with(&AIR7_PRO_BITMAP).push_step(set_at(0x0400, &[0x01], &[], 1000));
    assert!(
        script.text().contains(" in aa 07 00 00 00 84 0e 00 00\n"),
        "{}",
        script.text()
    );
    let (h, outcome) = find(&script, FindAction::Start).await;
    assert_eq!(outcome, Ok(WriteOutcome::NotConfirmed));
    h.at(9000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// Where the earbuds may not be rung, nothing is sent, start or stop: a row whose owner line does not
// name it (the Buds 4, PN-OPPO-257, with its own captured bitmap), no bitmap, and a bitmap with bit
// 5 clear.
#[tokio::test(start_paused = true)]
async fn find_is_refused_before_any_byte_where_it_may_not_be_sent() {
    let mut t200_lite = Script::t200_lite();
    t200_lite.reply(0x0100, &BUDS4_BITMAP);
    let mut no_bit5 = AIR7_PRO_BITMAP;
    no_bit5[1] &= !0x20;
    for action in [FindAction::Start, FindAction::Stop] {
        for (script, reason) in [
            (t200_lite.clone(), FIND_NOT_NAMED),
            (Script::nord3(), FIND_CAPS_NOT_READ),
            (nord3_with(&no_bit5), NO_FIND),
        ] {
            let (h, outcome) = find(&script, action).await;
            assert!(
                matches!(&outcome, Err(ApiError::NotSupported { reason: r }) if *r == reason),
                "{action:?} {outcome:?}"
            );
            h.at(9000).await;
            assert_eq!(h.transport.mismatches(), Vec::<String>::new());
        }
    }
}

// ---- what the snapshot says of the sound, and the stops the session sends itself ----
// provenance: our rules A1 and A4 and the coordinator's rulings of 2026-12-21; the frames are the ones
// above.

const START: Setting = Setting::Oppo(OppoSetting::Find(FindAction::Start));
const STOP: Setting = Setting::Oppo(OppoSetting::Find(FindAction::Stop));

fn sound(h: &Harness) -> FindSound {
    h.state.borrow().find_sound()
}

/// A session of a Nord Buds 3 that accepted a start at 1000 ms (its answer comes 10 ms later), with
/// `then` after it.
async fn ringing(then: &[Step], disconnect_ms: Option<u64>) -> Harness {
    let mut script = nord3_with(&AIR7_PRO_BITMAP).push_step(set_at(0x0400, &[0x01], &[0x00], 1000));
    for s in then {
        script = script.push_step(s.clone());
    }
    let mut h = start(&script.text(), disconnect_ms).await;
    h.init_done().await;
    h.at(1000).await;
    assert_eq!(sound(&h), FindSound::Quiet);
    let answer = h.set(START).await.await.unwrap();
    assert_eq!(answer, Ok(WriteOutcome::Confirmed));
    assert!(matches!(sound(&h), FindSound::Accepted { .. }));
    h
}

fn stop_at(at: u64) -> Step {
    set_at(0x0400, &[0x00], &[0x00], at)
}

fn unanswered(mut s: Step) -> Step {
    s.reply = None;
    s
}

#[tokio::test(start_paused = true)]
async fn the_snapshot_keeps_the_sound_until_a_stop_is_acknowledged() {
    let h = ringing(&[unanswered(stop_at(2000)), stop_at(10_000)], None).await;
    h.at(2000).await;
    let first = h.set(STOP).await;
    h.at(2500).await;
    assert!(matches!(
        sound(&h),
        FindSound::Stopping { accepted: true, .. }
    ));
    assert_eq!(first.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    assert!(matches!(sound(&h), FindSound::StopNotConfirmed { .. }));
    h.at(10_000).await;
    assert_eq!(
        h.set(STOP).await.await.unwrap(),
        Ok(WriteOutcome::Confirmed)
    );
    assert_eq!(sound(&h), FindSound::Quiet);
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn a_start_that_is_refused_or_not_answered_is_told_apart() {
    for (ack, quiet) in [(Some(0x01), true), (None, false)] {
        let mut s = set_at(0x0400, &[0x01], &[0x01], 1000);
        s.reply = ack.map(|status: u8| vec![status]);
        let (h, _) = find(
            &nord3_with(&AIR7_PRO_BITMAP).push_step(s),
            FindAction::Start,
        )
        .await;
        let expected = if quiet {
            FindSound::Quiet
        } else {
            FindSound::Sent { at: ms(1000) }
        };
        assert_eq!(sound(&h), expected);
    }
}

// A second stop pressed while the first waits is sent after it, not refused.
#[tokio::test(start_paused = true)]
async fn a_second_stop_goes_out_after_the_first() {
    let h = ringing(&[unanswered(stop_at(2000)), stop_at(4000)], None).await;
    h.at(2000).await;
    let first = h.set(STOP).await;
    h.at(2500).await;
    let second = h.set(STOP).await;
    assert_eq!(first.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    assert_eq!(second.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(sound(&h), FindSound::Quiet);
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// The Close of a quit: one stop goes out first, and its answer is waited for.
#[tokio::test(start_paused = true)]
async fn closing_stops_the_sound_first() {
    let h = ringing(&[stop_at(2000)], None).await;
    h.at(2000).await;
    let asked = Instant::now();
    h.commands.send(SessionCommand::Close).await.unwrap();
    let (s, transport, _) = h.ended().await;
    assert_eq!(s.find_sound(), FindSound::Quiet);
    assert!(asked.elapsed() < Duration::from_secs(1));
    assert_eq!(transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn closing_does_not_wait_longer_than_a_second_for_the_answer() {
    let h = ringing(&[unanswered(stop_at(2000))], None).await;
    h.at(2000).await;
    let asked = Instant::now();
    h.commands.send(SessionCommand::Close).await.unwrap();
    let (s, transport, _) = h.ended().await;
    assert!(asked.elapsed() <= Duration::from_millis(1_100));
    assert!(matches!(s.find_sound(), FindSound::StopNotConfirmed { .. }));
    assert_eq!(transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn closing_with_nothing_ringing_sends_nothing() {
    let mut h = start(&nord3_with(&AIR7_PRO_BITMAP).text(), None).await;
    h.init_done().await;
    h.at(1000).await;
    h.commands.send(SessionCommand::Close).await.unwrap();
    let (_, transport, _) = h.ended().await;
    assert_eq!(transport.mismatches(), Vec::<String>::new());
}

// A sound a lost link left behind can be stopped on the next one.
#[tokio::test(start_paused = true)]
async fn a_sound_outlives_its_link() {
    let h = ringing(&[], Some(3000)).await;
    let (s, _, _) = h.ended().await;
    assert!(matches!(s.find_sound(), FindSound::LinkEnded { .. }));
    let script = nord3_with(&AIR7_PRO_BITMAP).push_step(stop_at(1000));
    let mut h = start_after(s, &script.text(), None).await;
    h.init_done().await;
    assert!(matches!(sound(&h), FindSound::LinkEnded { .. }));
    h.at(1000).await;
    assert_eq!(
        h.set(STOP).await.await.unwrap(),
        Ok(WriteOutcome::Confirmed)
    );
    assert_eq!(sound(&h), FindSound::Quiet);
}

// The stop goes out before the read-back of a write the earbuds have not answered.
#[tokio::test(start_paused = true)]
async fn a_stop_does_not_wait_behind_a_write() {
    let set = unanswered(set_at(0x0403, &[0x06, 0x00], &[0], 2000));
    let h = ringing(&[set, stop_at(4000)], None).await;
    h.at(2000).await;
    let write = OppoSetting::Switch(dc_protocol::oppo::models::Feature::GameMode, false);
    let _write = h.set(Setting::Oppo(write)).await;
    h.at(2500).await;
    let stop = h.set(STOP).await;
    assert_eq!(stop.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(sound(&h), FindSound::Quiet);
}

// ---- the acknowledgement of an earlier command, and a stop that must come first ----
// provenance: the coordinator's rulings of 2026-12-21 (hearing safety); the frames are those above.

/// `s`, answered `delay` ms after it was sent.
fn late(mut s: Step, delay: u64) -> Step {
    s.delay = delay;
    s
}

// An acknowledgement carries the number of its command, so an old stop's is not taken for the new
// start's, nor an old start's for the new stop's.
#[tokio::test(start_paused = true)]
async fn the_late_answer_of_an_old_command_is_not_taken_for_the_new_one() {
    let script = nord3_with(&AIR7_PRO_BITMAP)
        .push_step(late(stop_at(1000), 9_050))
        .push_step(unanswered(set_at(0x0400, &[0x01], &[], 10_000)));
    let (h, first) = find(&script, FindAction::Stop).await;
    assert_eq!(first, Ok(WriteOutcome::NotConfirmed));
    h.at(10_000).await;
    let answer = h.set(START).await.await.unwrap();
    assert_eq!(answer, Ok(WriteOutcome::NotConfirmed));
    assert_eq!(sound(&h), FindSound::Sent { at: ms(10_000) });
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());

    let script = nord3_with(&AIR7_PRO_BITMAP)
        .push_step(late(set_at(0x0400, &[0x01], &[0x00], 1000), 9_050))
        .push_step(unanswered(stop_at(10_000)));
    let (h, first) = find(&script, FindAction::Start).await;
    assert_eq!(first, Ok(WriteOutcome::NotConfirmed));
    h.at(10_000).await;
    let answer = h.set(STOP).await.await.unwrap();
    assert_eq!(answer, Ok(WriteOutcome::NotConfirmed));
    let sent_at = ms(1000);
    assert_eq!(sound(&h), FindSound::StopNotConfirmed { sent_at });
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// The models that answer with a number of their own could mix the two up; none of them is rung. One
// that is allowed later needs the count the Galaxy session keeps (`FindAnswers`).
#[test]
fn no_model_that_answers_with_its_own_number_is_rung() {
    let own: Vec<_> = dc_protocol::oppo::models::all_models()
        .filter(|m| m.replies_with_own_seq())
        .collect();
    assert_ne!(own.len(), 0);
    for m in own {
        assert!(crate::oppo::find_refusal(m).is_some(), "{}", m.name);
    }
}

// Both asked for before the model is read: the stop goes out as soon as it may, the start never.
#[tokio::test(start_paused = true)]
async fn a_stop_cancels_a_start_that_was_not_sent_yet() {
    let mut script = nord3_with(&AIR7_PRO_BITMAP);
    // after the handshake, the registration and the product id
    script.steps.insert(3, step(0x0400, &[0x00], &[0x00]));
    let mut h = start(&script.numbered().text(), None).await;
    let start = h.set(START).await;
    let stop = h.set(STOP).await;
    let answer = start.await.unwrap();
    assert!(
        matches!(answer, Err(ApiError::Refused { .. })),
        "{answer:?}"
    );
    assert_eq!(stop.await.unwrap(), Ok(WriteOutcome::Confirmed));
    h.init_done().await;
    h.at(9000).await;
    assert_eq!(sound(&h), FindSound::Quiet);
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// The last chance to stop them: one more goes out, though an earlier one was given up.
#[tokio::test(start_paused = true)]
async fn closing_sends_one_more_stop_after_one_that_was_not_confirmed() {
    let h = ringing(&[unanswered(stop_at(2000)), stop_at(10_000)], None).await;
    h.at(2000).await;
    let answer = h.set(STOP).await.await.unwrap();
    assert_eq!(answer, Ok(WriteOutcome::NotConfirmed));
    h.at(10_000).await;
    h.commands.send(SessionCommand::Close).await.unwrap();
    let (s, transport, _) = h.ended().await;
    assert_eq!(s.find_sound(), FindSound::Quiet);
    assert_eq!(transport.mismatches(), Vec::<String>::new());
}
