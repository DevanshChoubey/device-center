//! Earbuds session tests, replayed in lockstep: a question that is missing, repeated or not expected closes the link and
//! fails the test.
//!
//! provenance: derived-upstream, PairFree 67877f47. The H3's answers are those of a real one, firmware S5 0.4.9, Windows 11,
//! 2026-10-10 (`data/soundpeats/reports/S5_0.4.9.txt`); that a change is told by itself about two seconds later, and that
//! nothing comes for 6 to 15 seconds after a touch, is from `docs/soundpeats/PROTOCOL.md` sections 2 and 11. The
//! `EarFun` answers follow the layout in `docs/earfun/PROTOCOL.md` sections 3 and 4 with values of ours. The times are ours.

use std::fmt::Write as _;
use std::sync::Arc;

use dc_core::{DeviceId, Part, Timestamp};
use dc_protocol::earbuds::models::model_by_name;
use dc_protocol::earbuds::{Choice, Key, Press, Side};
use dc_transport::{BtAddr, PairedDevice, RecordedTransport, Transport, parse};
use tokio::sync::oneshot;
use tokio::time::sleep;

use super::*;
use crate::earbuds::{Curve, EarbudsSetting, earbuds_profile};
use crate::saved_curves::Curves;
use crate::session::COMMAND_CAPACITY;
use crate::snapshot::SettingsSupport;
use crate::{Setting, WriteOutcome};

const ADDR: BtAddr = BtAddr([2, 0, 0, 0, 0, 1]);
const H3: &str = "SOUNDPEATS H3";
const AIR: &str = "EarFun Air 2 NC";

/// The H3's questions and answers, in the order they are asked.
const H3_SAYS: [(u16, &str); 11] = [
    (
        0x0309,
        "00 53 35 5f 32 30 32 35 30 36 30 35 5f 56 30 2e 34 2e 39",
    ),
    (0x0306, "00 64"),
    (0x0307, "00 64"),
    (0x0323, "00 2f"),
    (0x0310, "00 00"),
    (0x0324, "00 11 01 12 00 13 00 14 00"),
    (0x034C, "00 01 00 02 01"),
    (0x030E, "00 00"),
    (0x0314, "00 00"),
    (0x0312, "00 00"),
    (0x03AA, "00 01 02 02 01 03 03 04 03 05 05 06 06 07 07 08 06"),
];

type Outcome = Result<WriteOutcome, ApiError>;
const CONFIRMED: Outcome = Ok(WriteOutcome::Confirmed);
const NOT_CONFIRMED: Outcome = Ok(WriteOutcome::NotConfirmed);

fn hex(text: &str) -> Vec<u8> {
    text.split_whitespace()
        .map(|b| u8::from_str_radix(b, 16).unwrap())
        .collect()
}

fn line(bytes: &[u8]) -> String {
    let mut out = String::new();
    for b in bytes {
        write!(out, " {b:02x}").unwrap();
    }
    out
}

fn gaia(command: u16, payload: &[u8]) -> String {
    let len = u8::try_from(payload.len()).unwrap();
    let mut out = vec![0xFF, 4, 0, len, 0, 0x0A];
    out.extend(command.to_be_bytes());
    out.extend(payload);
    line(&out)
}

/// A question or a change to a SOUNDPEATS model.
fn sent(command: u16, payload: &str) -> String {
    format!("out{}", gaia(command, &hex(payload)))
}

/// What a SOUNDPEATS model says to the question `command`.
fn says(command: u16, payload: &str) -> String {
    format!("in{}", gaia(command | 0x8000, &hex(payload)))
}

/// `EarFun`'s own frame.
fn own(way: &str, command: u16, payload: &str) -> String {
    let payload = hex(payload);
    let mut body = vec![u8::try_from(payload.len()).unwrap()];
    body.extend(payload);
    let sum = body.iter().fold(0_u8, |sum, b| sum.wrapping_add(*b));
    let mut out = vec![0xEF];
    out.extend(command.to_be_bytes());
    out.extend(body);
    out.extend([sum, 0xFE]);
    format!("{way}{}", line(&out))
}

struct Device {
    transport: RecordedTransport,
    state: watch::Receiver<DeviceSnapshot>,
    commands: mpsc::Sender<SessionCommand>,
}

async fn connect(name: &str, lines: &[(u32, String)]) -> Device {
    connect_keeping(name, lines, Curves::default()).await
}

/// A folder for old copies of curves, and the store that keeps them there.
fn store() -> (tempfile::TempDir, Curves) {
    let dir = tempfile::tempdir().unwrap();
    let curves = Curves::default();
    curves.keep_in(dir.path());
    (dir, curves)
}

async fn connect_keeping(name: &str, lines: &[(u32, String)], curves: Curves) -> Device {
    let model = model_by_name(name).unwrap();
    let mut text = format!("# provenance: derived-doc\n# model: {name}\n");
    for (at, frame) in lines {
        writeln!(text, "{at} {frame}").unwrap();
    }
    let device = PairedDevice {
        addr: ADDR,
        name: Some(name.to_owned()),
        modalias: None,
        uuids: Vec::new(),
        connected: true,
        identity_known: true,
    };
    let transport = RecordedTransport::new(device, parse(&text).unwrap());
    let link = transport.open(ADDR, earbuds_profile(model)).await.unwrap();
    let start = Instant::now();
    let clock = Clock::from_source(Arc::new(move || {
        Timestamp::from_millis(i64::try_from(start.elapsed().as_millis()).unwrap())
    }));
    let id = DeviceId::from_bytes([7; 16]);
    let mut seed = DeviceSnapshot::not_connected(id, None, Some(model.name), None);
    earbuds_unreadable(&mut seed, model, &ReadError::NotConnected);
    let (state_tx, state) = watch::channel(seed);
    let (commands, rx) = mpsc::channel(COMMAND_CAPACITY);
    tokio::spawn(run_earbuds(link, model, clock, state_tx, rx, curves));
    sleep(Duration::from_millis(200)).await;
    Device {
        transport,
        state,
        commands,
    }
}

/// The start of an H3's link, 10 ms per question.
fn h3_start() -> Vec<(u32, String)> {
    let mut out = Vec::new();
    for ((command, answer), asked) in H3_SAYS.into_iter().zip((0_u32..).step_by(10)) {
        let at = asked.saturating_add(10);
        out.push((asked, sent(command, "")));
        out.push((at, says(command, answer)));
    }
    out
}

async fn h3(lines: Vec<(u32, String)>) -> Device {
    connect(H3, &[h3_start(), lines].concat()).await
}

const NOISE: What = What::Noise;

impl Device {
    async fn set(&self, what: What, choice: Choice) -> Outcome {
        let (tx, rx) = oneshot::channel();
        let setting = Setting::Earbuds(EarbudsSetting { what, choice });
        self.commands
            .send(SessionCommand::Set(setting, tx))
            .await
            .unwrap();
        rx.await.unwrap()
    }

    fn reading(&self, what: What) -> Reading<WriteState<Choice>> {
        let state = self.state.borrow();
        state.earbuds.as_ref().unwrap().get(what).unwrap().clone()
    }

    fn value(&self, what: What) -> Option<WriteState<Choice>> {
        self.reading(what).value().cloned()
    }

    fn levels(&self) -> Vec<(Part, Option<u8>)> {
        let state = self.state.borrow();
        state
            .battery
            .iter()
            .map(|p| (p.part, p.reading.value().map(|b| b.percent.get())))
            .collect()
    }

    /// Everything sent was expected, in this order.
    fn check(&self) {
        assert_eq!(self.transport.mismatches(), Vec::<String>::new());
    }
}

#[tokio::test(start_paused = true)]
async fn an_h3_is_read() {
    let e = h3(Vec::new()).await;
    assert_eq!(
        e.levels(),
        [
            (Part::Left, Some(100)),
            (Part::Right, Some(100)),
            (Part::Case, Some(47)),
        ]
    );
    assert_eq!(
        e.state.borrow().firmware.value().map(String::as_str),
        Some("0.4.9")
    );
    for (what, choice) in [
        (NOISE, Choice::Off),
        (What::Cancelling, Choice::Standard),
        (What::Ambient, Choice::Standard),
        (What::GameMode, Choice::Off),
        (What::TwoDevices, Choice::Off),
        (What::Touch, Choice::On),
        (
            What::Key(Key {
                side: Side::Left,
                press: Press::Hold,
            }),
            Choice::NoiseControl,
        ),
    ] {
        assert_eq!(e.value(what), Some(WriteState::Confirmed(choice)));
    }
    assert!(!e.state.borrow().awaiting_first_read);
    e.check();
}

#[tokio::test(start_paused = true)]
async fn a_change_counts_when_the_earbuds_tell_the_new_value() {
    // A real H3 tells it by itself; one that does not is asked. The old value on its way ends nothing.
    let to_nc = || (200, sent(0x0311, "01"));
    let ask = |at| (at, sent(0x0310, ""));
    for lines in [
        vec![to_nc(), (900, says(0x0310, "00 01"))],
        vec![
            to_nc(),
            (300, says(0x0310, "00 00")),
            ask(1200),
            (1210, says(0x0310, "00 00")),
            ask(4200),
            (4210, says(0x0310, "00 01")),
        ],
        // Late: the first question had its time, and the answer to it comes all the same.
        vec![to_nc(), ask(1200), (3900, says(0x0310, "00 01"))],
    ] {
        let e = h3(lines).await;
        let (outcome, ()) = tokio::join!(e.set(NOISE, Choice::NoiseCancelling), async {
            sleep(Duration::from_millis(400)).await;
            assert!(matches!(e.value(NOISE), Some(WriteState::Pending { .. })));
        });
        assert_eq!(outcome, CONFIRMED);
        assert_eq!(
            e.value(NOISE),
            Some(WriteState::Confirmed(Choice::NoiseCancelling))
        );
        e.check();
    }
}

#[tokio::test(start_paused = true)]
async fn a_change_that_is_not_made_or_not_answered_is_not_confirmed_and_sent_once() {
    let asks = [1200, 4200, 7200].map(|at| (at, sent(0x0310, "")));
    let mut answered = vec![(200, sent(0x0311, "01"))];
    let mut silent = answered.clone();
    for (at, ask) in asks {
        answered.extend([(at, ask.clone()), (at + 10, says(0x0310, "00 00"))]);
        silent.push((at, ask));
    }
    // 0311 is acknowledged, which says nothing about the value.
    answered.insert(1, (210, says(0x0311, "00")));
    for lines in [answered, silent] {
        let e = h3(lines).await;
        assert_eq!(e.set(NOISE, Choice::NoiseCancelling).await, NOT_CONFIRMED);
        assert_eq!(
            e.value(NOISE),
            Some(WriteState::NotConfirmed {
                requested: Choice::NoiseCancelling,
                last_confirmed: Choice::Off,
            })
        );
        sleep(Duration::from_secs(30)).await;
        e.check();
    }
}

#[tokio::test(start_paused = true)]
async fn what_the_model_does_not_take_is_refused_and_not_sent() {
    let e = h3(vec![(300, says(0x0310, "00 07"))]).await;
    assert_eq!(
        e.set(What::Bass, Choice::On).await,
        Err(ApiError::FeatureNotOnModel {
            feature: "bass boost",
            model: H3,
        })
    );
    assert_eq!(
        e.set(NOISE, Choice::Adaptive).await,
        Err(ApiError::InvalidValue {
            what: "noise control"
        })
    );
    assert!(matches!(
        e.set(What::TwoDevices, Choice::On).await,
        Err(ApiError::Refused { .. })
    ));
    // A mode this app could not set again is shown, and not replaced.
    sleep(Duration::from_millis(200)).await;
    assert_eq!(
        e.value(NOISE),
        Some(WriteState::Confirmed(Choice::Unknown(7)))
    );
    assert!(matches!(
        e.set(NOISE, Choice::Off).await,
        Err(ApiError::Refused { .. })
    ));
    e.check();
}

/// A renamed pair: nothing but its batteries is read, and nothing is changed.
#[tokio::test(start_paused = true)]
async fn the_code_of_another_model_leaves_the_batteries_only() {
    let mut lines = h3_start();
    lines.truncate(8);
    lines[1].1 = says(0x0309, "00 53 32 5f 32 30 32 35 30 38 31 36 5f 56 31 2e 32");
    // What it tells by itself afterwards is not taken for this model's.
    lines.push((60, says(0x0310, "00 01")));
    let e = connect(H3, &lines).await;
    assert_eq!(e.levels()[2], (Part::Case, Some(47)));
    assert_eq!(e.state.borrow().settings, SettingsSupport::ReadingsOnly);
    assert!(
        matches!(e.reading(NOISE), Reading::Unsupported { reason } if reason.contains("another model"))
    );
    assert!(e.set(NOISE, Choice::Off).await.is_err());
    e.check();
}

/// Switched off, asleep or not this protocol at all: four questions, then nothing.
#[tokio::test(start_paused = true)]
async fn a_device_that_does_not_answer_is_asked_no_setting() {
    let lines: Vec<_> = (0_u32..)
        .zip(&H3_SAYS[..4])
        .map(|(i, (command, _))| (i * 2000, sent(*command, "")))
        .collect();
    let e = connect(H3, &lines).await;
    sleep(Duration::from_secs(60)).await;
    let s = e.state.borrow().clone();
    assert!(matches!(s.link, LinkState::Connected { .. }));
    assert!(!s.awaiting_first_read);
    for part in &s.battery {
        assert_eq!(part.reading, Reading::Error(ReadError::NoReply));
    }
    assert_eq!(s.firmware, Reading::Error(ReadError::NoReply));
    assert_eq!(e.reading(NOISE), Reading::Error(ReadError::NoReply));
    assert_eq!(
        e.set(NOISE, Choice::Off).await,
        Err(ApiError::StateUnknown {
            feature: "noise control"
        })
    );
    e.check();
}

/// After a touch a real H3 is silent for up to 15 seconds and then answers everything at once.
#[tokio::test(start_paused = true)]
async fn answers_that_come_late_are_taken() {
    let mut lines: Vec<_> = (0_u32..)
        .zip(&H3_SAYS[..4])
        .map(|(i, (command, _))| (i * 2000, sent(*command, "")))
        .collect();
    for (command, answer) in &H3_SAYS[..4] {
        lines.push((13_000, says(*command, answer)));
    }
    let mut at = 13_000;
    for (command, answer) in &H3_SAYS[4..] {
        lines.push((at, sent(*command, "")));
        at += 10;
        lines.push((at, says(*command, answer)));
    }
    let e = connect(H3, &lines).await;
    sleep(Duration::from_secs(14)).await;
    assert_eq!(e.levels()[0], (Part::Left, Some(100)));
    assert_eq!(e.value(NOISE), Some(WriteState::Confirmed(Choice::Off)));
    e.check();
}

#[tokio::test(start_paused = true)]
async fn a_lost_link_leaves_stale_values_and_no_change_waiting() {
    let e = h3(vec![(200, sent(0x0311, "01"))]).await;
    let (outcome, ()) = tokio::join!(e.set(NOISE, Choice::NoiseCancelling), async {
        sleep(Duration::from_millis(300)).await;
        e.commands.send(SessionCommand::Close).await.unwrap();
    });
    assert_eq!(outcome, NOT_CONFIRMED);
    let s = e.state.borrow().clone();
    assert!(matches!(s.link, LinkState::NotConnected { .. }));
    assert!(matches!(
        e.reading(NOISE),
        Reading::Value {
            freshness: Freshness::Stale { .. },
            value: WriteState::NotConfirmed { .. },
        }
    ));
    assert!(matches!(
        s.battery[0].reading,
        Reading::Value {
            freshness: Freshness::Stale { .. },
            ..
        }
    ));
}

/// `EarFun`'s own frame: a gesture is written with the other seven, as they were told.
#[tokio::test(start_paused = true)]
async fn an_earfun_gesture_is_changed_with_the_others_kept() {
    let told = [
        (0x1010, "01 02 03"),
        (0x1014, "50 5a"),
        (0x1018, "28"),
        (0x2080, "04"),
        (0x2030, "01"),
        (0x2190, "01"),
        (0x2140, "01"),
        (0x2130, "ff"),
        (0x2070, "01 05 06 07 01 04 06 09"),
    ];
    let mut lines = Vec::new();
    let mut at = 0;
    for (command, answer) in told {
        lines.push((at, own("out", command, "")));
        at += 10;
        lines.push((at, own("in", command, answer)));
    }
    lines.push((200, own("out", 0x2075, "01 05 06 07 01 03 06 09")));
    lines.push((1200, own("out", 0x2070, "")));
    lines.push((1210, own("in", 0x2070, "01 05 06 07 01 03 06 09")));
    let e = connect(AIR, &lines).await;
    assert_eq!(
        e.levels(),
        [
            (Part::Left, Some(80)),
            (Part::Right, Some(90)),
            (Part::Case, Some(40)),
        ]
    );
    let right_double = What::Key(Key {
        side: Side::Right,
        press: Press::Double,
    });
    assert_eq!(
        e.value(right_double),
        Some(WriteState::Confirmed(Choice::Previous))
    );
    assert_eq!(
        e.value(What::AutoOff),
        Some(WriteState::Confirmed(Choice::Never))
    );
    assert_eq!(e.set(right_double, Choice::VolumeDown).await, CONFIRMED);
    e.check();
}

/// 1MORE: a greeting first, each frame with the next number, and one answer for both earbuds and the case.
#[tokio::test(start_paused = true)]
async fn a_1more_preset_is_changed_and_frames_are_counted() {
    let frame = |way: &str, command: u16, number: u8, payload: &str| {
        let payload = hex(payload);
        let first = u8::from(way == "out") << 4 | 1;
        let mut out = vec![first, u8::from(way == "out")];
        out.extend(command.to_be_bytes());
        out.extend([0, u8::try_from(payload.len()).unwrap(), 0, number]);
        out.push(out.iter().fold(0, |x, b| x ^ b));
        out.extend(payload);
        format!("{way}{}", line(&out))
    };
    let says = [
        (0x004D, "01", "01"),
        (0x004E, "", "00 01 00 02 50 01 00 02 5a 28"),
        (0x005F, "", "07"),
        (0x006A, "", "00"),
        (0x006C, "", "01"),
        (0x0083, "", "00"),
        (0x0077, "", "01"),
        (0x0087, "", "05 06 02 01"),
    ];
    let mut lines = Vec::new();
    let mut at = 0;
    for (number, (command, asks, answer)) in (0_u8..).zip(says) {
        lines.push((at, frame("out", command, number, asks)));
        at += 10;
        lines.push((at, frame("in", command, number, answer)));
    }
    // The custom curve is asked for after the settings: each band's frequency, and every band at 0 dB.
    lines.push((
        at,
        frame(
            "out",
            0x0054,
            8,
            "00 14 00 41 00 a0 01 68 03 20 0a f0 11 f8 17 70 21 34 3e 80",
        ),
    ));
    lines.push((at + 10, frame("in", 0x0054, 8, "01 08 fc 00 14 00 32 01 07 6c 00 41 00 50 01 05 14 00 a0 00 64 01 05 dc 01 68 00 64 01 07 3a 03 20 00 50 01 09 c4 0a f0 00 50 01 05 78 11 f8 00 c8 01 03 20 17 70 00 fa 01 05 dc 21 34 00 c8 01 07 d0 3e 80 00 78")));
    lines.push((200, frame("out", 0x0069, 9, "05")));
    lines.push((210, frame("in", 0x0069, 9, "01")));
    lines.push((1200, frame("out", 0x006A, 10, "")));
    lines.push((1210, frame("in", 0x006A, 10, "05")));
    let e = connect("1MORE PistonBuds PRO Q30", &lines).await;
    assert_eq!(e.levels()[2], (Part::Case, Some(40)));
    assert_eq!(
        e.value(NOISE),
        Some(WriteState::Confirmed(Choice::Adaptive))
    );
    let podcast = Choice::Preset(dc_protocol::earbuds::Preset::Podcast);
    assert_eq!(e.set(What::Equalizer, podcast).await, CONFIRMED);
    assert_eq!(
        e.value(What::Equalizer),
        Some(WriteState::Confirmed(podcast))
    );
    e.check();
}

/// A Technics frame; `kind` is 5A for what we send, 5B for an answer and 5D for a report.
fn race(kind: u8, command: u16, payload: &str) -> String {
    let payload = hex(payload);
    let mut out = vec![0x05, kind];
    out.extend(
        u16::try_from(payload.len().saturating_add(2))
            .unwrap()
            .to_le_bytes(),
    );
    out.extend(command.to_le_bytes());
    out.extend(payload);
    let way = if kind == 0x5A { "out" } else { "in" };
    format!("{way}{}", line(&out))
}

/// Technics: the model id, noise control and the ways of answering are those of a real `EAH-AZ100E` (benk7557, fe4ce85); the
/// levels are ours. Which earbud leads decides whose level it is.
#[tokio::test(start_paused = true)]
async fn an_az100_is_asked_who_it_is_before_anything_else() {
    let mut lines = vec![
        (0, race(0x5A, 0x0000, "")),
        (10, race(0x5B, 0x0000, "00 a1 00 00 fa f9 01")),
        (10, race(0x5A, 0x0CD4, "")),
        (20, race(0x5B, 0x0CD4, "00 01")),
        // The answer has only a status; the level comes by itself.
        (20, race(0x5A, 0x0CD6, "00")),
        (30, race(0x5B, 0x0CD6, "00")),
        (30, race(0x5A, 0x0CD6, "01")),
        (32, race(0x5D, 0x0CD6, "00 00 50")),
        (40, race(0x5B, 0x0CD6, "00")),
        (40, race(0x5A, 0x0040, "")),
        (42, race(0x5D, 0x0CD6, "00 01 5a")),
        (50, race(0x5B, 0x0040, "00 28")),
    ];
    let mut at = 50;
    for (command, asks, answer) in [
        (0x000A, "", "00 02 64 4c"),
        (0x0067, "", "00 00"),
        (0x0021, "", "00 00 00"),
        (0x0901, "00 00", "00 00 00 02"),
        (0x003A, "", "00 00"),
        (0x0006, "", "00 01 1e"),
    ] {
        lines.push((at, race(0x5A, command, asks)));
        at += 10;
        lines.push((at, race(0x5B, command, answer)));
    }
    lines.extend([
        (200, race(0x5A, 0x000B, "01 64 4c")),
        (230, race(0x5B, 0x000B, "00")),
        (1200, race(0x5A, 0x000A, "")),
        (1210, race(0x5B, 0x000A, "00 01 64 4c")),
    ]);
    let e = connect("EAH-AZ100", &lines).await;
    assert_eq!(
        e.levels(),
        [
            (Part::Left, Some(90)),
            (Part::Right, Some(80)),
            (Part::Case, Some(40)),
        ]
    );
    assert_eq!(
        e.value(What::AutoOff),
        Some(WriteState::Confirmed(Choice::Minutes(30)))
    );
    assert_eq!(
        e.state.borrow().firmware,
        Reading::Error(ReadError::NotReported)
    );
    assert_eq!(e.set(NOISE, Choice::NoiseCancelling).await, CONFIRMED);
    e.check();
}

/// Another maker's device with the same chip and a borrowed name: one question, and nothing after its answer.
#[tokio::test(start_paused = true)]
async fn another_model_id_ends_the_questions_to_a_technics_model() {
    let lines = [
        (0, race(0x5A, 0x0000, "")),
        (10, race(0x5B, 0x0000, "00 07 01 00")),
    ];
    let e = connect("EAH-AZ100", &lines).await;
    sleep(Duration::from_secs(30)).await;
    assert!(matches!(e.reading(NOISE), Reading::Unsupported { .. }));
    assert_eq!(e.levels()[0], (Part::Left, None));
    e.check();
}

/// The lines of a fixture of the app's, and what follows them, counted from when the link opened.
fn after(fixture: &str, more: &[(u32, &str)]) -> Vec<(u32, String)> {
    let start = fixture.lines().filter(|l| !l.starts_with('#'));
    let start = start.map(|l| {
        let (at, frame) = l.split_once(' ').unwrap();
        (at.parse().unwrap(), frame.to_owned())
    });
    start
        .chain(more.iter().map(|(at, frame)| (*at, (*frame).to_owned())))
        .collect()
}

const S40: &str = include_str!("../../../../dc-app/tests/fixtures/haylou_s40_init_derived.txt");
const H3_PRO: &str = include_str!("../../../../dc-app/tests/fixtures/qcy_h3_pro_init_derived.txt");
const MELOBUDS_PRO: &str =
    include_str!("../../../../dc-app/tests/fixtures/qcy_melobuds_pro_init_derived.txt");
const AEROSOUND: &str =
    include_str!("../../../../dc-app/tests/fixtures/tozo_aerosound6_pro_init_derived.txt");

/// Haylou: a change is answered the same whether it was taken or not, so only the value read back counts.
#[tokio::test(start_paused = true)]
async fn a_haylou_s40_is_read_and_changed() {
    let lines = [
        (200, "out aa bb cc 80 08 00 04 05 02 04 02 dd ee ff"),
        (210, "in aa bb cc 00 08 00 02 00 05 dd ee ff"),
        (1200, "out aa bb cc c0 09 00 05 06 00 00 02 00 dd ee ff"),
        (1210, "in aa bb cc 00 09 00 05 00 06 02 09 02 dd ee ff"),
        // the button on the headphones
        (3000, "in aa bb cc c0 0e 00 04 0a 02 08 00 dd ee ff"),
    ];
    let e = connect("Haylou S40", &after(S40, &lines)).await;
    assert_eq!(e.levels(), [(Part::Single, Some(100))]);
    // nobody knows how it tells its firmware
    assert_eq!(
        e.state.borrow().firmware,
        Reading::Error(ReadError::NotReported)
    );
    let is = |choice| Some(WriteState::Confirmed(choice));
    assert_eq!(e.value(NOISE), is(Choice::NoiseCancelling));
    assert_eq!(e.value(What::WindNoise), is(Choice::Off));
    assert_eq!(e.value(What::TwoDevices), is(Choice::On));
    assert_eq!(e.set(NOISE, Choice::Transparency).await, CONFIRMED);
    assert_eq!(e.value(NOISE), is(Choice::Transparency));
    sleep(Duration::from_secs(3)).await;
    assert_eq!(e.value(NOISE), is(Choice::Off));
    e.check();
}

/// The S40 answers "taken" to a change that it does not make.
#[tokio::test(start_paused = true)]
async fn a_haylou_change_that_is_only_said_to_be_taken_is_not_confirmed() {
    let old = "in aa bb cc 00 09 00 05 00 06 02 0b 00 dd ee ff";
    let ask = |n: u8| format!("out aa bb cc c0 09 00 05 {n:02x} 00 00 08 00 dd ee ff");
    let (one, two, three) = (ask(6), ask(7), ask(8));
    let lines = [
        (200, "out aa bb cc 80 08 00 04 05 02 05 01 dd ee ff"),
        (210, "in aa bb cc 00 08 00 02 00 05 dd ee ff"),
        (1200, &one),
        (1210, old),
        (4200, &two),
        (4210, old),
        (7200, &three),
        (7210, old),
    ];
    let e = connect("Haylou S40", &after(S40, &lines)).await;
    assert_eq!(e.set(What::GameMode, Choice::On).await, NOT_CONFIRMED);
    e.check();
}

#[tokio::test(start_paused = true)]
async fn a_qcy_h3_pro_is_read_and_changed() {
    let lines = [
        (200, "out fe dc ba c0 ff 00 06 04 17 03 02 00 00 ef"),
        (210, "in fe dc ba 00 ff 00 02 00 04 ef"),
        (1200, "out fe dc ba c0 ff 00 04 05 fe 01 17 ef"),
        (1210, "in fe dc ba 00 ff 00 07 00 05 17 03 02 00 00 ef"),
        // the button on the headphones: noise cancelling, scene 3
        (3000, "in fe dc ba 80 ff 00 06 09 17 03 01 03 01 ef"),
    ];
    let e = connect("QCY H3 Pro", &after(H3_PRO, &lines)).await;
    assert_eq!(e.levels(), [(Part::Single, Some(100))]);
    assert_eq!(
        e.state.borrow().firmware.value().map(String::as_str),
        Some("0.5.3.3")
    );
    let is = |choice| Some(WriteState::Confirmed(choice));
    assert_eq!(e.value(NOISE), is(Choice::Adaptive));
    assert_eq!(e.value(What::GameMode), is(Choice::Off));
    assert_eq!(e.set(NOISE, Choice::Off).await, CONFIRMED);
    sleep(Duration::from_secs(3)).await;
    assert_eq!(e.value(NOISE), is(Choice::NoiseCancelling));
    e.check();
}

/// Its noise control modes have commands of their own, and a gesture goes with the other seven.
#[tokio::test(start_paused = true)]
async fn a_tozo_aerosound6_pro_is_read_and_changed() {
    let left_tap = What::Key(Key {
        side: Side::Left,
        press: Press::Single,
    });
    let lines = [
        (200, "out 10 11 01 01 01"),
        (210, "in 10 11 01 00 00"),
        // told by itself, before it is asked
        (300, "in 20 30 01 06 06"),
        (300, "out 10 03 0a 01 03 0a 06 00 01 02 00 05 00 1c"),
        (310, "in 10 03 01 00 00"),
        (1300, "out 00 03 00 00"),
        (1310, "in 00 03 0a 01 03 0a 06 00 01 02 00 05 00 1c"),
    ];
    let e = connect("TOZO AeroSound6 Pro", &after(AEROSOUND, &lines)).await;
    assert_eq!(
        e.levels(),
        [(Part::Left, Some(100)), (Part::Right, Some(99))]
    );
    assert_eq!(
        e.state.borrow().firmware.value().map(String::as_str),
        Some("0.0.69")
    );
    let is = |choice| Some(WriteState::Confirmed(choice));
    assert_eq!(e.value(NOISE), is(Choice::NoiseCancelling));
    assert_eq!(e.set(NOISE, Choice::Adaptive).await, CONFIRMED);
    assert_eq!(e.set(left_tap, Choice::PlayPause).await, CONFIRMED);
    e.check();
}

/// Switched off or asleep: nothing answers, nothing is shown, and nothing can be changed.
#[tokio::test(start_paused = true)]
async fn the_ones_on_low_energy_that_say_nothing_show_nothing() {
    for (name, first, second) in [
        (
            "QCY H3 Pro",
            "out fe dc ba c0 03 00 06 00 00 00 00 20 00 ef",
            "out fe dc ba c0 c1 00 05 01 00 00 00 01 ef",
        ),
        ("TOZO NC9", "out 00 01 00 00", "out 00 02 00 00"),
        ("QCY MeloBuds N70", "out 07 00", "out 08 00"),
    ] {
        let lines = [(0, first.to_owned()), (2000, second.to_owned())];
        let e = connect(name, &lines).await;
        sleep(Duration::from_secs(20)).await;
        assert!(e.levels().iter().all(|(_, level)| level.is_none()));
        assert_eq!(
            e.reading(NOISE),
            Reading::Error(ReadError::NoReply),
            "{name}"
        );
        assert!(e.set(NOISE, Choice::Off).await.is_err());
        e.check();
    }
}

/// QCY: a strength that the person chose in the maker's app stays, also over "Off". The scene is the panel's only when the
/// earbuds told none on this link.
#[tokio::test(start_paused = true)]
async fn a_qcy_model_keeps_the_strength_that_it_told() {
    let lines = [
        // set on the headphones: noise cancelling, scene 3, strength 0; then off, with another item in the message
        (200, "in fe dc ba 80 ff 00 06 01 17 03 01 03 00 ef"),
        (300, "in fe dc ba 80 ff 00 09 02 17 03 02 00 00 1d 01 05 ef"),
        (400, "out fe dc ba c0 ff 00 06 04 17 03 01 03 00 ef"),
        (1400, "out fe dc ba c0 ff 00 04 05 fe 01 17 ef"),
        (1410, "in fe dc ba 00 ff 00 07 00 05 17 03 01 03 00 ef"),
        // transparency was not told: as the panel has it
        (1410, "out fe dc ba c0 ff 00 06 06 17 03 03 01 04 ef"),
        (2410, "out fe dc ba c0 ff 00 04 07 fe 01 17 ef"),
        (2420, "in fe dc ba 00 ff 00 07 00 07 17 03 03 01 04 ef"),
    ];
    let e = connect("QCY H3 Pro", &after(H3_PRO, &lines)).await;
    sleep(Duration::from_millis(200)).await;
    assert_eq!(e.value(NOISE), Some(WriteState::Confirmed(Choice::Off)));
    assert_eq!(e.set(NOISE, Choice::NoiseCancelling).await, CONFIRMED);
    assert_eq!(e.set(NOISE, Choice::Transparency).await, CONFIRMED);
    e.check();
}

/// QCY with another chip: the batteries, the firmware and the gestures are on characteristics of their own, and the earbuds
/// tell a battery by themselves. The scene that the person used last comes back with noise cancelling.
#[tokio::test(start_paused = true)]
async fn a_qcy_melobuds_pro_is_read_and_changed() {
    let left_tap = What::Key(Key {
        side: Side::Left,
        press: Press::Single,
    });
    let lines = [
        // on the earbuds: noise cancelling, scene 3; then off
        (200, "in ff 05 17 03 01 03 02"),
        (210, "in ff 05 17 03 02 00 00"),
        (300, "out ff 05 17 03 01 03 02"),
        (1300, "out ff 03 fe 01 17"),
        (1310, "in ff 05 17 03 01 03 02"),
        (1310, "out 0d 02 01 01"),
        (2310, "out 0d 00"),
        (
            2320,
            "in 0d 14 01 01 02 05 03 01 04 01 05 02 06 03 07 00 08 00 00 00 00 00",
        ),
        (3000, "in 08 03 5e 5f a8"),
    ];
    let e = connect("QCY MeloBuds Pro", &after(MELOBUDS_PRO, &lines)).await;
    assert_eq!(
        e.levels(),
        [
            (Part::Left, Some(95)),
            (Part::Right, Some(95)),
            (Part::Case, None)
        ]
    );
    assert_eq!(
        e.state.borrow().firmware.value().map(String::as_str),
        Some("2.0.6")
    );
    let is = |choice| Some(WriteState::Confirmed(choice));
    assert_eq!(e.value(NOISE), is(Choice::Off));
    assert_eq!(e.value(What::GameMode), is(Choice::Off));
    assert_eq!(e.value(left_tap), is(Choice::VolumeDown));
    sleep(Duration::from_millis(200)).await;
    assert_eq!(e.set(NOISE, Choice::NoiseCancelling).await, CONFIRMED);
    assert_eq!(e.set(left_tap, Choice::PlayPause).await, CONFIRMED);
    sleep(Duration::from_secs(2)).await;
    assert_eq!(e.levels()[2], (Part::Case, Some(40)));
    e.check();
}

/// A characteristic that the earbuds do not have, or that does not answer, leaves its value open and the rest goes on. Only
/// without a firmware nothing more is asked, as with every model here.
#[tokio::test(start_paused = true)]
async fn a_qcy_characteristic_that_does_not_answer_is_no_value() {
    let lines = [
        (0, "out 07 00"),
        (10, "in 07 06 05 00 03 05 00 03"),
        (10, "out 08 00"),
        (2010, "out ff 03 fe 01 0c"),
        (2020, "in ff 03 0c 01 63"),
        (2020, "out ff 03 fe 01 09"),
        (2030, "in ff 03 09 01 01"),
        (2030, "out 0d 00"),
    ];
    let lines: Vec<_> = lines.map(|(at, l)| (at, l.to_owned())).to_vec();
    let e = connect("QCY TWS HT05", &lines).await;
    sleep(Duration::from_secs(20)).await;
    assert!(e.levels().iter().all(|(_, level)| level.is_none()));
    let is = |choice| Some(WriteState::Confirmed(choice));
    assert_eq!(e.value(NOISE), is(Choice::NoiseCancelling));
    assert_eq!(e.value(What::GameMode), is(Choice::On));
    let tap = What::Key(Key {
        side: Side::Right,
        press: Press::Double,
    });
    assert_eq!(e.reading(tap), Reading::Error(ReadError::NoReply));
    assert!(e.set(tap, Choice::Next).await.is_err());
    e.check();
}

/// A gesture that the earbuds refuse, or whose characteristic does not answer, is not confirmed: only the table read back counts,
/// and the old action stays.
#[tokio::test(start_paused = true)]
async fn a_qcy_gesture_that_is_refused_is_not_confirmed() {
    let old = "in 0d 14 01 06 02 05 03 01 04 01 05 02 06 03 07 00 08 00 00 00 00 00";
    for answer in [Some(old), None] {
        let mut lines = vec![(200, "out 0d 02 01 01")];
        for at in [1200, 4200, 7200] {
            lines.push((at, "out 0d 00"));
            lines.extend(answer.map(|line| (at + 10, line)));
        }
        let e = connect("QCY MeloBuds Pro", &after(MELOBUDS_PRO, &lines)).await;
        let tap = What::Key(Key {
            side: Side::Left,
            press: Press::Single,
        });
        assert_eq!(e.set(tap, Choice::PlayPause).await, NOT_CONFIRMED);
        assert_eq!(
            e.value(tap),
            Some(WriteState::NotConfirmed {
                requested: Choice::PlayPause,
                last_confirmed: Choice::VolumeDown,
            })
        );
        e.check();
    }
}

const A_SERIES: &str = "Pixel Buds A-Series";

/// An A-Series' link: it tells its firmware, its type and its batteries, then the value of each setting.
fn a_series(kind: &str) -> Vec<(u32, String)> {
    let line = |at, text: &str| (at, text.to_owned());
    vec![
        line(0, "out 87 04 00 00"),
        line(5, "in 87 02 00 09 22 07 12 05 35 2e 36 2e 37"),
        line(6, &format!("in 87 05 00 02 08 {kind}")),
        line(
            10,
            "in 87 06 00 0e 32 0c 0a 04 08 5a 10 01 12 04 08 50 10 02",
        ),
    ]
}

// provenance: derived-doc, PairFree 67877f47 docs/pixel/PROTOCOL.md sections 2.2 to 5.3; the values and times are ours, and nobody has
// recorded a real pair.
#[tokio::test(start_paused = true)]
async fn an_a_series_opens_tells_who_it_is_and_takes_a_change() {
    let mut lines = a_series("02");
    for (at, number, value) in [
        (10, "05", "28 01"),
        (20, "0c", "60 00"),
        (30, "0e", "70 03"),
        (40, "0d", "68 01"),
        (50, "01", "08 01"),
    ] {
        lines.push((at, format!("out 87 08 00 02 18 {number}")));
        lines.push((at + 10, format!("in 87 0a 00 04 1a 02 {value}")));
    }
    // Nothing comes to a setting that this pair does not have.
    lines.push((60, "out 87 08 00 02 18 0b".to_owned()));
    lines.push((2300, "out 87 09 00 04 1a 02 70 05".to_owned()));
    lines.push((3300, "out 87 08 00 02 18 0e".to_owned()));
    lines.push((3310, "in 87 0a 00 04 1a 02 70 05".to_owned()));
    let e = connect(A_SERIES, &lines).await;
    assert_eq!(
        e.levels(),
        [
            (Part::Left, Some(80)),
            (Part::Right, None),
            (Part::Case, Some(90))
        ]
    );
    let firmware = e.state.borrow().firmware.value().cloned();
    assert_eq!(firmware.as_deref(), Some("5.6.7"));
    sleep(Duration::from_millis(2100)).await;
    let is = |choice| Some(WriteState::Confirmed(choice));
    assert_eq!(e.value(What::BassLevel), is(Choice::Step(2)));
    assert_eq!(e.value(What::Bass), is(Choice::Off));
    assert_eq!(e.reading(What::Touch), Reading::Error(ReadError::NoReply));
    assert!(e.set(What::Touch, Choice::Off).await.is_err());
    assert_eq!(e.set(What::BassLevel, Choice::Step(4)).await, CONFIRMED);
    e.check();
}

/// The name of the one and the type of another: no setting is asked for.
#[tokio::test(start_paused = true)]
async fn another_pixel_than_the_name_says_is_left_alone() {
    let e = connect(A_SERIES, &a_series("01")).await;
    assert_eq!(e.levels()[0], (Part::Left, Some(80)));
    assert!(matches!(e.reading(What::Bass), Reading::Unsupported { .. }));
    assert!(e.set(What::Bass, Choice::On).await.is_err());
    e.check();
}

/// A Beats frame. Its CRC is worked out bit by bit from the document's words, not by our code.
fn beats(way: &str, sequence: u8, command: u16, payload: &[u8]) -> String {
    let len = u8::try_from(payload.len().strict_add(11)).unwrap();
    let mut out = vec![0xFF, 0xB2, len, 0, sequence];
    out.extend(command.to_le_bytes());
    out.extend(payload);
    let mut crc = 0_u32;
    for bit in out
        .iter()
        .flat_map(|b| (0..8).rev().map(move |i| b >> i & 1))
    {
        let over = (crc >> 31) ^ u32::from(bit);
        crc = (crc << 1) ^ if over == 1 { 0x04C1_1DB7 } else { 0 };
    }
    out.extend((!crc).to_le_bytes());
    format!("{way}{}", line(&out))
}

// provenance: derived-doc, PairFree 67877f47 docs/apple/B2P.md; the values and times are ours, and nobody has tried it on a real pair.
#[tokio::test(start_paused = true)]
async fn beats_tell_their_number_first_and_take_one_earbud_noise_cancelling() {
    let e = connect(
        "Beats Fit Pro",
        &[
            (0, beats("out", 1, 0x013A, &[])),
            (10, beats("in", 1, 0x013B, &[0x12, 0x20])),
            (10, beats("out", 2, 0x0152, &[])),
            (20, beats("in", 2, 0x0153, &[0, 0, 77, 0, 0])),
            (20, beats("out", 3, 0x047C, &[])),
            (30, beats("in", 3, 0x047D, &[0])),
            (30, beats("out", 4, 0x014C, &[])),
            (40, beats("in", 4, 0x014D, &[2])),
            (200, beats("out", 5, 0x047E, &[1])),
            (205, beats("in", 5, 0x047F, &[0])),
            (1200, beats("out", 6, 0x047C, &[])),
            (1210, beats("in", 6, 0x047D, &[1])),
        ],
    )
    .await;
    assert_eq!(e.levels(), [(Part::Single, Some(77))]);
    assert_eq!(
        e.value(What::InEar),
        Some(WriteState::Confirmed(Choice::On))
    );
    assert!(matches!(
        e.set(What::InEar, Choice::Off).await,
        Err(ApiError::Refused { .. })
    ));
    assert_eq!(e.set(What::OneEarbud, Choice::On).await, CONFIRMED);
    e.check();
}

// The answers of these have no number that says which question they are to (Beats count, and no source says that an answer has the
// number of its question). A question of the start got no answer; it comes just after the change, with the value of before.
#[tokio::test(start_paused = true)]
async fn a_late_answer_confirms_nothing_on_the_older_pixel_buds() {
    let ask = |number: &str| format!("out 87 08 00 02 18 {number}");
    let says = |value: &str| format!("in 87 0a 00 04 1a 02 {value}");
    let mut lines = a_series("02");
    for (at, number, value) in [
        (10, "05", "28 01"),
        (20, "0c", "60 00"),
        (30, "0e", "70 03"),
        (40, "0d", "68 01"),
        (50, "01", "08 01"),
        (60, "0b", "58 01"),
    ] {
        lines.extend([(at, ask(number)), (at + 10, says(value))]);
    }
    // Asked for once more by the person: the bass level gets no answer.
    lines.push((200, "out 87 04 00 00".to_owned()));
    lines.push((205, "in 87 05 00 02 08 02".to_owned()));
    let refresh = lines.len();
    lines.push((
        210,
        "in 87 06 00 0e 32 0c 0a 04 08 5a 10 01 12 04 08 50 10 02".to_owned(),
    ));
    for (at, number, value) in [
        (210, "05", "28 01"),
        (220, "0c", "60 00"),
        (2230, "0d", "68 01"),
        (2240, "01", "08 01"),
        (2250, "0b", "58 01"),
    ] {
        lines.extend([(at, ask(number)), (at + 10, says(value))]);
    }
    lines.insert(refresh + 5, (230, ask("0e")));
    lines.extend([
        // to +2, which it already was when the question went out: first +4, then back
        (2300, "out 87 09 00 04 1a 02 70 05".to_owned()),
        (3300, ask("0e")),
        (3310, says("70 05")),
        (3310, ask("0e")),
        (3320, says("70 03")),
        (6300, ask("0e")),
        (6310, says("70 05")),
    ]);
    let e = connect(A_SERIES, &lines).await;
    e.commands.send(SessionCommand::Refresh).await.unwrap();
    sleep(Duration::from_millis(2100)).await;
    let set = e.set(What::BassLevel, Choice::Step(4));
    let (outcome, ()) = tokio::join!(set, async {
        sleep(Duration::from_millis(1500)).await;
        assert!(matches!(
            e.value(What::BassLevel),
            Some(WriteState::Pending { .. })
        ));
    });
    assert_eq!(outcome, CONFIRMED);
    e.check();
}

#[tokio::test(start_paused = true)]
async fn a_late_answer_confirms_nothing_on_beats() {
    let ask = |n, command| beats("out", n, command, &[]);
    let e = connect(
        "Beats Solo Buds",
        &[
            (0, ask(1, 0x013A)),
            (10, beats("in", 1, 0x013B, &[0x26, 0x20])),
            (10, ask(2, 0x0152)),
            (20, beats("in", 2, 0x0153, &[0, 0, 77, 0, 0])),
            (20, ask(3, 0x050C)),
            (30, beats("in", 3, 0x050D, &[1])),
            (200, ask(4, 0x013A)),
            (210, beats("in", 4, 0x013B, &[0x26, 0x20])),
            (210, ask(5, 0x0152)),
            (220, beats("in", 5, 0x0153, &[0, 0, 77, 0, 0])),
            (220, ask(6, 0x050C)),
            (2300, beats("out", 7, 0x050A, &[0])),
            (3300, ask(8, 0x050C)),
            // The answer to number 6: they were off for a moment.
            (3310, beats("in", 6, 0x050D, &[0])),
            (3310, ask(9, 0x050C)),
            (3320, beats("in", 8, 0x050D, &[1])),
            (6300, ask(10, 0x050C)),
            (6310, beats("in", 10, 0x050D, &[0])),
        ],
    )
    .await;
    e.commands.send(SessionCommand::Refresh).await.unwrap();
    sleep(Duration::from_millis(2100)).await;
    let set = e.set(What::CaseTones, Choice::Off);
    let (outcome, ()) = tokio::join!(set, async {
        sleep(Duration::from_millis(1500)).await;
        assert!(matches!(
            e.value(What::CaseTones),
            Some(WriteState::Pending { .. })
        ));
    });
    assert_eq!(outcome, CONFIRMED);
    e.check();
}

/// The key that names the chip, and the one with the product id.
fn chip_key(text: &str) -> String {
    let len = u8::try_from(text.len()).unwrap();
    line(&[&[len, 0], text.as_bytes()].concat())
}

fn id_key(id: &str) -> String {
    line(&[&[24, 0], &[0; 20][..], id.as_bytes()].concat())
}

const LIVE_BUDS_3: &str = "JBL Live Buds 3";

/// What a Live Buds 3 with the product id `id` says until its batteries are read. The last line is at 80.
fn live_buds_3(id: &str) -> Vec<(u32, String)> {
    let ask = |command, payload: &str| race(0x5A, command, payload);
    let says = |command, payload: &str| race(0x5B, command, payload);
    let tells = |command, payload: &str| race(0x5D, command, payload);
    vec![
        (0, ask(0x0A00, "02 10 e8 03")),
        (10, says(0x0A00, &chip_key("AB1577S_Earbuds"))),
        (10, ask(0x0A00, "03 10 64 00")),
        (20, says(0x0A00, &id_key(id))),
        (20, ask(0x0A00, "00 f5 64 00")),
        (30, says(0x0A00, "00 00")),
        (30, ask(0x1C07, "00")),
        (40, tells(0x1C07, "00 00 06 76 38 2e 31 2e 35")),
        (40, ask(0x0CD4, "")),
        (50, says(0x0CD4, "00 00")),
        (50, ask(0x0CD6, "00")),
        (60, tells(0x0CD6, "00 00 64")),
        (60, ask(0x0CD6, "01")),
        (70, tells(0x0CD6, "00 01 5f")),
        (70, ask(0x000B, "")),
        (80, tells(0x000B, "00 3f")),
    ]
}

// observed by others: PairFree 67877f47 data/jbl/reports/20F1_v8.1.5_0.4.1.txt (a real Live Buds 3, firmware 8.1.5) for the answers; the
// other earbud's level, the chip's and the id's frames, the changes and the times are ours.
#[tokio::test(start_paused = true)]
async fn a_jbl_with_airohas_chip_tells_it_first_and_takes_a_change() {
    let ask = |command, payload: &str| race(0x5A, command, payload);
    let says = |command, payload: &str| race(0x5B, command, payload);
    let mut lines = live_buds_3("20F1");
    lines.extend([
        (80, ask(0x0901, "05 00")),
        (90, says(0x0901, "05 00 00 01 07 00")),
        (90, ask(0x0013, "")),
        (100, says(0x0013, "00 00 02")),
        (100, ask(0x2C83, "07 00")),
        (110, says(0x2C83, "00 07 00 00")),
        (110, ask(0x2C83, "09 00")),
        (120, says(0x2C83, "00 09 00 00")),
        (120, ask(0x2C83, "01 00")),
        (130, says(0x2C83, "00 01 00 00 00 08 07 00 00 b0 04")),
        // the form of the later chips: no mode with off
        (200, ask(0x0E06, "00 0b")),
        (205, says(0x0E06, "00 0b")),
        (1200, ask(0x0901, "05 00")),
        (1210, says(0x0901, "05 00 00 00 07 00")),
        (1210, ask(0x2C82, "01 00 01 00 10 0e")),
        (1215, says(0x2C82, "00 01 00 01 00 10 0e")),
        (2210, ask(0x2C83, "01 00")),
        (2220, says(0x2C83, "00 01 00 01 00 10 0e")),
    ]);
    let e = connect(LIVE_BUDS_3, &lines).await;
    assert_eq!(
        e.levels(),
        [
            (Part::Left, Some(100)),
            (Part::Right, Some(95)),
            (Part::Case, Some(63))
        ]
    );
    let is = |choice| Some(WriteState::Confirmed(choice));
    assert_eq!(e.value(What::Noise), is(Choice::NoiseCancelling));
    assert_eq!(e.value(What::Prompts), is(Choice::Spoken));
    assert_eq!(e.value(What::AutoOff), is(Choice::Never));
    assert_eq!(e.set(What::Noise, Choice::Off).await, CONFIRMED);
    assert_eq!(e.set(What::AutoOff, Choice::Minutes(60)).await, CONFIRMED);
    let firmware = e.state.borrow().firmware.value().cloned();
    assert_eq!(firmware.as_deref(), Some("v8.1.5"));
    e.check();
}

/// Another product id than the name says, and a chip that nobody knows: nothing else is asked for.
#[tokio::test(start_paused = true)]
async fn a_jbl_of_another_model_or_chip_is_left_alone() {
    let e = connect(LIVE_BUDS_3, &live_buds_3("20F2")[..6]).await;
    assert!(matches!(
        e.reading(What::Noise),
        Reading::Unsupported { .. }
    ));
    assert!(e.set(What::Noise, Choice::Off).await.is_err());
    e.check();

    // A chip nobody knows; and on a Wave Beam 2, which has an AB1562E, the chip of others, whose noise control made a real one drop its link.
    for (name, chip) in [
        (LIVE_BUDS_3, "AB1999"),
        (LIVE_BUDS_3, "AB1562E"),
        ("JBL Wave Beam 2", "AB1585_Earbuds"),
    ] {
        let mut lines = live_buds_3("20F1");
        lines.truncate(1);
        lines.push((10, race(0x5B, 0x0A00, &chip_key(chip))));
        let e = connect(name, &lines).await;
        sleep(Duration::from_secs(5)).await;
        assert!(matches!(
            e.reading(What::Noise),
            Reading::Unsupported { .. }
        ));
        assert!(e.set(What::Noise, Choice::Off).await.is_err());
        e.check();
    }
}

/// The ten writes of the owner's saved curve (+2, +1, 0, 0, 0, 0, 0, +1, +2, +2) on an H3: its recorded starting curve and the
/// steps, at the master gain of -2 dB (`docs/soundpeats/PROTOCOL.md` section 11, and the layout of section 4).
const H3_CURVE: [&str; 10] = [
    "a1 ff 88 00 96 01 4a 08 00",
    "a2 ff 88 01 e0 fe d4 19 99",
    "a3 ff 88 04 1a ff 64 0b 33",
    "a4 ff 88 09 60 00 de 10 00",
    "a5 ff 88 12 c0 01 4a 10 00",
    "a6 ff 88 20 d0 01 86 18 00",
    "a7 ff 88 35 e8 ff 6a 1c cc",
    "a8 ff 88 5d c0 ff 6a 60 00",
    "a9 ff 88 8c a0 00 c0 18 00",
    "aa ff 88 c7 38 00 6c 18 00",
];

fn band(payload: &str) -> String {
    let bytes = hex(payload);
    let mut out = vec![0xFF, 4, 0, 9, 0, 0x1D, 0x0E, 0x01];
    out.extend(bytes);
    format!("out{}", line(&out))
}

fn curve(steps: &[i8]) -> Choice {
    Choice::Curve(Curve::new(steps).unwrap())
}

#[tokio::test(start_paused = true)]
async fn a_curve_goes_out_band_by_band_and_is_never_confirmed() {
    let lines = H3_CURVE
        .iter()
        .zip((200_u32..).step_by(50))
        .map(|(p, at)| (at, band(p)));
    let e = h3(lines.collect()).await;
    let own = e.state.borrow().earbuds.clone().unwrap().curve.unwrap();
    assert_eq!((own.lowest, own.highest), (-60, 60), "tenths of a dB");
    assert_eq!(own.frequencies.len(), 10);
    assert_eq!(own.sent, None);
    assert!(!own.untried, "the app's writes to a real H3 are recorded");
    let choice = curve(&[20, 10, 0, 0, 0, 0, 0, 10, 20, 20]);
    assert_eq!(e.set(What::Curve, choice).await, NOT_CONFIRMED);
    let own = e.state.borrow().earbuds.clone().unwrap().curve.unwrap();
    let sent = own.sent.unwrap();
    assert_eq!(Choice::Curve(sent.curve), choice);
    e.check();
}

#[tokio::test(start_paused = true)]
async fn a_curve_out_of_range_or_of_another_size_sends_nothing() {
    let e = h3(Vec::new()).await;
    for choice in [curve(&[70, 0, 0, 0, 0, 0, 0, 0, 0, 0]), curve(&[0; 8])] {
        let outcome = e.set(What::Curve, choice).await;
        assert!(
            matches!(outcome, Err(ApiError::InvalidValue { .. })),
            "{outcome:?}"
        );
    }
    e.check();
}

/// Until the earbuds told which model they are, nobody knows which curve is theirs.
#[tokio::test(start_paused = true)]
async fn before_the_model_is_known_no_curve_goes_out() {
    let e = connect(H3, &[(0, sent(0x0309, ""))]).await;
    let outcome = e.set(What::Curve, curve(&[0; 10])).await;
    assert!(
        matches!(outcome, Err(ApiError::StateUnknown { .. })),
        "{outcome:?}"
    );
    e.check();
}

/// The recorded curve of a real `AeroSound6` Pro (`data/tozo/research/vectors.json`).
const AERO_HELD: &str = "14 00 1d 00 32 00 1d 00 64 00 10 00 c8 00 08 00 90 01 00 01 20 03 07 01 40 06 09 01 80 0c 0f 01 00 19 10 01 00 32 1e 02";

/// A TOZO frame.
fn tozo_frame(head: &str, body: &[u8]) -> String {
    let sum = body.iter().fold(0_u8, |sum, b| sum.wrapping_add(*b));
    format!("{head}{} {sum:02x}", line(body))
}

/// [`AERO_HELD`] with the first band at 3.5 dB.
fn aero_moved() -> Vec<u8> {
    let mut bands = hex(AERO_HELD);
    bands[2] = 0x23;
    bands
}

/// The curve asked for at `at`, and `bands` told.
fn aero_read(at: u32, bands: &[u8]) -> Vec<(u32, String)> {
    vec![
        (at, "out 00 18 00 00".to_owned()),
        (at.saturating_add(10), tozo_frame("in 00 18 28", bands)),
    ]
}

/// A change of the senior curve from `from`: read right before, written, saved, acknowledged, then asked for and told.
fn aero_write(at: u32, from: &[u8], bands: &[u8]) -> Vec<(u32, String)> {
    let mut write = vec![1];
    write.extend(bands);
    let sent = vec![
        (at.saturating_add(20), tozo_frame("out 10 18 29", &write)),
        (at.saturating_add(30), "in 10 18 01 00 00".to_owned()),
    ];
    let told = aero_read(at.saturating_add(1020), bands);
    [aero_read(at, from), sent, told].concat()
}

async fn aero(lines: &[(u32, String)], curves: Curves) -> Device {
    let lines: Vec<(u32, &str)> = lines.iter().map(|(at, l)| (*at, l.as_str())).collect();
    connect_keeping("TOZO AeroSound6 Pro", &after(AEROSOUND, &lines), curves).await
}

fn own_curve_of(e: &Device) -> crate::earbuds::OwnCurve {
    e.state.borrow().earbuds.clone().unwrap().curve.unwrap()
}

fn held() -> Choice {
    curve(&[29, 29, 16, 8, 0, 7, 9, 15, 16, 30])
}

fn moved() -> Choice {
    curve(&[35, 29, 16, 8, 0, 7, 9, 15, 16, 30])
}

/// The recorded curve is read, one band moved to 3.5 dB is written with the others as they were told, and it counts when the
/// earbuds say it back. The old curve has gains between the app's steps: it goes back with the very bytes that were read.
#[tokio::test(start_paused = true)]
async fn a_tozo_curve_is_changed_and_put_back_byte_for_byte() {
    let (_dir, curves) = store();
    let lines = [
        aero_write(200, &hex(AERO_HELD), &aero_moved()),
        aero_write(1250, &aero_moved(), &hex(AERO_HELD)),
    ]
    .concat();
    let e = aero(&lines, curves).await;
    assert_eq!(e.value(What::Curve), Some(WriteState::Confirmed(held())));
    assert_eq!(own_curve_of(&e).frequencies[0], 200);
    assert_eq!(own_curve_of(&e).before, None, "nothing was changed yet");
    assert_eq!(e.set(What::Curve, moved()).await, CONFIRMED);
    assert_eq!(own_curve_of(&e).before.map(Choice::Curve), Some(held()));
    assert_eq!(e.set(What::Curve, held()).await, CONFIRMED);
    assert_eq!(e.value(What::Curve), Some(WriteState::Confirmed(held())));
    assert_eq!(own_curve_of(&e).before, None, "it is back");
    e.check();
}

/// The old copy is on disk: a later link, or a later start of the app, still offers it while the earbuds hold what was sent,
/// and not over a curve that something else made.
#[tokio::test(start_paused = true)]
async fn the_old_curve_outlives_the_link() {
    let (_dir, curves) = store();
    let lines = aero_write(200, &hex(AERO_HELD), &aero_moved());
    let e = aero(&lines, curves.clone()).await;
    assert_eq!(e.set(What::Curve, moved()).await, CONFIRMED);
    let later = |bands: &[u8]| {
        let mut text = AEROSOUND.to_owned();
        let held = tozo_frame("", &hex(AERO_HELD));
        text = text.replace(held.trim(), tozo_frame("", bands).trim());
        text
    };
    let text = later(&aero_moved());
    assert_ne!(text, AEROSOUND);
    let e = connect_keeping("TOZO AeroSound6 Pro", &after(&text, &[]), curves.clone()).await;
    assert_eq!(own_curve_of(&e).before.map(Choice::Curve), Some(held()));
    // Another gain, another frequency or another Q: something else made that curve.
    for (at, byte) in [(6, 0x05), (4, 0x33), (7, 0x07)] {
        let mut foreign = aero_moved();
        foreign[at] = byte;
        let text = later(&foreign);
        let e = connect_keeping("TOZO AeroSound6 Pro", &after(&text, &[]), curves.clone()).await;
        assert_eq!(own_curve_of(&e).before, None, "byte {at}");
    }
}

#[tokio::test(start_paused = true)]
async fn no_curve_is_sent_while_the_old_one_cannot_be_saved() {
    let e = aero(&aero_read(200, &hex(AERO_HELD)), Curves::default()).await;
    assert_eq!(
        e.set(What::Curve, moved()).await,
        Err(ApiError::Refused {
            reason: crate::oppo::CUSTOM_EQ_NOT_SAVED_HERE
        })
    );
    assert_eq!(e.value(What::Curve), Some(WriteState::Confirmed(held())));
    sleep(Duration::from_secs(20)).await;
    e.check();
}

/// The curve was changed on the phone while the link stayed: it is read right before the write, nothing is sent over it,
/// and it is shown. A change asked for then keeps it first, and it is what can be put back.
#[tokio::test(start_paused = true)]
async fn a_curve_changed_on_the_phone_is_not_written_over() {
    let (_dir, curves) = store();
    let mut phone = hex(AERO_HELD);
    phone[6] = 0x05;
    let mut wanted = phone.clone();
    wanted[2] = 0x23;
    let lines = [aero_read(200, &phone), aero_write(220, &phone, &wanted)].concat();
    let e = aero(&lines, curves).await;
    assert_eq!(
        e.set(What::Curve, moved()).await,
        Err(ApiError::Refused {
            reason: crate::oppo::CUSTOM_EQ_CHANGED
        })
    );
    let theirs = curve(&[29, 5, 16, 8, 0, 7, 9, 15, 16, 30]);
    assert_eq!(e.value(What::Curve), Some(WriteState::Confirmed(theirs)));
    let wanted = curve(&[35, 5, 16, 8, 0, 7, 9, 15, 16, 30]);
    assert_eq!(e.set(What::Curve, wanted).await, CONFIRMED);
    assert_eq!(own_curve_of(&e).before.map(Choice::Curve), Some(theirs));
    e.check();
}

/// Without an answer to the read right before, nothing is sent, and it is not said to be unconfirmed.
#[tokio::test(start_paused = true)]
async fn nothing_is_sent_where_the_curve_cannot_be_read_right_before() {
    let (_dir, curves) = store();
    let ask = vec![(200, "out 00 18 00 00".to_owned())];
    let e = aero(&ask, curves).await;
    assert!(matches!(
        e.set(What::Curve, moved()).await,
        Err(ApiError::StateUnknown { .. })
    ));
    sleep(Duration::from_secs(20)).await;
    e.check();
}

/// A lost answer is still owed for a while, so the next one to the same question may be it: a change that waits for its read
/// asks once more, and goes out.
#[tokio::test(start_paused = true)]
async fn a_lost_curve_answer_does_not_refuse_the_next_change() {
    let (_dir, curves) = store();
    let lines = [
        vec![(200, "out 00 18 00 00".to_owned())],
        aero_read(2300, &hex(AERO_HELD)),
        aero_write(2320, &hex(AERO_HELD), &aero_moved()),
    ]
    .concat();
    let e = aero(&lines, curves).await;
    assert!(matches!(
        e.set(What::Curve, moved()).await,
        Err(ApiError::StateUnknown { .. })
    ));
    assert_eq!(e.set(What::Curve, moved()).await, CONFIRMED);
    e.check();
}

/// The 1MORE curve is heard only with the custom preset, so it is changed only then; nothing is sent otherwise.
#[tokio::test(start_paused = true)]
async fn a_1more_curve_waits_for_the_custom_preset() {
    const Q30: &str = include_str!("../../../../dc-app/tests/fixtures/1more_q30_init_derived.txt");
    let e = connect("1MORE PistonBuds PRO Q30", &after(Q30, &[])).await;
    let own = e.state.borrow().earbuds.clone().unwrap().curve.unwrap();
    assert_eq!((own.lowest, own.highest, own.stride), (-30, 30, 10));
    assert_eq!(own.frequencies.len(), 10);
    assert_eq!(
        e.value(What::Curve),
        Some(WriteState::Confirmed(curve(&[0; 10])))
    );
    let outcome = e.set(What::Curve, curve(&[10; 10])).await;
    assert!(
        matches!(outcome, Err(ApiError::Refused { .. })),
        "{outcome:?}"
    );
    e.check();
}

/// The link drops after the first two bands: the earbuds may hold part of the curve, which is said, and stays said over a new
/// snapshot, because the earbuds cannot tell.
#[tokio::test(start_paused = true)]
async fn a_curve_cut_off_by_the_link_is_said_to_be_taken_in_part() {
    let lines = H3_CURVE
        .iter()
        .zip((200_u32..).step_by(50))
        .map(|(p, at)| (at, band(p)));
    let e = h3(lines.take(2).collect()).await;
    let choice = curve(&[20, 10, 0, 0, 0, 0, 0, 10, 20, 20]);
    let (outcome, ()) = tokio::join!(e.set(What::Curve, choice), async {
        sleep(Duration::from_millis(75)).await;
        e.commands.send(SessionCommand::Close).await.unwrap();
    });
    assert!(matches!(outcome, Err(ApiError::SentInPart)), "{outcome:?}");
    let mut s = e.state.borrow().clone();
    let cut = |s: &DeviceSnapshot| s.earbuds.as_ref().unwrap().cut_short.map(Choice::Curve);
    assert_eq!(cut(&s), Some(choice));
    earbuds_unreadable(&mut s, model_by_name(H3).unwrap(), &ReadError::NotConnected);
    assert_eq!(cut(&s), Some(choice));
}

/// A message of a wrapped Baseus model, as `BaseusTalk`'s tests build one (PairFree 67877f47): `78 9C`, the length, `02`, a
/// category, the size, the record, CRC-16/MODBUS high byte first.
fn baseus_frame(category: u8, record: &[u8]) -> String {
    let len = u8::try_from(record.len()).unwrap();
    let mut out = vec![0x78, 0x9C, 0, len.wrapping_add(9), 2, category, len];
    out.extend(record);
    let mut crc: u16 = 0xFFFF;
    for byte in &out {
        crc ^= u16::from(*byte);
        for _ in 0..8 {
            crc = if crc & 1 == 0 {
                crc >> 1
            } else {
                (crc >> 1) ^ 0xA001
            };
        }
    }
    out.extend(crc.to_be_bytes());
    line(&out)
}

fn baseus_in(record: &str) -> String {
    format!("in{}", baseus_frame(1, &hex(record)))
}

fn baseus_out(category: u8, record: &str) -> String {
    format!("out{}", baseus_frame(category, &hex(record)))
}

/// Derived from the reading's layouts with values of ours: a Bowie M4s is read and changed, and the kind of transparency that it
/// told goes back with the change.
#[tokio::test(start_paused = true)]
async fn a_wrapped_baseus_is_read_and_changed() {
    let lines = [
        (0, baseus_out(1, "19")),
        (10, baseus_in("19 00 10 12 10 12")),
        (10, baseus_out(1, "02")),
        (20, baseus_in("02 46 00 50 01")),
        (20, baseus_out(1, "27")),
        (30, baseus_in("27 5a")),
        (30, baseus_out(1, "33")),
        (40, baseus_in("33 01 66 02")),
        (40, baseus_out(1, "23")),
        (50, baseus_in("23 00")),
        (1200, baseus_out(3, "34 02 02")),
        (2200, baseus_out(1, "33")),
        (2210, baseus_in("33 02 ff 02")),
    ];
    let e = connect("Baseus Bowie M4s", &lines).await;
    assert_eq!(
        e.levels(),
        [
            (Part::FirstEarbud, Some(70)),
            (Part::SecondEarbud, Some(80)),
            (Part::Case, Some(90))
        ]
    );
    let is = |choice| Some(WriteState::Confirmed(choice));
    assert_eq!(e.value(NOISE), is(Choice::Indoor));
    assert_eq!(e.value(What::GameMode), is(Choice::Off));
    assert_eq!(e.set(NOISE, Choice::Transparency).await, CONFIRMED);
    assert_eq!(e.value(NOISE), is(Choice::Transparency));
    e.check();
}

/// A Shokz frame as `PairFree` 67877f47 `docs/shokz/PROTOCOL.md` lays it out: direction 1 set, 2 get, 3 told of its own.
fn shokz(way: &str, direction: u32, id: u32, value: &[u8]) -> String {
    let n = u32::try_from(value.len()).unwrap();
    let mut body = Vec::new();
    for field in [1, n.wrapping_add(32), 2, 4, direction, 3, 4, id, 4, n] {
        body.extend(field.to_le_bytes());
    }
    body.extend(value);
    let mut crc: u16 = 0;
    for byte in &body {
        crc ^= u16::from(*byte);
        for _ in 0..8 {
            crc = if crc & 1 == 0 {
                crc >> 1
            } else {
                (crc >> 1) ^ 0xA001
            };
        }
    }
    let mut out = vec![0xA5, 0x5A];
    out.extend(u16::try_from(n.wrapping_add(44)).unwrap().to_le_bytes());
    out.extend([1, 0, 0, 0]);
    out.extend(u16::try_from(n.wrapping_add(40)).unwrap().to_le_bytes());
    out.extend((!crc).to_le_bytes());
    out.extend(body);
    format!("{way}{}", line(&out))
}

/// The start of an `OpenFit Air`'s link.
fn air_start() -> Vec<(u32, String)> {
    vec![
        (0, shokz("out", 2, 0x02, &[])),
        (10, shokz("in", 2, 0x02, b"\x001.2")),
        (10, shokz("out", 2, 0x03, &[])),
        (20, shokz("in", 2, 0x03, &[0, 7, 9])),
        (20, shokz("out", 2, 0x0B, &[])),
        (30, shokz("in", 2, 0x0B, &[0, 55])),
        (30, shokz("out", 2, 0x27, &[])),
        (40, shokz("in", 2, 0x27, &[0, 1])),
        (40, shokz("out", 2, 0x36, &[])),
        (50, shokz("in", 2, 0x36, &[0, 0])),
    ]
}

/// Rule H5: only an acknowledgement, an old message again, a late answer, an update nobody asked for, and a change with its
/// read-back. The values are ours.
#[tokio::test(start_paused = true)]
async fn a_shokz_change_counts_only_when_read_back() {
    let mut lines = air_start();
    lines.extend([
        (1000, shokz("out", 1, 0x28, &[0, 0, 0, 0])),
        // the earbuds only say that they took it, and then the old value again
        (1010, shokz("in", 1, 0x28, &[0])),
        (2000, shokz("out", 2, 0x27, &[])),
        (2010, shokz("in", 2, 0x27, &[0, 1])),
        (5000, shokz("out", 2, 0x27, &[])),
        // late, with the new value
        (7000, shokz("in", 2, 0x27, &[0, 0])),
        // told of their own
        (9000, shokz("in", 3, 0x03, &[3, 4])),
    ]);
    let e = connect("OpenFit Air by Shokz", &lines).await;
    assert_eq!(
        e.levels(),
        [
            (Part::Left, Some(80)),
            (Part::Right, Some(100)),
            (Part::Case, Some(55))
        ]
    );
    let is = |choice| Some(WriteState::Confirmed(choice));
    assert_eq!(e.value(What::HoldVolume), is(Choice::Off));
    assert_eq!(e.set(What::HoldVolume, Choice::On).await, CONFIRMED);
    assert_eq!(e.value(What::HoldVolume), is(Choice::On));
    sleep(Duration::from_secs(3)).await;
    assert_eq!(
        e.levels()[..2],
        [(Part::Left, Some(40)), (Part::Right, Some(50))]
    );
    e.check();
}

/// The Airoha SDK models and the Rail: the leading earbud's battery alone, an answer that is only a status, the level told
/// later and again, and one told of its own. The other earbud is not asked, which is said as such.
#[tokio::test(start_paused = true)]
async fn the_ones_that_ask_one_earbud_say_so_of_the_other() {
    for (name, case) in [("TOZO-NC9 Plus", false), ("Rail ANC", true)] {
        let mut lines = vec![
            (0, race(0x5A, 0x0CD4, "")),
            (10, race(0x5B, 0x0CD4, "00 01")),
            (10, race(0x5A, 0x0CD6, "00")),
            (20, race(0x5B, 0x0CD6, "00")),
            (20, race(0x5D, 0x0CD6, "00 00 50")),
            // the same again, and late
            (30, race(0x5D, 0x0CD6, "00 00 50")),
        ];
        if case {
            lines.extend([
                (40, race(0x5A, 0x000B, "")),
                (50, race(0x5B, 0x000B, "00 28")),
            ]);
        }
        // a level of their own, and one about the earbud that was not asked about
        lines.extend([
            (4000, race(0x5D, 0x0CD6, "00 00 46")),
            (4010, race(0x5D, 0x0CD6, "00 01 11")),
        ]);
        let e = connect(name, &lines).await;
        sleep(Duration::from_secs(5)).await;
        assert_eq!(
            e.levels()[..2],
            [(Part::Left, None), (Part::Right, Some(70))]
        );
        let state = e.state.borrow();
        let left = &state.battery[0].reading;
        assert!(
            matches!(left, Reading::Unsupported { .. }),
            "{name}: {left:?}"
        );
        drop(state);
        assert!(e.set(NOISE, Choice::Off).await.is_err(), "{name}");
        e.check();
    }
}

// The five ways a change of a Baseus model can go (rule H5), in both framings. derived-doc: PairFree 67877f47
// `docs/baseus/COMMANDS.md` and `TRANSPORT.md`; the values and times are ours.

/// One framing: a model of it, a question, an answer and a change.
struct Framing {
    name: &'static str,
    ask: fn(&str) -> String,
    says: fn(&str) -> String,
    change: fn(&str) -> String,
}

const FRAMINGS: [Framing; 2] = [
    Framing {
        name: "Baseus Bowie M4s",
        ask: |id| baseus_out(1, id),
        says: baseus_in,
        change: |record| baseus_out(3, record),
    },
    Framing {
        name: "Baseus Bowie MH1",
        ask: |id| format!("out ba {id}"),
        says: |record| format!("in aa {record}"),
        change: |record| format!("out ba {record}"),
    },
];

impl Framing {
    /// Until everything is read: noise control is indoor, game mode and (on the headphones) bass are off.
    fn start(&self) -> Vec<(u32, String)> {
        let mut out = vec![
            (0, (self.ask)("19")),
            (10, (self.says)("19 00 10 12 10 12")),
            (10, (self.ask)("02")),
        ];
        let earbuds = self.name.ends_with("M4s");
        if earbuds {
            out.extend([
                (20, (self.says)("02 46 00 50 01")),
                (20, (self.ask)("27")),
                (30, (self.says)("27 5a")),
            ]);
        } else {
            out.push((30, (self.says)("02 46 00 00 01")));
        }
        out.extend([
            (30, (self.ask)("33")),
            (40, (self.says)("33 01 66")),
            (40, (self.ask)("23")),
            (50, (self.says)("23 00")),
        ]);
        if !earbuds {
            out.extend([(50, (self.ask)("53")), (60, (self.says)("53 00"))]);
        }
        out
    }

    /// The change to transparency, as it goes out.
    fn to_transparency(&self) -> String {
        (self.change)("34 02 ff")
    }
}

async fn change_with(framing: &Framing, after: Vec<(u32, String)>) -> (Device, Outcome) {
    let lines = [framing.start(), after].concat();
    let e = connect(framing.name, &lines).await;
    let outcome = e.set(NOISE, Choice::Transparency).await;
    (e, outcome)
}

#[tokio::test(start_paused = true)]
async fn a_baseus_change_is_confirmed_by_its_read_back() {
    for f in FRAMINGS {
        let (e, outcome) = change_with(
            &f,
            vec![
                (200, f.to_transparency()),
                (210, (f.says)("34 01")),
                (1200, (f.ask)("33")),
                (1210, (f.says)("33 02 ff")),
            ],
        )
        .await;
        assert_eq!(outcome, CONFIRMED, "{}", f.name);
        assert_eq!(
            e.value(NOISE),
            Some(WriteState::Confirmed(Choice::Transparency))
        );
        e.check();
    }
}

#[tokio::test(start_paused = true)]
async fn a_baseus_acknowledgement_alone_confirms_nothing() {
    for f in FRAMINGS {
        let (e, outcome) = change_with(
            &f,
            vec![
                (200, f.to_transparency()),
                (210, (f.says)("34 01")),
                (1200, (f.ask)("33")),
                (4200, (f.ask)("33")),
                (7200, (f.ask)("33")),
            ],
        )
        .await;
        assert_eq!(outcome, NOT_CONFIRMED, "{}", f.name);
        e.check();
    }
}

#[tokio::test(start_paused = true)]
async fn a_baseus_that_tells_the_old_value_again_has_not_confirmed() {
    for f in FRAMINGS {
        let old = || (f.says)("33 01 66");
        let (e, outcome) = change_with(
            &f,
            vec![
                (200, f.to_transparency()),
                (1200, (f.ask)("33")),
                (1210, old()),
                (4200, (f.ask)("33")),
                (4210, old()),
                (7200, (f.ask)("33")),
                (7210, old()),
            ],
        )
        .await;
        assert_eq!(outcome, NOT_CONFIRMED, "{}", f.name);
        assert_eq!(
            e.value(NOISE),
            Some(WriteState::NotConfirmed {
                requested: Choice::Transparency,
                last_confirmed: Choice::Indoor
            }),
            "{}",
            f.name
        );
        e.check();
    }
}

#[tokio::test(start_paused = true)]
async fn a_baseus_that_tells_the_change_on_its_own_has_confirmed_it() {
    for f in FRAMINGS {
        let (e, outcome) = change_with(
            &f,
            vec![(200, f.to_transparency()), (600, (f.says)("33 02 ff"))],
        )
        .await;
        assert_eq!(outcome, CONFIRMED, "{}", f.name);
        e.check();
    }
}

// A question of a refresh got no answer. Its answer comes after the change, saying what was asked for: it may be from before
// the change, so the value is asked for once more, and that says the old one.
#[tokio::test(start_paused = true)]
async fn a_late_answer_confirms_nothing_on_a_baseus() {
    for f in FRAMINGS {
        let mut lines = f.start();
        lines.extend([(200, (f.ask)("19")), (210, (f.says)("19 00 10 12 10 12"))]);
        lines.extend([(210, (f.ask)("02"))]);
        if f.name.ends_with("M4s") {
            lines.extend([
                (220, (f.says)("02 46 00 50 01")),
                (220, (f.ask)("27")),
                (230, (f.says)("27 5a")),
            ]);
        } else {
            lines.push((230, (f.says)("02 46 00 00 01")));
        }
        // No answer to the noise control, then the rest.
        lines.extend([
            (230, (f.ask)("33")),
            (2230, (f.ask)("23")),
            (2240, (f.says)("23 00")),
        ]);
        if !f.name.ends_with("M4s") {
            lines.extend([(2240, (f.ask)("53")), (2250, (f.says)("53 00"))]);
        }
        let old = || (f.says)("33 01 66");
        lines.extend([
            (2300, f.to_transparency()),
            (2400, (f.says)("33 02 ff")),
            (2400, (f.ask)("33")),
            (2410, old()),
            (5300, (f.ask)("33")),
            (5310, old()),
            (8300, (f.ask)("33")),
            (8310, old()),
            (11300, (f.ask)("33")),
        ]);
        let e = connect(f.name, &lines).await;
        e.commands.send(SessionCommand::Refresh).await.unwrap();
        sleep(Duration::from_millis(2100)).await;
        let outcome = e.set(NOISE, Choice::Transparency).await;
        assert_eq!(outcome, NOT_CONFIRMED, "{}", f.name);
        e.check();
    }
}
