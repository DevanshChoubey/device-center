//! Earbuds that leave our challenge, or the question about all their settings, unanswered.
//!
//! derived-doc: a real Redmi Buds 5 answered the target info and noise control questions with no
//! handshake on the link: cornerstone-phones `PROTOCOL.md`:1056-1140, f6fb8e5. A real Redmi Buds
//! 8 Pro left a question about several settings unanswered because of one of them: robin-liquidium/redmi-buds-bar,
//! eb4a233. Read 2026-12-22.

use super::*;

/// The target info request and its four repeats, numbered after our challenge alone.
// provenance: derived-upstream, the request of `HANDSHAKE` with our next numbers (BudsLink c7d169b)
const INFO_1: [(u32, &str); 5] = [
    (5000, "out fe dc ba c4 02 00 05 01 ff ff ff ff ef"),
    (5500, "out fe dc ba c4 02 00 05 02 ff ff ff ff ef"),
    (6000, "out fe dc ba c4 02 00 05 03 ff ff ff ff ef"),
    (6500, "out fe dc ba c4 02 00 05 04 ff ff ff ff ef"),
    (7000, "out fe dc ba c4 02 00 05 05 ff ff ff ff ef"),
];
/// The Redmi Buds 5's answer without a handshake: 75, 80 and 100 %.
// provenance: derived-doc, cornerstone-phones PROTOCOL.md "The battery", f6fb8e5, byte for byte
const INFO_5_REAL: &str = "in fe dc ba 00 02 00 2c 00 01 05 01 10 38 10 38 05 03 27 17 50 6a 02 04 \
                           01 02 05 00 03 06 10 38 04 07 4b 50 64 02 08 02 02 09 00 02 0c 00 02 0d \
                           02 02 0e 00 ef";
// provenance: `READ_5` and `SETTINGS_5` with the next number
const READ_2: &str = "out fe dc ba c4 f3 00 0b 02 00 02 00 03 00 07 00 0b 00 25 ef";
const SETTINGS_2: &str = "in fe dc ba 04 f3 00 22 00 02 0e 00 02 04 08 08 01 01 01 02 03 02 03 04 \
                          05 03 00 03 00 03 00 07 00 04 00 0b 01 00 03 00 25 00 ef";
/// The answer to our challenge in the capture, with one byte changed.
const WRONG: &str =
    "in fe dc ba 07 50 00 13 00 00 01 00 95 3f fa 34 f0 b8 75 cd 3b 68 50 b9 74 85 6c ef";

#[tokio::test(start_paused = true)]
async fn earbuds_that_leave_the_challenge_unanswered_are_read_anyway() {
    let e = connect(&[
        (0, HANDSHAKE[0]),
        INFO_1[0],
        (5010, INFO_5_REAL),
        (5010, READ_2),
        (5020, SETTINGS_2),
        (6000, BATTERY),
        (6000, BATTERY_TAKEN),
    ])
    .await;
    sleep(Duration::from_millis(5100)).await;
    let s = e.state.borrow().clone();
    assert_eq!(s.model, Some("Redmi Buds 5"));
    assert!(!s.awaiting_first_read);
    // provenance: derived-doc, the levels the vendor's app showed beside that answer (same section)
    assert_eq!(
        e.levels(),
        [
            (Part::Left, Some(75)),
            (Part::Right, Some(80)),
            (Part::Case, Some(100))
        ]
    );
    assert_eq!(confirmed(&e.eq()), Some(&EqPreset::Standard));
    // Their reports are read and answered as after a handshake.
    sleep(Duration::from_secs(1)).await;
    assert_eq!(e.levels()[1], (Part::Right, Some(70)));
    e.check();
}

#[tokio::test(start_paused = true)]
async fn earbuds_that_answer_nothing_have_no_reply() {
    let mut lines: Lines = vec![(0, HANDSHAKE[0])];
    lines.extend(INFO_1);
    let e = connect(&lines).await;
    sleep(Duration::from_secs(9)).await;
    assert!(e.state.borrow().awaiting_first_read);
    assert_eq!(e.eq(), Reading::Error(ReadError::NotReadYet));
    sleep(Duration::from_secs(1)).await;
    assert!(!e.state.borrow().awaiting_first_read);
    assert_eq!(e.eq(), Reading::Error(ReadError::NoReply));
    for part in &e.state.borrow().battery {
        assert_eq!(part.reading, Reading::Error(ReadError::NoReply));
    }
    e.check();
}

#[tokio::test(start_paused = true)]
async fn a_wrong_answer_that_comes_late_still_ends_the_reading() {
    // No repeat of the target info and no settings question follow it.
    let e = connect(&[(0, HANDSHAKE[0]), INFO_1[0], (5010, WRONG)]).await;
    sleep(Duration::from_secs(20)).await;
    let s = e.state.borrow().clone();
    for part in &s.battery {
        assert!(matches!(
            part.reading,
            Reading::Error(ReadError::InvalidValue { .. })
        ));
    }
    e.check();
}

#[tokio::test(start_paused = true)]
async fn a_right_answer_that_comes_late_resumes_the_handshake() {
    let mut lines: Lines = vec![(0, HANDSHAKE[0]), INFO_1[0], (5010, HANDSHAKE[1])];
    lines.extend([
        (5010, "out fe dc ba c4 51 00 03 02 01 00 ef"),
        (5020, "in fe dc ba 04 51 00 03 00 02 01 ef"),
    ]);
    lines.extend(HANDSHAKE[4..8].iter().map(|l| (5030, *l)));
    lines.extend([
        (5030, "out fe dc ba c4 02 00 05 03 ff ff ff ff ef"),
        // `INFO_5` with that number.
        (
            5040,
            "in fe dc ba 04 02 00 13 00 03 05 01 20 22 20 22 05 03 27 17 50 6a 04 07 e4 ff 64 ef",
        ),
        (
            5040,
            "out fe dc ba c4 f3 00 0b 04 00 02 00 03 00 07 00 0b 00 25 ef",
        ),
    ]);
    let e = connect(&lines).await;
    sleep(Duration::from_millis(5100)).await;
    assert_eq!(e.state.borrow().model, Some("Redmi Buds 5"));
    e.check();
}

/// The settings of a Redmi Buds 6 Play asked for one by one, after [`READ`] had no answer.
// provenance: the request of `READ`, one id each, with our next numbers
const ASK_GESTURES_4: &str = "out fe dc ba c4 f3 00 03 04 00 02 ef";
const ASK_EQ_5: &str = "out fe dc ba c4 f3 00 03 05 00 07 ef";
const ASK_LATENCY_6: &str = "out fe dc ba c4 f3 00 03 06 00 2f ef";
// provenance: the records of `SETTINGS`, one each
const GESTURES_4: &str = "in fe dc ba 04 f3 00 11 00 04 0e 00 02 04 08 08 01 01 01 02 03 02 03 04 \
                          05 ef";
const LATENCY_6: &str = "in fe dc ba 04 f3 00 06 00 06 03 00 2f 00 ef";

fn settings_unanswered_then(more: &[(u32, &'static str)]) -> Lines {
    let mut lines: Lines = HANDSHAKE.iter().map(|l| (0, *l)).collect();
    lines.extend([(10, INFO), (10, READ)]);
    lines.extend_from_slice(more);
    lines
}

#[tokio::test(start_paused = true)]
async fn one_unanswered_setting_does_not_hide_the_others() {
    let e = connect(&settings_unanswered_then(&[
        (5010, ASK_GESTURES_4),
        (5020, GESTURES_4),
        (5020, ASK_EQ_5),
        (7020, ASK_LATENCY_6),
        (7030, LATENCY_6),
    ]))
    .await;
    sleep(Duration::from_secs(6)).await;
    assert!(confirmed(&e.readings().gestures).is_some());
    // Still being asked for, so not yet "no reply".
    assert!(e.state.borrow().awaiting_first_read);
    assert_eq!(e.eq(), Reading::Error(ReadError::NotReadYet));
    sleep(Duration::from_secs(2)).await;
    assert!(!e.state.borrow().awaiting_first_read);
    assert_eq!(e.eq(), Reading::Error(ReadError::NoReply));
    assert_eq!(confirmed(&e.readings().low_latency), Some(&false));
    e.check();
}

#[tokio::test(start_paused = true)]
async fn each_setting_is_asked_for_alone_only_once() {
    let e = connect(&settings_unanswered_then(&[
        (5010, ASK_GESTURES_4),
        (7010, ASK_EQ_5),
        (9010, ASK_LATENCY_6),
    ]))
    .await;
    sleep(Duration::from_secs(10)).await;
    assert!(e.state.borrow().awaiting_first_read);
    sleep(Duration::from_secs(50)).await;
    let x = e.readings();
    assert_eq!(x.gestures, Reading::Error(ReadError::NoReply));
    assert_eq!(x.eq_preset, Reading::Error(ReadError::NoReply));
    assert_eq!(x.low_latency, Reading::Error(ReadError::NoReply));
    assert!(!e.state.borrow().awaiting_first_read);
    e.check();
}
