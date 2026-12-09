//! The 0x42 acknowledgement confirms a write, replayed from a real Galaxy Buds Pro.
//!
//! observed: `buds_pro_writes_observed.txt` (2026-12-05). The earbuds answer a SET at once with
//! 0x42, the id and the value they took, and never answer the 0x61 sent after it; after a connect
//! they send the same 0x61 five times, about a second apart.

use dc_protocol::galaxy::messages::NoiseControl;

use super::*;

const OBSERVED: &str = include_str!("../../../../tests/fixtures/buds_pro_writes_observed.txt");

// observed: the SET of ambient (40034 ms), of noise reduction (58534 ms) and their answers.
const SET_AMBIENT: &str = "fd 04 00 78 02 b2 a1 dd";
const ACK_AMBIENT: &str = "fd 05 1c 42 78 02 7f d2 dd";
const ACK_NOISE_REDUCTION: &str = "fd 05 5c 42 78 01 1c e2 dd";
// observed: the first 0x61 of the link (noise control off) and the same one resent 1 s later.
const STATUS_OFF: &str = "fd 29 cc 61 0a 02 59 5c 01 01 33 64 00 00 00 22 00 00 2a 01 2a 01 03 00 \
    03 66 00 01 00 00 00 01 00 10 00 00 00 00 11 02 00 00 13 14 dd";
const STATUS_OFF_AGAIN: &str = "fd 29 0c 61 0a 02 59 5c 01 01 33 64 00 00 00 22 00 00 2a 01 2a 01 03 00 \
    03 66 00 01 00 00 00 01 00 10 00 00 00 00 11 02 00 00 13 14 dd";

fn nc(mode: NoiseControl) -> Setting {
    Setting::Galaxy(GalaxySetting::NoiseControl(mode))
}

fn mode(h: &Harness) -> Reading<WriteState<NoiseControl>> {
    h.state
        .borrow()
        .galaxy
        .as_ref()
        .unwrap()
        .noise_control
        .clone()
}

/// A link whose init is the observed one (plus our 0x26 request, which the capture predates),
/// then `tail`.
async fn observed_init(tail: &str) -> Harness {
    let text = format!(
        "# provenance: observed\n0 out {OUT_STATUS}\n491 in {STATUS_OFF}\n495 out {OUT_MANAGER_INFO}\n495 out {OUT_ALL_DATA}\n{tail}"
    );
    let mut h = start(&text, None).await;
    h.init_done().await;
    h
}

// The bug of 0.1.5: both writes ended "did not confirm" although the earbuds took them.
#[tokio::test(start_paused = true)]
async fn the_observed_writes_are_confirmed() {
    // The capture predates our 0x26 request: `with_all_data` adds it, the rest is as captured.
    let mut h = start(&with_all_data(OBSERVED), None).await;
    h.init_done().await;
    h.at(40_034).await;
    let answer = h.set(nc(NoiseControl::Ambient)).await;
    assert_eq!(answer.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(mode(&h), confirmed(NoiseControl::Ambient, live_at(40_039)));
    h.at(58_534).await;
    let answer = h.set(nc(NoiseControl::NoiseReduction)).await;
    assert_eq!(answer.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(
        mode(&h),
        confirmed(NoiseControl::NoiseReduction, live_at(58_539))
    );
    // Past the 5 s a write waits: the 0x61 sent after the SET stays unanswered and changes nothing.
    h.at(64_000).await;
    assert_eq!(
        mode(&h),
        confirmed(NoiseControl::NoiseReduction, live_at(58_539))
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// observed: the earbuds resend the 0x61 of the connect for 4 s. One that arrives after a write is
// confirmed says what was true before it, so it must not bring the old mode back.
#[tokio::test(start_paused = true)]
async fn a_resent_old_status_does_not_undo_a_confirmed_write() {
    let h = observed_init(&format!(
        "1000 out {SET_AMBIENT}\n1000 out {OUT_STATUS}\n1005 in {ACK_AMBIENT}\n1509 in {STATUS_OFF_AGAIN}\n"
    ))
    .await;
    h.at(1_000).await;
    let answer = h.set(nc(NoiseControl::Ambient)).await;
    assert_eq!(answer.await.unwrap(), Ok(WriteOutcome::Confirmed));
    h.at(2_000).await;
    assert_eq!(mode(&h), confirmed(NoiseControl::Ambient, live_at(1_005)));
}

// The same status long after the resends is news: the mode really is off again.
#[tokio::test(start_paused = true)]
async fn the_same_status_later_is_a_new_report() {
    let h = observed_init(&format!(
        "1000 out {SET_AMBIENT}\n1000 out {OUT_STATUS}\n1005 in {ACK_AMBIENT}\n20000 in {STATUS_OFF_AGAIN}\n"
    ))
    .await;
    h.at(1_000).await;
    let answer = h.set(nc(NoiseControl::Ambient)).await;
    assert_eq!(answer.await.unwrap(), Ok(WriteOutcome::Confirmed));
    h.at(21_000).await;
    assert_eq!(mode(&h), confirmed(NoiseControl::Off, live_at(20_000)));
}

// A resend that lands between the SET and its 0x42 ends the write as not confirmed; the 0x42 right
// behind it is the truth and is shown.
#[tokio::test(start_paused = true)]
async fn an_acknowledgement_after_a_resent_status_corrects_the_reading() {
    let h = observed_init(&format!(
        "1000 out {SET_AMBIENT}\n1000 out {OUT_STATUS}\n1003 in {STATUS_OFF_AGAIN}\n1005 in {ACK_AMBIENT}\n"
    ))
    .await;
    h.at(1_000).await;
    let _answer = h.set(nc(NoiseControl::Ambient)).await;
    h.at(2_000).await;
    assert_eq!(mode(&h), confirmed(NoiseControl::Ambient, live_at(1_005)));
}

// An acknowledgement of another value is not a confirmation of ours.
#[tokio::test(start_paused = true)]
async fn an_acknowledgement_of_another_value_does_not_confirm() {
    let h = observed_init(&format!(
        "1000 out {SET_AMBIENT}\n1000 out {OUT_STATUS}\n1005 in {ACK_NOISE_REDUCTION}\n"
    ))
    .await;
    h.at(1_000).await;
    let answer = h.set(nc(NoiseControl::Ambient)).await;
    assert_eq!(answer.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
}
