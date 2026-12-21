//! What confirms a noise control change (rule H5), with the answers real devices send:
//! `dc-protocol` `gfps/captures/noise_control.txt` (a Pixel Buds Pro 2 accepts a SET, repeats its state
//! and then reports it; it refuses a SET while nobody wears it).
//!
//! The cases every brand needs: a device that only acknowledges, one that resends old messages, one
//! that answers late, and one that sends updates nobody asked for.

use dc_protocol::gfps::frame::Frame;

use super::ordering::{NC, OFF, Rig, TRANSPARENCY, notify, rig, set_frame, settled};
use super::*;

const CONFIRMED: Option<Result<WriteOutcome, ApiError>> = Some(Ok(WriteOutcome::Confirmed));
const NOT_CONFIRMED: Option<Result<WriteOutcome, ApiError>> = Some(Ok(WriteOutcome::NotConfirmed));
const NOT_NOW: &str = "the device does not allow this change right now; it may have to be worn";

/// `ff 01`: the SET is accepted, and the state is repeated.
fn accepted(bit: u8) -> Vec<u8> {
    vec![0xff, 0x01, 0x00, 0x06, 0x08, 0x12, 0x01, 0xe8, 0xe8, bit]
}

/// `ff 02`: the SET is refused.
fn refused(reason: u8) -> Vec<u8> {
    vec![0xff, 0x02, 0x00, 0x03, reason, 0x08, 0x12]
}

fn not_confirmed(r: &Rig, requested: AncState, shown: AncState) -> bool {
    r.noise_control().value()
        == Some(&WriteState::NotConfirmed {
            requested,
            last_confirmed: shown,
        })
}

#[tokio::test(start_paused = true)]
async fn a_device_that_only_acknowledges_confirms_every_change() {
    let mut r = rig().await;
    for (state, bit) in [
        (AncState::Transparency, TRANSPARENCY),
        (AncState::Off, OFF),
        (AncState::Transparency, TRANSPARENCY),
    ] {
        let answer = r.set(state).await;
        assert_eq!(r.sent(), Some(set_frame(0xe8, bit)));
        r.receive(accepted(bit)).await;
        assert_eq!(settled(answer), CONFIRMED, "{state:?}");
        assert_eq!(
            r.noise_control().value(),
            Some(&WriteState::Confirmed(state))
        );
    }
}

// The report of the first change arrives while the second one waits.
#[tokio::test(start_paused = true)]
async fn acknowledgement_and_report_are_not_taken_for_the_next_change() {
    let mut r = rig().await;
    let first = r.set(AncState::Transparency).await;
    r.receive(accepted(TRANSPARENCY)).await;
    assert_eq!(settled(first), CONFIRMED);
    let mut second = r.set(AncState::Off).await;
    r.receive(notify(0xe8, TRANSPARENCY)).await;
    assert!(second.try_recv().is_err(), "still waiting");
    r.receive(accepted(OFF)).await;
    assert_eq!(settled(second), CONFIRMED);
    r.receive(notify(0xe8, OFF)).await;
    assert_eq!(
        r.noise_control().value(),
        Some(&WriteState::Confirmed(AncState::Off))
    );
}

// A repeated old report says nothing about the change: the answer decides it.
#[tokio::test(start_paused = true)]
async fn old_reports_sent_again_decide_nothing() {
    let mut r = rig().await;
    let mut answer = r.set(AncState::Transparency).await;
    r.receive(notify(0xe8, NC)).await;
    r.receive(notify(0xe8, NC)).await;
    assert!(answer.try_recv().is_err(), "still waiting");
    r.receive(notify(0xe8, TRANSPARENCY)).await;
    assert_eq!(settled(answer), CONFIRMED);

    // and with nothing else the change is not confirmed, once its 5 s are over
    let answer = r.set(AncState::Off).await;
    r.receive(notify(0xe8, TRANSPARENCY)).await;
    r.wait(5_000).await;
    assert_eq!(settled(answer), NOT_CONFIRMED);
    assert!(not_confirmed(&r, AncState::Off, AncState::Transparency));

    // The same report again does not hide that; the state asked for confirms it after all.
    r.receive(notify(0xe8, TRANSPARENCY)).await;
    assert!(not_confirmed(&r, AncState::Off, AncState::Transparency));
    r.receive(notify(0xe8, OFF)).await;
    assert_eq!(
        r.noise_control().value(),
        Some(&WriteState::Confirmed(AncState::Off))
    );
}

// The first answer that arrives belongs to the change that already ended, so it decides nothing.
#[tokio::test(start_paused = true)]
async fn a_late_acknowledgement_does_not_confirm_a_later_change() {
    let mut r = rig().await;
    let first = r.set(AncState::Transparency).await;
    r.wait(5_000).await;
    assert_eq!(settled(first), NOT_CONFIRMED);
    let mut second = r.set(AncState::Transparency).await;
    r.receive(accepted(TRANSPARENCY)).await;
    assert!(second.try_recv().is_err(), "the first change's answer");
    r.receive(accepted(TRANSPARENCY)).await;
    assert_eq!(settled(second), CONFIRMED);
    // Nothing is left over: the next change is confirmed by its own answer.
    let third = r.set(AncState::Off).await;
    r.receive(accepted(OFF)).await;
    assert_eq!(settled(third), CONFIRMED);
}

#[tokio::test(start_paused = true)]
async fn a_dropped_acknowledgement_costs_one_change() {
    let mut r = rig().await;
    for (answers, expected) in [
        (false, NOT_CONFIRMED),
        (true, NOT_CONFIRMED),
        (true, CONFIRMED),
    ] {
        let answer = r.set(AncState::Transparency).await;
        if answers {
            r.receive(accepted(TRANSPARENCY)).await;
        }
        r.wait(5_000).await;
        assert_eq!(settled(answer), expected);
    }
}

// Somebody presses the button on the device while a change waits, and at other times.
#[tokio::test(start_paused = true)]
async fn updates_nobody_asked_for_are_shown_and_decide_nothing() {
    let mut r = rig().await;
    let mut answer = r.set(AncState::Transparency).await;
    r.receive(notify(0xe8, OFF)).await;
    assert!(answer.try_recv().is_err(), "still waiting");
    assert_eq!(
        r.noise_control().value().map(WriteState::shown),
        Some(&AncState::Off)
    );
    // an acceptance of another state is not the answer either
    r.receive(accepted(NC)).await;
    assert!(answer.try_recv().is_err(), "still waiting");
    r.receive(accepted(TRANSPARENCY)).await;
    assert_eq!(settled(answer), CONFIRMED);
    r.receive(notify(0xe8, OFF)).await;
    assert_eq!(
        r.noise_control().value(),
        Some(&WriteState::Confirmed(AncState::Off))
    );
    // answers with no change in flight change nothing
    r.receive(accepted(NC)).await;
    r.receive(refused(0x02)).await;
    assert_eq!(
        r.noise_control().value(),
        Some(&WriteState::Confirmed(AncState::Off))
    );
}

#[tokio::test(start_paused = true)]
async fn a_refusal_ends_the_change_with_its_reason() {
    let mut r = rig().await;
    for (byte, says) in [
        (0x00, "refused the change; it may accept it only from"),
        (0x01, "busy"),
        (0x02, NOT_NOW),
        (0x03, "refused the change; it may accept it only from"),
        (0x09, "refused the change"),
    ] {
        let answer = r.set(AncState::Transparency).await;
        assert!(r.sent().is_some());
        r.receive(refused(byte)).await;
        let Some(Err(ApiError::Refused { reason })) = settled(answer) else {
            panic!("reason {byte}: not refused");
        };
        assert!(reason.contains(says), "{reason}");
        assert!(not_confirmed(
            &r,
            AncState::Transparency,
            AncState::NoiseCancelling
        ));
        r.wait(10_000).await;
        assert_eq!(r.sent(), None, "never sent again");
    }
}

#[tokio::test(start_paused = true)]
async fn a_late_refusal_does_not_end_a_later_change() {
    let mut r = rig().await;
    let first = r.set(AncState::Transparency).await;
    r.wait(5_000).await;
    assert_eq!(settled(first), NOT_CONFIRMED);
    let mut second = r.set(AncState::Off).await;
    r.receive(refused(0x02)).await;
    assert!(second.try_recv().is_err(), "the first change's answer");
    r.receive(accepted(OFF)).await;
    assert_eq!(settled(second), CONFIRMED);
}

// "Redundant" says the device is in that state already: its report decides.
#[tokio::test(start_paused = true)]
async fn a_redundant_change_waits_for_the_report() {
    let mut r = rig().await;
    let mut answer = r.set(AncState::Transparency).await;
    r.receive(refused(0x04)).await;
    assert!(answer.try_recv().is_err(), "still waiting");
    r.receive(notify(0xe8, TRANSPARENCY)).await;
    assert_eq!(settled(answer), CONFIRMED);
}

// observed: with nobody wearing it the device offers the modes and accepts none (08 13 ... e8 00 20)
#[tokio::test(start_paused = true)]
async fn a_mode_that_is_not_settable_now_is_refused_before_anything_is_sent() {
    let mut r = rig().await;
    let frame = Frame {
        group: 0x08,
        code: 0x13,
        payload: vec![0x01, 0xe8, 0x00, 0x20],
    };
    r.receive(raw(&frame)).await;
    let answer = r.set(AncState::Transparency).await;
    assert_eq!(
        settled(answer),
        Some(Err(ApiError::Refused { reason: NOT_NOW }))
    );
    assert_eq!(r.sent(), None);
    assert_eq!(
        r.noise_control().value(),
        Some(&WriteState::Confirmed(AncState::Off))
    );
}

// The specification's sample acknowledgement repeats no state, so it cannot say what the device holds.
#[tokio::test(start_paused = true)]
async fn an_acknowledgement_without_a_state_confirms_nothing() {
    let mut r = rig().await;
    let answer = r.set(AncState::Transparency).await;
    r.receive(vec![0xff, 0x01, 0x00, 0x02, 0x08, 0x12]).await;
    r.wait(5_000).await;
    assert_eq!(settled(answer), NOT_CONFIRMED);
}
