//! What confirms a write (engineering rule H5): a device that only acknowledges, one that resends
//! an old report, one that answers late, one that sends reports nobody asked for, and one that did
//! not accept the subscription and so may apply a change without a word.
//!
//! Provenance. The QC35 II exchange is observed. The last case is derived-doc: a Noise Cancelling
//! Headphones 700 applies a SETGET and answers it only once notifications are on
//! (aaronsb/bosectl `NOTES.md`, d712d95, read 2026-12-05). That a QC Ultra Earbuds behaves so is
//! not observed; the frames follow the same layouts as the fixture's.

use dc_protocol::bose::messages::{AnrMode, SpatialMode};

use super::*;
use crate::bose_snapshot::BoseSetting;

const SUBSCRIBED: &str = "20 in 09 02 03 04 80 00 02 27";

async fn write(h: &Harness, at: u64, setting: BoseSetting) -> Result<WriteOutcome, ApiError> {
    h.at(at).await;
    let rx = h.set(Setting::Bose(setting)).await;
    timeout(Duration::from_secs(20), rx).await.unwrap().unwrap()
}

fn spatial(h: &Harness) -> SpatialMode {
    let s = h.state.borrow().clone();
    *s.bose.unwrap().spatial.value().unwrap().shown()
}

/// The earbuds' init when `reply` answers the subscription, then `tail`.
async fn earbuds(reply: &str, tail: &str) -> Harness {
    assert!(QCUE.contains(SUBSCRIBED));
    qcue_init(&format!("{}{tail}", QCUE.replace(SUBSCRIBED, reply)))
        .await
        .0
}

// observed: QuietComfort 35 II, firmware 4.8.1, Linux, 2026-07-28 (captures/qc35_ii_4.8.1.txt,
// 3861 to 3951 ms): its only answer to the write is the STATUS with the value it took, twice.
#[tokio::test(start_paused = true)]
async fn the_acknowledgement_alone_confirms() {
    let text = format!(
        "{QC35II}3861 out 01 06 02 01 03\n3871 in 01 06 03 02 03 0b\n3951 in 01 06 03 02 03 0b\n"
    );
    let (h, _) = qc35_init(&text).await;
    let result = write(&h, 3861, BoseSetting::Anr(AnrMode::Low)).await;
    assert_eq!(result, Ok(WriteOutcome::Confirmed));
    h.at(20_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// A resent old report looks like a refusal (a device answers one with the value it keeps), so the
// write ends as not confirmed. The real answer behind it must still correct the reading.
#[tokio::test(start_paused = true)]
async fn the_answer_behind_a_resent_old_report_corrects_the_reading() {
    let h = earbuds(
        SUBSCRIBED,
        "1000 out 05 0f 02 01 01\n1005 in 05 0f 03 01 00\n1030 in 05 0f 03 01 01\n",
    )
    .await;
    let result = write(&h, 1000, BoseSetting::Spatial(SpatialMode::Still)).await;
    assert_eq!(result, Ok(WriteOutcome::NotConfirmed));
    h.at(2000).await;
    assert_eq!(spatial(&h), SpatialMode::Still);
}

#[tokio::test(start_paused = true)]
async fn a_late_answer_within_the_wait_confirms() {
    let h = earbuds(
        SUBSCRIBED,
        "1000 out 05 0f 02 01 01\n5500 in 05 0f 03 01 01\n",
    )
    .await;
    let result = write(&h, 1000, BoseSetting::Spatial(SpatialMode::Still)).await;
    assert_eq!(result, Ok(WriteOutcome::Confirmed));
}

// Reports of other settings say nothing about the write.
#[tokio::test(start_paused = true)]
async fn reports_nobody_asked_for_do_not_decide_the_write() {
    let h = earbuds(
        SUBSCRIBED,
        "1000 out 05 0f 02 01 01\n1005 in 1f 03 06 01 01\n1010 in 01 18 03 01 00\n\
         1030 in 05 0f 03 01 01\n",
    )
    .await;
    let result = write(&h, 1000, BoseSetting::Spatial(SpatialMode::Still)).await;
    assert_eq!(result, Ok(WriteOutcome::Confirmed));
}

// The subscription is refused, or accepted without the block of the setting (5): the earbuds apply
// the change silently, and the GET after it shows it.
#[tokio::test(start_paused = true)]
async fn without_the_subscription_the_write_is_read_back() {
    for reply in ["20 in 09 02 04 01 06", "20 in 09 02 03 04 80 00 02 07"] {
        let tail = "1000 out 05 0f 02 01 01\n1250 out 05 0f 01 00\n1280 in 05 0f 03 01 01\n";
        let h = earbuds(reply, tail).await;
        let result = write(&h, 1000, BoseSetting::Spatial(SpatialMode::Still)).await;
        assert_eq!(result, Ok(WriteOutcome::Confirmed), "{reply}");
        h.at(20_000).await;
        assert_eq!(h.transport.mismatches(), Vec::<String>::new());
    }
}

// The read-back says the old value: the change was not taken.
#[tokio::test(start_paused = true)]
async fn a_read_back_of_the_old_value_is_not_confirmed() {
    let tail = "1000 out 05 0f 02 01 01\n1250 out 05 0f 01 00\n1280 in 05 0f 03 01 00\n";
    let h = earbuds("20 in 09 02 04 01 06", tail).await;
    let result = write(&h, 1000, BoseSetting::Spatial(SpatialMode::Still)).await;
    assert_eq!(result, Ok(WriteOutcome::NotConfirmed));
    assert_eq!(spatial(&h), SpatialMode::Off);
}

// The reading says so too, and a later report of the value asked for confirms it after all.
#[tokio::test(start_paused = true)]
async fn an_answer_with_the_old_value_is_told_until_the_value_comes() {
    let tail = "1000 out 05 0f 02 01 01\n1005 in 05 0f 03 01 00\n3000 in 05 0f 03 01 01\n";
    let h = earbuds(SUBSCRIBED, tail).await;
    let result = write(&h, 1000, BoseSetting::Spatial(SpatialMode::Still)).await;
    assert_eq!(result, Ok(WriteOutcome::NotConfirmed));
    let state = |h: &Harness| {
        let s = h.state.borrow().clone();
        s.bose.unwrap().spatial.value().cloned()
    };
    assert_eq!(
        state(&h),
        Some(WriteState::NotConfirmed {
            requested: SpatialMode::Still,
            last_confirmed: SpatialMode::Off
        })
    );
    h.at(3100).await;
    assert_eq!(state(&h), Some(WriteState::Confirmed(SpatialMode::Still)));
}

// A read-back answered after the queue moved on still counts, and one that is never answered leaves
// the write not confirmed and the reading as it was, not "no reply".
#[tokio::test(start_paused = true)]
async fn a_late_or_missing_read_back() {
    let sent = "1000 out 05 0f 02 01 01\n1250 out 05 0f 01 00\n";
    let h = earbuds(
        "20 in 09 02 04 01 06",
        &format!("{sent}3000 in 05 0f 03 01 01\n"),
    )
    .await;
    let result = write(&h, 1000, BoseSetting::Spatial(SpatialMode::Still)).await;
    assert_eq!(result, Ok(WriteOutcome::Confirmed));

    let h = earbuds("20 in 09 02 04 01 06", sent).await;
    let result = write(&h, 1000, BoseSetting::Spatial(SpatialMode::Still)).await;
    assert_eq!(result, Ok(WriteOutcome::NotConfirmed));
    assert_eq!(spatial(&h), SpatialMode::Off);
}

// When the write is answered after all, nothing is read back.
#[tokio::test(start_paused = true)]
async fn an_answered_write_is_not_read_back() {
    let tail = "1000 out 05 0f 02 01 01\n1020 in 05 0f 03 01 01\n";
    let h = earbuds("20 in 09 02 04 01 06", tail).await;
    let result = write(&h, 1000, BoseSetting::Spatial(SpatialMode::Still)).await;
    assert_eq!(result, Ok(WriteOutcome::Confirmed));
    h.at(20_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// Each equalizer band is read back before the next one goes out.
#[tokio::test(start_paused = true)]
async fn equalizer_bands_are_read_back_one_by_one() {
    // Block 1 (the equalizer's) is missing from what the earbuds accepted.
    let h = earbuds(
        "20 in 09 02 03 04 80 00 02 25",
        "1000 out 01 07 02 02 03 00\n1250 out 01 07 01 00\n\
         1270 in 01 07 03 0c f8 08 03 00 f8 08 02 01 f8 08 fe 02\n\
         1271 out 01 07 02 02 04 02\n1521 out 01 07 01 00\n\
         1540 in 01 07 03 0c f8 08 03 00 f8 08 02 01 f8 08 04 02\n",
    )
    .await;
    let result = write(&h, 1000, BoseSetting::Eq([Some(3), None, Some(4)])).await;
    assert_eq!(result, Ok(WriteOutcome::Confirmed));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// observed for the order START, PROCESSING, RESULT: QuietComfort Headphones (4075), firmware 1.0.6,
// Linux, 2026-11-23. The answer is on its way after PROCESSING, so nothing is read mid-switch. That
// the RESULT can take longer than the queue time is not observed.
#[tokio::test(start_paused = true)]
async fn a_switch_in_progress_is_not_read_back() {
    let tail = "1000 out 1f 03 05 02 01 00\n1008 in 1f 03 07 00\n1400 in 1f 03 06 01 01\n";
    let h = earbuds("20 in 09 02 04 01 06", tail).await;
    let result = write(&h, 1000, BoseSetting::AudioMode(1)).await;
    assert_eq!(result, Ok(WriteOutcome::Confirmed));
    h.at(20_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// observed: the same device accepts the subscription with a five-byte list. It is subscribed, so a
// write that is answered late is not read back.
#[tokio::test(start_paused = true)]
async fn a_five_byte_subscription_reply_counts() {
    let tail = "1000 out 05 0f 02 01 01\n1600 in 05 0f 03 01 01\n";
    let h = earbuds("20 in 09 02 03 05 00 80 00 02 27", tail).await;
    let result = write(&h, 1000, BoseSetting::Spatial(SpatialMode::Still)).await;
    assert_eq!(result, Ok(WriteOutcome::Confirmed));
    h.at(20_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}
