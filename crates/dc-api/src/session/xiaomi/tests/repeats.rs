//! Real earbuds that do not answer the first target info request.
//!
//! In the session logs of three BudsLink users the request sent right after our acknowledgement of
//! the earbuds' verdict (number 2) is never answered, and its repeat (number 3) is: Redmi Buds 6
//! Pro on firmware 1.3.9.9 (pull request 110), 6 Play on 2.0.2.2 (issue 46) and 8 Lite on 1.1.0.7
//! (issue 79). Read 2026-12-21.

use super::*;

/// The four repeats of a request nobody answers.
// provenance: derived-upstream, the request of `HANDSHAKE` with our next numbers; BudsLink bd00fd4
// repeats it up to four times
pub(super) const ALL: [(u32, &str); 4] = [
    (500, "out fe dc ba c4 02 00 05 03 ff ff ff ff ef"),
    (1000, "out fe dc ba c4 02 00 05 04 ff ff ff ff ef"),
    (1500, "out fe dc ba c4 02 00 05 05 ff ff ff ff ef"),
    (2000, "out fe dc ba c4 02 00 05 06 ff ff ff ff ef"),
];

/// The answer of the 6 Pro: firmware 1.3.9.9, ids 2717/509E, batteries 5F 64 FF.
// provenance: derived-doc, the user's log attached to BudsLink pull request 110, transcribed from
// a rendering of the page and not checked byte for byte against the file
const INFO_6_PRO_REAL: &str = "in fe dc ba 04 02 00 3e 00 03 11 00 52 65 64 6d 69 20 42 75 64 73 \
                               20 36 20 50 72 6f 05 01 13 99 13 99 02 02 64 05 03 27 17 50 9e 02 \
                               04 01 02 05 00 03 06 13 99 02 08 01 04 07 5f 64 ff 02 0d 05 02 0e \
                               03 02 0f 01 ef";
// provenance: derived-upstream, `READ_6_PRO` with our next number: the 6 Pro reads its gestures too
// (`CAPS_6_PRO`, whose table test names the upstream files and commit)
const READ_4: &str = "out fe dc ba c4 f3 00 0d 04 00 02 00 03 00 07 00 0b 00 25 00 2f ef";
// provenance: derived-doc, the same log's three answers (`03000700`, `04000b0100`, `03002f00`) in
// one frame, as our one request asks for them; none of the three is about the gestures, auto answer or
// automatic noise cancelling
const SETTINGS_4: &str = "in fe dc ba 04 f3 00 0f 00 04 03 00 07 00 04 00 0b 01 00 03 00 2f 00 ef";

fn unanswered_once(more: &[(u32, &'static str)]) -> Lines {
    let mut lines: Lines = HANDSHAKE.iter().map(|l| (0, *l)).collect();
    lines.push(ALL[0]);
    lines.extend_from_slice(more);
    lines
}

#[tokio::test(start_paused = true)]
async fn earbuds_that_answer_only_the_repeat_are_read() {
    let e = connect(&unanswered_once(&[
        (585, INFO_6_PRO_REAL),
        (585, READ_4),
        (600, SETTINGS_4),
    ]))
    .await;
    // Past every repeat: none follows the answer.
    sleep(Duration::from_secs(6)).await;
    let s = e.state.borrow().clone();
    assert_eq!(s.model, Some("Redmi Buds 6 Pro"));
    assert_eq!(s.firmware.value().map(String::as_str), Some("1.3.9.9"));
    // provenance: derived-doc, 5F is 95 % and 64 is 100 %; FF is not reported (OpenXia)
    assert_eq!(
        e.levels(),
        [
            (Part::Left, Some(95)),
            (Part::Right, Some(100)),
            (Part::Case, None)
        ]
    );
    assert_eq!(confirmed(&e.eq()), Some(&EqPreset::Standard));
    assert_eq!(e.readings().gestures.value(), None);
    e.check();
}

#[tokio::test(start_paused = true)]
async fn a_late_answer_to_the_first_request_counts_once() {
    // `INFO` carries number 2; the answer to the repeat then changes and asks nothing.
    let e = connect(&unanswered_once(&[
        (510, INFO),
        (510, "out fe dc ba c4 f3 00 07 04 00 02 00 07 00 2f ef"),
        (520, INFO_6_PRO_REAL),
    ]))
    .await;
    sleep(Duration::from_secs(1)).await;
    assert_eq!(e.state.borrow().model, Some("Redmi Buds 6 Play"));
    e.check();
}

// The handshake takes 3 s, so the 5 s of the target info end when the link is 8 s old.
#[tokio::test(start_paused = true)]
async fn the_target_info_is_awaited_after_a_slow_handshake() {
    let mut lines: Lines = HANDSHAKE
        .iter()
        .enumerate()
        .map(|(i, l)| (if i < 6 { 0 } else { 3000 }, *l))
        .collect();
    lines.extend(ALL.iter().map(|(at, l)| (3000 + at, *l)));
    let e = connect(&lines).await;
    sleep(Duration::from_secs(7)).await;
    assert!(e.state.borrow().awaiting_first_read);
    assert_eq!(e.eq(), Reading::Error(ReadError::NotReadYet));
    sleep(Duration::from_secs(1)).await;
    assert!(!e.state.borrow().awaiting_first_read);
    assert_eq!(e.eq(), Reading::Error(ReadError::NoReply));
    e.check();
}
