//! Find my earbuds in the Galaxy session: a start only with both earbuds known to be out of the
//! ears, sent once and never called confirmed; a stop confirmed by the earbuds' own 0xA1; and one
//! stop by the session itself when an earbud goes into an ear and before it closes the link.
//!
//! The fixtures are lockstep as in `writes.rs`: an unscripted write is a mismatch, and a scripted
//! `out` line that is never written holds back the `in` line after it.

use std::fmt::Write as _;

use super::*;
use crate::find_sound::FindSound;
use crate::galaxy_snapshot::{
    GALAXY_FIND_WEAR_NOT_KNOWN as WEAR_NOT_KNOWN, GALAXY_FIND_WORN as WORN, WearState,
};
use crate::oppo::FindAction;
use crate::session::galaxy::find::not_worn;

// provenance: derived-upstream, BudsLink a7fce99 galaxyBudsConfig.js:108-109 and
// galaxyBudsSocket.js:889-899 (0xA0 start, 0xA1 stop, no payload); derived-doc, GalaxyBudsClient
// 9896f5e SppMessageEnums.cs:190-191 and Gadgetbridge a0948ee GalaxyBudsProtocol.java:321-324. CRCs
// by an independent script.
const OUT_START: &str = "fd 03 00 a0 ea b5 dd";
const OUT_STOP: &str = "fd 03 00 a1 cb a5 dd";
// provenance: derived-doc, GalaxyBudsClient 9896f5e SppMessageReceiver.cs:79-80: the earbuds send
// the stop id when they stop. The empty payload is assumed; the decoder does not look at it.
const IN_STOPPED: &str = "fd 03 00 a1 cb a5 dd";
// provenance: the 0x60 push of the init fixture (derived-upstream, `_parseStatusUpdate` :507-524,
// c7d169b) with its wear byte 0x11: both earbuds worn.
const PUSH_WORN: &str = "fd 0b 00 60 00 47 41 00 00 11 28 00 21 e8 dd";

// provenance: the same push with the wear byte 0x22, both idle; CRC by the same script.
const PUSH_IDLE: &str = "fd 0b 00 60 00 47 41 00 00 22 28 00 d4 74 dd";

// provenance: the same push with the wear bytes 0x33 (both in the case) and 0x23 (the left one still
// out); CRCs by the same script.
const PUSH_CASED: &str = "fd 0b 00 60 00 47 41 00 00 33 28 00 87 00 dd";
const PUSH_ONE_CASED: &str = "fd 0b 00 60 00 47 41 00 00 23 28 00 e4 43 dd";

// provenance: derived-upstream, GalaxyBudsEarDetectionState (galaxyBudsConfig.js:134-140, c7d169b):
// left in the high half, right in the low half; 0 disconnected, 1 wearing, 2 idle, 3 case.
const IDLE: u8 = 0x22;
const CASED: u8 = 0x33;
const LEFT_WORN: u8 = 0x12;
const LEFT_DISCONNECTED: u8 = 0x02;
const RIGHT_UNKNOWN: u8 = 0x37;

/// The init exchange whose status has the wear byte `wear`, then `tail`, settled at 1 s.
async fn session(wear: u8, tail: &str) -> Harness {
    let mut payload = status_payload();
    payload[6] = wear;
    let mut h = start(&init_with(&payload, tail), None).await;
    h.init_done().await;
    h.at(1_000).await;
    h
}

fn find(action: FindAction) -> Setting {
    Setting::Galaxy(GalaxySetting::Find(action))
}

/// Waits for the battery level of a scripted push, delivered only once the `out` lines before it
/// were written.
async fn push_seen(h: &mut Harness) {
    h.until("the push", |s| {
        part_battery(s, Part::Left).and_then(Reading::value) == Some(&battery(71))
    })
    .await;
}

async fn no_mismatch(h: &Harness, at: u64) {
    h.at(at).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn a_start_is_sent_once_and_never_confirmed() {
    let tail = format!("1000 out {OUT_START}\n1500 in {PUSH_IDLE}\n");
    let mut h = session(IDLE, &tail).await;
    let answer = h.set(find(FindAction::Start)).await.await.unwrap();
    assert_eq!(answer, Ok(WriteOutcome::NotConfirmed));
    push_seen(&mut h).await;
    no_mismatch(&h, 30_000).await;
}

#[tokio::test(start_paused = true)]
async fn a_start_is_refused_unless_both_earbuds_are_known_to_be_out() {
    for (wear, reason) in [
        (LEFT_WORN, WORN),
        (LEFT_DISCONNECTED, WEAR_NOT_KNOWN),
        (RIGHT_UNKNOWN, WEAR_NOT_KNOWN),
    ] {
        let h = session(wear, "").await;
        let answer = h.set(find(FindAction::Start)).await.await.unwrap();
        assert_eq!(
            answer,
            Err(ApiError::NotSupported { reason }),
            "{wear:#04x}"
        );
        no_mismatch(&h, 10_000).await;
    }
}

// The readings that say nothing about now: none at all, an unread one and one of an earlier link.
#[test]
fn a_wear_reading_that_is_not_current_is_not_known() {
    let part = |part, reading| PartReading { part, reading };
    let idle = |freshness| Reading::Value {
        value: WearState::Idle,
        freshness,
    };
    let unknown = Err(ApiError::NotSupported {
        reason: WEAR_NOT_KNOWN,
    });
    assert_eq!(not_worn(&[]), unknown);
    let right = part(Part::Right, idle(live_at(1)));
    let unread = part(Part::Left, Reading::Error(ReadError::NoReply));
    assert_eq!(not_worn(&[unread, right.clone()]), unknown);
    let old = part(Part::Left, idle(Freshness::Stale { since: ms(1) }));
    assert_eq!(not_worn(&[old, right.clone()]), unknown);
    let now = part(Part::Left, idle(snapshot_at(1)));
    assert_eq!(not_worn(&[now, right]), Ok(()));
}

// provenance: which models start with 0xA6 only, `dc-protocol` `galaxy/messages/find.rs`.
#[test]
fn a_model_with_only_the_worn_start_is_refused_with_that_reason() {
    use dc_protocol::galaxy::messages::{FIND_ONLY_WHILE_WORN, Request};

    use crate::session::galaxy::write::request_for;

    let model = GALAXY_MODELS
        .iter()
        .find(|m| m.id == GalaxyModelId::Buds3Pro)
        .unwrap();
    let mut s = DeviceSnapshot::not_connected(
        DeviceId::from_bytes(ID),
        None,
        Some(model.name),
        Some(dc_core::DeviceClass::Earbuds),
    );
    galaxy_unreadable(&mut s, model, &ReadError::NotConnected);
    let readings = s.galaxy.unwrap();
    assert_eq!(
        request_for(&GalaxySetting::Find(FindAction::Start), &readings, model),
        Err(ApiError::NotSupported {
            reason: FIND_ONLY_WHILE_WORN
        })
    );
    // a stop goes to every model, whatever is known about wear
    assert_eq!(
        request_for(&GalaxySetting::Find(FindAction::Stop), &readings, model),
        Ok(Request::Find(false))
    );
}

// A stop needs no start of ours and no wear reading.
#[tokio::test(start_paused = true)]
async fn a_stop_is_confirmed_by_the_earbuds_own_stop() {
    let tail = format!("1000 out {OUT_STOP}\n1100 in {IN_STOPPED}\n");
    let h = session(LEFT_WORN, &tail).await;
    let answer = h.set(find(FindAction::Stop)).await.await.unwrap();
    assert_eq!(answer, Ok(WriteOutcome::Confirmed));
    no_mismatch(&h, 30_000).await;
}

#[tokio::test(start_paused = true)]
async fn a_stop_the_earbuds_do_not_answer_is_not_confirmed_and_not_sent_again() {
    let tail = format!("1000 out {OUT_STOP}\n1500 in {PUSH_IDLE}\n");
    let mut h = session(IDLE, &tail).await;
    let answer = h.set(find(FindAction::Stop)).await.await.unwrap();
    assert_eq!(answer, Ok(WriteOutcome::NotConfirmed));
    push_seen(&mut h).await;
    no_mismatch(&h, 30_000).await;
}

// Worn while they beep: one stop, however often they say so.
#[tokio::test(start_paused = true)]
async fn an_earbud_put_in_while_beeping_sends_one_stop() {
    let tail = format!(
        "1000 out {OUT_START}\n2000 in {PUSH_WORN}\n2000 out {OUT_STOP}\n2500 in {PUSH_WORN}\n\
         2600 in {IN_STOPPED}\n3000 in {PUSH_WORN}\n"
    );
    let h = session(IDLE, &tail).await;
    let answer = h.set(find(FindAction::Start)).await.await.unwrap();
    assert_eq!(answer, Ok(WriteOutcome::NotConfirmed));
    // the push of 2500 ms is delivered only once the stop was written
    h.at(2_550).await;
    let wear = h.state.borrow().galaxy.clone().unwrap().wear;
    for part in wear {
        assert_eq!(
            part.reading,
            Reading::Value {
                value: WearState::Wearing,
                freshness: live_at(2500),
            }
        );
    }
    no_mismatch(&h, 30_000).await;
}

#[tokio::test(start_paused = true)]
async fn an_earbud_put_in_with_nothing_beeping_sends_nothing() {
    let h = session(IDLE, &format!("2000 in {PUSH_WORN}\n")).await;
    no_mismatch(&h, 30_000).await;
}

// It ends with the earbuds' answer, which is delivered only once the stop was written.
#[tokio::test(start_paused = true)]
async fn closing_stops_the_beeping_first() {
    let tail = format!("1000 out {OUT_START}\n1500 out {OUT_STOP}\n1600 in {IN_STOPPED}\n");
    let h = session(IDLE, &tail).await;
    h.set(find(FindAction::Start)).await.await.unwrap().unwrap();
    h.at(1_500).await;
    let asked = Instant::now();
    h.commands.send(SessionCommand::Close).await.unwrap();
    let (_, transport, end) = h.ended().await;
    assert!(end.initialised);
    // over at 1600 ms, not after the one second it waits at most
    let took = asked.elapsed();
    assert!(took >= Duration::from_millis(100), "{took:?}");
    assert!(took < Duration::from_secs(1), "{took:?}");
    assert_eq!(transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn closing_does_not_wait_longer_than_a_second_for_the_answer() {
    let tail = format!("1000 out {OUT_START}\n1500 out {OUT_STOP}\n");
    let h = session(IDLE, &tail).await;
    h.set(find(FindAction::Start)).await.await.unwrap().unwrap();
    h.at(1_500).await;
    let asked = Instant::now();
    h.commands.send(SessionCommand::Close).await.unwrap();
    let (_, transport, _) = h.ended().await;
    assert!(asked.elapsed() <= Duration::from_millis(1_100));
    assert_eq!(transport.mismatches(), Vec::<String>::new());
}

// Nothing beeps: the link closes with no frame.
#[tokio::test(start_paused = true)]
async fn closing_with_nothing_beeping_sends_nothing() {
    let h = session(IDLE, "").await;
    h.commands.send(SessionCommand::Close).await.unwrap();
    let (_, transport, _) = h.ended().await;
    assert_eq!(transport.mismatches(), Vec::<String>::new());
}

// ---- what the snapshot says of the sound ----

fn sound(s: &DeviceSnapshot) -> FindSound {
    s.galaxy.as_ref().unwrap().find
}

// The times are the fixture's: the start at 1000 ms, the earbuds' own stop at 2100 ms.
#[tokio::test(start_paused = true)]
async fn the_snapshot_says_what_was_sent_until_the_earbuds_stop() {
    let tail = format!("1000 out {OUT_START}\n2000 out {OUT_STOP}\n2100 in {IN_STOPPED}\n");
    let mut h = session(IDLE, &tail).await;
    assert_eq!(sound(&h.state.borrow()), FindSound::Quiet);
    h.set(find(FindAction::Start)).await.await.unwrap().unwrap();
    assert_eq!(sound(&h.state.borrow()), FindSound::Sent { at: ms(1000) });
    h.at(2_000).await;
    let stop = h.set(find(FindAction::Stop)).await;
    h.until("the stop on its way", |s| {
        sound(s)
            == FindSound::Stopping {
                sent_at: ms(1000),
                accepted: false,
            }
    })
    .await;
    assert_eq!(stop.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(sound(&h.state.borrow()), FindSound::Quiet);
}

#[tokio::test(start_paused = true)]
async fn a_stop_that_is_not_confirmed_stays_in_the_snapshot() {
    let tail = format!("1000 out {OUT_START}\n2000 out {OUT_STOP}\n");
    let h = session(IDLE, &tail).await;
    h.set(find(FindAction::Start)).await.await.unwrap().unwrap();
    h.at(2_000).await;
    let answer = h.set(find(FindAction::Stop)).await.await.unwrap();
    assert_eq!(answer, Ok(WriteOutcome::NotConfirmed));
    let sent_at = ms(1000);
    assert_eq!(
        sound(&h.state.borrow()),
        FindSound::StopNotConfirmed { sent_at }
    );
    no_mismatch(&h, 30_000).await;
}

// The 0xA1 of that stop would be taken for the end of the new beeping.
#[tokio::test(start_paused = true)]
async fn a_start_is_refused_while_a_stop_waits_for_its_answer() {
    let h = session(IDLE, &format!("1000 out {OUT_STOP}\n")).await;
    let stop = h.set(find(FindAction::Stop)).await;
    let start = h.set(find(FindAction::Start)).await;
    assert_eq!(start.await.unwrap(), Err(ApiError::WritePending));
    assert_eq!(stop.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    no_mismatch(&h, 30_000).await;
}

// provenance: derived-upstream, setNCModes :727-731 ([1] is noise reduction), c7d169b, as
// `writes.rs`; the device never answers it, so the write is in flight when the stop is asked for.
#[tokio::test(start_paused = true)]
async fn a_stop_does_not_wait_behind_a_write() {
    const SET_NOISE_REDUCTION: &str = "fd 04 00 78 01 d1 91 dd";
    let tail = format!(
        "1000 out {OUT_START}\n1000 out {SET_NOISE_REDUCTION}\n1000 out {OUT_STATUS}\n\
         1500 out {OUT_STOP}\n1600 in {IN_STOPPED}\n"
    );
    let h = session(IDLE, &tail).await;
    h.set(find(FindAction::Start)).await.await.unwrap().unwrap();
    let mode = GalaxySetting::NoiseControl(crate::NoiseControl::NoiseReduction);
    let mut write = h.set(Setting::Galaxy(mode)).await;
    h.at(1_500).await;
    let answer = h.set(find(FindAction::Stop)).await.await.unwrap();
    assert_eq!(answer, Ok(WriteOutcome::Confirmed));
    assert!(write.try_recv().is_err(), "the write still waits");
    no_mismatch(&h, 1_700).await;
}

#[tokio::test(start_paused = true)]
async fn a_link_that_drops_leaves_the_sound_in_the_snapshot() {
    let mut payload = status_payload();
    payload[6] = IDLE;
    let text = init_with(&payload, &format!("1000 out {OUT_START}\n"));
    let mut h = start(&text, Some(3_000)).await;
    h.init_done().await;
    h.at(1_000).await;
    h.set(find(FindAction::Start)).await.await.unwrap().unwrap();
    let (mut s, _, _) = h.ended().await;
    let sent_at = ms(1000);
    assert_eq!(sound(&s), FindSound::LinkEnded { sent_at });
    // Nothing can be read any more, but they may go on ringing.
    galaxy_unreadable(&mut s, pro(), &ReadError::ControlChannelBusy);
    assert_eq!(sound(&s), FindSound::LinkEnded { sent_at });
}

// A stop asked for just before the close is waited for, not sent again.
#[tokio::test(start_paused = true)]
async fn closing_waits_for_a_stop_already_sent() {
    let tail = format!("1000 out {OUT_START}\n1500 out {OUT_STOP}\n1600 in {IN_STOPPED}\n");
    let h = session(IDLE, &tail).await;
    h.set(find(FindAction::Start)).await.await.unwrap().unwrap();
    h.at(1_500).await;
    let stop = h.set(find(FindAction::Stop)).await;
    h.commands.send(SessionCommand::Close).await.unwrap();
    assert_eq!(stop.await.unwrap(), Ok(WriteOutcome::Confirmed));
    let (s, transport, _) = h.ended().await;
    assert_eq!(sound(&s), FindSound::Quiet);
    assert_eq!(transport.mismatches(), Vec::<String>::new());
}

// provenance: the coordinator's ruling of 2026-12-21: Stop can be pressed again at any time, and both
// presses have the earbuds' one answer.
#[tokio::test(start_paused = true)]
async fn a_second_stop_is_sent_while_the_first_waits() {
    let tail = format!(
        "1000 out {OUT_START}\n2000 out {OUT_STOP}\n2500 out {OUT_STOP}\n2600 in {IN_STOPPED}\n"
    );
    let h = session(IDLE, &tail).await;
    h.set(find(FindAction::Start)).await.await.unwrap().unwrap();
    h.at(2_000).await;
    let first = h.set(find(FindAction::Stop)).await;
    h.at(2_500).await;
    let second = h.set(find(FindAction::Stop)).await;
    assert_eq!(second.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(first.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(sound(&h.state.borrow()), FindSound::Quiet);
    no_mismatch(&h, 30_000).await;
}

// After a stop that was given up: a later stop, or the earbuds' own word at any time, ends it.
#[tokio::test(start_paused = true)]
async fn a_stop_that_was_given_up_can_be_ended_later() {
    let tail = format!("1000 out {OUT_START}\n2000 out {OUT_STOP}\n20000 in {IN_STOPPED}\n");
    let h = session(IDLE, &tail).await;
    h.set(find(FindAction::Start)).await.await.unwrap().unwrap();
    h.at(2_000).await;
    let answer = h.set(find(FindAction::Stop)).await.await.unwrap();
    assert_eq!(answer, Ok(WriteOutcome::NotConfirmed));
    no_mismatch(&h, 20_100).await;
    assert_eq!(sound(&h.state.borrow()), FindSound::Quiet);

    let tail = format!(
        "1000 out {OUT_START}\n2000 out {OUT_STOP}\n20000 out {OUT_STOP}\n20100 in {IN_STOPPED}\n"
    );
    let h = session(IDLE, &tail).await;
    h.set(find(FindAction::Start)).await.await.unwrap().unwrap();
    h.at(2_000).await;
    let answer = h.set(find(FindAction::Stop)).await.await.unwrap();
    assert_eq!(answer, Ok(WriteOutcome::NotConfirmed));
    h.at(20_000).await;
    let answer = h.set(find(FindAction::Stop)).await.await.unwrap();
    assert_eq!(answer, Ok(WriteOutcome::Confirmed));
    assert_eq!(sound(&h.state.borrow()), FindSound::Quiet);
}

// provenance: the coordinator's ruling of 2026-12-22 (hearing safety), which changes the one of
// 2026-12-21: both back in the case is no proof of silence, so one stop goes out; until then the state
// just ended there. One earbud in the case is not enough. A stop they never confirm does not hold up
// the next start: the state ends when it is given up.
#[tokio::test(start_paused = true)]
async fn both_earbuds_back_in_the_case_end_a_stop_that_was_not_confirmed() {
    let tail = format!(
        "1000 out {OUT_START}\n2000 out {OUT_STOP}\n20000 in {PUSH_ONE_CASED}\n\
         21000 in {PUSH_CASED}\n21000 out {OUT_STOP}\n22000 in {PUSH_CASED}\n\
         30000 in {PUSH_IDLE}\n31000 in {PUSH_CASED}\n40000 out {OUT_START}\n"
    );
    let h = session(IDLE, &tail).await;
    h.set(find(FindAction::Start)).await.await.unwrap().unwrap();
    h.at(2_000).await;
    let answer = h.set(find(FindAction::Stop)).await.await.unwrap();
    assert_eq!(answer, Ok(WriteOutcome::NotConfirmed));
    h.at(20_500).await;
    let sent_at = ms(1000);
    assert_eq!(
        sound(&h.state.borrow()),
        FindSound::StopNotConfirmed { sent_at }
    );
    no_mismatch(&h, 21_500).await;
    assert!(matches!(
        sound(&h.state.borrow()),
        FindSound::Stopping { .. }
    ));
    no_mismatch(&h, 26_500).await;
    assert_eq!(sound(&h.state.borrow()), FindSound::Quiet);
    // Out and in again: that stop is not repeated, and a start is taken.
    no_mismatch(&h, 40_000).await;
    let answer = h.set(find(FindAction::Start)).await.await.unwrap();
    assert_eq!(answer, Ok(WriteOutcome::NotConfirmed));
    no_mismatch(&h, 41_000).await;
}

// provenance: the same ruling: the audit's case. No stop was pressed; they went in the case, came out
// and one went into an ear.
#[tokio::test(start_paused = true)]
async fn the_case_sends_a_stop_and_an_earbud_put_in_later_sends_one_more() {
    let tail = format!(
        "1000 out {OUT_START}\n2000 in {PUSH_CASED}\n2000 out {OUT_STOP}\n10000 in {PUSH_IDLE}\n\
         11000 in {PUSH_WORN}\n11000 out {OUT_STOP}\n12000 in {PUSH_WORN}\n20000 in {IN_STOPPED}\n\
         21000 in {PUSH_IDLE}\n22000 in {PUSH_WORN}\n"
    );
    let h = session(IDLE, &tail).await;
    h.set(find(FindAction::Start)).await.await.unwrap().unwrap();
    h.at(10_500).await;
    assert_eq!(sound(&h.state.borrow()), FindSound::Quiet);
    // It may ring in an ear: the pages say so again, with their Stop.
    no_mismatch(&h, 17_000).await;
    let sent_at = ms(1000);
    assert_eq!(
        sound(&h.state.borrow()),
        FindSound::StopNotConfirmed { sent_at }
    );
    // Their own word ends it: nothing more is sent.
    no_mismatch(&h, 30_000).await;
    assert_eq!(sound(&h.state.borrow()), FindSound::Quiet);
}

#[tokio::test(start_paused = true)]
async fn the_answer_to_the_stop_of_the_case_ends_it() {
    let tail = format!(
        "1000 out {OUT_START}\n2000 in {PUSH_CASED}\n2000 out {OUT_STOP}\n2100 in {IN_STOPPED}\n\
         3000 in {PUSH_WORN}\n"
    );
    let h = session(IDLE, &tail).await;
    h.set(find(FindAction::Start)).await.await.unwrap().unwrap();
    no_mismatch(&h, 2_500).await;
    assert_eq!(sound(&h.state.borrow()), FindSound::Quiet);
    no_mismatch(&h, 30_000).await;
}

// The link often ends with the case. The next one still stops them when one is worn.
#[tokio::test(start_paused = true)]
async fn a_stop_of_the_case_that_was_not_answered_is_remembered_on_the_next_link() {
    let mut payload = status_payload();
    payload[6] = IDLE;
    let tail = format!("1000 out {OUT_START}\n2000 in {PUSH_CASED}\n2000 out {OUT_STOP}\n");
    let mut h = start(&init_with(&payload, &tail), Some(3_000)).await;
    h.init_done().await;
    h.at(1_000).await;
    h.set(find(FindAction::Start)).await.await.unwrap().unwrap();
    let (left, _, _) = h.ended().await;
    assert_eq!(sound(&left), FindSound::Quiet);

    let tail = format!("2000 in {PUSH_WORN}\n2000 out {OUT_STOP}\n2100 in {IN_STOPPED}\n");
    let mut h = start_after(left, &init_with(&payload, &tail)).await;
    h.init_done().await;
    no_mismatch(&h, 2_050).await;
    assert!(matches!(
        sound(&h.state.borrow()),
        FindSound::Stopping { .. }
    ));
    no_mismatch(&h, 30_000).await;
    assert_eq!(sound(&h.state.borrow()), FindSound::Quiet);
}

// ---- a wear code nobody knows ----
// provenance: the coordinator's ruling of 2026-12-22 (hearing safety): the earbud may be in an ear, so
// it is treated as one that goes in. Code 0, not connected, is not: a lost earbud may be out of range,
// and a stop would end the search. The codes are BudsLink's 0 to 4 (galaxyBudsConfig.js, a7fce99).
#[tokio::test(start_paused = true)]
async fn an_unknown_wear_code_while_beeping_sends_one_stop() {
    let (odd, worn) = (push_wear(RIGHT_UNKNOWN), push_wear(LEFT_WORN));
    let tail = format!(
        "1000 out {OUT_START}\n2000 in {odd}\n2000 out {OUT_STOP}\n3000 in {odd}\n\
         10000 in {odd}\n11000 in {worn}\n11000 out {OUT_STOP}\n11100 in {IN_STOPPED}\n\
         12000 in {odd}\n"
    );
    let h = session(IDLE, &tail).await;
    h.set(find(FindAction::Start)).await.await.unwrap().unwrap();
    no_mismatch(&h, 30_000).await;
    assert_eq!(sound(&h.state.borrow()), FindSound::Quiet);
}

#[tokio::test(start_paused = true)]
async fn an_earbud_that_is_not_connected_does_not_end_the_search() {
    let away = push_wear(LEFT_DISCONNECTED);
    let h = session(IDLE, &format!("1000 out {OUT_START}\n2000 in {away}\n")).await;
    h.set(find(FindAction::Start)).await.await.unwrap().unwrap();
    no_mismatch(&h, 30_000).await;
    assert_eq!(sound(&h.state.borrow()), FindSound::Sent { at: ms(1000) });
}

// Started in the case: that they are still there says nothing about the sound.
#[tokio::test(start_paused = true)]
async fn earbuds_that_were_in_the_case_all_along_do_not_end_the_sound() {
    let tail = format!("1000 out {OUT_START}\n2000 in {PUSH_CASED}\n");
    let h = session(CASED, &tail).await;
    h.set(find(FindAction::Start)).await.await.unwrap().unwrap();
    no_mismatch(&h, 3_000).await;
    assert_eq!(sound(&h.state.borrow()), FindSound::Sent { at: ms(1000) });
}

// ---- the 0xA1 of an earlier stop, and a stop that must come first ----
// provenance: the coordinator's rulings of 2026-12-21 (hearing safety): an 0xA1 that may be the late
// answer to a stop sent before the start does not end the new sound. The frames are those above; the
// times are ours.

/// A start at 1000 ms and a stop at 2000 ms that is given up, then a second start at 10 s.
async fn started_again(tail: &str) -> Harness {
    let tail = format!("1000 out {OUT_START}\n2000 out {OUT_STOP}\n10000 out {OUT_START}\n{tail}");
    let h = session(IDLE, &tail).await;
    h.set(find(FindAction::Start)).await.await.unwrap().unwrap();
    h.at(2_000).await;
    let answer = h.set(find(FindAction::Stop)).await.await.unwrap();
    assert_eq!(answer, Ok(WriteOutcome::NotConfirmed));
    h.at(10_000).await;
    let answer = h.set(find(FindAction::Start)).await.await.unwrap();
    assert_eq!(answer, Ok(WriteOutcome::NotConfirmed));
    h
}

fn sent_again() -> FindSound {
    FindSound::Sent { at: ms(10_000) }
}

// The stop when one is worn still goes out after it, and its answer ends the sound.
#[tokio::test(start_paused = true)]
async fn the_late_answer_of_an_old_stop_does_not_end_a_new_sound() {
    let h = started_again(&format!(
        "11000 in {IN_STOPPED}\n12000 in {PUSH_WORN}\n12000 out {OUT_STOP}\n\
         12100 in {IN_STOPPED}\n"
    ))
    .await;
    h.at(11_500).await;
    assert_eq!(sound(&h.state.borrow()), sent_again());
    no_mismatch(&h, 13_000).await;
    assert_eq!(sound(&h.state.borrow()), FindSound::Quiet);
}

// Once the old answer came, the next one nobody asked for ends the sound.
#[tokio::test(start_paused = true)]
async fn an_unasked_stop_ends_the_sound_once_no_old_stop_is_open() {
    let h = started_again(&format!("11000 in {IN_STOPPED}\n12000 in {IN_STOPPED}\n")).await;
    h.at(11_500).await;
    assert_eq!(sound(&h.state.borrow()), sent_again());
    h.at(12_500).await;
    assert_eq!(sound(&h.state.borrow()), FindSound::Quiet);

    let tail = format!("1000 out {OUT_START}\n2000 in {IN_STOPPED}\n");
    let h = session(IDLE, &tail).await;
    h.set(find(FindAction::Start)).await.await.unwrap().unwrap();
    no_mismatch(&h, 2_500).await;
    assert_eq!(sound(&h.state.borrow()), FindSound::Quiet);
}

// Two stops, one answer: the other may still come, after the next start.
#[tokio::test(start_paused = true)]
async fn every_stop_without_an_answer_counts() {
    let tail = format!(
        "1000 out {OUT_START}\n2000 out {OUT_STOP}\n2500 out {OUT_STOP}\n2600 in {IN_STOPPED}\n\
         3000 out {OUT_START}\n3100 in {IN_STOPPED}\n4000 in {IN_STOPPED}\n"
    );
    let h = session(IDLE, &tail).await;
    h.set(find(FindAction::Start)).await.await.unwrap().unwrap();
    h.at(2_000).await;
    let _first = h.set(find(FindAction::Stop)).await;
    h.at(2_500).await;
    let second = h.set(find(FindAction::Stop)).await;
    assert_eq!(second.await.unwrap(), Ok(WriteOutcome::Confirmed));
    h.at(3_000).await;
    h.set(find(FindAction::Start)).await.await.unwrap().unwrap();
    h.at(3_500).await;
    let at = ms(3000);
    assert_eq!(sound(&h.state.borrow()), FindSound::Sent { at });
    no_mismatch(&h, 4_500).await;
    assert_eq!(sound(&h.state.borrow()), FindSound::Quiet);
}

// The old answer was lost: the first 0xA1 may be it, so the stop is not confirmed; the next stop is.
#[tokio::test(start_paused = true)]
async fn a_stop_pressed_again_is_confirmed_when_the_old_answer_never_came() {
    let h = started_again(&format!(
        "11000 out {OUT_STOP}\n11100 in {IN_STOPPED}\n20000 out {OUT_STOP}\n\
         20100 in {IN_STOPPED}\n"
    ))
    .await;
    h.at(11_000).await;
    let answer = h.set(find(FindAction::Stop)).await.await.unwrap();
    assert_eq!(answer, Ok(WriteOutcome::NotConfirmed));
    let sent_at = ms(10_000);
    assert_eq!(
        sound(&h.state.borrow()),
        FindSound::StopNotConfirmed { sent_at }
    );
    h.at(20_000).await;
    let answer = h.set(find(FindAction::Stop)).await.await.unwrap();
    assert_eq!(answer, Ok(WriteOutcome::Confirmed));
    assert_eq!(sound(&h.state.borrow()), FindSound::Quiet);
    no_mismatch(&h, 30_000).await;
}

#[tokio::test(start_paused = true)]
async fn the_case_ends_a_new_sound_though_an_old_stop_is_open() {
    // The stop of the case (ruling of 2026-12-22) has no answer here.
    let h = started_again(&format!("11000 in {PUSH_CASED}\n11000 out {OUT_STOP}\n")).await;
    no_mismatch(&h, 16_500).await;
    assert_eq!(sound(&h.state.borrow()), FindSound::Quiet);
}

// Nothing shows that the earbuds cannot send the old answer on their next link.
#[tokio::test(start_paused = true)]
async fn an_old_stop_stays_open_on_the_next_link() {
    let tail = format!("1000 out {OUT_START}\n2000 out {OUT_STOP}\n");
    let mut payload = status_payload();
    payload[6] = IDLE;
    let mut h = start(&init_with(&payload, &tail), Some(9_000)).await;
    h.init_done().await;
    h.at(1_000).await;
    h.set(find(FindAction::Start)).await.await.unwrap().unwrap();
    h.at(2_000).await;
    let answer = h.set(find(FindAction::Stop)).await.await.unwrap();
    assert_eq!(answer, Ok(WriteOutcome::NotConfirmed));
    let (left, _, _) = h.ended().await;

    let tail = format!("1000 out {OUT_START}\n2000 in {IN_STOPPED}\n3000 in {IN_STOPPED}\n");
    let mut h = start_after(left, &init_with(&payload, &tail)).await;
    h.init_done().await;
    h.at(1_000).await;
    h.set(find(FindAction::Start)).await.await.unwrap().unwrap();
    h.at(2_500).await;
    assert_eq!(sound(&h.state.borrow()), FindSound::Sent { at: ms(1000) });
    no_mismatch(&h, 3_500).await;
    assert_eq!(sound(&h.state.borrow()), FindSound::Quiet);
}

// Both asked for while the first status is awaited: the stop goes out at once and the start never.
#[tokio::test(start_paused = true)]
async fn a_stop_cancels_a_start_that_was_not_sent_yet() {
    let mut payload = status_payload();
    payload[6] = IDLE;
    let text = init_with(&payload, &format!("1100 in {PUSH_IDLE}\n"));
    let text = text.replace("40 in ", &format!("20 out {OUT_STOP}\n40 in "));
    let mut h = start(&text, None).await;
    h.at(10).await;
    let start = h.set(find(FindAction::Start)).await;
    h.at(20).await;
    let stop = h.set(find(FindAction::Stop)).await;
    h.at(30).await;
    let answer = start.await.unwrap();
    assert!(
        matches!(answer, Err(ApiError::Refused { .. })),
        "{answer:?}"
    );
    assert_eq!(stop.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    push_seen(&mut h).await;
    no_mismatch(&h, 30_000).await;
}

// The last chance to stop them: one more goes out, though an earlier one was given up.
#[tokio::test(start_paused = true)]
async fn closing_sends_one_more_stop_after_one_that_was_not_confirmed() {
    for answered in [true, false] {
        let mut tail = format!("1000 out {OUT_START}\n2000 out {OUT_STOP}\n10000 out {OUT_STOP}\n");
        if answered {
            writeln!(tail, "10100 in {IN_STOPPED}").unwrap();
        }
        let h = session(IDLE, &tail).await;
        h.set(find(FindAction::Start)).await.await.unwrap().unwrap();
        h.at(2_000).await;
        let answer = h.set(find(FindAction::Stop)).await.await.unwrap();
        assert_eq!(answer, Ok(WriteOutcome::NotConfirmed));
        h.at(10_000).await;
        let asked = Instant::now();
        h.commands.send(SessionCommand::Close).await.unwrap();
        let (s, transport, _) = h.ended().await;
        // it waits for the answer, up to a second
        let expected = if answered { 100 } else { 1_000 };
        assert_eq!(asked.elapsed(), Duration::from_millis(expected));
        assert_eq!(sound(&s) == FindSound::Quiet, answered);
        assert_eq!(transport.mismatches(), Vec::<String>::new());
    }
}

// ---- an earbud put in after a stop that was not confirmed ----
// provenance: the coordinator's ruling of 2026-12-21 (hearing safety): while they may still ring, each
// time an earbud goes into an ear one more stop goes out. The frames are those above; the times are
// ours.

/// The wear push of [`PUSH_IDLE`] with another wear byte (its payload's sixth).
fn push_wear(wear: u8) -> String {
    frame_hex(0x60, &[0x00, 0x47, 0x41, 0x00, 0x00, wear, 0x28, 0x00])
}

/// A start at 1000 ms and a stop at 2000 ms that the earbuds do not answer, then `tail`; at 7.1 s.
async fn stop_given_up(tail: &str) -> Harness {
    let h = session(
        IDLE,
        &format!("1000 out {OUT_START}\n2000 out {OUT_STOP}\n{tail}"),
    )
    .await;
    h.set(find(FindAction::Start)).await.await.unwrap().unwrap();
    h.at(2_000).await;
    let answer = h.set(find(FindAction::Stop)).await.await.unwrap();
    assert_eq!(answer, Ok(WriteOutcome::NotConfirmed));
    h.at(7_100).await;
    h
}

fn may_ring(h: &Harness) -> bool {
    sound(&h.state.borrow()) == FindSound::StopNotConfirmed { sent_at: ms(1000) }
}

#[test]
fn the_wear_push_is_the_one_of_the_fixtures() {
    assert_eq!(push_wear(IDLE), PUSH_IDLE);
    assert_eq!(push_wear(0x11), PUSH_WORN);
}

// One for each time it goes in, none for a repeated report, and none once they said they stopped.
#[tokio::test(start_paused = true)]
async fn an_earbud_put_in_after_an_unconfirmed_stop_sends_one_more() {
    let h = stop_given_up(&format!(
        "10000 in {PUSH_WORN}\n10000 out {OUT_STOP}\n11000 in {PUSH_WORN}\n16000 in {PUSH_WORN}\n\
         17000 in {PUSH_IDLE}\n18000 in {PUSH_WORN}\n18000 out {OUT_STOP}\n18100 in {IN_STOPPED}\n\
         19000 in {PUSH_IDLE}\n20000 in {PUSH_WORN}\n"
    ))
    .await;
    assert!(may_ring(&h));
    h.at(12_000).await;
    assert!(matches!(
        sound(&h.state.borrow()),
        FindSound::Stopping { .. }
    ));
    no_mismatch(&h, 17_500).await;
    assert!(may_ring(&h), "given up, and nothing more was sent");
    no_mismatch(&h, 30_000).await;
    assert_eq!(sound(&h.state.borrow()), FindSound::Quiet);
}

// The other earbud goes in while the first stays in: that is an earbud going into an ear too.
#[tokio::test(start_paused = true)]
async fn the_second_earbud_put_in_sends_one_more_too() {
    let left = push_wear(LEFT_WORN);
    let h = stop_given_up(&format!(
        "10000 in {left}\n10000 out {OUT_STOP}\n16000 in {PUSH_WORN}\n16000 out {OUT_STOP}\n\
         16100 in {IN_STOPPED}\n"
    ))
    .await;
    no_mismatch(&h, 15_500).await;
    assert!(may_ring(&h));
    no_mismatch(&h, 30_000).await;
    assert_eq!(sound(&h.state.borrow()), FindSound::Quiet);
}

// Put in while the stop was awaited: that stop is not doubled; when it is given up one more goes
// out, and only one.
#[tokio::test(start_paused = true)]
async fn an_earbud_put_in_while_a_stop_waits_sends_one_more_when_it_is_given_up() {
    let h = stop_given_up(&format!(
        "3000 in {PUSH_WORN}\n7000 out {OUT_STOP}\n13000 in {PUSH_WORN}\n"
    ))
    .await;
    assert!(matches!(
        sound(&h.state.borrow()),
        FindSound::Stopping { .. }
    ));
    no_mismatch(&h, 30_000).await;
    assert!(may_ring(&h));
}

// Out again before the stop was given up, or in before the stop was sent: nothing more.
#[tokio::test(start_paused = true)]
async fn a_stop_that_is_given_up_sends_nothing_without_an_earbud_put_in_meanwhile() {
    let h = stop_given_up(&format!("3000 in {PUSH_WORN}\n4000 in {PUSH_IDLE}\n")).await;
    no_mismatch(&h, 30_000).await;
    assert!(may_ring(&h));

    let tail = format!("1000 out {OUT_START}\n2000 in {PUSH_WORN}\n2000 out {OUT_STOP}\n");
    let h = session(IDLE, &tail).await;
    h.set(find(FindAction::Start)).await.await.unwrap().unwrap();
    no_mismatch(&h, 30_000).await;
    assert!(may_ring(&h));
}

// Each of these stops may be answered late, so each counts: two late answers do not end a new sound.
#[tokio::test(start_paused = true)]
async fn the_stops_sent_when_worn_count_as_open_too() {
    let h = stop_given_up(&format!(
        "8000 in {PUSH_WORN}\n8000 out {OUT_STOP}\n14000 in {PUSH_IDLE}\n15000 out {OUT_START}\n\
         16000 in {IN_STOPPED}\n17000 in {IN_STOPPED}\n18000 in {IN_STOPPED}\n"
    ))
    .await;
    h.at(15_000).await;
    h.set(find(FindAction::Start)).await.await.unwrap().unwrap();
    h.at(17_500).await;
    let at = ms(15_000);
    assert_eq!(sound(&h.state.borrow()), FindSound::Sent { at });
    no_mismatch(&h, 18_500).await;
    assert_eq!(sound(&h.state.borrow()), FindSound::Quiet);
}
