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
// The same frames without a time stamp, for fixtures that give their own.
const SET_AMBIENT_10_BODY: &str = "3e 0c 01 00 00 00 08 68 02 11 02 00 01 00 0a 9d 3c";
const SET_AMBIENT_12_BODY: &str = "3e 0c 01 00 00 00 08 68 02 11 02 00 01 00 0c 9f 3c";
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
// W2's read-back stays owed 5 s more (to 16100), so W3 is asked for after that: W3 (16200)
// works normally, its reply (16300) decides. (A write inside that 5 s ends NotConfirmed too.) A device that dropped one reply costs one
// spurious NotConfirmed.
#[tokio::test(start_paused = true)]
async fn a_dropped_reply_costs_one_not_confirmed_then_writes_work() {
    let text = format!(
        "{INIT}{SET_AMBIENT_12}6100 out {SET_AMBIENT_10_BODY}\n6110 in {ACK_IN_0}\n6110 out {GET_AMBIENT}\n\
         6120 in {ACK_IN_1}\n6200 in {RET_AMBIENT_10_SEQ_1}\n6200 out {ACK_OUT_0}\n\
         16200 out {SET_AMBIENT_12_BODY}\n16210 in {ACK_IN_0}\n16210 out {GET_AMBIENT}\n\
         16220 in {ACK_IN_1}\n16300 in {RET_AMBIENT_12_SEQ_0}\n16300 out {ACK_OUT_1}\n"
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
    assert_eq!(third.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(h.state.borrow().listening, confirmed_listening(12, 16_300));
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
    assert_eq!(refresh_outs.len(), 10);
    let refresh_outs = refresh_outs.join("\n") + "\n";
    let text = format!(
        "{INIT}{refresh_outs}{refresh_outs}\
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
    assert_eq!(refresh_outs.len(), 10);
    let refresh_outs = refresh_outs.join("\n") + "\n";
    let text = format!(
        "{INIT}{refresh_outs}{refresh_outs}\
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
    assert_eq!(refresh_outs.len(), 10);
    let refresh_outs = refresh_outs.join("\n") + "\n";
    let text = format!(
        "{INIT}{refresh_outs}{refresh_outs}\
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
    const GARBLED_NTFY: &str = "3e 0c 01 00 00 00 03 69 02 01 7c 3c";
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
    let text = format!(
        "{INIT}{SET_AMBIENT_12}{REFRESH}\
         40000 out {SET_AMBIENT_10_BODY}\n40010 in {ACK_IN_0}\n40010 out {GET_AMBIENT}\n\
         40020 in {ACK_IN_1}\n40100 in {RET_AMBIENT_10_SEQ_1}\n40100 out {ACK_OUT_0}\n"
    );
    let mut h = start(&text, xm4(), None).await;
    h.init_done().await;
    h.at(1000).await;
    let first = h.set(Setting::Listening(ambient_12())).await;
    assert_eq!(first.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(21_000).await;
    h.commands.send(SessionCommand::Refresh).await.unwrap();
    h.at(40_000).await;
    let write = h.set(Setting::Listening(ambient(10))).await;
    assert_eq!(write.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(h.state.borrow().listening, confirmed_listening(10, 40_100));
    h.at(60_000).await;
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

// Amendment 3a for the Sony v2 protocol, which shares the owed-GET bookkeeping: a write's own
// read-back entry is the one numbered `mark` or later. Once it is forgotten or paid, a reply
// pays nothing of the write's and `owes_from` says so.
#[tokio::test(start_paused = true)]
async fn a_reply_that_pays_no_entry_of_the_write_is_old_in_the_shared_bookkeeping() {
    use super::super::values::{Replies, Want};
    let mut replies = Replies::default();
    replies.expect(Want::PauseWhenTakenOff); // an older read
    let mark = replies.mark();
    assert!(!replies.owes_from(Want::PauseWhenTakenOff, mark));
    replies.expect(Want::PauseWhenTakenOff); // the write's read-back
    assert!(replies.owes_from(Want::PauseWhenTakenOff, mark));
    replies.bump(Want::PauseWhenTakenOff); // pays the older read, not the write's
    assert!(replies.owes_from(Want::PauseWhenTakenOff, mark));
    replies.bump(Want::PauseWhenTakenOff); // pays the write's
    assert!(!replies.owes_from(Want::PauseWhenTakenOff, mark));
}
