//! The earbuds' own reports are answered, or they send them again (docs/xiaomi-id-audit.md, "Answering
//! the earbuds' reports").
//!
//! The answer's bytes are [`BATTERY_TAKEN`]'s. The reports' layouts are those of the parent module; which report
//! asks for no answer is bit 6 of the first byte (muirbil/Komimi docs/PROTOCOL.md:49, e1ffbd3, and
//! redmi-buds-bar PROTOCOL.md:36, eb4a233, read 2026-12-21).

use super::*;

/// [`BATTERY`] and [`PUSH_BASS`] without the bit that asks for an answer.
const BATTERY_NO_ANSWER: &str = "in fe dc ba 87 0e 00 06 03 04 00 64 c6 64 ef";
const PUSH_BASS_NO_ANSWER: &str = "in fe dc ba 87 f4 00 05 09 03 00 07 05 ef";
/// A report of a wear change, which this app does not read, and one that does not parse.
const NOT_READ: &str = "in fe dc ba c7 0e 00 04 05 02 06 01 ef";
const NOT_READ_TAKEN: &str = "out fe dc ba 04 0e 00 02 00 05 ef";
const BROKEN: &str = "in fe dc ba c7 f4 00 04 06 09 00 07 ef";
const BROKEN_TAKEN: &str = "out fe dc ba 04 f4 00 02 00 06 ef";

// Every one that asks is answered once, with its own number, also when it is sent again and when nothing in
// it is read; our own next request keeps its number.
#[tokio::test(start_paused = true)]
async fn each_report_that_asks_is_answered() {
    let e = connect(&initialised(&[
        (100, BATTERY),
        (100, BATTERY_TAKEN),
        (110, BATTERY),
        (110, BATTERY_TAKEN),
        (120, NOT_READ),
        (120, NOT_READ_TAKEN),
        (130, BROKEN),
        (130, BROKEN_TAKEN),
        (200, SET_BASS),
        (210, ACK),
        (210, ASK_EQ),
        (220, EQ_BASS),
    ]))
    .await;
    sleep(Duration::from_millis(150)).await;
    assert_eq!(e.set(BASS).await, CONFIRMED);
    e.check();
}

#[tokio::test(start_paused = true)]
async fn a_report_that_asks_for_no_answer_gets_none() {
    let e = connect(&initialised(&[
        (100, BATTERY_NO_ANSWER),
        (110, PUSH_BASS_NO_ANSWER),
    ]))
    .await;
    sleep(Duration::from_millis(100)).await;
    assert_eq!(e.levels()[1], (Part::Right, Some(70)));
    assert_eq!(confirmed(&e.eq()), Some(&EqPreset::Bass));
    e.check();
}

// Earbuds may report in the middle of the handshake (thetriu/OpenXia docs/auth-validation-results.md:294-300,
// f2650cf, with a Redmi Buds 6 Play). BudsLink answers no report before its first questions are through
// (`_allowStatusNotifyConfigRsp`), and neither do we before the handshake is.
#[tokio::test(start_paused = true)]
async fn a_report_during_the_handshake_is_not_answered() {
    let mut lines: Lines = HANDSHAKE.iter().map(|l| (0, *l)).collect();
    lines.insert(3, (0, BATTERY));
    lines.extend([(10, INFO), (10, READ), (20, SETTINGS)]);
    let e = connect(&lines).await;
    assert!(e.eq().value().is_some());
    e.check();
}
