//! Voice notifications on protocol v2 (`46 01`, `48 01`): read when the T2 list names them, changed with
//! one write and one read-back, never asked on another list. The rest of the stream is
//! `xm5_init_derived.txt`.

// provenance: derived-doc, the T2 id 41 and the bytes: the sources at `sony::v2::opened_tests`; the reply
// `47 01 00 05` was seen on a real WF-C700N (andreabedini/overheard 91b42ca). Synthetic otherwise; framed by
// refit.py, not by our encoder.

use super::*;

const VOICE_OFF_CONFIRMED: &str = "0 out 3e 0c 00 00 00 00 02 00 00 0e 3c\n\
10 in 3e 01 01 00 00 00 00 02 3c\n\
20 in 3e 0c 00 00 00 00 05 01 00 02 00 00 14 3c\n\
20 out 3e 01 01 00 00 00 00 02 3c\n\
20 out 3e 0c 01 00 00 00 02 04 02 15 3c\n\
30 in 3e 01 00 00 00 00 00 01 3c\n\
30 out 3e 0c 00 00 00 00 02 06 00 14 3c\n\
40 in 3e 0c 01 00 00 00 08 05 02 05 31 2e 32 2e 33 13 3c\n\
40 out 3e 01 00 00 00 00 00 01 3c\n\
50 in 3e 01 01 00 00 00 00 02 3c\n\
60 in 3e 0c 00 00 00 00 0b 07 00 04 28 00 50 00 6b 00 25 00 2a 3c\n\
60 out 3e 01 01 00 00 00 00 02 3c\n\
60 out 3e 0e 01 00 00 00 02 06 00 17 3c\n\
70 in 3e 01 00 00 00 00 00 01 3c\n\
80 in 3e 0e 01 00 00 00 07 07 00 02 32 00 41 00 92 3c\n\
80 out 3e 01 00 00 00 00 00 01 3c\n\
80 out 3e 0c 00 00 00 00 02 22 08 38 3c\n\
90 in 3e 01 01 00 00 00 00 02 3c\n\
90 out 3e 0c 01 00 00 00 02 56 00 65 3c\n\
100 in 3e 0c 00 00 00 00 04 23 08 50 00 8b 3c\n\
100 out 3e 01 01 00 00 00 00 02 3c\n\
110 in 3e 01 00 00 00 00 00 01 3c\n\
110 out 3e 0c 00 00 00 00 02 66 17 8b 3c\n\
120 in 3e 0c 01 00 00 00 0a 57 00 10 06 0a 0c 0d 0a 09 0b c5 3c\n\
120 out 3e 01 00 00 00 00 00 01 3c\n\
130 in 3e 01 01 00 00 00 00 02 3c\n\
140 in 3e 0c 00 00 00 00 07 67 17 01 01 01 01 0c a1 3c\n\
140 out 3e 01 01 00 00 00 00 02 3c\n\
150 out 3e 0e 01 00 00 00 02 46 01 58 3c\n\
165 in 3e 01 00 00 00 00 00 01 3c\n\
165 out 3e 0c 00 00 00 00 02 e6 01 f5 3c\n\
170 in 3e 0e 01 00 00 00 04 47 01 00 05 60 3c\n\
170 out 3e 01 00 00 00 00 00 01 3c\n\
185 in 3e 01 01 00 00 00 00 02 3c\n\
185 out 3e 0c 01 00 00 00 02 f6 01 06 3c\n\
195 in 3e 0c 00 00 00 00 03 e7 01 01 f8 3c\n\
195 out 3e 01 01 00 00 00 00 02 3c\n\
205 in 3e 01 00 00 00 00 00 01 3c\n\
205 out 3e 0c 00 00 00 00 02 26 05 39 3c\n\
215 in 3e 0c 01 00 00 00 03 f7 01 00 08 3c\n\
215 out 3e 01 00 00 00 00 00 01 3c\n\
225 in 3e 01 01 00 00 00 00 02 3c\n\
225 out 3e 0c 01 00 00 00 02 f6 0c 11 3c\n\
235 in 3e 0c 00 00 00 00 04 27 05 10 00 4c 3c\n\
235 out 3e 01 01 00 00 00 00 02 3c\n\
245 in 3e 01 00 00 00 00 00 01 3c\n\
245 out 3e 0c 00 00 00 00 02 fa 0c 14 3c\n\
255 in 3e 0c 01 00 00 00 04 f7 0c 01 01 16 3c\n\
255 out 3e 01 00 00 00 00 00 01 3c\n\
265 in 3e 01 01 00 00 00 00 02 3c\n\
265 out 3e 0e 01 00 00 00 02 36 02 49 3c\n\
275 in 3e 0c 00 00 00 00 04 fb 0c 01 02 1a 3c\n\
275 out 3e 01 01 00 00 00 00 02 3c\n\
285 in 3e 01 00 00 00 00 00 01 3c\n\
295 in 3e 0e 01 00 00 00 04 37 02 00 00 4c 3c\n\
295 out 3e 01 00 00 00 00 00 01 3c\n\
1000 out 3e 0e 00 00 00 00 03 48 01 01 5b 3c\n\
1010 in 3e 01 01 00 00 00 00 02 3c\n\
1010 out 3e 0e 01 00 00 00 02 46 01 58 3c\n\
1020 in 3e 01 00 00 00 00 00 01 3c\n\
1030 in 3e 0e 00 00 00 00 04 47 01 01 05 60 3c\n\
1030 out 3e 01 01 00 00 00 00 02 3c\n";

const VOICE_STILL_ON: &str = "0 out 3e 0c 00 00 00 00 02 00 00 0e 3c\n\
10 in 3e 01 01 00 00 00 00 02 3c\n\
20 in 3e 0c 00 00 00 00 05 01 00 02 00 00 14 3c\n\
20 out 3e 01 01 00 00 00 00 02 3c\n\
20 out 3e 0c 01 00 00 00 02 04 02 15 3c\n\
30 in 3e 01 00 00 00 00 00 01 3c\n\
30 out 3e 0c 00 00 00 00 02 06 00 14 3c\n\
40 in 3e 0c 01 00 00 00 08 05 02 05 31 2e 32 2e 33 13 3c\n\
40 out 3e 01 00 00 00 00 00 01 3c\n\
50 in 3e 01 01 00 00 00 00 02 3c\n\
60 in 3e 0c 00 00 00 00 0b 07 00 04 28 00 50 00 6b 00 25 00 2a 3c\n\
60 out 3e 01 01 00 00 00 00 02 3c\n\
60 out 3e 0e 01 00 00 00 02 06 00 17 3c\n\
70 in 3e 01 00 00 00 00 00 01 3c\n\
80 in 3e 0e 01 00 00 00 07 07 00 02 32 00 41 00 92 3c\n\
80 out 3e 01 00 00 00 00 00 01 3c\n\
80 out 3e 0c 00 00 00 00 02 22 08 38 3c\n\
90 in 3e 01 01 00 00 00 00 02 3c\n\
90 out 3e 0c 01 00 00 00 02 56 00 65 3c\n\
100 in 3e 0c 00 00 00 00 04 23 08 50 00 8b 3c\n\
100 out 3e 01 01 00 00 00 00 02 3c\n\
110 in 3e 01 00 00 00 00 00 01 3c\n\
110 out 3e 0c 00 00 00 00 02 66 17 8b 3c\n\
120 in 3e 0c 01 00 00 00 0a 57 00 10 06 0a 0c 0d 0a 09 0b c5 3c\n\
120 out 3e 01 00 00 00 00 00 01 3c\n\
130 in 3e 01 01 00 00 00 00 02 3c\n\
140 in 3e 0c 00 00 00 00 07 67 17 01 01 01 01 0c a1 3c\n\
140 out 3e 01 01 00 00 00 00 02 3c\n\
150 out 3e 0e 01 00 00 00 02 46 01 58 3c\n\
165 in 3e 01 00 00 00 00 00 01 3c\n\
165 out 3e 0c 00 00 00 00 02 e6 01 f5 3c\n\
170 in 3e 0e 01 00 00 00 04 47 01 00 05 60 3c\n\
170 out 3e 01 00 00 00 00 00 01 3c\n\
185 in 3e 01 01 00 00 00 00 02 3c\n\
185 out 3e 0c 01 00 00 00 02 f6 01 06 3c\n\
195 in 3e 0c 00 00 00 00 03 e7 01 01 f8 3c\n\
195 out 3e 01 01 00 00 00 00 02 3c\n\
205 in 3e 01 00 00 00 00 00 01 3c\n\
205 out 3e 0c 00 00 00 00 02 26 05 39 3c\n\
215 in 3e 0c 01 00 00 00 03 f7 01 00 08 3c\n\
215 out 3e 01 00 00 00 00 00 01 3c\n\
225 in 3e 01 01 00 00 00 00 02 3c\n\
225 out 3e 0c 01 00 00 00 02 f6 0c 11 3c\n\
235 in 3e 0c 00 00 00 00 04 27 05 10 00 4c 3c\n\
235 out 3e 01 01 00 00 00 00 02 3c\n\
245 in 3e 01 00 00 00 00 00 01 3c\n\
245 out 3e 0c 00 00 00 00 02 fa 0c 14 3c\n\
255 in 3e 0c 01 00 00 00 04 f7 0c 01 01 16 3c\n\
255 out 3e 01 00 00 00 00 00 01 3c\n\
265 in 3e 01 01 00 00 00 00 02 3c\n\
265 out 3e 0e 01 00 00 00 02 36 02 49 3c\n\
275 in 3e 0c 00 00 00 00 04 fb 0c 01 02 1a 3c\n\
275 out 3e 01 01 00 00 00 00 02 3c\n\
285 in 3e 01 00 00 00 00 00 01 3c\n\
295 in 3e 0e 01 00 00 00 04 37 02 00 00 4c 3c\n\
295 out 3e 01 00 00 00 00 00 01 3c\n\
1000 out 3e 0e 00 00 00 00 03 48 01 01 5b 3c\n\
1010 in 3e 01 01 00 00 00 00 02 3c\n\
1010 out 3e 0e 01 00 00 00 02 46 01 58 3c\n\
1020 in 3e 01 00 00 00 00 00 01 3c\n\
1030 in 3e 0e 00 00 00 00 04 47 01 00 05 5f 3c\n\
1030 out 3e 01 01 00 00 00 00 02 3c\n";

async fn turned_off_on(text: &str) -> (Harness, Result<WriteOutcome, ApiError>) {
    let mut h = start_v2(text, xm5(), None).await;
    hosts_done(&mut h).await;
    assert!(matches!(
        h.state.borrow().voice_notifications,
        Reading::Value {
            value: WriteState::Confirmed(true),
            ..
        }
    ));
    h.at(1000).await;
    let outcome = h.set(Setting::VoiceNotifications(false)).await;
    let outcome = outcome.await.unwrap();
    quiet_after(&h, 30_000).await;
    (h, outcome)
}

#[tokio::test(start_paused = true)]
async fn a_listed_switch_is_read_and_a_change_is_read_back() {
    let (h, outcome) = turned_off_on(VOICE_OFF_CONFIRMED).await;
    assert_eq!(outcome, Ok(WriteOutcome::Confirmed));
    assert_eq!(h.state.borrow().voice_notifications, value(false, 1030));
}

// The device acknowledges the change and still says "on".
#[tokio::test(start_paused = true)]
async fn a_change_the_device_did_not_make_is_not_confirmed() {
    let (h, outcome) = turned_off_on(VOICE_STILL_ON).await;
    assert_eq!(outcome, Ok(WriteOutcome::NotConfirmed));
    assert!(matches!(
        h.state.borrow().voice_notifications,
        Reading::Value {
            value: WriteState::NotConfirmed {
                requested: false,
                last_confirmed: true
            },
            ..
        }
    ));
}
