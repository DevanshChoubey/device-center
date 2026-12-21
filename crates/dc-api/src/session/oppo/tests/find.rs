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
        // `0400`, seq 0d (after the init's twelve requests), one byte.
        assert!(
            text.contains(&format!("1000 out aa 08 00 00 00 04 0d 01 00 {byte:02x}\n")),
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
        script.text().contains(" in aa 07 00 00 00 84 0d 00 00\n"),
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
    let mut buds4 = Script::buds4();
    buds4.reply(0x0100, &BUDS4_BITMAP);
    let mut no_bit5 = AIR7_PRO_BITMAP;
    no_bit5[1] &= !0x20;
    for action in [FindAction::Start, FindAction::Stop] {
        for (script, reason) in [
            (buds4.clone(), FIND_NOT_NAMED),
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
