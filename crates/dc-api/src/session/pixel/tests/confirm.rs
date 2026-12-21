//! What ends a write (rule H5), what a late answer does, and the silence probe (rule H6).
//!
//! The order of the messages is observed: Pixel Buds Pro 2, `release_4.467` and `release_5.203`
//! (`dc-protocol`, `pixel/captures/*.txt`). The frames are on channel 18 and were laid out like the
//! captured ones by an independent script, with the CRC-32 computed there.

use dc_core::LinkState;
use dc_protocol::pixel::messages::{AncState, NoiseMode};

use super::*;
use crate::Silence;

// the answer to a write (call id 101): a response with status 9
pub(super) const W_REFUSED: &str =
    "7e 00 2b 03 08 01 10 12 1d ea 71 de 7d 5e 25 1d 9a 8c 9e 2a 00 30 09 38 65 21 a6 e2 79 7e";
// a settings push with call id 0, ANC state 1
pub(super) const PUSH_ANC1: &str = "7e 00 2b 03 08 07 10 12 1d ea 71 de 7d 5e 25 f5 ad 21 28 2a 04 22 02 68 01 30 00 38 00 25 26 03 bd 7e";
// a settings push with call id 0, ANC state 2
pub(super) const PUSH_ANC2: &str = "7e 00 2b 03 08 07 10 12 1d ea 71 de 7d 5e 25 f5 ad 21 28 2a 04 22 02 68 02 30 00 38 00 f5 5c a3 fa 7e";
// a read-back (call id 102): ANC state 0, no mode right now
pub(super) const RB_NONE: &str = "7e 00 2b 03 08 01 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 04 22 02 68 00 30 00 38 66 ca 90 75 63 7e";
// ReadSetting 13 with call id 101
pub(super) const READ_13_AGAIN: &str = "7e 00 2b 03 08 00 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 02 20 0d 30 00 38 65 3c 22 cc 8d 7e";
// its answer, ANC state 4
pub(super) const ANC4_101: &str = "7e 00 2b 03 08 01 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 04 22 02 68 04 30 00 38 65 b0 67 fc 0f 7e";
// SubscribeRuntimeInfo, call id 0
pub(super) const SUB_RUNTIME_0: &str =
    "7e 00 2b 03 08 00 10 12 1d ea 71 de 7d 5e 25 90 82 1e e6 2a 00 30 00 38 00 39 c7 c8 2a 7e";
// observed: the answer to it in CAP-062 (captures/pro2_android.txt), with channel 18 for 19 and the CRC-32
// computed again: both buds 100%, no case.
pub(super) const RUNTIME_0: &str = "7e 80 a3 03 2a 18 18 00 32 0c 12 04 08 64 10 01 1a 04 08 64 10 01 3a 06 08 00 10 00 18 00 08 07 10 12 1d ea 71 de 7d 5e 25 90 82 1e e6 e2 a0 2a ed 7e";

fn off() -> PixelSetting {
    PixelSetting::NoiseControl(NoiseMode::Off)
}

/// The noise state and how the write of Off at 500 ms ended, with `tail` after the init exchange.
async fn write_off(tail: &[(u64, Dir, &str)]) -> (AncState, Result<WriteOutcome, ApiError>) {
    let mut h = start(&init(0, &[], tail), None).await;
    h.init_done().await;
    h.at(500).await;
    let outcome = h.set(off()).await.await.unwrap();
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
    let s = h.state.borrow().clone();
    let held = match pixel(&s).noise_control.value().unwrap() {
        WriteState::Confirmed(held) => *held,
        WriteState::NotConfirmed { last_confirmed, .. } => *last_confirmed,
        WriteState::Pending { .. } => panic!("still pending"),
    };
    (held, outcome)
}

const OFF: AncState = AncState::Known(NoiseMode::Off);
const CANCELLING: AncState = AncState::Known(NoiseMode::NoiseCancelling);

// observed: the first change in captures/pro2_budslink.txt: a report, then the answer and another report
// in one chunk, then the read-back.
#[tokio::test(start_paused = true)]
async fn a_change_reported_before_its_answer_is_confirmed_by_the_read_back() {
    let answer = format!("{W_OK} {PUSH_ANC1}");
    let tail = [
        (500, Dir::Out, W_ANC1),
        (539, Dir::In, PUSH_ANC1),
        (560, Dir::In, &answer),
        (561, Dir::Out, RB_13),
        (600, Dir::In, RB_ANC1),
    ];
    assert_eq!(write_off(&tail).await, (OFF, Ok(WriteOutcome::Confirmed)));
}

// A device that only acknowledges: the answer alone, even with the wanted state reported, confirms
// nothing.
#[tokio::test(start_paused = true)]
async fn an_answer_alone_confirms_nothing() {
    let tail = [
        (500, Dir::Out, W_ANC1),
        (540, Dir::In, W_OK),
        (541, Dir::Out, RB_13),
    ];
    let ended = Ok(WriteOutcome::NotConfirmed);
    assert_eq!(write_off(&tail).await, (CANCELLING, ended.clone()));
    let tail = [(500, Dir::Out, W_ANC1), (520, Dir::In, PUSH_ANC1)];
    assert_eq!(write_off(&tail).await, (OFF, ended));
}

// A failed change stays told when the old state is reported again, until the new one is.
#[tokio::test(start_paused = true)]
async fn a_failed_change_is_told_until_the_state_comes() {
    let tail = [
        (500, Dir::Out, W_ANC1),
        (540, Dir::In, W_OK),
        (541, Dir::Out, RB_13),
        (600, Dir::In, RB_ANC2),
        (1000, Dir::In, PUSH_ANC2),
        (2000, Dir::In, PUSH_ANC1),
    ];
    let mut h = start(&init(0, &[], &tail), None).await;
    h.init_done().await;
    h.at(500).await;
    let outcome = h.set(off()).await.await.unwrap();
    assert_eq!(outcome, Ok(WriteOutcome::NotConfirmed));
    h.at(1500).await;
    let shown = |h: &Harness| pixel(&h.state.borrow()).noise_control.value().cloned();
    assert_eq!(
        shown(&h),
        Some(WriteState::NotConfirmed {
            requested: OFF,
            last_confirmed: CANCELLING
        })
    );
    h.at(2100).await;
    assert_eq!(shown(&h), Some(WriteState::Confirmed(OFF)));
}

// A device that sends old messages again: the answer to an earlier read and an old report end
// nothing, and the write is still confirmed by its own read-back.
#[tokio::test(start_paused = true)]
async fn old_messages_end_no_write() {
    let tail = [
        (500, Dir::Out, W_ANC1),
        (510, Dir::In, ANC2),
        (520, Dir::In, PUSH_ANC2),
        (540, Dir::In, W_OK),
        (541, Dir::Out, RB_13),
        (550, Dir::In, ANC2),
        (560, Dir::In, PUSH_ANC2),
        (600, Dir::In, RB_ANC1),
    ];
    assert_eq!(write_off(&tail).await, (OFF, Ok(WriteOutcome::Confirmed)));
}

// A device that answers late: the first write ran out, and its answers do not confirm the second.
#[tokio::test(start_paused = true)]
async fn late_answers_do_not_confirm_the_next_write() {
    let tail = [
        (500, Dir::Out, W_ANC1),
        (3600, Dir::Out, W2_ANC3),
        (3700, Dir::In, W_OK),
        (3710, Dir::In, RB_ANC1),
    ];
    let mut h = start(&init(0, &[], &tail), None).await;
    h.init_done().await;
    h.at(500).await;
    let first = h.set(off()).await.await.unwrap();
    assert_eq!(first, Ok(WriteOutcome::NotConfirmed));
    h.at(3600).await;
    let next = PixelSetting::NoiseControl(NoiseMode::Transparency);
    let second = h.set(next).await.await.unwrap();
    assert_eq!(second, Ok(WriteOutcome::NotConfirmed));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// observed: captures/pro2_android.txt: buds nobody wears refuse a noise mode with status 9, and have none.
#[tokio::test(start_paused = true)]
async fn a_refused_write_says_so() {
    let tail = [
        (500, Dir::Out, W_ANC1),
        (540, Dir::In, W_REFUSED),
        (541, Dir::Out, RB_13),
        (600, Dir::In, RB_NONE),
    ];
    let (held, ended) = write_off(&tail).await;
    assert_eq!(held, AncState::Unavailable);
    let Err(ApiError::Refused { reason }) = ended else {
        panic!("{ended:?}");
    };
    assert!(reason.starts_with("noise control is not available right now"));
}

// A read that timed out is asked with a new call id, so its late answer (noise cancelling) is not
// taken for the new one (adaptive).
#[tokio::test(start_paused = true)]
async fn a_late_answer_is_not_taken_by_the_next_read() {
    let text = format!(
        "# provenance: derived-upstream\n\
         0 in {SW_INFO}\n1 out {SUB_RUNTIME}\n2 out {SUB_SETTINGS}\n40 in {RUNTIME_FULL}\n\
         41 out {READ_12}\n80 in {GESTURE}\n81 out {READ_13}\n3082 out {READ_15}\n\
         3100 in {VOL_ON}\n3101 out {READ_16}\n3120 in {EQ_5300}\n3121 out {READ_18}\n\
         3140 in {LAST_SAVED}\n\
         5000 out {READ_12}\n5010 in {GESTURE}\n5011 out {READ_13_AGAIN}\n5020 in {ANC2}\n\
         5030 in {ANC4_101}\n5031 out {READ_15}\n5040 in {VOL_ON}\n5041 out {READ_16}\n"
    );
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.at(5000).await;
    h.refresh().await;
    h.at(5045).await;
    let s = h.state.borrow().clone();
    assert_eq!(
        pixel(&s).noise_control,
        confirmed(AncState::Known(NoiseMode::Adaptive), snapshot_at(5030))
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

/// The silence verdict at `t` ms, with the link up and nothing mismatched.
async fn silence_at(h: &Harness, t: u64) -> Silence {
    h.at(t).await;
    for _ in 0..20 {
        tokio::task::yield_now().await;
    }
    let s = h.state.borrow().clone();
    assert!(matches!(s.link, LinkState::Connected { .. }), "at {t}");
    assert_eq!(h.transport.mismatches(), Vec::<String>::new(), "at {t}");
    s.silence
}

// The buds answer the request with their batteries. That they do so on an idle link is in the notes on
// CAP-063 and CAP-079 (`docs/pixel-id-audit.md`); those repeats are not published as single frames.
#[tokio::test(start_paused = true)]
async fn quiet_buds_are_asked_once_and_their_answer_counts() {
    let tail = [
        (60_240, Dir::Out, SUB_RUNTIME_0),
        (60_300, Dir::In, RUNTIME_0),
    ];
    let mut h = start(&init(0, &[], &tail), None).await;
    h.init_done().await;
    assert_eq!(silence_at(&h, 66_000).await, Silence::Answering);
    let s = h.state.borrow().clone();
    assert_eq!(
        part_battery(&s, Part::Left),
        Some(&value(battery(100, Some(false)), live_at(60_300)))
    );
}

#[tokio::test(start_paused = true)]
async fn buds_that_stop_answering_are_silent_until_they_speak() {
    let tail = [
        (60_240, Dir::Out, SUB_RUNTIME_0),
        (60_300, Dir::In, RUNTIME_0),
        (120_300, Dir::Out, SUB_RUNTIME_0),
        (150_000, Dir::In, PUSH_ANC1),
    ];
    let mut h = start(&init(0, &[], &tail), None).await;
    h.init_done().await;
    assert_eq!(silence_at(&h, 125_200).await, Silence::Answering);
    let silent = Silence::Silent {
        last_frame: ms(60_300),
    };
    assert_eq!(silence_at(&h, 125_400).await, silent);
    assert_eq!(silence_at(&h, 149_000).await, silent);
    assert_eq!(silence_at(&h, 150_100).await, Silence::Answering);
}

// Rule H6: no capture shows that every model answers the request. Buds that never did are not judged.
#[tokio::test(start_paused = true)]
async fn buds_that_never_answered_the_request_stay_connected() {
    let tail = [
        (60_240, Dir::Out, SUB_RUNTIME_0),
        (90_000, Dir::In, PUSH_ANC1),
        (150_000, Dir::Out, SUB_RUNTIME_0),
    ];
    let mut h = start(&init(0, &[], &tail), None).await;
    h.init_done().await;
    for t in [66_000, 89_000, 149_000, 156_000, 400_000] {
        assert_eq!(silence_at(&h, t).await, Silence::Answering, "at {t}");
    }
}

// Before the software info there is no channel to ask on, so there is no verdict either.
#[tokio::test(start_paused = true)]
async fn buds_that_never_spoke_are_not_judged() {
    let text = format!("# provenance: derived-doc\n200000 in {SW_INFO}\n");
    let h = start(&text, None).await;
    assert_eq!(silence_at(&h, 190_000).await, Silence::Answering);
}
