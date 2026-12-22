//! The first state request of a link, repeated while nothing answers it.
//!
//! provenance: derived-upstream, `OpenSCQ30` common/packet/packet_io_controller.rs:120-134, b9d2bab (three in all). The
//! 1.5 s wait is our rule (docs/soundcore-id-audit.md). An extra frame to the device is a mismatch.

use dc_protocol::soundcore::models::Flag;

use super::*;
use crate::soundcore::SoundcoreSetting;

/// Requests for the state at these times, and nothing else.
fn asked(at: &[u64]) -> String {
    let lines = at
        .iter()
        .map(|ms| format!("{ms} out {OUT_STATE}\n"))
        .collect::<Vec<_>>()
        .concat();
    format!("# provenance: derived-upstream\n{lines}")
}

#[tokio::test(start_paused = true)]
async fn the_state_request_is_repeated_twice_and_never_after_that() {
    let h = start(&asked(&[100, 1600, 3100]), None).await;
    h.at(5_050).await;
    let s = h.state.borrow().clone();
    assert_eq!(s.firmware, Reading::Error(ReadError::NotReadYet));
    h.at(5_200).await;
    let s = h.state.borrow().clone();
    assert_eq!(s.firmware, Reading::Error(ReadError::NoReply));
    h.at(50_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn an_answer_ends_the_repeats() {
    let text = format!(
        "{}1700 in {STATE}\n1950 out {OUT_LDAC}\n2000 in {LDAC_OFF}\n2200 out {OUT_HOSTS}\n2250 in {HOSTS}\n",
        asked(&[100, 1600])
    );
    let mut h = start(&text, None).await;
    let s = h.init_done().await;
    assert!(matches!(
        &s.firmware,
        Reading::Value { freshness, .. } if *freshness == snapshot_at(1_700)
    ));
    h.at(50_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// Rule A5: a write is sent once, and a read that is not the first of the link is not repeated either.
#[tokio::test(start_paused = true)]
async fn a_write_and_its_read_back_are_not_repeated() {
    let set = "08 ee 00 00 00 01 83 0b 00 00 85";
    let text = format!("{}1000 out {set}\n1250 out {OUT_STATE}\n", init());
    let mut h = start(&text, None).await;
    h.init_done().await;
    h.at(1_000).await;
    let off = SoundcoreSetting::Flag(Flag::TouchTone, false);
    let answer = h.set(Setting::Soundcore(off)).await;
    assert_eq!(answer.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(40_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}
