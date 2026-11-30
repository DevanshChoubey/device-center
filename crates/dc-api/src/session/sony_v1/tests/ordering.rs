//! Write ordering in the Sony session (rule A5): what was received before a write is handled
//! before it is built, and a reply to an earlier request never settles a later write.
//!
//! Every frame is computed by hand from the upstream framing algorithm
//! (`sonySocketBase.js:_encodeSonyMessage`: kind, seq, u32 length, payload, sum checksum,
//! escaping) with a scratch script written from it, and checked against the frames of
//! [`SET_AMBIENT_12`] and [`RET_AMBIENT_12`]. Payloads: `sonySocketV1.js:setAmbientSoundControl`
//! (68 02 11 02 00 01 00 <level>), `_parseAmbientSoundControl` (67 reply, 69 notification),
//! `setEqualizer` (58 01 <preset> 06 <bands>), `_parseEqualizer` (57 reply, 59 notification);
//! commit c7d169b. Our seq after the init is 1, and the device's next is 1; the ACKs carry
//! 1 - seq. The read-back after the ACK window is our deviation (rule A5), not upstream.

use super::*;

// A device notification of the noise-control setting (ambient, level 12), device seq 1; our ACK
// carries seq 0.
const NTFY_AMBIENT_12: &str = "3e 0c 01 00 00 00 08 69 02 01 02 00 01 00 0c 90 3c";
const ACK_OUT_0: &str = "3e 01 00 00 00 00 00 01 3c";
const ACK_OUT_1: &str = "3e 01 01 00 00 00 00 02 3c";
// The device's ACKs of our commands (seq not checked).
const ACK_IN_0: &str = "3e 01 00 00 00 00 00 01 3c";
const ACK_IN_1: &str = "3e 01 01 00 00 00 00 02 3c";
// SET ambient level 10 (our seq 1), its read-back GET (seq 0), and the replies.
const SET_AMBIENT_10: &str = "3e 0c 01 00 00 00 08 68 02 11 02 00 01 00 0a 9d 3c";
const GET_AMBIENT: &str = "3e 0c 00 00 00 00 02 66 02 76 3c";
const RET_AMBIENT_12_SEQ_0: &str = "3e 0c 00 00 00 00 08 67 02 01 02 00 01 00 0c 8d 3c";
const RET_AMBIENT_12_SEQ_1: &str = "3e 0c 01 00 00 00 08 67 02 01 02 00 01 00 0c 8e 3c";
const RET_AMBIENT_10_SEQ_0: &str = "3e 0c 00 00 00 00 08 67 02 01 02 00 01 00 0a 8b 3c";
const RET_AMBIENT_10_SEQ_1: &str = "3e 0c 01 00 00 00 08 67 02 01 02 00 01 00 0a 8c 3c";

fn ambient(level: u8) -> NcAsmSetting {
    NcAsmSetting {
        mode: ListeningMode::Ambient,
        focus_on_voice: false,
        ambient_level: level,
    }
}

fn confirmed_listening(level: u8, read_at: i64) -> Reading<WriteState<NcAsmSetting>> {
    Reading::Value {
        value: WriteState::Confirmed(ambient(level)),
        freshness: snapshot_at(read_at),
    }
}

// S1 scenario A of the write-ordering audit. W1 sets ambient 12; no report comes in its ACK
// window, so its read-back GET goes out (1010). A notification (1030) confirms W1 while the GET's
// reply is still on the way. W2 (ambient level 10) is asked for right after: the reply to W1's
// GET (1500) must not be taken as W2's report, so W2 waits for it, then sends its SET and its own
// read-back and is decided by that reply (1530).
#[tokio::test(start_paused = true)]
async fn the_reply_to_the_previous_read_back_does_not_settle_the_next_write() {
    let text = format!(
        "{INIT}{SET_AMBIENT_12}1030 in {NTFY_AMBIENT_12}\n1030 out {ACK_OUT_0}\n\
         1500 in {RET_AMBIENT_12_SEQ_0}\n1500 out {ACK_OUT_1}\n\
         1500 out {SET_AMBIENT_10}\n1510 in {ACK_IN_0}\n1510 out {GET_AMBIENT}\n1520 in {ACK_IN_1}\n\
         1530 in {RET_AMBIENT_10_SEQ_1}\n1530 out {ACK_OUT_0}\n"
    );
    let mut h = start(&text, xm4(), None).await;
    h.init_done().await;
    h.at(1000).await;
    let first = h.set(Setting::Listening(ambient_12())).await;
    assert_eq!(first.await.unwrap(), Ok(WriteOutcome::Confirmed));
    let second = h.set(Setting::Listening(ambient(10))).await;
    assert_eq!(second.await.unwrap(), Ok(WriteOutcome::Confirmed));
    let s = h.state.borrow().clone();
    assert_eq!(s.listening, confirmed_listening(10, 1530));
    h.at(30_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// S1 scenario B. W1's read-back GET is never answered in time (NotConfirmed at 6010). W2 at 6100
// is refused: the GET is still owed, and its late reply would be taken for W2's. The late reply
// (6200) is shown as what it is; the retry (6300) is decided by its own read-back (6330).
#[tokio::test(start_paused = true)]
async fn a_late_reply_to_an_expired_read_back_does_not_settle_the_next_write() {
    let text = format!(
        "{INIT}{SET_AMBIENT_12}6200 in {RET_AMBIENT_12_SEQ_1}\n6200 out {ACK_OUT_0}\n\
         6300 out {SET_AMBIENT_10}\n6310 in {ACK_IN_0}\n6310 out {GET_AMBIENT}\n6320 in {ACK_IN_1}\n\
         6330 in {RET_AMBIENT_10_SEQ_0}\n6330 out {ACK_OUT_1}\n"
    );
    let mut h = start(&text, xm4(), None).await;
    h.init_done().await;
    h.at(1000).await;
    let first = h.set(Setting::Listening(ambient_12())).await;
    assert_eq!(first.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(6100).await;
    let refused = h.set(Setting::Listening(ambient(10))).await;
    assert_eq!(
        refused.await.unwrap(),
        Err(ApiError::StateUnknown {
            feature: "noise control"
        })
    );
    h.at(6250).await;
    assert_eq!(
        h.state.borrow().listening,
        Reading::Value {
            value: WriteState::Confirmed(ambient_12()),
            freshness: snapshot_at(6200),
        }
    );
    h.at(6300).await;
    let second = h.set(Setting::Listening(ambient(10))).await;
    assert_eq!(second.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(h.state.borrow().listening, confirmed_listening(10, 6330));
    h.at(30_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// S2 folded into the S1 fix: a report that arrives before the device ACKed the SET (1005) was
// sent before the device handled it, so it does not replace the read-back: the GET still goes
// out after the ACK window, and the reply to it (1030) decides.
#[tokio::test(start_paused = true)]
async fn a_report_before_the_ack_does_not_replace_the_read_back() {
    let text = format!(
        "{INIT}1000 out 3e 0c 01 00 00 00 08 68 02 11 02 00 01 00 0c 9f 3c\n\
         1005 in {NTFY_AMBIENT_12}\n1005 out {ACK_OUT_0}\n1010 in {ACK_IN_0}\n\
         1310 out 3e 0c 00 00 00 00 02 66 02 76 3c\n1320 in {ACK_IN_1}\n\
         1330 in {RET_AMBIENT_12_SEQ_0}\n1330 out {ACK_OUT_1}\n"
    );
    let mut h = start(&text, xm4(), None).await;
    h.init_done().await;
    h.at(1000).await;
    let outcome = h.set(Setting::Listening(ambient_12())).await;
    assert_eq!(outcome.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(h.state.borrow().listening, confirmed_listening(12, 1330));
    h.at(30_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// R of the write-ordering audit. EqBands carries the preset the device reports now. The write is
// held while the init runs; the last init reply is followed, in the same instant, by a
// notification that the preset is now Custom 2 (a2) which waits unread in the channel when the
// write is taken. The SET carries a2, not the a1 of the init.
#[tokio::test(start_paused = true)]
async fn a_notification_unread_in_the_channel_is_applied_before_the_set_is_built() {
    const NTFY_EQ_A2: &str = "3e 0c 01 00 00 00 0a 59 01 a2 06 0a 0c 0d 0a 09 0b 5a 3c";
    const SET_EQ_A2: &str = "3e 0c 01 00 00 00 0a 58 01 a2 06 0b 0b 0b 0b 0b 0b 5a 3c";
    const GET_EQ: &str = "3e 0c 00 00 00 00 02 56 01 65 3c";
    const RET_EQ_A2: &str = "3e 0c 00 00 00 00 0a 57 01 a2 06 0b 0b 0b 0b 0b 0b 58 3c";
    // INIT ends with the ACK of its last reply; the notification is delivered with that reply.
    let (body, last) = INIT.trim_end().rsplit_once('\n').unwrap();
    assert!(last.starts_with("260 out"));
    let text = format!(
        "{body}\n260 in {NTFY_EQ_A2}\n{last}\n260 out {ACK_OUT_0}\n\
         400 out {SET_EQ_A2}\n410 in {ACK_IN_0}\n410 out {GET_EQ}\n420 in {ACK_IN_1}\n\
         430 in {RET_EQ_A2}\n430 out {ACK_OUT_1}\n"
    );
    let h = start(&text, xm4(), None).await;
    let outcome = h.set(Setting::EqBands([1; 6])).await;
    assert_eq!(outcome.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(
        h.state.borrow().equalizer,
        Reading::Value {
            value: WriteState::Confirmed(Equalizer {
                preset: EqPreset::Custom2,
                bands: [1; 6],
            }),
            freshness: snapshot_at(430),
        }
    );
    h.at(30_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// Two GETs of one setting owed, then a write. W1's read-back GET is never answered (NotConfirmed
// at 6010); a refresh (6100) asks for the noise control again and is not answered either, so two
// replies are owed. One late reply (30000) pays off one: a write asked for then (30050) is still
// refused. The second (30500) pays off the other, and only then does the retry go out and be
// decided by its own read-back reply (30540). Frames: W1's, the refresh's own GETs (the `out`
// lines of `REFRESH`, whose seq starts at 1 as here), then replies as above.
#[tokio::test(start_paused = true)]
async fn one_late_reply_does_not_pay_off_two_owed_reads() {
    let refresh_outs: Vec<&str> = REFRESH
        .lines()
        .filter(|l| l.contains(" out 3e 0c ") || l.contains(" out 3e 0e "))
        .collect();
    let refresh_outs = refresh_outs.join("\n") + "\n";
    let text = format!(
        "{INIT}{SET_AMBIENT_12}{refresh_outs}\
         30000 in {RET_AMBIENT_12_SEQ_1}\n30000 out {ACK_OUT_0}\n\
         30500 in {RET_AMBIENT_12_SEQ_0}\n30500 out {ACK_OUT_1}\n\
         30510 out {SET_AMBIENT_10}\n30520 in {ACK_IN_0}\n30520 out {GET_AMBIENT}\n\
         30530 in {ACK_IN_1}\n30540 in {RET_AMBIENT_10_SEQ_1}\n30540 out {ACK_OUT_0}\n"
    );
    let mut h = start(&text, xm4(), None).await;
    h.init_done().await;
    h.at(1000).await;
    let first = h.set(Setting::Listening(ambient_12())).await;
    assert_eq!(first.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(6100).await;
    h.commands.send(SessionCommand::Refresh).await.unwrap();
    h.at(30_050).await;
    let refused = h.set(Setting::Listening(ambient(10))).await;
    assert_eq!(
        refused.await.unwrap(),
        Err(ApiError::StateUnknown {
            feature: "noise control"
        })
    );
    h.at(30_501).await;
    let second = h.set(Setting::Listening(ambient(10))).await;
    assert_eq!(second.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(h.state.borrow().listening, confirmed_listening(10, 30_540));
    h.at(50_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}
