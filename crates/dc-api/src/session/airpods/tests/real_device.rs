//! What real AirPods did on a link, as other projects recorded it. Read 2026-12-21:
//! mstroecker/LinuxPods (facts and frames only) at commit 9b46bf0, `docs/protocol/aap/`, and
//! d4rken-org/capod (GPL-3.0) at commit 1c2bb94, its `AirPods*AapSessionTest.kt` captures.

use super::*;

/// The whole answer to the handshake, 18 bytes.
// provenance: observed, AirPods Pro 3 (firmware 81.2675000075000000.6503) and Pro 2 USB-C
// (81.2675000075000000.6082), Android 17, 2026-03-30 and 2026-04-02: capod
// AirPodsPro3AapSessionTest.kt:30, AirPodsPro2UsbcAapSessionTest.kt:30. LinuxPods session.md
// "Step 2" has the same bytes from a Pro 3 on Linux.
const ACK_PRO3: &str = "in 01 00 04 00 00 00 01 00 03 00 00 00 00 00 00 00 00 00";
/// Both earbuds worn, the case away: its level 0 is a placeholder.
// provenance: observed, AirPods Pro 3, Linux, 2026-10-20: LinuxPods battery.md "#108".
const WORN: &str = "in 04 00 04 00 04 00 03 04 01 4e 02 01 02 01 4f 02 01 08 01 00 04 01";
/// Left worn, right charged in the open case, with a status no source explains.
// provenance: observed, AirPods Pro 3 (firmware 9A348), Linux, 2026-11-10: LinuxPods battery.md
// "The 2026-11-10 run", 18:56:25.
const ONE_WORN: &str = "in 04 00 04 00 04 00 03 04 01 64 02 01 02 01 64 05 01 08 01 3a 02 01";

// provenance: observed, AirPods Pro 3, Linux, 2026-10-20 and 2026-10-25: LinuxPods session.md
// "Step 2" (just connected, the answer took 1.23 s, and requests sent before it were never
// answered) and "#71 capture 1" (the battery 146 ms after the request).
#[tokio::test(start_paused = true)]
async fn the_reports_are_asked_for_only_once_the_handshake_is_answered() {
    // No answer yet: anything sent after the handshake would be a mismatch.
    let e = connect("AirPods Pro 3rd Gen", &[(0, HANDSHAKE)]).await;
    sleep(Duration::from_millis(900)).await;
    e.check();

    let lines = [
        (0, HANDSHAKE),
        (1230, ACK_PRO3),
        (1230, NOTIFY),
        (1376, WORN),
    ];
    let e = connect("AirPods Pro 3rd Gen", &lines).await;
    sleep(Duration::from_millis(1200)).await;
    assert_eq!(
        e.levels(),
        [
            (Part::Left, Some(78), Some(false)),
            (Part::Right, Some(79), Some(false)),
            (Part::Case, None, None),
        ]
    );
    assert_eq!(
        e.state.borrow().battery[2].reading,
        Reading::Error(ReadError::NotReported)
    );
    e.check();
}

#[tokio::test(start_paused = true)]
async fn an_unanswered_handshake_is_no_reply_and_a_late_answer_still_counts() {
    let lines = [
        (0, HANDSHAKE),
        (8000, ACK_PRO3),
        (8000, NOTIFY),
        (8150, WORN),
    ];
    let e = connect("AirPods Pro 3rd Gen", &lines).await;
    sleep(Duration::from_millis(5000)).await;
    for part in &e.state.borrow().battery {
        assert_eq!(part.reading, Reading::Error(ReadError::NoReply));
    }
    assert_eq!(
        e.readings().noise_control,
        Reading::Error(ReadError::NoReply)
    );
    sleep(Duration::from_millis(3000)).await;
    assert_eq!(e.levels()[0], (Part::Left, Some(78), Some(false)));
    e.check();
}

#[tokio::test(start_paused = true)]
async fn a_charged_earbud_in_the_case_keeps_its_level_and_claims_no_charging() {
    let lines = [
        (0, HANDSHAKE),
        (10, ACK_PRO3),
        (250, NOTIFY),
        (260, ONE_WORN),
    ];
    let e = connect("AirPods Pro 3rd Gen", &lines).await;
    assert_eq!(
        e.levels(),
        [
            (Part::Left, Some(100), Some(false)),
            (Part::Right, Some(100), None),
            (Part::Case, Some(58), Some(false)),
        ]
    );
    e.check();
}

// provenance: observed, AirPods 4 with ANC, 2026-02-15: LinuxPods noise-control.md "Run 1". The
// change to transparency was heard, and the only report after it was the old mode, `02`.
#[tokio::test(start_paused = true)]
async fn a_report_of_the_old_mode_does_not_say_the_change_was_refused() {
    let lines = [
        (0, HANDSHAKE),
        (10, ACK_PRO3),
        (250, NOTIFY),
        (260, NC),
        (400, TO_TRANSPARENCY),
        (700, NC),
    ];
    let e = connect("AirPods 4th Gen with ANC", &lines).await;
    sleep(Duration::from_millis(100)).await;
    assert_eq!(e.set(SET_TRANSPARENCY).await, NOT_CONFIRMED);
    assert_eq!(
        e.noise(),
        Some(WriteState::NotConfirmed {
            requested: NoiseMode::Transparency,
            last_confirmed: NoiseMode::NoiseCancelling
        })
    );
    e.check();
}

// provenance: observed, AirPods Pro 3, Linux, 2026-10-25: LinuxPods noise-control.md "#71 capture
// 1". A change was followed by a report of the old mode after 0.33 s and of the new one after
// 1.4 s. There it was a change to off, which this app never sends to a Pro 3; the times are its.
#[tokio::test(start_paused = true)]
async fn a_report_of_the_old_mode_before_the_new_one_still_confirms() {
    let lines = [
        (0, HANDSHAKE),
        (10, ACK_PRO3),
        (250, NOTIFY),
        (260, NC),
        (400, TO_TRANSPARENCY),
        (730, NC),
        (1800, TRANSPARENCY),
    ];
    let e = connect("AirPods Pro 3rd Gen", &lines).await;
    sleep(Duration::from_millis(100)).await;
    assert_eq!(e.set(SET_TRANSPARENCY).await, CONFIRMED);
    e.check();
}
