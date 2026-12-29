//! What captures of real devices show that upstream's code does not: repeated reports, PROCESSING
//! frames, and the silence probe (ours).
//!
//! Provenance. The order and timing of the repeated report and of PROCESSING are observed (see
//! each test). The 60 s and 5 s of the silence probe are the owner's approved behaviour. The last
//! frame of the QCUE fixture is at 323 ms, so its probe is due at 60 323 ms.

use dc_core::LinkState;
use dc_protocol::bose::frame::{Frame, Operator};
use dc_protocol::bose::messages::{AnrMode, Request};

use super::*;
use crate::Silence;
use crate::bose_snapshot::BoseSetting;

const OUT_BATTERY: &str = "out 02 02 01 00";
const BATTERY: &str = "in 02 02 03 0c 46 00 00 02 41 00 00 01 32 00 00 03";

async fn write(h: &Harness, at: u64, setting: BoseSetting) -> Result<WriteOutcome, ApiError> {
    h.at(at).await;
    let rx = h.set(Setting::Bose(setting)).await;
    timeout(Duration::from_secs(20), rx).await.unwrap().unwrap()
}

// observed: QuietComfort 35 II, firmware 4.8.1, Linux, 2026-07-28
// (crates/dc-protocol/src/bose/captures/qc35_ii_4.8.1.txt): each noise control report comes twice,
// the second 50 to 80 ms after the first. The second report of one write must not decide the next.
#[tokio::test(start_paused = true)]
async fn a_repeated_report_does_not_decide_the_next_write() {
    let text = format!(
        "{QC35II}1000 out 01 06 02 01 03\n1010 in 01 06 03 02 03 0b\n\
         1030 out 01 06 02 01 00\n1070 in 01 06 03 02 03 0b\n\
         1080 in 01 06 03 02 00 0b\n1140 in 01 06 03 02 00 0b\n"
    );
    let (h, _) = qc35_init(&text).await;
    let first = write(&h, 1000, BoseSetting::Anr(AnrMode::Low)).await;
    assert_eq!(first, Ok(WriteOutcome::Confirmed));
    let second = write(&h, 1030, BoseSetting::Anr(AnrMode::Off)).await;
    assert_eq!(second, Ok(WriteOutcome::Confirmed));
    h.at(2000).await;
    let s = h.state.borrow().clone();
    let anr = s.bose.unwrap().anr;
    assert_eq!(anr, confirmed(AnrMode::Off, live_at(1140)));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// The same between two equalizer bands, which go out as soon as the one before is reported. That
// these earbuds repeat a report is not observed; the rule is the same for every function.
#[tokio::test(start_paused = true)]
async fn a_repeated_report_does_not_decide_the_next_equalizer_band() {
    let first = "in 01 07 03 0c f8 08 03 00 f8 08 02 01 f8 08 fe 02";
    let text = format!(
        "{QCUE}1000 out 01 07 02 02 03 00\n1020 {first}\n1021 out 01 07 02 02 04 02\n\
         1070 {first}\n1080 in 01 07 03 0c f8 08 03 00 f8 08 02 01 f8 08 04 02\n"
    );
    let (h, _) = qcue_init(&text).await;
    let result = write(&h, 1000, BoseSetting::Eq([Some(3), None, Some(4)])).await;
    assert_eq!(result, Ok(WriteOutcome::Confirmed));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// observed: QuietComfort Headphones (4075), firmware 1.0.6, Linux, 2026-11-23
// (captures/qc_headphones_1.0.6.txt): a mode switch is answered by PROCESSING (`1f 03 07 00`) and
// 30 ms later by the RESULT. PROCESSING is not an answer: it leaves the request in flight, and a
// reply owed from before is still owed.
#[tokio::test(start_paused = true)]
async fn processing_releases_and_pays_nothing() {
    let mut session = bare_session(HOLD_MAX).await;
    let frame = |operator, payload: &[u8]| Frame {
        function: 0x1F03,
        operator,
        flags: 0,
        payload: payload.to_vec(),
    };
    session.queue.push(Request::GetAudioMode);
    let get = session.queue.next().unwrap();
    session.queue.sent(get, Instant::now());
    session.handle_frame(&frame(Operator::Processing, &[]));
    assert!(session.queue.release(0x1F03).is_some(), "still in flight");
    session.queue.sent(get, Instant::now());
    sleep_until(session.queue.deadline().unwrap()).await;
    assert!(session.queue.expire(Instant::now()).is_some());
    session.handle_frame(&frame(Operator::Processing, &[]));
    assert!(session.queue.pay(0x1F03, Instant::now()), "still owed");
}

fn silent() -> Silence {
    Silence::Silent {
        last_frame: ms(323),
    }
}

impl Harness {
    /// The silence verdict at `t` ms, with the link up and nothing mismatched.
    async fn silence_at(&self, t: u64) -> Silence {
        self.at(t).await;
        for _ in 0..20 {
            tokio::task::yield_now().await;
        }
        let s = self.state.borrow().clone();
        assert!(matches!(s.link, LinkState::Connected { .. }), "at {t}");
        assert_eq!(self.transport.mismatches(), Vec::<String>::new(), "at {t}");
        s.silence
    }
}

#[tokio::test(start_paused = true)]
async fn one_probe_at_60_seconds_and_a_reply_keeps_it_answering() {
    let text = format!("{QCUE}60323 {OUT_BATTERY}\n60330 {BATTERY}\n");
    let (h, _) = qcue_init(&text).await;
    assert_eq!(h.silence_at(61_000).await, Silence::Answering);
    let s = h.state.borrow().clone();
    let left = part_battery(&s, Part::Left).unwrap();
    assert!(matches!(
        left,
        Reading::Value { freshness, .. } if *freshness == snapshot_at(60_330)
    ));
    assert_eq!(h.silence_at(120_000).await, Silence::Answering);
}

#[tokio::test(start_paused = true)]
async fn no_reply_shows_silent_and_nothing_is_asked_again() {
    let text = format!("{QCUE}60323 {OUT_BATTERY}\n");
    let (h, _) = qcue_init(&text).await;
    assert_eq!(h.silence_at(65_200).await, Silence::Answering);
    assert_eq!(h.silence_at(65_400).await, silent());
    let shown = h.state.borrow().shown();
    let stale = Freshness::Stale { since: ms(323) };
    assert_eq!(
        part_battery(&shown, Part::Left),
        Some(&Reading::Value {
            value: battery(70, None),
            freshness: stale
        })
    );
    assert_eq!(shown.bose.unwrap().multipoint, confirmed(true, stale));
    assert_eq!(h.silence_at(400_000).await, silent());
}

#[tokio::test(start_paused = true)]
async fn any_frame_lifts_the_silence() {
    let text = format!("{QCUE}60323 {OUT_BATTERY}\n70000 in 01 18 03 01 00\n");
    let (h, _) = qcue_init(&text).await;
    assert_eq!(h.silence_at(69_000).await, silent());
    assert_eq!(h.silence_at(70_100).await, Silence::Answering);
}

#[tokio::test(start_paused = true)]
async fn a_link_that_drops_while_silent_clears_the_verdict() {
    let text = format!("{QCUE}60323 {OUT_BATTERY}\n");
    let mut h = start(&text, BoseModelId::QcUltraEarbuds, Some(100_000)).await;
    h.until("silent", |s| s.silence != Silence::Answering).await;
    let (s, _, _) = h.ended().await;
    assert_eq!(s.silence, Silence::Answering);
    assert!(matches!(s.link, LinkState::Lost { .. }));
}

// A write that waits while the device is judged silent stays pending in what the app draws: the
// link is up, and its own window decides it.
#[tokio::test(start_paused = true)]
async fn a_pending_write_stays_pending_while_silent() {
    let (_h, mut s) = qcue_init(QCUE).await;
    let pending = WriteState::Pending {
        requested: false,
        last_confirmed: true,
        since: ms(400),
    };
    let b = s.bose.as_mut().unwrap();
    b.multipoint = Reading::Value {
        value: pending.clone(),
        freshness: live_at(400),
    };
    s.silence = silent();
    assert_eq!(
        s.shown().bose.unwrap().multipoint,
        Reading::Value {
            value: pending,
            freshness: Freshness::Stale { since: ms(323) }
        }
    );
}

// observed: every reply payload but the noise cancelling one is a QuietComfort Headphones' (4075),
// firmware 1.0.6, Linux, 2026-11-23 (captures/qc_headphones_1.0.6.txt). The noise cancelling reply and
// the times are synthetic, and so is that it has none of the settings asked from 231 on. That a change made in the vendor's app is not pushed: BudsLink issue 163.
const QCH: &str = "# provenance: derived-doc\n\
# model: QuietComfort Headphones\n\
# address: 02:00:00:00:00:01\n\
0 out 09 02 02 05 01 80 00 02 27\n\
20 in 09 02 03 05 00 80 00 02 27\n\
21 out 00 05 01 00\n\
41 in 00 05 03 10 31 2e 30 2e 36 2d 38 30 2b 66 35 66 32 31 39 62\n\
42 out 02 02 01 00\n\
62 in 02 02 03 04 64 ff ff 00\n\
63 out 02 05 01 00\n\
83 in 02 05 03 01 00\n\
84 out 01 07 01 00\n\
104 in 01 07 03 0c f6 0a 00 00 f6 0a 00 01 f6 0a 00 02\n\
105 out 1f 03 01 00\n\
125 in 1f 03 03 01 01\n\
126 out 01 05 01 00\n\
146 in 01 05 03 03 0b 0a 03\n\
147 out 01 0a 01 00\n\
167 in 01 0a 03 01 07\n\
168 out 01 0b 01 00\n\
188 in 01 0b 03 03 01 01 0f\n\
189 out 01 03 01 00\n\
209 in 01 03 03 07 e1 00 01 81 5e 00 00\n\
210 out 01 04 01 00\n\
230 in 01 04 03 01 3c\n\
231 out 01 08 01 00\n\
232 in 01 08 04 01 04\n\
232 out 01 0e 01 00\n\
233 in 01 0e 04 01 04\n\
233 out 01 10 01 00\n\
234 in 01 10 04 01 04\n\
234 out 01 14 01 00\n\
235 in 01 14 04 01 04\n\
235 out 01 16 01 00\n\
236 in 01 16 04 01 04\n\
236 out 01 20 01 00\n\
237 in 01 20 04 01 04\n\
237 out 01 22 01 00\n\
238 in 01 22 04 01 04\n\
238 out 01 09 01 00\n\
239 in 01 09 04 01 04\n";

fn bass(s: &DeviceSnapshot) -> (i8, Freshness) {
    let Reading::Value { value, freshness } = &s.bose.as_ref().unwrap().eq else {
        panic!("no equalizer");
    };
    (value.shown().first().unwrap().gain, *freshness)
}

// The probe reads the equalizer again, and a report nobody asked for is dated, never "live".
#[tokio::test(start_paused = true)]
async fn an_equalizer_that_is_not_pushed_is_read_again_and_never_live() {
    let text = format!(
        "{QCH}1000 in 01 07 03 0c f6 0a 01 00 f6 0a 00 01 f6 0a 00 02\n\
61000 out 02 02 01 00\n61020 in 02 02 03 04 64 ff ff 00\n61021 out 01 07 01 00\n\
61041 in 01 07 03 0c f6 0a 03 00 f6 0a 00 01 f6 0a 00 02\n"
    );
    let h = start(&text, BoseModelId::QcHeadphones, None).await;
    assert_eq!(h.silence_at(500).await, Silence::Answering);
    assert_eq!(bass(&h.state.borrow()), (0, snapshot_at(104)));
    assert_eq!(h.silence_at(1500).await, Silence::Answering);
    assert_eq!(bass(&h.state.borrow()), (1, snapshot_at(1000)));
    assert_eq!(h.silence_at(62_000).await, Silence::Answering);
    assert_eq!(bass(&h.state.borrow()), (3, snapshot_at(61_041)));
}
