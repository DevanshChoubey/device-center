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
const NTFY_AMBIENT_12: &str = "3e 0c 00 00 00 00 08 69 02 01 02 00 01 00 0c 8f 3c";
const ACK_OUT_0: &str = "3e 01 01 00 00 00 00 02 3c";
const ACK_OUT_1: &str = "3e 01 00 00 00 00 00 01 3c";
// The device's ACKs of our commands (seq not checked).
const ACK_IN_0: &str = "3e 01 01 00 00 00 00 02 3c";
const ACK_IN_1: &str = "3e 01 00 00 00 00 00 01 3c";
// SET ambient level 10 (our seq 1), its read-back GET (seq 0), and the replies.
const SET_AMBIENT_10: &str = "3e 0c 00 00 00 00 08 68 02 11 02 00 01 00 0a 9c 3c";
// The same frames without a time stamp, for fixtures that give their own.
const SET_AMBIENT_10_BODY: &str = "3e 0c 00 00 00 00 08 68 02 11 02 00 01 00 0a 9c 3c";
const SET_AMBIENT_12_BODY: &str = "3e 0c 00 00 00 00 08 68 02 11 02 00 01 00 0c 9e 3c";
const GET_AMBIENT: &str = "3e 0c 01 00 00 00 02 66 02 77 3c";
const RET_AMBIENT_12_SEQ_0: &str = "3e 0c 01 00 00 00 08 67 02 01 02 00 01 00 0c 8e 3c";
const RET_AMBIENT_12_SEQ_1: &str = "3e 0c 00 00 00 00 08 67 02 01 02 00 01 00 0c 8d 3c";
const RET_AMBIENT_10_SEQ_0: &str = "3e 0c 01 00 00 00 08 67 02 01 02 00 01 00 0a 8c 3c";
const RET_AMBIENT_10_SEQ_1: &str = "3e 0c 00 00 00 00 08 67 02 01 02 00 01 00 0a 8b 3c";

// The `out` frames of `REFRESH` with the other seq parity: `REFRESH` asks an odd number of
// requests, so a second refresh after it starts on the other side.
const REFRESH_OUTS_B: &str = "3000 out 3e 0c 01 00 00 00 02 10 00 1f 3c\n\
3010 out 3e 0c 00 00 00 00 02 56 01 65 3c\n\
3030 out 3e 0c 01 00 00 00 02 66 02 77 3c\n\
3060 out 3e 0e 00 00 00 00 03 46 01 01 59 3c\n\
3070 out 3e 0c 01 00 00 00 02 e6 02 f7 3c\n\
3090 out 3e 0c 00 00 00 00 02 f6 03 07 3c\n\
3110 out 3e 0c 01 00 00 00 02 f6 04 09 3c\n\
3130 out 3e 0c 00 00 00 00 02 f6 05 09 3c\n\
3150 out 3e 0c 01 00 00 00 02 fa 05 0e 3c\n";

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
// window, so its read-back GET goes out (1010). A notification (1030) is held: it never decides a
// write, only the reply to the GET does (1500), which confirms W1. W2 (ambient level 10) is asked
// for right after and its SET goes out at once; the reply to W1's GET was paid off by W1 and is
// not taken for W2's, so W2 is decided by its own reply (1530).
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

// S1 scenario B, under the 2026-12-01 amendment. W1's read-back GET is never answered in time
// (NotConfirmed at 6010) and stays owed. W2 at 6100 is not refused or held: its SET and GET go
// out at once. The late reply to W1's GET (6200) pays that owed request off, is held, and so does
// not settle W2: the reading is not changed by it. W2's own reply (6330) decides. This test used
// to expect W2 to be refused (StateUnknown) until the late reply arrived.
#[tokio::test(start_paused = true)]
async fn a_late_reply_to_an_expired_read_back_does_not_settle_the_next_write() {
    let text = format!(
        "{INIT}{SET_AMBIENT_12}6100 out {SET_AMBIENT_10_BODY}\n6110 in {ACK_IN_0}\n6110 out {GET_AMBIENT}\n\
         6120 in {ACK_IN_1}\n6200 in {RET_AMBIENT_12_SEQ_1}\n6200 out {ACK_OUT_0}\n\
         6330 in {RET_AMBIENT_10_SEQ_0}\n6330 out {ACK_OUT_1}\n"
    );
    let mut h = start(&text, xm4(), None).await;
    h.init_done().await;
    h.at(1000).await;
    let first = h.set(Setting::Listening(ambient_12())).await;
    assert_eq!(first.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(6100).await;
    let second = h.set(Setting::Listening(ambient(10))).await;
    h.at(6250).await;
    // the late reply (level 12) is held: the write is still pending on its own value
    assert!(matches!(
        h.state.borrow().listening,
        Reading::Value {
            value: WriteState::Pending { .. },
            ..
        }
    ));
    assert_eq!(second.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(h.state.borrow().listening, confirmed_listening(10, 6330));
    h.at(30_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// A dropped reply, then two writes (amendment). W1's GET is answered by nobody: NotConfirmed at
// 6010, one reply owed. W2 (6100) goes out at once and gets one reply (6200): it pays off W1's
// GET, so it is not W2's answer, and W2 ends NotConfirmed; the request it answered is forgiven.
// W2's read-back stays owed 5 s more (to 16100) and leaves a ghost until its natural time (41110,
// Amendment 3b): W3 (16200) is inside it and ends NotConfirmed, W4 (41500) is decided by its own
// reply. A device that dropped one reply costs a few NotConfirmed within ~70 s.
#[tokio::test(start_paused = true)]
async fn a_dropped_reply_costs_one_not_confirmed_then_writes_work() {
    let text = format!(
        "{INIT}{SET_AMBIENT_12}6100 out {SET_AMBIENT_10_BODY}\n6110 in {ACK_IN_0}\n6110 out {GET_AMBIENT}\n\
         6120 in {ACK_IN_1}\n6200 in {RET_AMBIENT_10_SEQ_1}\n6200 out {ACK_OUT_0}\n\
         16200 out {SET_AMBIENT_12_BODY}\n16210 in {ACK_IN_0}\n16210 out {GET_AMBIENT}\n\
         16220 in {ACK_IN_1}\n16300 in {RET_AMBIENT_12_SEQ_0}\n16300 out {ACK_OUT_1}\n\
         41500 out {SET_AMBIENT_12_BODY}\n41510 in {ACK_IN_0}\n41510 out {GET_AMBIENT}\n\
         41520 in {ACK_IN_1}\n41600 in {RET_AMBIENT_12_SEQ_1}\n41600 out {ACK_OUT_0}\n"
    );
    let mut h = start(&text, xm4(), None).await;
    h.init_done().await;
    h.at(1000).await;
    let first = h.set(Setting::Listening(ambient_12())).await;
    assert_eq!(first.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(6100).await;
    let second = h.set(Setting::Listening(ambient(10))).await;
    assert_eq!(second.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(16_200).await;
    let third = h.set(Setting::Listening(ambient_12())).await;
    // inside the ghost that forgiving W2 left (its read-back is forgotten at 11110 and its
    // natural time is 41110, Amendment 3b) no reply confirms: NotConfirmed (stricter than before)
    assert_eq!(third.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(41_500).await;
    let fourth = h.set(Setting::Listening(ambient_12())).await;
    assert_eq!(fourth.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(h.state.borrow().listening, confirmed_listening(12, 41_600));
    h.at(60_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// S2 folded into the S1 fix: a report that arrives before the device ACKed the SET (1005) was
// sent before the device handled it, so it does not replace the read-back: the GET still goes
// out after the ACK window, and the reply to it (1030) decides.
#[tokio::test(start_paused = true)]
async fn a_report_before_the_ack_does_not_replace_the_read_back() {
    let text = format!(
        "{INIT}1000 out 3e 0c 00 00 00 00 08 68 02 11 02 00 01 00 0c 9e 3c\n\
         1005 in {NTFY_AMBIENT_12}\n1005 out {ACK_OUT_0}\n1010 in {ACK_IN_0}\n\
         1310 out 3e 0c 01 00 00 00 02 66 02 77 3c\n1320 in {ACK_IN_1}\n\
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
    const NTFY_EQ_A2: &str = "3e 0c 00 00 00 00 0a 59 01 a2 06 0a 0c 0d 0a 09 0b 59 3c";
    const SET_EQ_A2: &str = "3e 0c 00 00 00 00 0a 58 01 a2 06 0b 0b 0b 0b 0b 0b 59 3c";
    const GET_EQ: &str = "3e 0c 01 00 00 00 02 56 01 66 3c";
    const RET_EQ_A2: &str = "3e 0c 01 00 00 00 0a 57 01 a2 06 0b 0b 0b 0b 0b 0b 59 3c";
    // INIT ends with the ACK of its last reply; the notification is delivered with that reply.
    let (body, last) = INIT.trim_end().rsplit_once('\n').unwrap();
    assert!(last.starts_with("240 out"));
    let text = format!(
        "{body}\n240 in {NTFY_EQ_A2}\n{last}\n240 out {ACK_OUT_0}\n\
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

// Two GETs of one setting owed, then a write whose replies equal its target (amendment). W1 and
// W2 each end NotConfirmed with their read-back GET unanswered (6010, 11100): two replies are
// owed. W3 (ambient 10, asked at 11200) goes out at once. Three replies all show level 10: the
// first two (11300, 11400) pay off the owed GETs, are held and do not settle W3, which is still
// pending at 11500; the third (11600) is the first after both are paid, and decides.
#[tokio::test(start_paused = true)]
async fn two_owed_replies_equal_to_the_target_are_not_the_answer() {
    let text = format!(
        "{INIT}{SET_AMBIENT_12}6100 out {SET_AMBIENT_12_BODY}\n6110 in {ACK_IN_0}\n6110 out {GET_AMBIENT}\n\
         6120 in {ACK_IN_1}\n\
         11200 out {SET_AMBIENT_10_BODY}\n11210 in {ACK_IN_0}\n11210 out {GET_AMBIENT}\n\
         11220 in {ACK_IN_1}\n\
         11300 in {RET_AMBIENT_10_SEQ_1}\n11300 out {ACK_OUT_0}\n\
         11400 in {RET_AMBIENT_10_SEQ_0}\n11400 out {ACK_OUT_1}\n\
         11600 in {RET_AMBIENT_10_SEQ_1}\n11600 out {ACK_OUT_0}\n"
    );
    let mut h = start(&text, xm4(), None).await;
    h.init_done().await;
    h.at(1000).await;
    let first = h.set(Setting::Listening(ambient_12())).await;
    assert_eq!(first.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(6100).await;
    let second = h.set(Setting::Listening(ambient_12())).await;
    assert_eq!(second.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(11_200).await;
    let third = h.set(Setting::Listening(ambient(10))).await;
    h.at(11_500).await;
    assert!(matches!(
        h.state.borrow().listening,
        Reading::Value {
            value: WriteState::Pending { .. },
            ..
        }
    ));
    assert_eq!(third.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(h.state.borrow().listening, confirmed_listening(10, 11_600));
    h.at(30_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// Owed counts reset at link start (amendment). Link 1 ends with W1's read-back GET unanswered
// (NotConfirmed, one reply owed); link 2 starts from link 1's snapshot and its one write is
// decided by its one reply. This cannot fail first: the count lives in the session, which is new
// for every link; the test guards that it stays so.
#[tokio::test(start_paused = true)]
async fn owed_replies_do_not_survive_a_reconnect() {
    let mut first = start(&format!("{INIT}{SET_AMBIENT_12}"), xm4(), None).await;
    first.init_done().await;
    first.at(1000).await;
    let write = first.set(Setting::Listening(ambient_12())).await;
    assert_eq!(write.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    first.commands.send(SessionCommand::Close).await.unwrap();
    let (link1, _) = first.ended().await;

    let text = format!("{INIT}{SET_AMBIENT_12}{RET_AMBIENT_12}");
    let mut second = start_seeded(&text, xm4(), None, |_| link1).await;
    second.init_done().await;
    second.at(1000).await;
    let write = second.set(Setting::Listening(ambient_12())).await;
    assert_eq!(write.await.unwrap(), Ok(WriteOutcome::Confirmed));
}

// Amendment 2: an owed reply is forgotten 30 s after its request expired. W1's GET (sent 1010)
// is dropped: expired 6010, forgotten 36010. A write inside the 30 s ends NotConfirmed (the
// dropped-reply test above); W2 at 40000 is decided by its one reply, Confirmed.
#[tokio::test(start_paused = true)]
async fn an_owed_reply_is_forgotten_30_s_after_it_expired() {
    let text = format!(
        "{INIT}{SET_AMBIENT_12}40000 out {SET_AMBIENT_10_BODY}\n40010 in {ACK_IN_0}\n\
         40010 out {GET_AMBIENT}\n40020 in {ACK_IN_1}\n40100 in {RET_AMBIENT_10_SEQ_1}\n\
         40100 out {ACK_OUT_0}\n"
    );
    let mut h = start(&text, xm4(), None).await;
    h.init_done().await;
    h.at(1000).await;
    let first = h.set(Setting::Listening(ambient_12())).await;
    assert_eq!(first.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(40_000).await;
    let second = h.set(Setting::Listening(ambient(10))).await;
    assert_eq!(second.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(h.state.borrow().listening, confirmed_listening(10, 40_100));
}

// I3 of the review: a refresh GET counts as owed. Two refreshes (1000, 12000) are not answered, so
// two listening GETs are owed (and the reading becomes NoReply). The first late reply (30000,
// level 12) pays the first and brings the reading back; a write of ambient 10 (30100) then goes
// out with one GET still owed. The second late reply (level 12, read before the SET) arrives
// after the write's GET and pays the refresh's owed GET: it is not the write's answer, which is
// the reply after it (level 10). Without the owed count for refresh GETs (`replies.expect` in
// `read_all`) the second late reply would decide the write as NotConfirmed(12). A refresh is 10
// commands (even), so both batches carry the seqs of `REFRESH`'s `out` lines. Device seq
// alternates 1, 0, 1 and our ACKs carry 0, 1, 0.
#[tokio::test(start_paused = true)]
async fn a_late_reply_to_a_refresh_get_does_not_settle_a_write() {
    let refresh_outs: Vec<&str> = REFRESH
        .lines()
        .filter(|l| l.contains(" out 3e 0c ") || l.contains(" out 3e 0e "))
        .collect();
    assert_eq!(refresh_outs.len(), 9);
    let refresh_outs = refresh_outs.join("\n") + "\n";
    let text = format!(
        "{INIT}{refresh_outs}{REFRESH_OUTS_B}\
         30000 in {RET_AMBIENT_12_SEQ_1}\n30000 out {ACK_OUT_0}\n\
         30100 out {SET_AMBIENT_10_BODY}\n30110 in {ACK_IN_0}\n30110 out {GET_AMBIENT}\n\
         30120 in {ACK_IN_1}\n30200 in {RET_AMBIENT_12_SEQ_0}\n30200 out {ACK_OUT_1}\n\
         30300 in {RET_AMBIENT_10_SEQ_1}\n30300 out {ACK_OUT_0}\n"
    );
    let mut h = start(&text, xm4(), None).await;
    h.init_done().await;
    h.at(1000).await;
    h.commands.send(SessionCommand::Refresh).await.unwrap();
    h.at(12_000).await;
    h.commands.send(SessionCommand::Refresh).await.unwrap();
    h.at(30_100).await;
    let write = h.set(Setting::Listening(ambient(10))).await;
    assert_eq!(write.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(h.state.borrow().listening, confirmed_listening(10, 30_300));
    h.at(60_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// M1 of the review (the Sony form of probe P2): a slow device. W1's GET (1010) is answered late;
// W2 (6100, ambient 10) is paid by that late reply (6200) and its own reply is late too, so W2
// ends NotConfirmed (11110) and its read-back stays owed for 5 s more. W3 (11150, ambient 12) is
// inside that: W2's late reply (11200, level 12, which equals W3's target) pays that entry and
// does not settle W3, which ends NotConfirmed, never Confirmed on a reply read before W3's SET.
#[tokio::test(start_paused = true)]
async fn a_late_own_reply_after_forgiveness_does_not_settle_the_next_write() {
    let text = format!(
        "{INIT}{SET_AMBIENT_12}6100 out {SET_AMBIENT_10_BODY}\n6110 in {ACK_IN_0}\n\
         6110 out {GET_AMBIENT}\n6120 in {ACK_IN_1}\n6200 in {RET_AMBIENT_12_SEQ_1}\n\
         6200 out {ACK_OUT_0}\n11150 out {SET_AMBIENT_12_BODY}\n11160 in {ACK_IN_0}\n\
         11160 out {GET_AMBIENT}\n11170 in {ACK_IN_1}\n11200 in {RET_AMBIENT_12_SEQ_0}\n\
         11200 out {ACK_OUT_1}\n"
    );
    let mut h = start(&text, xm4(), None).await;
    h.init_done().await;
    h.at(1000).await;
    let first = h.set(Setting::Listening(ambient_12())).await;
    assert_eq!(first.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(6100).await;
    let second = h.set(Setting::Listening(ambient(10))).await;
    assert_eq!(second.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(11_150).await;
    let third = h.set(Setting::Listening(ambient_12())).await;
    assert_eq!(third.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(30_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// M5 of the review: an undecodable NOTIFY during a gate is not a reply. W1's SET (1000) and
// read-back GET (1010) go out; a garbled notification of the noise control (1030, level byte
// missing) neither decides W1 nor pays W1's own owed GET; W1's real reply (1500) decides it. W2
// (1600) then goes out with nothing owed: its own reply (1630) decides it, not a stray one.
// The frame is the NTFY 69 02 01 02 00 01 00 0c of `NTFY_AMBIENT_12` cut to 69 02 01 (3 bytes).
#[tokio::test(start_paused = true)]
async fn a_garbled_notification_is_not_a_reply() {
    // device seq 1 (ack carries 0); kind 0c, len 3, payload 69 02 01, checksum = 0c+01+00000003 + 69+02+01 sum
    const GARBLED_NTFY: &str = "3e 0c 00 00 00 00 03 69 02 01 7b 3c";
    let text = format!(
        "{INIT}{SET_AMBIENT_12}1030 in {GARBLED_NTFY}\n1030 out {ACK_OUT_0}\n\
         1500 in {RET_AMBIENT_12_SEQ_0}\n1500 out {ACK_OUT_1}\n\
         1600 out {SET_AMBIENT_10_BODY}\n1610 in {ACK_IN_0}\n1610 out {GET_AMBIENT}\n\
         1620 in {ACK_IN_1}\n1630 in {RET_AMBIENT_10_SEQ_1}\n1630 out {ACK_OUT_0}\n"
    );
    let mut h = start(&text, xm4(), None).await;
    h.init_done().await;
    h.at(1000).await;
    let first = h.set(Setting::Listening(ambient_12())).await;
    assert_eq!(first.await.unwrap(), Ok(WriteOutcome::Confirmed));
    h.at(1600).await;
    let second = h.set(Setting::Listening(ambient(10))).await;
    assert_eq!(second.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(h.state.borrow().listening, confirmed_listening(10, 1630));
    h.at(30_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// Amendment 3 (the debt clock does not roll forward): W1's GET (sent 1010) is dropped; it is
// forgotten at 36010. A refresh at 21000 is answered at once (frames of `REFRESH`): its reply pays
// W1's dropped GET, and the refresh's own owed GET takes the earlier forget time (36010, not
// 56000). A write at 40000 answered at once is therefore decided by its own reply: Confirmed.
// Without the rule the refresh's entry would still be owed at 40000 and the write would end
// NotConfirmed, and so would every write while the app keeps refreshing.
#[tokio::test(start_paused = true)]
async fn polling_does_not_keep_a_dropped_reply_owed() {
    // `REFRESH` asks nine requests (odd), so every frame after it carries the other parity of the
    // frames above: our seq and the device's seq are both on the other side.
    const SET_10_AFTER: &str = "3e 0c 01 00 00 00 08 68 02 11 02 00 01 00 0a 9d 3c";
    const GET_AFTER: &str = "3e 0c 00 00 00 00 02 66 02 76 3c";
    let text = format!(
        "{INIT}{SET_AMBIENT_12}{REFRESH}\
         40000 out {SET_10_AFTER}\n40010 in {ACK_IN_1}\n40010 out {GET_AFTER}\n\
         40020 in {ACK_IN_0}\n40100 in {RET_AMBIENT_10_SEQ_0}\n40100 out {ACK_OUT_1}\n\
         57500 out {SET_10_AFTER}\n57510 in {ACK_IN_1}\n57510 out {GET_AFTER}\n\
         57520 in {ACK_IN_0}\n57600 in {RET_AMBIENT_10_SEQ_1}\n57600 out {ACK_OUT_0}\n"
    );
    let mut h = start(&text, xm4(), None).await;
    h.init_done().await;
    h.at(1000).await;
    let first = h.set(Setting::Listening(ambient_12())).await;
    assert_eq!(first.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(21_000).await;
    h.commands.send(SessionCommand::Refresh).await.unwrap();
    h.at(40_000).await;
    let inside = h.set(Setting::Listening(ambient(10))).await;
    // inside the ghost the hand-over leaves (the refresh's entry, natural time 56600): its reply
    // could be a forgotten read's, so no reply confirms (Amendment 3b)
    assert_eq!(inside.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(57_500).await;
    let write = h.set(Setting::Listening(ambient(10))).await;
    assert_eq!(write.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(h.state.borrow().listening, confirmed_listening(10, 57_600));
    h.at(80_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// Amendment 3 for the Sony v2 protocol, which shares the owed-GET bookkeeping (`Replies`) with v1
// (there is no v2 refresh fixture to replay end to end). One GET of a setting is dropped
// (asked at 0, forgotten at 35 s), refreshes every 20 s are each answered by one reply: each
// reply pays the oldest entry and the one behind it takes the earlier forget time, so at 40 s
// nothing of that setting is owed and a write is not held behind any reply.
#[tokio::test(start_paused = true)]
async fn polling_does_not_keep_a_dropped_get_owed_in_the_shared_bookkeeping() {
    use super::super::values::{Replies, Want};
    use tokio::time::{Duration, advance};
    let mut replies = Replies::default();
    replies.expect(Want::PauseWhenTakenOff); // dropped
    advance(Duration::from_secs(20)).await;
    replies.expect(Want::PauseWhenTakenOff); // refresh at 20 s
    replies.bump(Want::PauseWhenTakenOff); // its reply pays the dropped one
    assert_eq!(
        replies.owed_before(Want::PauseWhenTakenOff, replies.mark()),
        1
    );
    advance(Duration::from_secs(20)).await;
    // 40 s: the refresh's own entry took the dropped one's forget time (35 s) and is gone
    assert_eq!(
        replies.owed_before(Want::PauseWhenTakenOff, replies.mark()),
        0
    );
}

// The refresh frames of the two-refresh scenarios below: two refreshes (1000, 12000) each owe one
// GET of the noise control; the first one's reply is late (30000, level 12) and pays the first
// entry, so the second takes its forget time (36000) and leaves a ghost until its natural time
// (47000, Amendment 3b).
fn two_refreshes_and_a_late_reply() -> String {
    let refresh_outs: Vec<&str> = REFRESH
        .lines()
        .filter(|l| l.contains(" out 3e 0c ") || l.contains(" out 3e 0e "))
        .collect();
    assert_eq!(refresh_outs.len(), 9);
    let refresh_outs = refresh_outs.join("\n") + "\n";
    format!(
        "{INIT}{refresh_outs}{REFRESH_OUTS_B}\
         30000 in {RET_AMBIENT_12_SEQ_1}\n30000 out {ACK_OUT_0}\n"
    )
}

async fn after_two_refreshes(text: &str, write_at: u64) -> (Harness, WriteOutcome) {
    let mut h = start(text, xm4(), None).await;
    h.init_done().await;
    h.at(1000).await;
    h.commands.send(SessionCommand::Refresh).await.unwrap();
    h.at(12_000).await;
    h.commands.send(SessionCommand::Refresh).await.unwrap();
    h.at(write_at).await;
    let write = h.set(Setting::Listening(ambient(10))).await;
    let outcome = write.await.unwrap().unwrap();
    h.at(write_at.saturating_add(25_000)).await;
    (h, outcome)
}

// The noise-control GETs of the two-refresh scenarios go out at 1.6 s and at 14 s (a refresh is
// paced by the 300 ms ACK window of each command; measured with a probe in `Replies::expect`). The
// first is owed until 36600 and the second inherits that when the late reply pays the first, so
// from 36600 a ghost lives until the second's natural time, 14 s + 5 s + 30 s = 49000.
const IN_GHOST: u64 = 37_000;
const AFTER_GHOST: u64 = 52_000;

// A slow-ACK write (the SET is not ACKed within 300 ms), I-C (re-review probe SG4b): the device
// ACKs at +400 ms, in order. The read-back GET goes out only after that first ACK, so the
// forgotten read's late reply (+400 ms, level 10 = the target) arrives before it is asked and is
// not its answer; the device then refuses the SET (level 12 to the read-back): NotConfirmed.
// derived-doc: the re-review's probe SG4b (wo-main-rereview.md); frames as above.
#[tokio::test(start_paused = true)]
async fn sg4b_a_slow_ack_does_not_let_a_late_reply_confirm_a_refused_write() {
    let t = IN_GHOST;
    let text = format!(
        "{}{t} out {SET_AMBIENT_10_BODY}\n{} in {RET_AMBIENT_10_SEQ_0}\n{} out {ACK_OUT_1}\n\
         {} in {ACK_IN_0}\n{} out {GET_AMBIENT}\n{} in {ACK_IN_1}\n\
         {} in {RET_AMBIENT_12_SEQ_1}\n{} out {ACK_OUT_0}\n",
        two_refreshes_and_a_late_reply(),
        t + 400,
        t + 400,
        t + 410,
        t + 410,
        t + 420,
        t + 500,
        t + 500
    );
    let (h, outcome) = after_two_refreshes(&text, t).await;
    assert_eq!(outcome, WriteOutcome::NotConfirmed);
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// SG4b's mirror (G5): the same slow ACK inside the ghost; the late reply says level 12, the
// device applies the SET and reports 10. A ghost is live: NotConfirmed (the cost of 3b).
#[tokio::test(start_paused = true)]
async fn sg5_a_slow_ack_inside_a_live_ghost_is_not_confirmed() {
    let t = IN_GHOST;
    let text = format!(
        "{}{t} out {SET_AMBIENT_10_BODY}\n{} in {RET_AMBIENT_12_SEQ_0}\n{} out {ACK_OUT_1}\n\
         {} in {ACK_IN_0}\n{} out {GET_AMBIENT}\n{} in {ACK_IN_1}\n\
         {} in {RET_AMBIENT_10_SEQ_1}\n{} out {ACK_OUT_0}\n",
        two_refreshes_and_a_late_reply(),
        t + 400,
        t + 400,
        t + 410,
        t + 410,
        t + 420,
        t + 500,
        t + 500
    );
    let (h, outcome) = after_two_refreshes(&text, t).await;
    assert_eq!(outcome, WriteOutcome::NotConfirmed);
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// The same slow ACK after the ghost lapsed: the device applies the SET and reports 10: Confirmed.
#[tokio::test(start_paused = true)]
async fn sg5_a_slow_ack_after_the_ghost_lapses_confirms_an_applied_write() {
    let t = AFTER_GHOST;
    let text = format!(
        "{}{t} out {SET_AMBIENT_10_BODY}\n{} in {ACK_IN_0}\n{} out {GET_AMBIENT}\n\
         {} in {ACK_IN_1}\n{} in {RET_AMBIENT_10_SEQ_0}\n{} out {ACK_OUT_1}\n",
        two_refreshes_and_a_late_reply(),
        t + 400,
        t + 400,
        t + 410,
        t + 500,
        t + 500
    );
    let (h, outcome) = after_two_refreshes(&text, t).await;
    assert_eq!(outcome, WriteOutcome::Confirmed);
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// A device that never ACKs the SET: no read-back is asked, and the write ends NotConfirmed.
#[tokio::test(start_paused = true)]
async fn a_set_that_is_never_acked_asks_no_read_back_and_is_not_confirmed() {
    let text = format!("{INIT}1000 out {SET_AMBIENT_10_BODY}\n");
    let mut h = start(&text, xm4(), None).await;
    h.init_done().await;
    h.at(1000).await;
    let write = h.set(Setting::Listening(ambient(10))).await;
    assert_eq!(write.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(20_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// G4 before the SET's ACK (the late reply is held as the gate is not armed): the forgotten read's
// late reply (level 10 = target) comes at +5 ms, the device then refuses (level 12): NotConfirmed.
// derived-doc: the controller's brief, exec-brief.md Amendment 3a/3b (2026-12-01); frames as above.
#[tokio::test(start_paused = true)]
async fn g4_a_late_reply_before_the_ack_does_not_confirm_a_refused_write() {
    let t = IN_GHOST;
    let text = format!(
        "{}{t} out {SET_AMBIENT_10_BODY}\n{} in {RET_AMBIENT_10_SEQ_0}\n{} out {ACK_OUT_1}\n\
         {} in {ACK_IN_0}\n{} out {GET_AMBIENT}\n{} in {ACK_IN_1}\n\
         {} in {RET_AMBIENT_12_SEQ_1}\n{} out {ACK_OUT_0}\n",
        two_refreshes_and_a_late_reply(),
        t + 5,
        t + 5,
        t + 10,
        t + 10,
        t + 20,
        t + 100,
        t + 100
    );
    let (h, outcome) = after_two_refreshes(&text, t).await;
    assert_eq!(outcome, WriteOutcome::NotConfirmed);
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// Ruling 3b-all: a hand-over-forgotten read's late reply arrives in order AFTER the write's
// read-back GET went out (the device answered the old request slowly) and equals the target; it
// pays the write's own entry. A ghost is live (until 49000), so it does not confirm; the
// device then refuses the SET (level 12): NotConfirmed.
// derived-doc: the controller's brief, exec-brief.md Ruling 3b-all (2026-12-01); frames as above.
#[tokio::test(start_paused = true)]
async fn g4_a_forgotten_reads_late_reply_after_the_read_back_does_not_confirm_a_refused_write() {
    let t = IN_GHOST;
    let text = format!(
        "{}{t} out {SET_AMBIENT_10_BODY}\n{} in {ACK_IN_0}\n{} out {GET_AMBIENT}\n\
         {} in {ACK_IN_1}\n{} in {RET_AMBIENT_10_SEQ_0}\n{} out {ACK_OUT_1}\n\
         {} in {RET_AMBIENT_12_SEQ_1}\n{} out {ACK_OUT_0}\n",
        two_refreshes_and_a_late_reply(),
        t + 10,
        t + 10,
        t + 20,
        t + 100,
        t + 100,
        t + 200,
        t + 200
    );
    let (h, outcome) = after_two_refreshes(&text, t).await;
    assert_eq!(outcome, WriteOutcome::NotConfirmed);
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// G5 inside the live ghost, after the read-back GET: the late reply says 12, the device applies
// the SET and says 10. The ghost is live, so NotConfirmed (the cost of 3b, the safe side).
#[tokio::test(start_paused = true)]
async fn g5_inside_a_live_ghost_after_the_read_back_is_not_confirmed() {
    let t = IN_GHOST;
    let text = format!(
        "{}{t} out {SET_AMBIENT_10_BODY}\n{} in {ACK_IN_0}\n{} out {GET_AMBIENT}\n\
         {} in {ACK_IN_1}\n{} in {RET_AMBIENT_12_SEQ_0}\n{} out {ACK_OUT_1}\n\
         {} in {RET_AMBIENT_10_SEQ_1}\n{} out {ACK_OUT_0}\n",
        two_refreshes_and_a_late_reply(),
        t + 10,
        t + 10,
        t + 20,
        t + 100,
        t + 100,
        t + 200,
        t + 200
    );
    let (h, outcome) = after_two_refreshes(&text, t).await;
    assert_eq!(outcome, WriteOutcome::NotConfirmed);
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// The same write after the ghost lapsed, answered at once with the target: Confirmed.
#[tokio::test(start_paused = true)]
async fn g5_after_the_ghost_lapses_is_confirmed() {
    let t = AFTER_GHOST;
    let text = format!(
        "{}{t} out {SET_AMBIENT_10_BODY}\n{} in {ACK_IN_0}\n{} out {GET_AMBIENT}\n\
         {} in {ACK_IN_1}\n{} in {RET_AMBIENT_10_SEQ_0}\n{} out {ACK_OUT_1}\n",
        two_refreshes_and_a_late_reply(),
        t + 10,
        t + 10,
        t + 20,
        t + 100,
        t + 100
    );
    let (h, outcome) = after_two_refreshes(&text, t).await;
    assert_eq!(outcome, WriteOutcome::Confirmed);
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// Ruling 3b-c on Sony: the quarantine blocks deciding, never accounting. One reply is dropped (W1
// at 1000, whose GET is owed until 36010). Writes every 15 s from 35 s are each answered at once
// with the target. W(35 s) is paid W1's debt first and is not confirmed, and its own entry, left
// owed, is forgiven early and leaves a ghost until 70010; W(50 s) and W(65 s) fall inside it:
// NotConfirmed; W(80 s) and W(95 s) are Confirmed. The heal bound is up to about 70 s after the
// drop. The device's seqs alternate; each write is SET (seq 1), GET (seq 0).
// derived-doc: the controller's brief, exec-brief.md Ruling 3b-c (2026-12-01).
#[tokio::test(start_paused = true)]
async fn writes_every_15_s_after_a_dropped_reply_heal_after_the_ghost() {
    let times = [35_000u64, 50_000, 65_000, 80_000, 95_000];
    let mut text = format!("{INIT}{SET_AMBIENT_12}");
    for (i, t) in times.iter().enumerate() {
        let (ret, ack) = if i % 2 == 0 {
            (RET_AMBIENT_10_SEQ_1, ACK_OUT_0)
        } else {
            (RET_AMBIENT_10_SEQ_0, ACK_OUT_1)
        };
        text = format!(
            "{text}{t} out {SET_AMBIENT_10_BODY}\n{} in {ACK_IN_0}\n{} out {GET_AMBIENT}\n\
             {} in {ACK_IN_1}\n{} in {ret}\n{} out {ack}\n",
            t.saturating_add(10),
            t.saturating_add(10),
            t.saturating_add(20),
            t.saturating_add(100),
            t.saturating_add(100)
        );
    }
    let mut h = start(&text, xm4(), None).await;
    h.init_done().await;
    h.at(1000).await;
    let first = h.set(Setting::Listening(ambient_12())).await;
    assert_eq!(first.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    let mut outcomes = Vec::new();
    for t in times {
        h.at(t).await;
        let write = h.set(Setting::Listening(ambient(10))).await;
        outcomes.push(write.await.unwrap().unwrap());
    }
    assert_eq!(
        outcomes,
        vec![
            WriteOutcome::NotConfirmed,
            WriteOutcome::NotConfirmed,
            WriteOutcome::NotConfirmed,
            WriteOutcome::Confirmed,
            WriteOutcome::Confirmed,
        ]
    );
    h.at(120_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// The Sony v2 opcode list of `is_notification` (the V2_NTFY_* constants of `protocol.rs`, each
// cited there to its upstream source): a payload starting with one of these is a push whatever its
// body; a reply opcode, a v1-only opcode, an opcode of the other command, an empty payload, an
// ACK and an unknown kind are not.
// derived-upstream: sonySocketV2.js notification opcodes, via the constants' own citations.
#[test]
fn the_v2_opcode_list_decides_what_a_notification_is() {
    use super::super::protocol::Protocol;
    use dc_protocol::sony::frame::MessageType;
    let v2 = Protocol::V2 { context: None };
    for opcode in [0x25u8, 0x29, 0x59, 0x69, 0xF9, 0xFD, 0xE9] {
        assert!(
            v2.is_notification(MessageType::Command1, &[opcode, 0, 0]),
            "{opcode:#x}"
        );
        assert!(!v2.is_notification(MessageType::Command2, &[opcode, 0, 0]));
    }
    for opcode in [0x39u8, 0x49] {
        assert!(
            v2.is_notification(MessageType::Command2, &[opcode, 0, 0]),
            "{opcode:#x}"
        );
        assert!(
            !v2.is_notification(MessageType::Command1, &[opcode, 0, 0]),
            "{opcode:#x}"
        );
    }
    // v1's battery notification is not a v2 one; a reply opcode is never a notification.
    assert!(!v2.is_notification(MessageType::Command1, &[0x13, 0]));
    assert!(!v2.is_notification(MessageType::Command1, &[0x67, 0x02]));
    assert!(!v2.is_notification(MessageType::Command1, &[]));
    assert!(!v2.is_notification(MessageType::Ack, &[0x69]));
    assert!(!v2.is_notification(MessageType::Unknown(7), &[0x69]));
}

// Ruling 3b-d on Sony: a write whose reply was quarantined owes no debt (3b-c) and leaves a short
// ghost until its window end + 5 s. Ghost as in the G4 tests (two refreshes, the first one's late
// reply at 30000, ghost until 49000). W (ambient 10, 44000) is inside it: the ghost's late reply
// (44100, level 10) pays W's own entry and is quarantined; W times out at 49010. The same-mode
// retry W2 (49100) is after the ghost: W's own late reply (51000, level 10) lands in W2's window
// and would confirm it, but the short ghost (until 54010) quarantines it; the device refuses W2
// (53200, level 12): NotConfirmed. Residual: as on Galaxy, documented in the module docs.
// derived-doc: the controller's brief, exec-brief.md Ruling 3b-d (2026-12-01); frames as above.
#[tokio::test(start_paused = true)]
async fn a_quarantined_writes_own_late_reply_does_not_confirm_the_next_write() {
    let text = format!(
        "{}44000 out {SET_AMBIENT_10_BODY}\n44010 in {ACK_IN_0}\n44010 out {GET_AMBIENT}\n\
         44020 in {ACK_IN_1}\n44100 in {RET_AMBIENT_10_SEQ_0}\n44100 out {ACK_OUT_1}\n\
         49100 out {SET_AMBIENT_10_BODY}\n49110 in {ACK_IN_0}\n49110 out {GET_AMBIENT}\n\
         49120 in {ACK_IN_1}\n51000 in {RET_AMBIENT_10_SEQ_1}\n51000 out {ACK_OUT_0}\n\
         53200 in {RET_AMBIENT_12_SEQ_0}\n53200 out {ACK_OUT_1}\n",
        two_refreshes_and_a_late_reply()
    );
    let mut h = start(&text, xm4(), None).await;
    h.init_done().await;
    h.at(1000).await;
    h.commands.send(SessionCommand::Refresh).await.unwrap();
    h.at(12_000).await;
    h.commands.send(SessionCommand::Refresh).await.unwrap();
    h.at(44_000).await;
    let first = h.set(Setting::Listening(ambient(10))).await;
    assert_eq!(first.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(49_100).await;
    let retry = h.set(Setting::Listening(ambient(10))).await;
    assert_eq!(retry.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(70_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// Ruling 3b-e on Sony: short ghosts never chain. One reply is dropped (W1 at 1000), then writes
// every `step` ms from 35 s are each applied and read back as the target at once. The long ghost
// (until about 70010) quarantines the writes inside it, each leaving a short ghost (3b-d); a write
// held only by another write's short ghost ends NotConfirmed and leaves none, so the first write
// after both is Confirmed, within about 85 s of the drop.
// derived-doc: the controller's brief, exec-brief.md Ruling 3b-e (2026-12-01).
async fn writes_every(step: u64) -> Vec<(u64, WriteOutcome)> {
    let times: Vec<u64> = (0..9)
        .map(|i: u64| i.saturating_mul(step).saturating_add(35_000))
        .collect();
    let mut text = format!("{INIT}{SET_AMBIENT_12}");
    for (i, t) in times.iter().enumerate() {
        let (ret, ack) = if i % 2 == 0 {
            (RET_AMBIENT_10_SEQ_1, ACK_OUT_0)
        } else {
            (RET_AMBIENT_10_SEQ_0, ACK_OUT_1)
        };
        text = format!(
            "{text}{t} out {SET_AMBIENT_10_BODY}\n{} in {ACK_IN_0}\n{} out {GET_AMBIENT}\n\
             {} in {ACK_IN_1}\n{} in {ret}\n{} out {ack}\n",
            t.saturating_add(10),
            t.saturating_add(10),
            t.saturating_add(20),
            t.saturating_add(100),
            t.saturating_add(100)
        );
    }
    let mut h = start(&text, xm4(), None).await;
    h.init_done().await;
    h.at(1000).await;
    let first = h.set(Setting::Listening(ambient_12())).await;
    assert_eq!(first.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    let mut outcomes = Vec::new();
    for t in times {
        h.at(t).await;
        let write = h.set(Setting::Listening(ambient(10))).await;
        outcomes.push((t, write.await.unwrap().unwrap()));
    }
    outcomes
}

#[tokio::test(start_paused = true)]
async fn writes_every_8_s_after_a_dropped_reply_heal_within_85_s() {
    let outcomes = writes_every(8_000).await;
    assert_eq!(
        outcomes
            .iter()
            .find(|(_, o)| *o == WriteOutcome::Confirmed)
            .map(|(t, _)| *t),
        Some(83_000),
        "{outcomes:?}"
    );
    assert!(
        outcomes
            .iter()
            .filter(|(t, _)| *t >= 83_000)
            .all(|(_, o)| *o == WriteOutcome::Confirmed),
        "{outcomes:?}"
    );
}

#[tokio::test(start_paused = true)]
async fn writes_every_6_s_after_a_dropped_reply_heal_within_85_s() {
    let outcomes = writes_every(6_000).await;
    assert_eq!(
        outcomes
            .iter()
            .find(|(_, o)| *o == WriteOutcome::Confirmed)
            .map(|(t, _)| *t),
        Some(77_000),
        "{outcomes:?}"
    );
    assert!(
        outcomes
            .iter()
            .filter(|(t, _)| *t >= 77_000)
            .all(|(_, o)| *o == WriteOutcome::Confirmed),
        "{outcomes:?}"
    );
}

// Restored (they were deleted in 548d73b..67404e7 when the 3b rebuilt set was written, against the rule
// that tests are never deleted). Their timing (a write at 36500) does not reach a forgotten read:
// the second read's entry is still owed until 36600, so these exercise the debt path, not a ghost.
// The ghost cases are the g4_/g5_ tests and sg4b/sg5 above. Both still pass unchanged.

// Amendment 3a, G4 (the device refuses the SET). Two refreshes (1000, 12000) leave one owed GET of the noise control each.
// The first one's reply is late, not dropped (30000, level 12): it pays the first entry and the
// second takes its forget time (36000). The write at 36500 (ambient 10) finds the second forgotten.
// That read's own late reply (level 10, equal to the target) reaches us before the SET's ACK, when the read-back GET
// has not gone out: it pays nothing, so it may not decide the write. The device then refuses the SET and reports level 12 to the read-back: NotConfirmed, never Confirmed on the old late reply.
// derived-doc: the controller's brief, exec-brief.md Amendment 3a (2026-12-01); frames computed
// from sonySocketBase.js:_encodeSonyMessage at commit c7d169b, as the rest of this file.
#[tokio::test(start_paused = true)]
async fn g4_a_forgotten_reads_late_reply_equal_to_the_target_does_not_confirm_a_refused_write() {
    let refresh_outs: Vec<&str> = REFRESH
        .lines()
        .filter(|l| l.contains(" out 3e 0c ") || l.contains(" out 3e 0e "))
        .collect();
    assert_eq!(refresh_outs.len(), 9);
    let refresh_outs = refresh_outs.join("\n") + "\n";
    let text = format!(
        "{INIT}{refresh_outs}{REFRESH_OUTS_B}\
         30000 in {RET_AMBIENT_12_SEQ_1}\n30000 out {ACK_OUT_0}\n\
         36500 out {SET_AMBIENT_10_BODY}\n36505 in {RET_AMBIENT_10_SEQ_0}\n36505 out {ACK_OUT_1}\n\
         36510 in {ACK_IN_0}\n36510 out {GET_AMBIENT}\n36520 in {ACK_IN_1}\n\
         36600 in {RET_AMBIENT_12_SEQ_1}\n36600 out {ACK_OUT_0}\n"
    );
    let mut h = start(&text, xm4(), None).await;
    h.init_done().await;
    h.at(1000).await;
    h.commands.send(SessionCommand::Refresh).await.unwrap();
    h.at(12_000).await;
    h.commands.send(SessionCommand::Refresh).await.unwrap();
    h.at(36_500).await;
    let write = h.set(Setting::Listening(ambient(10))).await;
    assert_eq!(write.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(60_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// Amendment 3a, G5 (the device applies the SET). Two refreshes (1000, 12000) leave one owed GET of the noise control each.
// The first one's reply is late, not dropped (30000, level 12): it pays the first entry and the
// second takes its forget time (36000). The write at 36500 (ambient 10) finds the second forgotten.
// That read's own late reply (level 12, not the target) reaches us before the SET's ACK, when the read-back GET
// has not gone out: it pays nothing, so it may not decide the write. The device applies the SET and reports level 10 to the read-back: Confirmed.
// derived-doc: the controller's brief, exec-brief.md Amendment 3a (2026-12-01); frames computed
// from sonySocketBase.js:_encodeSonyMessage at commit c7d169b, as the rest of this file.
#[tokio::test(start_paused = true)]
async fn g5_a_forgotten_reads_late_reply_that_differs_does_not_refuse_an_applied_write() {
    let refresh_outs: Vec<&str> = REFRESH
        .lines()
        .filter(|l| l.contains(" out 3e 0c ") || l.contains(" out 3e 0e "))
        .collect();
    assert_eq!(refresh_outs.len(), 9);
    let refresh_outs = refresh_outs.join("\n") + "\n";
    let text = format!(
        "{INIT}{refresh_outs}{REFRESH_OUTS_B}\
         30000 in {RET_AMBIENT_12_SEQ_1}\n30000 out {ACK_OUT_0}\n\
         36500 out {SET_AMBIENT_10_BODY}\n36505 in {RET_AMBIENT_12_SEQ_0}\n36505 out {ACK_OUT_1}\n\
         36510 in {ACK_IN_0}\n36510 out {GET_AMBIENT}\n36520 in {ACK_IN_1}\n\
         36600 in {RET_AMBIENT_10_SEQ_1}\n36600 out {ACK_OUT_0}\n"
    );
    let mut h = start(&text, xm4(), None).await;
    h.init_done().await;
    h.at(1000).await;
    h.commands.send(SessionCommand::Refresh).await.unwrap();
    h.at(12_000).await;
    h.commands.send(SessionCommand::Refresh).await.unwrap();
    h.at(36_500).await;
    let write = h.set(Setting::Listening(ambient(10))).await;
    assert_eq!(write.await.unwrap(), Ok(WriteOutcome::Confirmed));
    h.at(60_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// Sony mirror of the Galaxy GM1 (wo-main-rereview2.md m3): forgiving a write whose reply was
// paid off by an older one leaves a ghost until its natural time (Amendment 3b). W1 (1000) gets no
// reply; W2 (6100, ambient 10) is paid W1's debt by the reply at 6200 and ends NotConfirmed; its
// read-back is forgiven at 11110 + 5 s but its natural time is 41110. W3 (16200, ambient 12) is
// inside the ghost: a late reply with level 12 (16300, equal to W3's target) must not confirm it,
// and W3's own reply (16400) says level 10: the device refused. NotConfirmed.
// derived-doc: wo-main-rereview2.md m3, Amendment 3b; frames as the rest of this file.
#[tokio::test(start_paused = true)]
async fn gm1_forgiving_a_write_leaves_a_ghost_so_a_late_reply_does_not_confirm_the_next() {
    let text = format!(
        "{INIT}{SET_AMBIENT_12}6100 out {SET_AMBIENT_10_BODY}\n6110 in {ACK_IN_0}\n6110 out {GET_AMBIENT}\n\
         6120 in {ACK_IN_1}\n6200 in {RET_AMBIENT_10_SEQ_1}\n6200 out {ACK_OUT_0}\n\
         16200 out {SET_AMBIENT_12_BODY}\n16210 in {ACK_IN_0}\n16210 out {GET_AMBIENT}\n\
         16220 in {ACK_IN_1}\n16300 in {RET_AMBIENT_12_SEQ_0}\n16300 out {ACK_OUT_1}\n\
         16400 in {RET_AMBIENT_10_SEQ_1}\n16400 out {ACK_OUT_0}\n"
    );
    let mut h = start(&text, xm4(), None).await;
    h.init_done().await;
    h.at(1000).await;
    let first = h.set(Setting::Listening(ambient_12())).await;
    assert_eq!(first.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(6100).await;
    let second = h.set(Setting::Listening(ambient(10))).await;
    assert_eq!(second.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(16_200).await;
    let third = h.set(Setting::Listening(ambient_12())).await;
    assert_eq!(third.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(40_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}
