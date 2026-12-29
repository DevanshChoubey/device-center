//! Xiaomi and Redmi session tests, replayed in lockstep: a request that is missing, repeated or
//! not expected closes the link and fails the test.
//!
//! derived-doc: the handshake is the official app's with a Redmi Buds 6 Play in thetriu/OpenXia
//! docs/auth-validation-results.md:63-114 (f2650cf), byte for byte, with its challenge. The target
//! info carries the attributes of that file's frame 293 (:380-392). The battery report is
//! creeperkafasi/redmi-buds-linux PROTOCOL.md:244-258's. The settings frames follow the layouts of
//! `OpenXia` docs/feature-capture-findings.md:58-98 and redmi-buds-linux PROTOCOL.md:265-310; their
//! numbers, values and times are ours. Read 2026-12-05.

use std::fmt::Write as _;
use std::sync::Arc;
use std::time::Duration;

use dc_core::{DeviceClass, DeviceId, Part, Timestamp, WriteState};
use dc_protocol::xiaomi::messages::GestureKind;
use dc_protocol::xiaomi::models::XIAOMI_UUID;
use dc_transport::{BtAddr, LinkProfile, PairedDevice, RecordedTransport, Transport, parse};
use tokio::sync::oneshot;
use tokio::time::sleep;

use super::*;
use crate::session::COMMAND_CAPACITY;
use crate::xiaomi::{EqPreset, FAMILY_LABEL, GestureAction, NoiseControl, Side, XiaomiSetting};
use crate::{Setting, WriteOutcome};

mod opened;
mod repeats;
mod reports;
mod unanswered;

const ADDR: BtAddr = BtAddr([2, 0, 0, 0, 0, 1]);

/// The challenge of the capture.
const CHALLENGE: [u8; 16] = [
    0x67, 0xc6, 0x69, 0x73, 0x51, 0xff, 0x4a, 0xec, 0x29, 0xcd, 0xba, 0xab, 0xf2, 0xfb, 0xe3, 0x46,
];

/// The handshake of the capture, then our target info request.
const HANDSHAKE: [&str; 9] = [
    "out fe dc ba c4 50 00 12 00 01 67 c6 69 73 51 ff 4a ec 29 cd ba ab f2 fb e3 46 ef",
    "in fe dc ba 07 50 00 13 00 00 01 12 95 3f fa 34 f0 b8 75 cd 3b 68 50 b9 74 85 6c ef",
    "out fe dc ba c4 51 00 03 01 01 00 ef",
    "in fe dc ba 04 51 00 03 00 01 01 ef",
    "in fe dc ba c7 50 00 12 02 01 0c 69 ea ea 3a 76 0b 4c 2e 22 34 e9 a5 e4 59 5c ef",
    "out fe dc ba 04 50 00 13 00 02 01 a9 b3 89 a0 be 9d cd 42 d7 68 43 5f 85 53 c7 bf ef",
    "in fe dc ba c7 51 00 03 03 01 00 ef",
    "out fe dc ba 04 51 00 03 00 03 01 ef",
    "out fe dc ba c4 02 00 05 02 ff ff ff ff ef",
];
/// Target info: firmware 2.0.2.2, ids 2717/509B (Redmi Buds 6 Play), batteries E4 FF 64.
const INFO: &str = "in fe dc ba 04 02 00 36 00 02 12 00 52 65 64 6d 69 20 42 75 64 73 20 36 20 50 \
                    6c 61 79 05 01 20 22 20 22 02 02 0a 05 03 27 17 50 9b 02 04 01 02 05 00 03 06 \
                    02 02 04 07 e4 ff 64 02 0d 01 ef";
/// The settings read of a Redmi Buds 6 Play: gestures, equalizer preset, low latency.
const READ: &str = "out fe dc ba c4 f3 00 07 03 00 02 00 07 00 2f ef";
/// Single tap none, double tap play/pause, triple tap next/previous, hold volume up/down;
/// Standard; low latency off.
const SETTINGS: &str = "in fe dc ba 04 f3 00 19 00 03 0e 00 02 04 08 08 01 01 01 02 03 02 03 04 \
                        05 03 00 07 00 03 00 2f 00 ef";
const BATTERY: &str = "in fe dc ba c7 0e 00 06 03 04 00 64 c6 64 ef";

/// Our answer to [`BATTERY`], [`PUSH_BASS`] and [`PUSH_TRANSPARENCY`]: the report's number and nothing else.
/// provenance: derived-doc: Sam11112222/xiaomi-buds-watch-control
/// app/src/test/java/ProtocolSelfTest.java:57 (`FEDCBA040E00020003EF`, from the official app's log with a
/// Redmi Buds 8 Pro), c4f9e0f; derived-upstream: BudsLink redmiBudsSocket.js:213, :226, a7fce99. Read
/// 2026-12-21.
const BATTERY_TAKEN: &str = "out fe dc ba 04 0e 00 02 00 03 ef";
const PUSH_BASS_TAKEN: &str = "out fe dc ba 04 f4 00 02 00 09 ef";
const PUSH_TRANSPARENCY_TAKEN: &str = "out fe dc ba 04 f4 00 02 00 4e ef";

const SET_BASS: &str = "out fe dc ba c4 f2 00 05 04 03 00 07 05 ef";
const ACK: &str = "in fe dc ba 04 f2 00 02 00 04 ef";
const REFUSED: &str = "in fe dc ba 04 f2 00 02 01 04 ef";
const ASK_EQ: &str = "out fe dc ba c4 f3 00 03 05 00 07 ef";
const EQ_BASS: &str = "in fe dc ba 04 f3 00 06 00 05 03 00 07 05 ef";
const EQ_STANDARD: &str = "in fe dc ba 04 f3 00 06 00 05 03 00 07 00 ef";
const ASK_EQ_AGAIN: &str = "out fe dc ba c4 f3 00 03 06 00 07 ef";
const EQ_BASS_AGAIN: &str = "in fe dc ba 04 f3 00 06 00 06 03 00 07 05 ef";
/// An answer numbered as the settings read: it answers that, not the read-back.
const EQ_BASS_LATE: &str = "in fe dc ba 04 f3 00 06 00 03 03 00 07 05 ef";
const PUSH_BASS: &str = "in fe dc ba c7 f4 00 05 09 03 00 07 05 ef";
/// [`PUSH_BASS`] with the preset of [`EQ_STANDARD`].
const PUSH_STANDARD: &str = "in fe dc ba c7 f4 00 05 09 03 00 07 00 ef";
const SET_DOUBLE_LEFT_NEXT: &str = "out fe dc ba c4 f2 00 07 04 05 00 02 01 03 ff ef";
const ASK_GESTURES: &str = "out fe dc ba c4 f3 00 03 05 00 02 ef";
const GESTURES_NEXT: &str = "in fe dc ba 04 f3 00 11 00 05 0e 00 02 04 08 08 01 03 01 02 03 02 03 \
                             04 05 ef";

/// A target info reply with status `01`.
const INFO_REFUSED: &str = "in fe dc ba 04 02 00 02 01 02 ef";
/// Target info of other models, with BudsLink's ids (`deviceConfigs/XiaomiBuds5Pro.js`,
/// `RedmiBuds5.js`, `XiaomiBuds4.js`, `RedmiBuds6Lite.js`, `RedmiBuds6Pro.js`), one of the vendor's list (a headphone,
/// 20720) and one in no table; the other attributes are those of frame 293.
const INFO_BUDS_5_PRO: &str = "in fe dc ba 04 02 00 13 00 02 05 01 20 22 20 22 05 03 27 17 50 b4 \
                               04 07 e4 ff 64 ef";
const INFO_5: &str = "in fe dc ba 04 02 00 13 00 02 05 01 20 22 20 22 05 03 27 17 50 6a 04 07 e4 \
                      ff 64 ef";
const INFO_BUDS_4: &str = "in fe dc ba 04 02 00 13 00 02 05 01 20 22 20 22 05 03 27 17 50 44 04 07 \
                           e4 ff 64 ef";
const INFO_6_LITE: &str = "in fe dc ba 04 02 00 13 00 02 05 01 20 22 20 22 05 03 27 17 50 8b 04 07 \
                           e4 ff 64 ef";
const INFO_6_PRO: &str = "in fe dc ba 04 02 00 13 00 02 05 01 20 22 20 22 05 03 27 17 50 9d 04 07 \
                          e4 ff 64 ef";
const INFO_HEADPHONES: &str = "in fe dc ba 04 02 00 13 00 02 05 01 20 22 20 22 05 03 27 17 50 f0 \
                               04 07 e4 ff 64 ef";
const INFO_UNKNOWN: &str = "in fe dc ba 04 02 00 13 00 02 05 01 20 22 20 22 05 03 27 17 5f ff 04 \
                            07 e4 ff 64 ef";
/// The settings read of a Xiaomi Buds 5 Pro, Redmi Buds 5 and 6 Lite: gestures, equalizer preset, noise control.
const READ_NOISE: &str = "out fe dc ba c4 f3 00 07 03 00 02 00 07 00 0b ef";
/// The gestures of [`SETTINGS`]; Standard; noise cancelling.
const SETTINGS_NOISE: &str = "in fe dc ba 04 f3 00 1a 00 03 0e 00 02 04 08 08 01 01 01 02 03 02 03 \
                              04 05 03 00 07 00 04 00 0b 01 00 ef";
/// The settings read of a Redmi Buds 5: also auto answer (`0003`, off) and automatic noise cancelling (`0025`, off), which the
/// maker's list gives it.
const READ_5: &str = "out fe dc ba c4 f3 00 0b 03 00 02 00 03 00 07 00 0b 00 25 ef";
const SETTINGS_5: &str = "in fe dc ba 04 f3 00 22 00 03 0e 00 02 04 08 08 01 01 01 02 03 02 03 04 05 \
                          03 00 03 00 03 00 07 00 04 00 0b 01 00 03 00 25 00 ef";
/// The settings read of a Redmi Buds 6 Pro: the same and low latency.
const READ_6_PRO: &str = "out fe dc ba c4 f3 00 0d 03 00 02 00 03 00 07 00 0b 00 25 00 2f ef";
const SETTINGS_6_PRO: &str = "in fe dc ba 04 f3 00 26 00 03 0e 00 02 04 08 08 01 01 01 02 03 02 03 \
                              04 05 03 00 03 00 03 00 07 00 04 00 0b 01 00 03 00 25 00 03 00 2f 00 ef";

// Switching a Redmi Buds 6 Lite to transparency. derived-doc: the order and layouts are muirbil/Komimi
// docs/PROTOCOL.md:164-167 (a real Redmi Buds 6 Lite: the report comes before the answer), e1ffbd3,
// read 2026-12-21; the refusal is the status a Redmi Buds 3 Pro gave
// janKonicek/RedmiBuds3Pro_controller (src/frame.rs:252), b6497dc. The numbers are ours.
const SET_TRANSPARENCY: &str = "out fe dc ba c4 08 00 04 04 02 04 02 ef";
const PUSH_TRANSPARENCY: &str = "in fe dc ba c7 f4 00 06 4e 04 00 0b 02 03 ef";
const NOISE_ACK: &str = "in fe dc ba 04 08 00 02 00 04 ef";
const NOISE_REFUSED: &str = "in fe dc ba 04 08 00 02 09 04 ef";
const ASK_NOISE: &str = "out fe dc ba c4 f3 00 03 05 00 0b ef";
const NOISE_TRANSPARENCY: &str = "in fe dc ba 04 f3 00 07 00 05 04 00 0b 02 03 ef";
const NOISE_STILL_ON: &str = "in fe dc ba 04 f3 00 07 00 05 04 00 0b 01 00 ef";
const ASK_NOISE_AGAIN: &str = "out fe dc ba c4 f3 00 03 06 00 0b ef";

/// A refresh: target info and the settings again, numbered 4 and 5.
const ASK_INFO_AGAIN: &str = "out fe dc ba c4 02 00 05 04 ff ff ff ff ef";
const INFO_AGAIN: &str = "in fe dc ba 04 02 00 36 00 04 12 00 52 65 64 6d 69 20 42 75 64 73 20 36 \
                          20 50 6c 61 79 05 01 20 22 20 22 02 02 0a 05 03 27 17 50 9b 02 04 01 02 \
                          05 00 03 06 02 02 04 07 e4 ff 64 02 0d 01 ef";
const READ_AGAIN: &str = "out fe dc ba c4 f3 00 07 05 00 02 00 07 00 2f ef";
const SETTINGS_AGAIN: &str = "in fe dc ba 04 f3 00 19 00 05 0e 00 02 04 08 08 01 01 01 02 03 02 03 \
                              04 05 03 00 07 00 03 00 2f 00 ef";
const SET_BASS_6: &str = "out fe dc ba c4 f2 00 05 06 03 00 07 05 ef";
const ACK_6: &str = "in fe dc ba 04 f2 00 02 00 06 ef";
const ASK_EQ_7: &str = "out fe dc ba c4 f3 00 03 07 00 07 ef";
const EQ_BASS_7: &str = "in fe dc ba 04 f3 00 06 00 07 03 00 07 05 ef";

const TRANSPARENCY: Setting =
    Setting::Xiaomi(XiaomiSetting::NoiseControl(NoiseControl::Transparency));
const BASS: Setting = Setting::Xiaomi(XiaomiSetting::EqPreset(EqPreset::Bass));

type Outcome = Result<WriteOutcome, ApiError>;
const CONFIRMED: Outcome = Ok(WriteOutcome::Confirmed);
const NOT_CONFIRMED: Outcome = Ok(WriteOutcome::NotConfirmed);

type Lines = Vec<(u32, &'static str)>;

struct Earbuds {
    transport: RecordedTransport,
    state: watch::Receiver<DeviceSnapshot>,
    commands: mpsc::Sender<SessionCommand>,
}

/// The handshake, target info and settings read at 0-20 ms, then `more`.
fn initialised(more: &[(u32, &'static str)]) -> Lines {
    let mut lines: Lines = HANDSHAKE.iter().map(|l| (0, *l)).collect();
    lines.extend([(10, INFO), (10, READ), (20, SETTINGS)]);
    lines.extend_from_slice(more);
    lines
}

/// Connects to earbuds that say `lines`: (milliseconds, frame).
async fn connect(lines: &[(u32, &str)]) -> Earbuds {
    let mut text = "# provenance: derived-doc\n# model: Redmi Buds 6 Play\n".to_owned();
    for (at, frame) in lines {
        writeln!(text, "{at} {frame}").unwrap();
    }
    let device = PairedDevice {
        addr: ADDR,
        name: None,
        modalias: None,
        uuids: vec![XIAOMI_UUID],
        connected: true,
        identity_known: true,
    };
    let transport = RecordedTransport::new(device, parse(&text).unwrap());
    let profile = LinkProfile::Rfcomm {
        service: XIAOMI_UUID,
    };
    let link = transport.open(ADDR, profile).await.unwrap();
    let start = Instant::now();
    let clock = Clock::from_source(Arc::new(move || {
        Timestamp::from_millis(i64::try_from(start.elapsed().as_millis()).unwrap())
    }));
    let mut seed = DeviceSnapshot::not_connected(
        DeviceId::from_bytes([7; 16]),
        None,
        Some(FAMILY_LABEL),
        Some(DeviceClass::Earbuds),
    );
    xiaomi_unreadable(&mut seed, &ReadError::NotConnected);
    let (state_tx, state) = watch::channel(seed);
    let (commands, rx) = mpsc::channel(COMMAND_CAPACITY);
    tokio::spawn(run_xiaomi(link, clock, Some(CHALLENGE), state_tx, rx));
    sleep(Duration::from_millis(50)).await;
    Earbuds {
        transport,
        state,
        commands,
    }
}

impl Earbuds {
    async fn set(&self, setting: Setting) -> Outcome {
        let (tx, rx) = oneshot::channel();
        self.commands
            .send(SessionCommand::Set(setting, tx))
            .await
            .unwrap();
        rx.await.unwrap()
    }

    fn readings(&self) -> XiaomiReadings {
        self.state.borrow().xiaomi.clone().unwrap()
    }

    fn eq(&self) -> Reading<WriteState<EqPreset>> {
        self.readings().eq_preset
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

fn confirmed<T>(reading: &Reading<WriteState<T>>) -> Option<&T> {
    match reading {
        Reading::Value {
            value: WriteState::Confirmed(v),
            ..
        } => Some(v),
        Reading::Value { .. } | Reading::Unsupported { .. } | Reading::Error(_) => None,
    }
}

#[tokio::test(start_paused = true)]
async fn the_handshake_names_the_model_and_reads_its_settings() {
    let e = connect(&initialised(&[(100, BATTERY), (100, BATTERY_TAKEN)])).await;
    let s = e.state.borrow().clone();
    assert_eq!(s.model, Some("Redmi Buds 6 Play"));
    assert_eq!(s.firmware.value().map(String::as_str), Some("2.0.2.2"));
    // E4: 100 % and charging; FF: not reported; 64: 100 %.
    assert_eq!(
        e.levels(),
        [
            (Part::Left, Some(100)),
            (Part::Right, None),
            (Part::Case, Some(100))
        ]
    );
    assert_eq!(s.battery[1].reading, Reading::Error(ReadError::NotReported));
    let x = e.readings();
    assert_eq!(confirmed(&x.eq_preset), Some(&EqPreset::Standard));
    assert_eq!(confirmed(&x.low_latency), Some(&false));
    let gestures = confirmed(&x.gestures).unwrap();
    assert_eq!(gestures.len(), 4);
    assert_eq!(gestures[0].kind, GestureKind::Single);
    assert_eq!(gestures[0].left, GestureAction::NoAction);
    assert_eq!(gestures[1].on(Side::Right), GestureAction::PlayPause);
    assert_eq!(gestures[2].left, GestureAction::Next);
    assert_eq!(gestures[2].right, GestureAction::Previous);
    assert_eq!(gestures[3].left, GestureAction::VolumeUp);
    assert_eq!(gestures[3].right, GestureAction::VolumeDown);
    // The 6 Play has no noise control in BudsLink's model file.
    assert!(matches!(x.noise_control, Reading::Unsupported { .. }));
    // The report the earbuds send on their own: C6 is 70 % and charging.
    sleep(Duration::from_millis(100)).await;
    assert_eq!(
        e.levels(),
        [
            (Part::Left, Some(100)),
            (Part::Right, Some(70)),
            (Part::Case, Some(100))
        ]
    );
    e.check();
}

#[tokio::test(start_paused = true)]
async fn a_wrong_answer_to_our_challenge_ends_the_reading() {
    let wrong =
        "in fe dc ba 07 50 00 13 00 00 01 00 95 3f fa 34 f0 b8 75 cd 3b 68 50 b9 74 85 6c ef";
    // Nothing more is sent: a verdict would match no line.
    let e = connect(&[(0, HANDSHAKE[0]), (10, wrong)]).await;
    let s = e.state.borrow().clone();
    for part in &s.battery {
        assert!(matches!(
            part.reading,
            Reading::Error(ReadError::InvalidValue { .. })
        ));
    }
    assert!(matches!(s.link, LinkState::Connected { .. }));
    e.check();
}

#[tokio::test(start_paused = true)]
async fn quiet_earbuds_stay_connected_and_are_not_asked_anything() {
    let e = connect(&initialised(&[])).await;
    sleep(Duration::from_secs(600)).await;
    let s = e.state.borrow().clone();
    assert!(matches!(s.link, LinkState::Connected { .. }));
    assert_eq!(s.silence, crate::Silence::Answering);
    assert_eq!(confirmed(&e.eq()), Some(&EqPreset::Standard));
    e.check();
}

#[tokio::test(start_paused = true)]
async fn a_preset_is_confirmed_by_reading_it_back() {
    let e = connect(&initialised(&[
        (60, SET_BASS),
        (70, ACK),
        (70, ASK_EQ),
        (80, EQ_BASS),
    ]))
    .await;
    assert_eq!(e.set(BASS).await, CONFIRMED);
    assert_eq!(confirmed(&e.eq()), Some(&EqPreset::Bass));
    e.check();
}

#[tokio::test(start_paused = true)]
async fn an_acknowledgement_alone_confirms_nothing() {
    let e = connect(&initialised(&[(60, SET_BASS), (70, ACK), (70, ASK_EQ)])).await;
    assert_eq!(e.set(BASS).await, NOT_CONFIRMED);
    let Reading::Value { value, .. } = e.eq() else {
        panic!("{:?}", e.eq());
    };
    let not_confirmed = WriteState::NotConfirmed {
        requested: EqPreset::Bass,
        last_confirmed: EqPreset::Standard,
    };
    assert_eq!(value, not_confirmed);
    e.check();
}

#[tokio::test(start_paused = true)]
async fn earbuds_that_keep_the_old_preset_are_asked_again_and_not_believed() {
    let lines = initialised(&[
        (60, SET_BASS),
        (70, ACK),
        (70, ASK_EQ),
        (80, EQ_STANDARD),
        (1080, ASK_EQ_AGAIN),
    ]);
    let e = connect(&lines).await;
    let (outcome, ()) = tokio::join!(e.set(BASS), async {
        sleep(Duration::from_millis(500)).await;
        assert!(matches!(
            e.eq(),
            Reading::Value {
                value: WriteState::Pending { .. },
                ..
            }
        ));
    });
    assert_eq!(outcome, NOT_CONFIRMED);
    e.check();
    let failed = WriteState::NotConfirmed {
        requested: EqPreset::Bass,
        last_confirmed: EqPreset::Standard,
    };
    assert_eq!(e.eq().value(), Some(&failed));

    // The old preset reported again does not hide that.
    let mut again = lines.clone();
    again.extend([(7000, PUSH_STANDARD), (7000, PUSH_BASS_TAKEN)]);
    let e = connect(&again).await;
    assert_eq!(e.set(BASS).await, NOT_CONFIRMED);
    sleep(Duration::from_secs(5)).await;
    assert_eq!(e.eq().value(), Some(&failed));
    e.check();

    // The second answer has the change.
    let mut lines = lines;
    lines.push((1090, EQ_BASS_AGAIN));
    let e = connect(&lines).await;
    assert_eq!(e.set(BASS).await, CONFIRMED);
    e.check();
}

#[tokio::test(start_paused = true)]
async fn a_refusal_leaves_the_old_preset() {
    let e = connect(&initialised(&[(60, SET_BASS), (70, REFUSED)])).await;
    let refused = ApiError::Refused {
        reason: "the earbuds refused the change",
    };
    assert_eq!(e.set(BASS).await, Err(refused));
    assert_eq!(confirmed(&e.eq()), Some(&EqPreset::Standard));
    e.check();
}

#[tokio::test(start_paused = true)]
async fn a_late_answer_to_an_earlier_question_does_not_confirm() {
    let e = connect(&initialised(&[
        (60, SET_BASS),
        (70, ACK),
        (70, ASK_EQ),
        (80, EQ_BASS_LATE),
    ]))
    .await;
    assert_eq!(e.set(BASS).await, NOT_CONFIRMED);
    e.check();
}

#[tokio::test(start_paused = true)]
async fn a_report_before_the_acknowledgement_does_not_confirm_one_after_does() {
    let e = connect(&initialised(&[
        (60, SET_BASS),
        (65, PUSH_BASS),
        (65, PUSH_BASS_TAKEN),
    ]))
    .await;
    assert_eq!(e.set(BASS).await, NOT_CONFIRMED);
    e.check();

    let e = connect(&initialised(&[
        (60, SET_BASS),
        (70, ACK),
        (70, ASK_EQ),
        (75, PUSH_BASS),
        (75, PUSH_BASS_TAKEN),
    ]))
    .await;
    assert_eq!(e.set(BASS).await, CONFIRMED);
    assert!(matches!(
        e.eq(),
        Reading::Value {
            value: WriteState::Confirmed(EqPreset::Bass),
            freshness: Freshness::Live { .. }
        }
    ));
    e.check();
}

#[tokio::test(start_paused = true)]
async fn a_report_nobody_asked_for_is_shown_live() {
    let e = connect(&initialised(&[(100, PUSH_BASS), (100, PUSH_BASS_TAKEN)])).await;
    sleep(Duration::from_millis(100)).await;
    assert!(matches!(
        e.eq(),
        Reading::Value {
            value: WriteState::Confirmed(EqPreset::Bass),
            freshness: Freshness::Live { .. }
        }
    ));
    e.check();
}

#[tokio::test(start_paused = true)]
async fn a_gesture_changes_one_earbud_and_leaves_the_other() {
    let e = connect(&initialised(&[
        (60, SET_DOUBLE_LEFT_NEXT),
        (70, ACK),
        (70, ASK_GESTURES),
        (80, GESTURES_NEXT),
    ]))
    .await;
    let next = Setting::Xiaomi(XiaomiSetting::Gesture {
        kind: GestureKind::Double,
        side: Side::Left,
        action: GestureAction::Next,
    });
    assert_eq!(e.set(next).await, CONFIRMED);
    let gestures = confirmed(&e.readings().gestures).cloned().unwrap();
    assert_eq!(gestures[1].left, GestureAction::Next);
    assert_eq!(gestures[1].right, GestureAction::PlayPause);
    e.check();
}

#[tokio::test(start_paused = true)]
async fn what_is_not_sent() {
    let e = connect(&initialised(&[])).await;
    // No preset and no action the 6 Play's list lacks.
    let custom = Setting::Xiaomi(XiaomiSetting::EqPreset(EqPreset::Custom));
    let preset = ApiError::InvalidValue {
        what: "equalizer preset",
    };
    assert_eq!(e.set(custom).await, Err(preset));
    let hold_noise = Setting::Xiaomi(XiaomiSetting::Gesture {
        kind: GestureKind::Hold,
        side: Side::Right,
        action: GestureAction::NoiseControl,
    });
    let action = ApiError::InvalidValue {
        what: "gesture action",
    };
    assert_eq!(e.set(hold_noise).await, Err(action));
    let other = ApiError::FeatureNotOnModel {
        feature: "Sony headphone settings",
        model: "Redmi Buds 6 Play",
    };
    assert_eq!(e.set(Setting::Dsee(true)).await, Err(other));
    e.check();
}

#[tokio::test(start_paused = true)]
async fn nothing_is_changed_before_the_model_is_known() {
    // The handshake only: the earbuds never send their target info, however often they are asked.
    let mut lines: Lines = HANDSHAKE.iter().map(|l| (0, *l)).collect();
    lines.extend(repeats::ALL);
    let e = connect(&lines).await;
    let unknown = ApiError::StateUnknown {
        feature: "model of the earbuds",
    };
    assert_eq!(e.set(BASS).await, Err(unknown));
    sleep(Duration::from_secs(6)).await;
    for part in &e.state.borrow().battery {
        assert_eq!(part.reading, Reading::Error(ReadError::NoReply));
    }
    // Nothing is still waiting: the settings say so too.
    let x = e.readings();
    assert_eq!(x.noise_control, Reading::Error(ReadError::NoReply));
    assert_eq!(x.eq_preset, Reading::Error(ReadError::NoReply));
    assert_eq!(x.low_latency, Reading::Error(ReadError::NoReply));
    assert_eq!(x.gestures, Reading::Error(ReadError::NoReply));
    e.check();
}

#[tokio::test(start_paused = true)]
async fn a_refused_target_info_ends_the_settings_wait_too() {
    let mut lines: Lines = HANDSHAKE.iter().map(|l| (0, *l)).collect();
    lines.push((10, INFO_REFUSED));
    let e = connect(&lines).await;
    let x = e.readings();
    assert!(matches!(
        x.eq_preset,
        Reading::Error(ReadError::InvalidValue { .. })
    ));
    assert!(matches!(
        x.gestures,
        Reading::Error(ReadError::InvalidValue { .. })
    ));
    e.check();
}

#[tokio::test(start_paused = true)]
async fn when_the_link_ends_nothing_stays_current_or_waiting() {
    let mut e = connect(&initialised(&[(60, SET_BASS)])).await;
    let (outcome, ()) = tokio::join!(e.set(BASS), async {
        sleep(Duration::from_millis(50)).await;
        e.transport.set_connected(false);
    });
    assert_eq!(outcome, NOT_CONFIRMED);
    let s = e
        .state
        .wait_for(|s| matches!(s.link, LinkState::Lost { .. }))
        .await
        .unwrap()
        .clone();
    let stale = |f: &Freshness| matches!(f, Freshness::Stale { .. });
    let eq = s.xiaomi.unwrap().eq_preset;
    assert!(matches!(&eq, Reading::Value { freshness, .. } if stale(freshness)));
    for part in s.battery.iter().filter(|p| p.part != Part::Right) {
        assert!(matches!(&part.reading, Reading::Value { freshness, .. } if stale(freshness)));
    }
}

#[tokio::test(start_paused = true)]
async fn a_read_only_model_reads_its_settings_and_changes_none() {
    let mut lines: Lines = HANDSHAKE.iter().map(|l| (0, *l)).collect();
    // The Xiaomi Buds 5 Pro: a real pair did not take this protocol's changes.
    lines.extend([
        (10, INFO_BUDS_5_PRO),
        (10, READ_NOISE),
        (20, SETTINGS_NOISE),
    ]);
    // No change is sent: one would match no line.
    let e = connect(&lines).await;
    let s = e.state.borrow().clone();
    assert_eq!(s.model, Some("Xiaomi Buds 5 Pro"));
    assert_eq!(s.settings, crate::SettingsSupport::CliOnly);
    let x = e.readings();
    assert_eq!(
        confirmed(&x.noise_control),
        Some(&NoiseControl::NoiseCancelling)
    );
    assert_eq!(confirmed(&x.eq_preset), Some(&EqPreset::Standard));
    assert_eq!(confirmed(&x.gestures).map(Vec::len), Some(4));
    assert!(matches!(x.low_latency, Reading::Unsupported { .. }));
    let refused = e.set(BASS).await;
    assert!(
        matches!(refused, Err(ApiError::NotSupported { .. })),
        "{refused:?}"
    );
    let low_latency = Setting::Xiaomi(XiaomiSetting::LowLatency(true));
    assert!(matches!(
        e.set(low_latency).await,
        Err(ApiError::NotSupported { .. })
    ));
    assert!(matches!(
        e.set(TRANSPARENCY).await,
        Err(ApiError::NotSupported { .. })
    ));
    e.check();
}

/// The handshake, a Redmi Buds 6 Lite's target info and settings, then `more`.
fn six_lite(more: &[(u32, &'static str)]) -> Lines {
    let mut lines: Lines = HANDSHAKE.iter().map(|l| (0, *l)).collect();
    lines.extend([(10, INFO_6_LITE), (10, READ_NOISE), (20, SETTINGS_NOISE)]);
    lines.extend_from_slice(more);
    lines
}

fn noise(e: &Earbuds) -> Option<NoiseControl> {
    e.readings().noise_control.value().map(|w| *w.shown())
}

#[tokio::test(start_paused = true)]
async fn noise_control_is_switched_and_read_back() {
    let e = connect(&six_lite(&[
        (60, SET_TRANSPARENCY),
        (70, PUSH_TRANSPARENCY),
        (70, PUSH_TRANSPARENCY_TAKEN),
        (80, NOISE_ACK),
        (80, ASK_NOISE),
        (90, NOISE_TRANSPARENCY),
    ]))
    .await;
    assert_eq!(noise(&e), Some(NoiseControl::NoiseCancelling));
    let (outcome, ()) = tokio::join!(e.set(TRANSPARENCY), async {
        // Asked for, and not shown before the earbuds say so.
        sleep(Duration::from_millis(5)).await;
        assert_eq!(noise(&e), Some(NoiseControl::NoiseCancelling));
        assert!(matches!(
            e.readings().noise_control.value(),
            Some(WriteState::Pending {
                requested: NoiseControl::Transparency,
                ..
            })
        ));
    });
    assert_eq!(outcome, CONFIRMED);
    assert_eq!(noise(&e), Some(NoiseControl::Transparency));
    e.check();
}

#[tokio::test(start_paused = true)]
async fn a_noise_control_change_the_earbuds_do_not_take() {
    let e = connect(&six_lite(&[(60, SET_TRANSPARENCY), (70, NOISE_REFUSED)])).await;
    assert!(matches!(
        e.set(TRANSPARENCY).await,
        Err(ApiError::Refused { .. })
    ));
    assert_eq!(noise(&e), Some(NoiseControl::NoiseCancelling));
    e.check();

    // Acknowledged, and still the old mode when read back.
    let e = connect(&six_lite(&[
        (60, SET_TRANSPARENCY),
        (70, NOISE_ACK),
        (70, ASK_NOISE),
        (80, NOISE_STILL_ON),
        (1080, ASK_NOISE_AGAIN),
    ]))
    .await;
    assert_eq!(e.set(TRANSPARENCY).await, NOT_CONFIRMED);
    assert_eq!(noise(&e), Some(NoiseControl::NoiseCancelling));
    assert!(matches!(
        e.readings().noise_control.value(),
        Some(WriteState::NotConfirmed {
            requested: NoiseControl::Transparency,
            ..
        })
    ));
    e.check();
}

#[tokio::test(start_paused = true)]
async fn a_model_takes_only_the_changes_two_sources_show() {
    let gesture = |kind, action| {
        Setting::Xiaomi(XiaomiSetting::Gesture {
            kind,
            side: Side::Left,
            action,
        })
    };
    let low_latency = Setting::Xiaomi(XiaomiSetting::LowLatency(true));
    // No change is sent: one would match no line.
    let e = connect(&six_lite(&[])).await;
    assert!(matches!(
        e.set(low_latency).await,
        Err(ApiError::NotSupported { .. })
    ));
    let boost = Setting::Xiaomi(XiaomiSetting::EqPreset(EqPreset::BoostVolume));
    assert!(matches!(
        e.set(boost).await,
        Err(ApiError::InvalidValue { .. })
    ));
    let unknown = Setting::Xiaomi(XiaomiSetting::NoiseControl(NoiseControl::Unknown(3)));
    assert!(matches!(
        e.set(unknown).await,
        Err(ApiError::InvalidValue { .. })
    ));
    e.check();

    // The Redmi Buds 6 Pro takes no photo on a double tap, and has no low latency in the vendor's list.
    // Its touch and hold holds a value that is not in that list, so it is not replaced.
    let mut lines: Lines = HANDSHAKE.iter().map(|l| (0, *l)).collect();
    lines.extend([(10, INFO_6_PRO), (10, READ_6_PRO), (20, SETTINGS_6_PRO)]);
    let e = connect(&lines).await;
    assert!(matches!(
        e.set(gesture(GestureKind::Double, GestureAction::Unknown(9)))
            .await,
        Err(ApiError::InvalidValue { .. })
    ));
    assert!(matches!(
        e.set(low_latency).await,
        Err(ApiError::NotSupported { .. })
    ));
    assert!(matches!(
        e.set(gesture(GestureKind::Hold, GestureAction::NoiseControl))
            .await,
        Err(ApiError::Refused { .. })
    ));
    e.check();
}

#[tokio::test(start_paused = true)]
async fn headphones_are_named_and_their_battery_is_not_guessed() {
    let mut lines: Lines = HANDSHAKE.iter().map(|l| (0, *l)).collect();
    lines.extend([(10, INFO_HEADPHONES), (20, BATTERY), (20, BATTERY_TAKEN)]);
    let e = connect(&lines).await;
    let s = e.state.borrow().clone();
    assert_eq!(s.model, Some("Redmi Headphones Neo"));
    assert_eq!(s.settings, crate::SettingsSupport::ReadingsOnly);
    assert_eq!(s.parts, [Part::Single]);
    assert_eq!(s.battery.len(), 1);
    assert!(matches!(s.battery[0].reading, Reading::Unsupported { .. }));
    assert_eq!(s.firmware.value().map(String::as_str), Some("2.0.2.2"));
    e.check();
}

#[tokio::test(start_paused = true)]
async fn a_model_without_settings_is_asked_for_none() {
    let mut lines: Lines = HANDSHAKE.iter().map(|l| (0, *l)).collect();
    lines.push((10, INFO_BUDS_4));
    let e = connect(&lines).await;
    sleep(Duration::from_secs(6)).await;
    let s = e.state.borrow().clone();
    assert_eq!(s.model, Some("Xiaomi Buds 4"));
    assert_eq!(s.settings, crate::SettingsSupport::ReadingsOnly);
    assert_eq!(s.firmware.value().map(String::as_str), Some("2.0.2.2"));
    let x = e.readings();
    assert!(matches!(x.eq_preset, Reading::Unsupported { .. }));
    assert!(matches!(x.noise_control, Reading::Unsupported { .. }));
    assert!(matches!(
        e.set(BASS).await,
        Err(ApiError::NotSupported { .. })
    ));
    e.check();
}

#[tokio::test(start_paused = true)]
async fn earbuds_in_no_table_show_their_batteries_only() {
    let mut lines: Lines = HANDSHAKE.iter().map(|l| (0, *l)).collect();
    lines.push((10, INFO_UNKNOWN));
    let e = connect(&lines).await;
    let s = e.state.borrow().clone();
    assert_eq!(s.model, Some(FAMILY_LABEL));
    assert_eq!(s.settings, crate::SettingsSupport::ReadingsOnly);
    assert_eq!(e.levels()[0], (Part::Left, Some(100)));
    assert!(matches!(
        e.readings().eq_preset,
        Reading::Unsupported { .. }
    ));
    assert!(matches!(
        e.set(BASS).await,
        Err(ApiError::StateUnknown { .. })
    ));
    e.check();
}

#[tokio::test(start_paused = true)]
async fn a_settings_read_from_before_a_change_leaves_it_waiting() {
    let e = connect(&initialised(&[
        (60, ASK_INFO_AGAIN),
        (70, INFO_AGAIN),
        (70, READ_AGAIN),
        (80, SET_BASS_6),
        // the answer to the read sent before the change, then to the change
        (90, SETTINGS_AGAIN),
        (100, ACK_6),
        (100, ASK_EQ_7),
        (110, EQ_BASS_7),
    ]))
    .await;
    e.commands.send(SessionCommand::Refresh).await.unwrap();
    sleep(Duration::from_millis(25)).await;
    let (outcome, ()) = tokio::join!(e.set(BASS), async {
        sleep(Duration::from_millis(20)).await;
        assert!(matches!(
            e.eq(),
            Reading::Value {
                value: WriteState::Pending { .. },
                ..
            }
        ));
    });
    assert_eq!(outcome, CONFIRMED);
    e.check();
}

/// `dcx` reads the app's snapshots and sends it settings over the local connection, as JSON.
#[tokio::test(start_paused = true)]
async fn a_snapshot_and_its_settings_survive_json() {
    let e = connect(&initialised(&[])).await;
    let s = e.state.borrow().clone();
    let json = serde_json::to_string(&s).unwrap();
    assert_eq!(serde_json::from_str::<DeviceSnapshot>(&json).unwrap(), s);
    let gesture = Setting::Xiaomi(XiaomiSetting::Gesture {
        kind: GestureKind::Triple,
        side: Side::Right,
        action: GestureAction::VolumeDown,
    });
    for setting in [
        BASS,
        Setting::Xiaomi(XiaomiSetting::LowLatency(true)),
        TRANSPARENCY,
        gesture,
    ] {
        let json = serde_json::to_string(&setting).unwrap();
        assert_eq!(serde_json::from_str::<Setting>(&json).unwrap(), setting);
    }
    e.check();
}
