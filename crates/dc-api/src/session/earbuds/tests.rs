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
use dc_protocol::earbuds::models::{model_by_name, service};
use dc_protocol::earbuds::{Choice, Key, Press, Side};
use dc_transport::{BtAddr, LinkProfile, PairedDevice, RecordedTransport, Transport, parse};
use tokio::sync::oneshot;
use tokio::time::sleep;

use super::*;
use crate::earbuds::EarbudsSetting;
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
    let model = model_by_name(name).unwrap();
    let service = service(model.protocol);
    let mut text = format!("# provenance: derived-doc\n# model: {name}\n");
    for (at, frame) in lines {
        writeln!(text, "{at} {frame}").unwrap();
    }
    let device = PairedDevice {
        addr: ADDR,
        name: Some(name.to_owned()),
        modalias: None,
        uuids: vec![service],
        connected: true,
        identity_known: true,
    };
    let transport = RecordedTransport::new(device, parse(&text).unwrap());
    let profile = LinkProfile::Rfcomm { service };
    let link = transport.open(ADDR, profile).await.unwrap();
    let start = Instant::now();
    let clock = Clock::from_source(Arc::new(move || {
        Timestamp::from_millis(i64::try_from(start.elapsed().as_millis()).unwrap())
    }));
    let id = DeviceId::from_bytes([7; 16]);
    let mut seed = DeviceSnapshot::not_connected(id, None, Some(model.name), None);
    earbuds_unreadable(&mut seed, model, &ReadError::NotConnected);
    let (state_tx, state) = watch::channel(seed);
    let (commands, rx) = mpsc::channel(COMMAND_CAPACITY);
    tokio::spawn(run_earbuds(link, model, clock, state_tx, rx));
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
    lines.push((200, frame("out", 0x0069, 8, "05")));
    lines.push((210, frame("in", 0x0069, 8, "01")));
    lines.push((1200, frame("out", 0x006A, 9, "")));
    lines.push((1210, frame("in", 0x006A, 9, "05")));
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
