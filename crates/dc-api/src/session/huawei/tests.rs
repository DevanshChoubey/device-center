//! Huawei and Honor session tests, replayed in lockstep: a frame that is missing, repeated or not
//! expected closes the link and fails the test.
//!
//! provenance: the frames are real ones other projects published: librebuds c7b0833
//! `test-vectors/round2` (`FreeBuds` 5), `HuaweiPods` bb3ffac `HuaweiAncPacketsTest.kt`,
//! `HuaweiWearDetectionControllerTest.kt` and `HuaweiLowLatencyControllerTest.kt`, `OpenFreebuds`
//! d2b4905, `HyperEars` 4b5ab1a `docs/honor-x5s-protocol.md` (X5s Pro), and `MFBuds` e5aaee3 (X5
//! Pro). The model number replies of the Honor and mismatch tests are built here. The times are ours.

use std::fmt::Write as _;
use std::sync::Arc;
use std::time::Duration;

use dc_core::{Battery, DeviceId, Percent, Timestamp, WriteState};
use dc_protocol::huawei::frame::crc;
use dc_protocol::huawei::models::{NAME_ONLY, model_by_name};
use dc_protocol::model::SPP_UUID;
use dc_transport::{BtAddr, LinkProfile, PairedDevice, RecordedTransport, Transport, parse};
use tokio::time::sleep;

use super::*;
use crate::huawei::STRENGTH_UNKNOWN;
use crate::huawei::{AwarenessTime, CancellingLevel, HoldAction, HoldModes, Side, TapAction};
use crate::saved_curves::Curves;
use crate::session::COMMAND_CAPACITY;

mod gestures;
mod touch;

const ADDR: BtAddr = BtAddr([2, 0, 0, 0, 0, 1]);

const ASK_INFO: &str = "out 5a 00 43 00 01 07 00 00 01 00 02 00 03 00 04 00 05 00 06 00 07 00 08 00 \
    09 00 0a 00 0b 00 0c 00 0d 00 0e 00 0f 00 10 00 11 00 12 00 13 00 14 00 15 00 16 00 17 00 18 00 \
    19 00 1a 00 1b 00 1c 00 1d 00 1e 00 1f 00 8b e9";
const ASK_BATTERY: &str = "out 5a 00 09 00 01 08 01 00 02 00 03 00 fb b9";
const ASK_NOISE: &str = "out 5a 00 05 00 2b 2a 01 00 42 7e";
const ASK_WEAR: &str = "out 5a 00 05 00 2b 11 01 00 77 2a";
const ASK_LATENCY: &str = "out 5a 00 05 00 2b 6c 02 00 b8 20";
const ASK_EQ: &str = "out 5a 00 05 00 2b 4a 02 00 8c 46";

/// The `FreeBuds` 5; its serial numbers were already made up where it was published.
const INFO_FB5: &str = "in 5a 00 76 00 01 07 02 02 01 41 03 09 48 4c 31 52 48 45 49 4e 4d 07 20 48 61 \
    72 6d 6f 6e 79 4f 53 20 35 2e 30 2e 30 2e 32 30 38 28 46 30 30 31 48 30 30 33 43 39 30 29 09 10 \
    54 45 53 54 53 45 52 49 41 4c 30 30 30 30 30 31 0a 0f 42 54 46 54 30 30 31 33 2d 30 30 30 31 34 \
    31 0f 08 42 54 46 54 30 30 31 33 18 10 54 45 53 54 42 55 44 53 45 52 49 41 4c 30 30 31 19 01 00 \
    a9 83";
/// The `FreeBuds` 7i.
const INFO_7I: &str = "in 5a 00 25 00 01 07 02 02 01 63 0a 0f 42 54 46 54 30 30 32 35 2d 30 30 30 31 \
    36 33 0f 08 42 54 46 54 30 30 32 35 19 01 02 42 b3";
/// 100% each, the case 89%, nothing charging.
const BATTERY: &str =
    "in 5a 00 14 00 01 08 01 01 64 02 03 64 64 59 03 03 00 00 00 04 02 14 0a a5 88";
const NOISE_OFF: &str = "in 5a 00 07 00 2b 2a 01 02 00 00 15 31";
/// Noise cancelling at the dynamic, cozy and general level.
const NC_DYNAMIC: &str = "in 5a 00 07 00 2b 2a 01 02 03 01 50 43";
const NC_COZY: &str = "in 5a 00 07 00 2b 2a 01 02 01 01 36 21";
const NOISE_ACK: &str = "in 5a 00 06 00 2b 04 02 01 00 31 71";
const WORN: &str = "in 5a 00 09 00 2b 25 01 01 00 02 01 00 da 6a";
const WEAR_ON: &str = "in 5a 00 06 00 2b 11 01 01 01 df e2";
const WEAR_OFF: &str = "in 5a 00 06 00 2b 11 01 01 00 cf c3";
const WEAR_RESULT: &str = "in 5a 00 09 00 2b 10 7f 04 00 01 86 a0 72 9d";
const LATENCY_OFF: &str = "in 5a 00 06 00 2b 6c 02 01 00 ed 60";
/// Default in use; default, bass, treble and voice offered.
const EQ_DEFAULT: &str =
    "in 5a 00 14 00 2b 4a 01 01 01 02 01 01 03 04 01 02 03 09 04 01 01 08 00 74 2d";

const TO_NC: &str = "out 5a 00 07 00 2b 04 01 02 01 ff ff ec";
const TO_COZY: &str = "out 5a 00 07 00 2b 04 01 02 01 01 f1 3d";
const TO_WEAR_OFF: &str = "out 5a 00 06 00 2b 10 01 01 00 b9 77";

const FB5: &str = "HUAWEI FreeBuds 5";
const X5S: &str = "HONOR CHOICE Earbuds X5s Pro";

type Outcome = Result<WriteOutcome, ApiError>;
const CONFIRMED: Outcome = Ok(WriteOutcome::Confirmed);
const NOT_CONFIRMED: Outcome = Ok(WriteOutcome::NotConfirmed);

/// An info reply with only a model number, in the layout of the captured ones.
fn info(number: &str) -> String {
    let len = u8::try_from(number.len()).unwrap();
    let mut raw = vec![0x5a, 0, len.checked_add(5).unwrap(), 0, 1, 7, 10, len];
    raw.extend(number.as_bytes());
    let sum = crc(&raw).to_be_bytes();
    raw.extend(sum);
    let mut line = "in".to_owned();
    for byte in raw {
        write!(line, " {byte:02x}").unwrap();
    }
    line
}

/// Connecting to `FreeBuds` 5 with noise control off.
fn fb5() -> Vec<(u32, &'static str)> {
    vec![
        (0, ASK_INFO),
        (0, ASK_BATTERY),
        (100, INFO_FB5),
        (100, ASK_NOISE),
        (100, ASK_WEAR),
        (100, ASK_LATENCY),
        (100, ASK_EQ),
        (110, BATTERY),
        (120, NOISE_OFF),
        (130, WEAR_ON),
        (140, LATENCY_OFF),
        (150, EQ_DEFAULT),
    ]
}

struct Device {
    transport: RecordedTransport,
    state: watch::Receiver<DeviceSnapshot>,
    opened: Instant,
    commands: mpsc::Sender<SessionCommand>,
}

/// The settings read of a Huawei model ends with its gestures, which these tests are not about: their questions, and an answer with
/// the first choice of each, follow the other questions. A test about gestures writes the lines itself, and is left as it is.
fn with_gestures(name: &str, lines: &[(u32, &str)]) -> Vec<(u32, String)> {
    let row = model_by_name(name).unwrap().gestures();
    let own = |(at, line): &(u32, &str)| (*at, (*line).to_owned());
    let Some(row) = row.filter(|_| !lines.iter().any(|(_, l)| is_gesture(command(l)))) else {
        return lines.iter().map(own).collect();
    };
    let mut out = Vec::new();
    let mut settings = false;
    for (i, line) in lines.iter().enumerate() {
        out.push(own(line));
        let outgoing = line.1.starts_with("out");
        let id = command(line.1);
        // The settings are asked for after the model number, or by a refresh, which begins with the batteries.
        settings = if outgoing {
            (settings || id == 0x0108 && i > 1) && id != 0x0107
        } else {
            id == 0x0107
        };
        let next = lines.get(i.checked_add(1).unwrap());
        if outgoing && settings && next.is_none_or(|(_, l)| l.starts_with("in")) {
            for ask in row.asks() {
                out.push((line.0, gestures::question(ask)));
            }
            for ask in row.asks() {
                out.push((line.0, gestures::answer(row, ask, |_| None)));
            }
        }
    }
    out
}

/// The command of a frame written out.
fn command(line: &str) -> u16 {
    let bytes: Vec<&str> = line.split_whitespace().skip(5).take(2).collect();
    u16::from_str_radix(&bytes.concat(), 16).unwrap()
}

fn is_gesture(command: u16) -> bool {
    [0x0120, 0x0126, 0x2B17, 0x2B19, 0x2B1F, 0x2B93].contains(&command)
}

/// Connects to earbuds of this name that say what `lines` replay.
async fn connect(name: &str, lines: &[(u32, &str)]) -> Device {
    connect_keeping(name, lines, Curves::default()).await
}

/// [`connect`] with the folder where what is known of a device is kept.
async fn connect_keeping(name: &str, lines: &[(u32, &str)], curves: Curves) -> Device {
    let mut text = "# provenance: derived-doc\n".to_owned();
    for (at, frame) in with_gestures(name, lines) {
        writeln!(text, "{at} {frame}").unwrap();
    }
    let device = PairedDevice {
        addr: ADDR,
        name: Some(name.to_owned()),
        modalias: None,
        uuids: vec![SPP_UUID],
        connected: true,
        identity_known: true,
    };
    let transport = RecordedTransport::new(device, parse(&text).unwrap());
    let profile = LinkProfile::Rfcomm { service: SPP_UUID };
    let opened = Instant::now();
    let link = transport.open(ADDR, profile).await.unwrap();
    let clock = Clock::from_source(Arc::new(move || {
        Timestamp::from_millis(i64::try_from(opened.elapsed().as_millis()).unwrap())
    }));
    let model = model_by_name(name).unwrap();
    let id = DeviceId::from_bytes([7; 16]);
    let mut seed = DeviceSnapshot::not_connected(id, None, Some(model.name), None);
    huawei_unreadable(&mut seed, model, &ReadError::NotConnected);
    let (state_tx, state) = watch::channel(seed);
    let (commands, rx) = mpsc::channel(COMMAND_CAPACITY);
    tokio::spawn(run_huawei(link, clock, model, state_tx, rx, curves));
    sleep(Duration::from_millis(200)).await;
    Device {
        transport,
        state,
        opened,
        commands,
    }
}

impl Device {
    async fn sleep_until_ms(&self, ms: u64) {
        let at = self.opened.checked_add(Duration::from_millis(ms)).unwrap();
        sleep_until(at).await;
    }

    async fn set(&self, setting: HuaweiSetting) -> Outcome {
        let (tx, rx) = oneshot::channel();
        self.commands
            .send(SessionCommand::Set(Setting::Huawei(setting), tx))
            .await
            .unwrap();
        rx.await.unwrap()
    }

    fn readings(&self) -> HuaweiReadings {
        *self.state.borrow().huawei.clone().unwrap()
    }

    /// Everything sent was expected, in this order.
    fn check(&self) {
        assert_eq!(self.transport.mismatches(), Vec::<String>::new());
    }
}

fn confirmed<T: Clone>(reading: &Reading<WriteState<T>>) -> Option<T> {
    match reading.value()? {
        WriteState::Confirmed(value) => Some(value.clone()),
        WriteState::Pending { .. } | WriteState::NotConfirmed { .. } => None,
    }
}

#[tokio::test(start_paused = true)]
async fn settings_are_asked_for_once_the_model_number_is_known() {
    let mut lines = fb5();
    lines.push((160, WORN));
    let e = connect(FB5, &lines).await;
    let s = e.state.borrow().clone();
    assert_eq!(
        s.firmware.value().map(String::as_str),
        Some("HarmonyOS 5.0.0.208(F001H003C90)")
    );
    let levels: Vec<Option<Battery>> = s
        .battery
        .iter()
        .map(|b| b.reading.value().copied())
        .collect();
    let at = |percent| {
        Some(Battery {
            percent: Percent::new(percent).unwrap(),
            charging: Some(false),
        })
    };
    assert_eq!(levels, [at(100), at(100), at(89)]);
    let h = e.readings();
    assert_eq!(confirmed(&h.noise_control), Some(NoiseMode::Off));
    assert_eq!(
        h.cancelling_level,
        Reading::Unsupported {
            reason: ONLY_CANCELLING.to_owned()
        }
    );
    assert_eq!(confirmed(&h.wear_detection), Some(true));
    assert_eq!(confirmed(&h.low_latency), Some(false));
    assert_eq!(confirmed(&h.eq_preset), Some(EqPreset::Default));
    assert!(h.in_ear.iter().all(|e| e.reading.value() == Some(&false)));
    e.check();
}

#[tokio::test(start_paused = true)]
async fn another_model_number_leaves_the_settings_alone() {
    let lines = [
        (0, ASK_INFO),
        (0, ASK_BATTERY),
        (100, INFO_7I),
        (110, BATTERY),
        // A noise control report of that other model says nothing here.
        (120, NC_COZY),
    ];
    let e = connect(FB5, &lines).await;
    let refused = Reading::Unsupported {
        reason: OTHER_MODEL.to_owned(),
    };
    assert_eq!(e.readings().noise_control, refused);
    assert_eq!(
        e.set(HuaweiSetting::NoiseControl(NoiseMode::Off)).await,
        Err(ApiError::Refused {
            reason: OTHER_MODEL
        })
    );
    // What the third battery field means is the model's to say.
    let s = e.state.borrow().clone();
    assert!(
        s.battery
            .iter()
            .all(|b| b.reading.value().is_some_and(|b| b.charging.is_none()))
    );
    e.check();
}

#[tokio::test(start_paused = true)]
async fn earbuds_that_stay_silent_are_no_reply_and_take_no_change() {
    let e = connect(FB5, &[(0, ASK_INFO), (0, ASK_BATTERY)]).await;
    assert_eq!(
        e.set(HuaweiSetting::LowLatency(true)).await,
        Err(ApiError::StateUnknown {
            feature: "low latency"
        })
    );
    sleep(Duration::from_millis(5000)).await;
    let s = e.state.borrow().clone();
    assert!(matches!(s.link, LinkState::Connected { .. }));
    for part in &s.battery {
        assert_eq!(part.reading, Reading::Error(ReadError::NoReply));
    }
    let h = s.huawei.unwrap();
    assert_eq!(h.noise_control, Reading::Error(ReadError::NoReply));
    for ear in &h.in_ear {
        assert_eq!(ear.reading, Reading::Error(ReadError::NotReported));
    }
    e.check();
}

// Nothing is awaited once the last question has its answer; which earbud is worn is never asked for.
#[tokio::test(start_paused = true)]
async fn the_first_read_is_over_with_the_last_answer() {
    let mut lines = fb5();
    let (_, last) = lines.pop().unwrap();
    lines.push((1000, last));
    let e = connect(FB5, &lines).await;
    assert!(e.state.borrow().awaiting_first_read);
    e.sleep_until_ms(1100).await;
    assert!(!e.state.borrow().awaiting_first_read);
    for ear in &e.readings().in_ear {
        assert_eq!(ear.reading, Reading::Error(ReadError::NotReported));
    }
    e.check();
}

// The settings are asked for after the model number, with 5 s of their own, also when it came after
// the first wait was given up.
#[tokio::test(start_paused = true)]
async fn the_settings_are_awaited_after_a_late_model_number() {
    let e = connect(
        FB5,
        &[
            (0, ASK_INFO),
            (0, ASK_BATTERY),
            (6000, INFO_FB5),
            (6000, ASK_NOISE),
            (6000, ASK_WEAR),
            (6000, ASK_LATENCY),
            (6000, ASK_EQ),
            (8000, WEAR_ON),
        ],
    )
    .await;
    assert!(e.state.borrow().awaiting_first_read);
    e.sleep_until_ms(5500).await;
    assert!(!e.state.borrow().awaiting_first_read);
    assert_eq!(
        e.readings().noise_control,
        Reading::Error(ReadError::NoReply)
    );
    e.sleep_until_ms(9000).await;
    assert!(e.state.borrow().awaiting_first_read);
    assert_eq!(confirmed(&e.readings().wear_detection), Some(true));
    assert_eq!(
        e.readings().noise_control,
        Reading::Error(ReadError::NotReadYet)
    );
    e.sleep_until_ms(11_500).await;
    assert!(!e.state.borrow().awaiting_first_read);
    assert_eq!(
        e.readings().noise_control,
        Reading::Error(ReadError::NoReply)
    );
    e.check();
}

#[tokio::test(start_paused = true)]
async fn a_report_of_the_mode_confirms_it_and_opens_the_level() {
    let mut lines = fb5();
    lines.extend([
        (1000, TO_NC),
        (1050, NC_DYNAMIC),
        (2000, TO_COZY),
        (2050, NOISE_ACK),
        (2050, ASK_NOISE),
        (2100, NC_COZY),
    ]);
    let e = connect(FB5, &lines).await;
    assert_eq!(
        e.set(HuaweiSetting::CancellingLevel(CancellingLevel::Cozy))
            .await,
        Err(ApiError::Refused {
            reason: ONLY_CANCELLING
        })
    );
    e.sleep_until_ms(1000).await;
    let on = HuaweiSetting::NoiseControl(NoiseMode::NoiseCancelling);
    assert_eq!(e.set(on).await, CONFIRMED);
    assert_eq!(
        confirmed(&e.readings().cancelling_level),
        Some(CancellingLevel::Dynamic)
    );
    // Reported already: nothing is sent.
    assert_eq!(e.set(on).await, CONFIRMED);
    e.sleep_until_ms(2000).await;
    let cozy = HuaweiSetting::CancellingLevel(CancellingLevel::Cozy);
    assert_eq!(e.set(cozy).await, CONFIRMED);
    assert_eq!(
        confirmed(&e.readings().cancelling_level),
        Some(CancellingLevel::Cozy)
    );
    e.check();
}

// The result 100000 came for a change the earbuds never made (MFBuds e5aaee3 docs/protocol.md:47),
// so it confirms nothing: the value read back does.
#[tokio::test(start_paused = true)]
async fn the_result_of_a_change_is_no_confirmation() {
    let kept = WriteState::NotConfirmed {
        requested: false,
        last_confirmed: true,
    };
    for (value, outcome, shown) in [
        (WEAR_OFF, CONFIRMED, WriteState::Confirmed(false)),
        (WEAR_ON, NOT_CONFIRMED, kept),
    ] {
        let mut lines = fb5();
        lines.extend([
            (1000, TO_WEAR_OFF),
            (1050, WEAR_RESULT),
            (1050, ASK_WEAR),
            (1100, value),
        ]);
        let e = connect(FB5, &lines).await;
        e.sleep_until_ms(1000).await;
        assert_eq!(e.set(HuaweiSetting::WearDetection(false)).await, outcome);
        assert!(
            matches!(&e.readings().wear_detection, Reading::Value { value, .. } if *value == shown)
        );
        e.check();
    }
}

#[tokio::test(start_paused = true)]
async fn a_change_nothing_answers_runs_out() {
    let mut lines = fb5();
    lines.push((1000, TO_WEAR_OFF));
    let e = connect(FB5, &lines).await;
    e.sleep_until_ms(1000).await;
    assert_eq!(
        e.set(HuaweiSetting::WearDetection(false)).await,
        NOT_CONFIRMED
    );
    assert_eq!(confirmed(&e.readings().wear_detection), None);
    e.check();
}

// The model has no awareness, no ultra level and no film preset; nothing is sent.
#[tokio::test(start_paused = true)]
async fn values_the_model_does_not_take_are_refused() {
    let mut lines = fb5();
    lines[8] = (120, NC_COZY);
    let e = connect(FB5, &lines).await;
    for (setting, what) in [
        (
            HuaweiSetting::NoiseControl(NoiseMode::Awareness),
            "noise control mode",
        ),
        (
            HuaweiSetting::CancellingLevel(CancellingLevel::Ultra),
            "noise cancelling level",
        ),
        (
            HuaweiSetting::Equalizer(EqPreset::Movie),
            "equalizer preset",
        ),
    ] {
        assert_eq!(e.set(setting).await, Err(ApiError::InvalidValue { what }));
    }
    e.check();
}

#[tokio::test(start_paused = true)]
async fn honor_earbuds_are_told_the_level_they_reported() {
    let number = info("BTV-ME10-00USFY");
    let lines = [
        (0, ASK_INFO),
        (0, ASK_BATTERY),
        (100, number.as_str()),
        (100, ASK_NOISE),
        (100, ASK_WEAR),
        (110, NC_COZY),
        (120, WEAR_ON),
        // awareness at the level last reported, 1
        (1000, "out 5a 00 07 00 2b 04 01 02 02 01 a4 6e"),
        (1050, "in 5a 00 07 00 2b 2a 01 02 01 02 06 42"),
    ];
    let e = connect(X5S, &lines).await;
    assert!(matches!(
        e.readings().cancelling_level,
        Reading::Unsupported { .. }
    ));
    assert!(matches!(
        e.set(HuaweiSetting::WearDetection(false)).await,
        Err(ApiError::Refused { .. })
    ));
    assert!(matches!(
        e.set(HuaweiSetting::LowLatency(true)).await,
        Err(ApiError::Refused { .. })
    ));
    e.sleep_until_ms(1000).await;
    let awareness = HuaweiSetting::NoiseControl(NoiseMode::Awareness);
    assert_eq!(e.set(awareness).await, CONFIRMED);
    e.check();
}

/// The Honor models whose noise control is offered once the earbuds name the model number of the
/// maker's app.
const HONOR_NOISE: [(&str, &str); 6] = [
    ("HONOR Earbuds 2 SE", "BTV-ME10-00L003"),
    ("HONOR Earbuds 2 Lite", "BTV-ME10-00L003"),
    ("HONOR Earbuds S2", "BTV-ME10-00XBSG"),
    ("HONOR Earbuds 4", "BTV-ME10-00JK29"),
    ("HONOR Earbuds X9", "BTV-ME10-00JJBK"),
    ("HONOR Earbuds X10 Pro", "BTV-ME10-00T19C"),
];

/// What an Honor model says about noise control, and the change it is sent: the level byte and the mode as it reports them.
fn honor_says(level: u8, mode: u8) -> String {
    made("in", 0x2B2A, &[(1, &[level, mode])])
}

/// The mode's byte in these frames.
fn mode_byte(mode: NoiseMode) -> u8 {
    match mode {
        NoiseMode::Off => 0,
        NoiseMode::NoiseCancelling => 1,
        NoiseMode::Awareness => 2,
    }
}

fn honor_change(mode: u8, second: u8) -> String {
    made("out", 0x2B04, &[(1, &[mode, second])])
}

/// Connects an Honor model that says `said`, then asks for each of `wanted`, sending the change and hearing the answer after it.
async fn honor_changes(
    name: &str,
    number: &str,
    said: (u8, u8),
    wanted: &[(NoiseMode, u8, (u8, u8))],
) {
    let number = info(number);
    let mut lines = vec![
        (0, ASK_INFO.to_owned()),
        (0, ASK_BATTERY.to_owned()),
        (100, number),
        (100, ASK_NOISE.to_owned()),
        (110, BATTERY.to_owned()),
        (120, honor_says(said.0, said.1)),
    ];
    for ((mode, second, then), at) in wanted.iter().zip((1000_u32..).step_by(1000)) {
        lines.push((at, honor_change(mode_byte(*mode), *second)));
        lines.push((at.wrapping_add(50), honor_says(then.0, then.1)));
    }
    lines.push((19_000, last_word()));
    let lines: Vec<(u32, &str)> = lines.iter().map(|(at, l)| (*at, l.as_str())).collect();
    let e = connect(name, &lines).await;
    for ((mode, _, _), at) in wanted.iter().zip((1000_u64..).step_by(1000)) {
        e.sleep_until_ms(at).await;
        let setting = HuaweiSetting::NoiseControl(*mode);
        assert_eq!(e.set(setting).await, CONFIRMED, "{name} {mode:?}");
    }
    played_out(&e).await;
}

// provenance: derived-doc: OpenFreebuds 414ce1a (`openfreebuds/driver/huawei/handler/anc.py`, tried on an Earbuds S2,
// V20.0.0.117); HONOR Earbuds X10 Pro's handler there (V20.0.0.144). Made in those layouts.
#[tokio::test(start_paused = true)]
async fn honor_models_are_sent_the_form_that_was_tried_on_them() {
    use NoiseMode::{Awareness, NoiseCancelling, Off};
    // Off as `00 00`, and the other modes with `FF`: the level stays the earbuds' own.
    for (name, number) in [("HONOR Earbuds S2", "BTV-ME10-00XBSG")] {
        honor_changes(
            name,
            number,
            (0, 0),
            &[
                (NoiseCancelling, 0xFF, (2, 1)),
                (Awareness, 0xFF, (0, 2)),
                (Off, 0, (0, 0)),
            ],
        )
        .await;
    }
    // The X10 Pro is told a strength: the one last heard with noise cancelling, or "dynamic" where none was.
    let (name, number) = ("HONOR Earbuds X10 Pro", "BTV-ME10-00T19C");
    honor_changes(name, number, (0, 0), &[(NoiseCancelling, 3, (3, 1))]).await;
    honor_changes(
        name,
        number,
        (1, 1),
        &[
            (Off, 0, (0, 0)),
            (NoiseCancelling, 1, (1, 1)),
            (Awareness, 0xFF, (0, 2)),
        ],
    )
    .await;
}

/// The models that are sent the strength in use with every mode, as Honor's app does (PairFree 67877f47
/// `docs/honor/PROTOCOL.md` L33).
const IN_USE: [(&str, &str); 4] = [
    ("HONOR Earbuds 2 SE", "BTV-ME10-00L003"),
    ("HONOR Earbuds 2 Lite", "BTV-ME10-00L003"),
    ("HONOR Earbuds 4", "BTV-ME10-00JK29"),
    ("HONOR Earbuds X9", "BTV-ME10-00JJBK"),
];

// An off report says strength 0 (PairFree issue 513), so the strength is only what noise cancelling itself reported.
#[tokio::test(start_paused = true)]
async fn the_strength_of_noise_cancelling_survives_the_other_modes() {
    use NoiseMode::{NoiseCancelling, Off};
    for (name, number) in IN_USE {
        honor_changes(
            name,
            number,
            (2, 1),
            &[(Off, 2, (0, 0)), (NoiseCancelling, 2, (2, 1))],
        )
        .await;
    }
}

#[tokio::test(start_paused = true)]
async fn a_strength_that_was_never_heard_is_not_made_up() {
    for (name, number) in IN_USE {
        let (number, off) = (info(number), honor_says(0, 0));
        let lines = [
            (0, ASK_INFO),
            (0, ASK_BATTERY),
            (100, number.as_str()),
            (100, ASK_NOISE),
            (110, BATTERY),
            (120, off.as_str()),
        ];
        let e = connect(name, &lines).await;
        e.sleep_until_ms(1000).await;
        for mode in [NoiseMode::NoiseCancelling, NoiseMode::Awareness] {
            assert_eq!(
                e.set(HuaweiSetting::NoiseControl(mode)).await,
                Err(ApiError::Refused {
                    reason: STRENGTH_UNKNOWN
                }),
                "{name} {mode:?}"
            );
        }
        e.check();
    }
}

// `2B 03` with tag 1: the mode was changed on the earbuds (PairFree docs/huawei/PROTOCOL.md L149).
#[tokio::test(start_paused = true)]
async fn a_mode_changed_on_the_earbuds_is_asked_for_again() {
    let (number, off) = (info("BTV-ME10-00L003"), honor_says(0, 0));
    let changed = made("in", 0x2B03, &[(1, &[1])]);
    let on = honor_says(2, 1);
    let lines = [
        (0, ASK_INFO),
        (0, ASK_BATTERY),
        (100, number.as_str()),
        (100, ASK_NOISE),
        (110, BATTERY),
        (120, off.as_str()),
        (1000, changed.as_str()),
        (1000, ASK_NOISE),
        (1050, on.as_str()),
    ];
    let e = connect("HONOR Earbuds 2 SE", &lines).await;
    e.sleep_until_ms(1020).await;
    assert_eq!(confirmed(&e.readings().noise_control), None);
    e.sleep_until_ms(1100).await;
    assert_eq!(
        confirmed(&e.readings().noise_control),
        Some(NoiseMode::NoiseCancelling)
    );
    e.check();
}

/// A battery report that says 42 %. It is delivered only once every line before it was played, what we send included.
fn last_word() -> String {
    made(
        "in",
        0x0127,
        &[(1, &[42]), (2, &[42, 42, 42]), (3, &[0, 0, 0])],
    )
}

/// The whole recording was played.
async fn played_out(e: &Device) {
    e.sleep_until_ms(20_000).await;
    let state = e.state.borrow().clone();
    let said =
        |b: &dc_core::PartReading<Battery>| b.reading.value().map(|b| b.percent.get()) == Some(42);
    assert!(state.battery.iter().any(said), "{:?}", state.battery);
    e.check();
}

// The oldest models are asked before a request is called done: their earbuds change the mode on their own.
#[tokio::test(start_paused = true)]
async fn the_oldest_models_are_asked_before_a_mode_is_called_done() {
    let [old, _] = ways();
    let number = info(old.number);
    let head = [
        (0, ASK_INFO),
        (0, ASK_BATTERY),
        (100, number.as_str()),
        (100, old.ask.as_str()),
        (110, BATTERY),
        (120, old.off.as_str()),
        (1000, old.ask.as_str()),
    ];
    let off = HuaweiSetting::NoiseControl(NoiseMode::Off);
    // Still off: nothing is sent.
    let end = last_word();
    let lines = [head.as_slice(), &[(1010, old.off.as_str()), (1060, &end)]].concat();
    let e = connect(old.name, &lines).await;
    e.sleep_until_ms(1000).await;
    assert_eq!(e.set(off).await, CONFIRMED);
    played_out(&e).await;
    // Changed on the earbuds meanwhile: the change is sent.
    let to_off = made("out", 0x2B04, &[(1, &[0])]);
    let after = [
        (1010, old.on.as_str()),
        (1020, to_off.as_str()),
        (1030, NOISE_ACK),
        (1030, old.ask.as_str()),
        (1040, old.off.as_str()),
        (1060, end.as_str()),
    ];
    let lines = [head.as_slice(), &after].concat();
    let e = connect(old.name, &lines).await;
    e.sleep_until_ms(1000).await;
    assert_eq!(e.set(off).await, CONFIRMED);
    played_out(&e).await;
}

// The FreeLace Pro is asked the newer way first, and is written to in the form it answers in.
#[tokio::test(start_paused = true)]
async fn the_freelace_pro_are_written_to_as_they_answer() {
    let (number, end) = (info("BTFT0003-000117"), last_word());
    let old_ask = "out 5a 00 05 00 2b 05 01 00 e8 89";
    let cancel = HuaweiSetting::NoiseControl(NoiseMode::NoiseCancelling);
    let head = [
        (0, ASK_INFO),
        (0, ASK_BATTERY),
        (100, number.as_str()),
        (100, ASK_NOISE),
        (100, old_ask),
        (110, BATTERY),
    ];
    // The newer answer: two bytes, and `FF` for the level.
    let (off, on) = (honor_says(0, 0), honor_says(0, 1));
    let two = made("out", 0x2B04, &[(1, &[1, 0xFF])]);
    let after = [
        (120, off.as_str()),
        (1000, two.as_str()),
        (1010, NOISE_ACK),
        (1010, ASK_NOISE),
        (1020, on.as_str()),
        (1060, end.as_str()),
    ];
    let lines = [head.as_slice(), &after].concat();
    let e = connect("HUAWEI FreeLace Pro", &lines).await;
    e.sleep_until_ms(1000).await;
    assert_eq!(e.set(cancel).await, CONFIRMED);
    played_out(&e).await;
    // Only the oldest answer: one byte.
    let off = "in 5a 00 06 00 2b 05 01 01 00 1e 95";
    let on = "in 5a 00 06 00 2b 05 01 01 01 0e b4";
    let after = [
        (120, off),
        (1000, "out 5a 00 06 00 2b 04 01 01 01 78 00"),
        (1010, NOISE_ACK),
        (1010, old_ask),
        (1020, on),
        (1060, end.as_str()),
    ];
    let lines = [head.as_slice(), &after].concat();
    let e = connect("HUAWEI FreeLace Pro", &lines).await;
    e.sleep_until_ms(1000).await;
    assert_eq!(e.set(cancel).await, CONFIRMED);
    played_out(&e).await;
}

#[tokio::test(start_paused = true)]
async fn honor_earbuds_with_another_model_number_are_not_changed() {
    for (name, _) in HONOR_NOISE {
        // Another product's id, the id without its leading zeros, and the Earbuds 3 Pro's code.
        for number in ["BTV-ME10-00USFY", "BTV-ME10-L003", "IRO-T10"] {
            let number = info(number);
            let lines = [
                (0, ASK_INFO),
                (0, ASK_BATTERY),
                (100, number.as_str()),
                (110, BATTERY),
            ];
            let e = connect(name, &lines).await;
            let off = HuaweiSetting::NoiseControl(NoiseMode::Off);
            assert_eq!(
                e.set(off).await,
                Err(ApiError::Refused {
                    reason: OTHER_MODEL
                }),
                "{name}"
            );
            e.check();
        }
    }
}

#[test]
fn a_model_known_by_name_only_says_so_everywhere() {
    let model = model_by_name("HUAWEI FreeLace").unwrap();
    let id = DeviceId::from_bytes([7; 16]);
    let mut s = DeviceSnapshot::not_connected(id, None, Some(model.name), None);
    huawei_unreadable(&mut s, model, &ReadError::NotConnected);
    let why = NAME_ONLY.to_owned();
    assert_eq!(
        s.firmware,
        Reading::Unsupported {
            reason: why.clone()
        }
    );
    assert_eq!(
        s.huawei.unwrap().noise_control,
        Reading::Unsupported { reason: why }
    );
}

/// A frame with these fields: (tag, value), in the layout and with the check of the captured ones.
fn made(direction: &str, command: u16, fields: &[(u8, &[u8])]) -> String {
    let mut body = vec![0];
    body.extend(command.to_be_bytes());
    for (tag, value) in fields {
        body.extend([*tag, u8::try_from(value.len()).unwrap()]);
        body.extend(*value);
    }
    let mut raw = vec![0x5a];
    raw.extend(u16::try_from(body.len()).unwrap().to_be_bytes());
    raw.extend(body);
    let sum = crc(&raw).to_be_bytes();
    raw.extend(sum);
    let mut line = direction.to_owned();
    for byte in raw {
        write!(line, " {byte:02x}").unwrap();
    }
    line
}

// provenance: the change frames are captured ones of the same requests on other models (HuaweiPods
// bb3ffac HuaweiAncPacketsTest.kt); that this model takes them is dc_protocol::huawei::evidence. The
// answers are made here in the captured layout.
#[tokio::test(start_paused = true)]
async fn a_freelace_pro_2_takes_the_mode_the_level_and_low_latency() {
    let number = info("BTFT0020-00014D");
    let one_battery = made("in", 0x0108, &[(1, &[77]), (3, &[0])]);
    let latency_on = made("in", 0x2B6C, &[(2, &[1])]);
    let nc_ultra = made("in", 0x2B2A, &[(1, &[2, 1])]);
    let aware = made("in", 0x2B2A, &[(1, &[2, 2])]);
    let lines = [
        (0, ASK_INFO),
        (0, ASK_BATTERY),
        (100, number.as_str()),
        (100, ASK_NOISE),
        (100, ASK_LATENCY),
        (110, one_battery.as_str()),
        (120, NC_DYNAMIC),
        (130, LATENCY_OFF),
        (1000, "out 5a 00 07 00 2b 04 01 02 01 02 c1 5e"),
        (1050, nc_ultra.as_str()),
        (2000, "out 5a 00 07 00 2b 04 01 02 02 ff aa bf"),
        (2050, aware.as_str()),
        (3000, "out 5a 00 06 00 2b 6c 01 01 01 a4 11"),
        (3050, latency_on.as_str()),
    ];
    let e = connect("HUAWEI FreeLace Pro 2", &lines).await;
    let levels: Vec<Option<u8>> = e
        .state
        .borrow()
        .battery
        .iter()
        .map(|b| b.reading.value().map(|b| b.percent.get()))
        .collect();
    assert_eq!(levels, [Some(77)]);
    for (at, setting) in [
        (1000, HuaweiSetting::CancellingLevel(CancellingLevel::Ultra)),
        (2000, HuaweiSetting::NoiseControl(NoiseMode::Awareness)),
        (3000, HuaweiSetting::LowLatency(true)),
    ] {
        e.sleep_until_ms(at).await;
        assert_eq!(e.set(setting).await, CONFIRMED, "{setting:?}");
    }
    assert!(matches!(
        e.set(HuaweiSetting::Equalizer(EqPreset::Bass)).await,
        Err(ApiError::Refused { .. })
    ));
    e.check();
}

// provenance: observed by others: the first reply is the captured one of a FreeArc whose own curve
// (100) is in use, its change to a preset the captured frame (HuaweiPods bb3ffac
// HuaweiEqualizerCodecFreeArcTest.kt:27-31 and 67-69). The other replies are made here.
#[tokio::test(start_paused = true)]
async fn a_freearc_changes_its_preset_unless_a_curve_of_its_own_is_in_use() {
    const OWN_CURVE: &str = "in 5a 00 62 00 2b 4a 01 01 01 02 01 64 03 05 01 0a 02 03 09 04 01 01 05 \
        01 0a 06 0a 00 00 00 00 00 00 00 00 00 00 07 18 e6 88 91 e7 9a 84 e9 9f b3 e6 95 88 20 31 00 \
        00 00 00 00 00 00 00 00 00 08 24 64 0a 00 00 00 00 00 00 00 00 00 00 e6 88 91 e7 9a 84 e9 9f \
        b3 e6 95 88 20 31 00 00 00 00 00 00 00 00 00 00 18 85";
    const TO_SPORT: &str = "out 5a 00 06 00 2b 49 01 01 0a 9e 71";
    let number = info("BTFT0021-00015D");
    let start = |state| {
        [
            (0, ASK_INFO),
            (0, ASK_BATTERY),
            (100, number.as_str()),
            (100, ASK_LATENCY),
            (100, ASK_EQ),
            (110, BATTERY),
            (115, LATENCY_OFF),
            (120, state),
        ]
    };
    let e = connect("HUAWEI FreeArc", &start(OWN_CURVE)).await;
    let sport = HuaweiSetting::Equalizer(EqPreset::Sport);
    assert_eq!(
        confirmed(&e.readings().eq_preset),
        Some(EqPreset::Unknown(100))
    );
    assert!(matches!(e.set(sport).await, Err(ApiError::Refused { .. })));
    e.check();

    let offered: &[u8] = &[1, 10, 2, 3, 9];
    let bass = made("in", 0x2B4A, &[(1, &[1]), (2, &[2]), (3, offered)]);
    let now_sport = made("in", 0x2B4A, &[(1, &[1]), (2, &[10]), (3, offered)]);
    let mut lines = start(&bass).to_vec();
    lines.extend([(1000, TO_SPORT), (1050, now_sport.as_str())]);
    let e = connect("HUAWEI FreeArc", &lines).await;
    e.sleep_until_ms(1000).await;
    assert_eq!(e.set(sport).await, CONFIRMED);
    e.check();
}

// provenance: derived-doc: what a FreeBuds Neo takes is `dc_protocol::huawei::evidence` (Huawei's own
// app). The frames are the captured ones of the same requests; the replies are made here.
#[tokio::test(start_paused = true)]
async fn earbuds_take_only_the_presets_they_list() {
    let number = info("BTFT0030-000175");
    let start = |state| {
        vec![
            (0, ASK_INFO),
            (0, ASK_BATTERY),
            (100, number.as_str()),
            (100, ASK_NOISE),
            (100, ASK_WEAR),
            (100, ASK_LATENCY),
            (100, ASK_EQ),
            (110, BATTERY),
            (120, NOISE_OFF),
            (130, WEAR_ON),
            (140, LATENCY_OFF),
            (150, state),
        ]
    };
    let listed = made("in", 0x2B4A, &[(1, &[1]), (2, &[5]), (3, &[5, 2, 25])]);
    let bass = made("in", 0x2B4A, &[(1, &[1]), (2, &[2]), (3, &[5, 2, 25])]);
    let mut lines = start(&listed);
    lines.extend([
        (1000, "out 5a 00 06 00 2b 49 01 01 02 1f 79"),
        (1050, bass.as_str()),
    ]);
    let e = connect("HUAWEI FreeBuds Neo", &lines).await;
    let set = |preset| e.set(HuaweiSetting::Equalizer(preset));
    assert_eq!(
        set(EqPreset::Voice).await,
        Err(ApiError::Refused {
            reason: NOT_OFFERED
        })
    );
    e.sleep_until_ms(1000).await;
    assert_eq!(set(EqPreset::Bass).await, CONFIRMED);
    e.check();

    // No list: nothing is sent.
    let unlisted = made("in", 0x2B4A, &[(1, &[1]), (2, &[5])]);
    let e = connect("HUAWEI FreeBuds Neo", &start(&unlisted)).await;
    assert!(matches!(
        e.set(HuaweiSetting::Equalizer(EqPreset::Bass)).await,
        Err(ApiError::Refused { .. })
    ));
    e.check();
}

/// Connecting to HONOR Earbuds 3 Pro that say `noise` about noise control.
fn earbuds_3_pro<'a>(code: &'a str, noise: &'a str, more: &'a [String; 2]) -> Vec<(u32, &'a str)> {
    vec![
        (0, ASK_INFO),
        (0, ASK_BATTERY),
        (100, code),
        (100, ASK_NOISE),
        (100, ASK_WEAR),
        (100, "out 5a 00 05 00 2b 68 01 00 31 b3"),
        (100, more[0].as_str()),
        (100, "out 5a 00 07 00 01 20 01 00 02 00 e8 97"),
        (100, "out 5a 00 07 00 2b 17 01 00 02 00 30 a7"),
        (100, "out 5a 00 07 00 2b 19 01 00 02 00 ff 0f"),
        (
            110,
            "in 5a 00 10 00 01 08 01 01 4b 02 03 4b 4d 42 03 03 00 00 00 3e 20",
        ),
        (120, noise),
        (130, WEAR_ON),
        (140, "in 5a 00 06 00 2b 68 01 01 00 7e c1"),
        (150, more[1].as_str()),
        (160, TAPS),
        (
            170,
            "in 5a 00 16 00 2b 17 01 01 ff 02 01 ff 03 0b 00 01 02 03 04 05 06 07 08 09 0a fc c8",
        ),
        (
            180,
            "in 5a 00 15 00 2b 19 01 01 02 02 01 02 03 0a 01 02 03 04 05 06 07 08 09 0a 7d 45",
        ),
    ]
}

const E3P: &str = "HONOR Earbuds 3 Pro";
/// Play or pause on both; play or pause, next, previous, the assistant and nothing offered.
const TAPS: &str = "in 5a 00 10 00 01 20 01 01 01 02 01 01 03 05 01 02 07 00 ff 4b c5";

/// The question for the time of AI awareness and its answer, 10 seconds.
fn time() -> [String; 2] {
    [
        made("out", 0x2B63, &[(1, &[])]),
        made("in", 0x2B63, &[(1, &[10])]),
    ]
}

// provenance: observed by others: OpenFreebuds d362277 test_honor_3_pro.py, recorded between Honor's app
// and a real pair (firmware 6.0.0.178). Made here in that layout: the info reply (which field has the
// code is not published), the frames of the time, the replies after a change of the tap and the modes.
#[tokio::test(start_paused = true)]
async fn the_earbuds_3_pro_take_what_their_app_changes() {
    let code = made("in", 0x0107, &[(7, b"6.0.0.178"), (15, b"IRO-T10")]);
    let more = time();
    let next = made(
        "in",
        0x0120,
        &[(1, &[1]), (2, &[2]), (3, &[1, 2, 7, 0, 255])],
    );
    let modes = made("in", 0x2B19, &[(1, &[3]), (2, &[3])]);
    let to_30 = made("out", 0x2B64, &[(1, &[30])]);
    let is_30 = made("in", 0x2B67, &[(1, &[30])]);
    let mut lines = earbuds_3_pro(&code, "in 5a 00 07 00 2b 2a 01 02 02 01 63 72", &more);
    lines.extend([
        // Off keeps the level, ultra, though the earbuds then report 0.
        (1000, "out 5a 00 07 00 2b 04 01 02 00 02 f2 6f"),
        (1050, NOISE_OFF),
        (2000, "out 5a 00 07 00 2b 04 01 02 01 02 c1 5e"),
        (2050, "in 5a 00 07 00 2b 2a 01 02 02 01 63 72"),
        (3000, "out 5a 00 07 00 2b 04 01 02 01 03 d1 7f"),
        (3050, "in 5a 00 07 00 2b 2a 01 02 03 01 50 43"),
        (4000, "out 5a 00 06 00 2b 69 01 01 01 18 54"),
        (4050, "in 5a 00 06 00 2b 6a 01 01 01 83 88"),
        (5000, to_30.as_str()),
        (5050, is_30.as_str()),
        (6000, "out 5a 00 06 00 01 1f 02 01 02 5a 91"),
        (6050, "in 5a 00 06 00 01 1f 03 01 02 6d a1"),
        (6050, "out 5a 00 07 00 01 20 01 00 02 00 e8 97"),
        (6100, next.as_str()),
        (7000, "out 5a 00 09 00 2b 16 01 01 0a 02 01 ff 2d 3e"),
        (7050, "in 5a 00 06 00 2b 16 03 01 00 f0 8e"),
        (7050, "out 5a 00 07 00 2b 17 01 00 02 00 30 a7"),
        (
            7100,
            "in 5a 00 16 00 2b 17 01 01 0a 02 01 0a 03 0b 00 01 02 03 04 05 06 07 08 09 0a a4 90",
        ),
        (8000, "out 5a 00 09 00 2b 18 01 01 03 02 01 03 c2 52"),
        (8050, "in 5a 00 06 00 2b 18 03 01 00 52 d4"),
        (8050, "out 5a 00 07 00 2b 19 01 00 02 00 ff 0f"),
        (8100, modes.as_str()),
    ]);
    let e = connect(E3P, &lines).await;
    let h = e.readings();
    assert_eq!(confirmed(&h.cancelling_level), Some(CancellingLevel::Ultra));
    assert_eq!(confirmed(&h.honor.ai_awareness), Some(false));
    assert_eq!(
        confirmed(&h.honor.awareness_time),
        Some(AwarenessTime::Seconds10)
    );
    assert_eq!(
        confirmed(&h.honor.double_tap_right),
        Some(TapAction::PlayPause)
    );
    assert_eq!(confirmed(&h.honor.hold), Some(HoldAction::Nothing));
    assert_eq!(confirmed(&h.honor.hold_modes), Some(HoldModes::All));
    assert!(!e.state.borrow().awaiting_first_read);
    for (at, setting) in [
        (1000, HuaweiSetting::NoiseControl(NoiseMode::Off)),
        (
            2000,
            HuaweiSetting::NoiseControl(NoiseMode::NoiseCancelling),
        ),
        (
            3000,
            HuaweiSetting::CancellingLevel(CancellingLevel::Intelligent),
        ),
        (4000, HuaweiSetting::AiAwareness(true)),
        (5000, HuaweiSetting::AwarenessTime(AwarenessTime::Seconds30)),
        (6000, HuaweiSetting::DoubleTap(Side::Right, TapAction::Next)),
        (7000, HuaweiSetting::Hold(HoldAction::NoiseControl)),
        (
            8000,
            HuaweiSetting::HoldModes(HoldModes::CancellingAwareness),
        ),
    ] {
        e.sleep_until_ms(at).await;
        assert_eq!(e.set(setting).await, CONFIRMED, "{setting:?}");
    }
    // The other earbud keeps its tap.
    assert_eq!(
        confirmed(&e.readings().honor.double_tap_left),
        Some(TapAction::PlayPause)
    );
    e.check();
}

// provenance: observed by others: OpenFreebuds d362277 test_honor_3_pro.py:85-91: with the level not
// known, their app's frame has 3, intelligent.
#[tokio::test(start_paused = true)]
async fn a_level_the_earbuds_have_not_said_is_said_to_be_unknown() {
    let code = info("IRO-T10-00L001");
    let more = time();
    let mut lines = earbuds_3_pro(&code, NOISE_OFF, &more);
    lines.extend([
        (1000, "out 5a 00 07 00 2b 04 01 02 01 03 d1 7f"),
        (1050, "in 5a 00 07 00 2b 2a 01 02 03 01 50 43"),
        (1100, NOISE_OFF),
    ]);
    let e = connect(E3P, &lines).await;
    let why = |reason: &str| Reading::Unsupported {
        reason: reason.to_owned(),
    };
    assert_eq!(e.readings().cancelling_level, why(NOT_SAID));
    e.sleep_until_ms(1000).await;
    let on = HuaweiSetting::NoiseControl(NoiseMode::NoiseCancelling);
    assert_eq!(e.set(on).await, CONFIRMED);
    e.sleep_until_ms(1200).await;
    assert_eq!(e.readings().cancelling_level, why(ONLY_CANCELLING));
    e.check();
}

// The name can be anybody's: other earbuds are asked for nothing more and take nothing.
#[tokio::test(start_paused = true)]
async fn another_model_code_leaves_the_earbuds_3_pro_settings_alone() {
    let other = made("in", 0x0107, &[(10, b"BTV-ME10-00USFY"), (17, b"BTV-ME10")]);
    let e = connect(
        E3P,
        &[
            (0, ASK_INFO),
            (0, ASK_BATTERY),
            (100, other.as_str()),
            // Not believed either.
            (110, TAPS),
        ],
    )
    .await;
    assert_eq!(
        e.readings().honor.double_tap_left,
        Reading::Unsupported {
            reason: OTHER_MODEL.to_owned()
        }
    );
    assert_eq!(
        e.set(HuaweiSetting::Hold(HoldAction::Nothing)).await,
        Err(ApiError::Refused {
            reason: OTHER_MODEL
        })
    );
    e.check();
}

// A value without a word here could not be put back, a tap the earbuds do not list is not sent, and
// two earbuds that disagree about press and hold are not one value.
#[tokio::test(start_paused = true)]
async fn what_could_not_be_put_back_is_not_replaced() {
    let code = made("in", 0x0107, &[(15, b"IRO-T10")]);
    let more = time();
    let taps = made("in", 0x0120, &[(1, &[1]), (2, &[1]), (3, &[1, 2])]);
    let hold = made("in", 0x2B17, &[(1, &[10]), (2, &[255])]);
    let modes = made("in", 0x2B19, &[(1, &[9]), (2, &[9])]);
    let mut lines = earbuds_3_pro(&code, NOISE_OFF, &more);
    lines[15].1 = &taps;
    lines[16].1 = &hold;
    lines[17].1 = &modes;
    let e = connect(E3P, &lines).await;
    assert!(matches!(
        e.readings().honor.hold,
        Reading::Error(ReadError::InvalidValue { .. })
    ));
    for (setting, refused) in [
        (
            HuaweiSetting::DoubleTap(Side::Left, TapAction::Assistant),
            true,
        ),
        (HuaweiSetting::HoldModes(HoldModes::All), true),
        (HuaweiSetting::Hold(HoldAction::Nothing), false),
    ] {
        let answer = e.set(setting).await;
        let as_refusal = matches!(answer, Err(ApiError::Refused { .. }));
        assert!(answer.is_err() && as_refusal == refused, "{answer:?}");
    }
    e.check();
}

// The link goes while a change waits: it is not confirmed, and nothing stays live.
#[tokio::test(start_paused = true)]
async fn a_lost_link_ends_a_change_of_the_earbuds_3_pro() {
    let code = made("in", 0x0107, &[(15, b"IRO-T10")]);
    let more = time();
    let mut lines = earbuds_3_pro(&code, NOISE_OFF, &more);
    lines.push((1000, "out 5a 00 06 00 2b 69 01 01 01 18 54"));
    let e = connect(E3P, &lines).await;
    e.sleep_until_ms(1000).await;
    let (tx, rx) = oneshot::channel();
    let setting = Setting::Huawei(HuaweiSetting::AiAwareness(true));
    e.commands
        .send(SessionCommand::Set(setting, tx))
        .await
        .unwrap();
    sleep(Duration::from_millis(100)).await;
    e.commands.send(SessionCommand::Close).await.unwrap();
    assert_eq!(rx.await.unwrap(), NOT_CONFIRMED);
    sleep(Duration::from_millis(10)).await;
    let honor = e.readings().honor;
    assert!(matches!(
        honor.ai_awareness,
        Reading::Value {
            value: WriteState::NotConfirmed { .. },
            freshness: Freshness::Stale { .. }
        }
    ));
    assert!(matches!(
        honor.hold,
        Reading::Value {
            freshness: Freshness::Stale { .. },
            ..
        }
    ));
    e.check();
}

// derived-doc: PairFree 67877f47 docs/huawei/PROTOCOL.md L118 and L197, the oldest form of noise control; values of ours, their
// CRCs computed.
#[tokio::test(start_paused = true)]
async fn the_freebuds_3_are_asked_and_changed_in_the_oldest_form() {
    let reply = info("BTFT0003-000027");
    let lines = [
        (0, ASK_INFO),
        (0, ASK_BATTERY),
        (100, reply.as_str()),
        (100, "out 5a 00 05 00 2b 05 01 00 e8 89"),
        (110, BATTERY),
        (120, "in 5a 00 06 00 2b 05 01 01 00 1e 95"),
        (1000, "out 5a 00 06 00 2b 04 01 01 01 78 00"),
        (1010, NOISE_ACK),
        (1010, "out 5a 00 05 00 2b 05 01 00 e8 89"),
        (1020, "in 5a 00 06 00 2b 05 01 01 01 0e b4"),
    ];
    let e = connect("HUAWEI FreeBuds 3", &lines).await;
    assert_eq!(confirmed(&e.readings().noise_control), Some(NoiseMode::Off));
    assert_eq!(
        e.set(HuaweiSetting::NoiseControl(NoiseMode::NoiseCancelling))
            .await,
        CONFIRMED
    );
    e.check();
}

// The ways a change of the noise control can go (rule H5), for the oldest form (FreeBuds 3) and for Honor. The frames are in
// the layouts of the tests above; the values and times are ours.

/// The oldest form or Honor's: the model, what it reports as its number, the noise question, off and noise cancelling as it
/// says them, and the change to noise cancelling.
struct Way {
    name: &'static str,
    number: &'static str,
    ask: String,
    off: String,
    on: String,
    change: String,
}

fn ways() -> [Way; 2] {
    [
        Way {
            name: "HUAWEI FreeBuds 3",
            number: "BTFT0003-000027",
            ask: "out 5a 00 05 00 2b 05 01 00 e8 89".to_owned(),
            off: "in 5a 00 06 00 2b 05 01 01 00 1e 95".to_owned(),
            on: "in 5a 00 06 00 2b 05 01 01 01 0e b4".to_owned(),
            change: "out 5a 00 06 00 2b 04 01 01 01 78 00".to_owned(),
        },
        Way {
            name: "HONOR Earbuds S2",
            number: "BTV-ME10-00XBSG",
            ask: ASK_NOISE.to_owned(),
            off: made("in", 0x2B2A, &[(1, &[2, 0])]),
            on: made("in", 0x2B2A, &[(1, &[2, 1])]),
            change: made("out", 0x2B04, &[(1, &[1, 0xFF])]),
        },
    ]
}

/// Connects `way`, reads off, asks for noise cancelling at 1 s, and takes what `after` says happens then.
async fn cancel_noise(way: &Way, after: &[(u32, &str)]) -> (Device, Outcome) {
    let number = info(way.number);
    let mut lines = vec![
        (0, ASK_INFO),
        (0, ASK_BATTERY),
        (100, number.as_str()),
        (100, way.ask.as_str()),
        (110, BATTERY),
        (120, way.off.as_str()),
        (1000, way.change.as_str()),
    ];
    lines.extend_from_slice(after);
    let e = connect(way.name, &lines).await;
    e.sleep_until_ms(1000).await;
    let outcome = e
        .set(HuaweiSetting::NoiseControl(NoiseMode::NoiseCancelling))
        .await;
    (e, outcome)
}

#[tokio::test(start_paused = true)]
async fn an_acknowledgement_alone_confirms_no_noise_control() {
    for way in ways() {
        let (e, outcome) = cancel_noise(&way, &[(1010, NOISE_ACK), (1010, &way.ask)]).await;
        assert_eq!(outcome, NOT_CONFIRMED, "{}", way.name);
        e.check();
    }
}

#[tokio::test(start_paused = true)]
async fn the_old_noise_mode_again_confirms_nothing() {
    for way in ways() {
        let after = [
            (1010, NOISE_ACK),
            (1010, way.ask.as_str()),
            (1020, way.off.as_str()),
        ];
        let (e, outcome) = cancel_noise(&way, &after).await;
        assert_eq!(outcome, NOT_CONFIRMED, "{}", way.name);
        e.check();
    }
}

#[tokio::test(start_paused = true)]
async fn an_old_answer_that_comes_late_does_not_end_the_wait_for_the_noise_mode() {
    for way in ways() {
        let after = [
            // Said on its own, before the change was made.
            (1005, way.off.as_str()),
            (1010, NOISE_ACK),
            (1010, way.ask.as_str()),
            (1500, way.on.as_str()),
        ];
        let (e, outcome) = cancel_noise(&way, &after).await;
        assert_eq!(outcome, CONFIRMED, "{}", way.name);
        e.check();
    }
}

#[tokio::test(start_paused = true)]
async fn a_noise_mode_the_earbuds_tell_on_their_own_confirms_the_change() {
    for way in ways() {
        let (e, outcome) = cancel_noise(&way, &[(1005, way.on.as_str())]).await;
        assert_eq!(outcome, CONFIRMED, "{}", way.name);
        e.check();
    }
}

// What noise cancelling last said is kept for the device: the next run can switch it on again while the earbuds say off.
#[tokio::test(start_paused = true)]
async fn the_strength_heard_is_kept_for_the_next_run_and_never_shown_as_now() {
    let dir = tempfile::tempdir().unwrap();
    let curves = Curves::default();
    curves.keep_in(dir.path());
    let number = info("BTV-ME10-00JK29");
    let (nc, off) = (honor_says(2, 1), honor_says(0, 0));
    let head = [
        (0, ASK_INFO),
        (0, ASK_BATTERY),
        (100, number.as_str()),
        (100, ASK_NOISE),
        (110, BATTERY),
    ];
    let first = [head.as_slice(), &[(120, nc.as_str())]].concat();
    let e = connect_keeping("HONOR Earbuds 4", &first, curves.clone()).await;
    e.sleep_until_ms(500).await;
    e.check();
    drop(e);
    let end = last_word();
    let change = honor_change(1, 2);
    let then = honor_says(2, 1);
    let second = [
        head.as_slice(),
        &[
            (120, off.as_str()),
            (1000, change.as_str()),
            (1050, then.as_str()),
            (1100, end.as_str()),
        ],
    ]
    .concat();
    let e = connect_keeping("HONOR Earbuds 4", &second, curves).await;
    e.sleep_until_ms(500).await;
    assert_eq!(confirmed(&e.readings().noise_control), Some(NoiseMode::Off));
    assert!(e.readings().cancelling_level.value().is_none());
    e.sleep_until_ms(1000).await;
    let cancel = HuaweiSetting::NoiseControl(NoiseMode::NoiseCancelling);
    assert_eq!(e.set(cancel).await, CONFIRMED);
    played_out(&e).await;
}

// A mode changed on the earbuds takes the strength with it: neither is shown as now until it is said again.
#[tokio::test(start_paused = true)]
async fn after_a_change_on_the_earbuds_nothing_stale_is_shown_as_live() {
    let changed = made("in", 0x2B03, &[(1, &[1])]);
    let mut lines = fb5();
    let noise = lines.iter().position(|(_, l)| *l == NOISE_OFF).unwrap();
    lines[noise] = (120, NC_COZY);
    lines.extend([(1000, changed.as_str()), (1000, ASK_NOISE)]);
    let e = connect(FB5, &lines).await;
    e.sleep_until_ms(900).await;
    assert_eq!(
        confirmed(&e.readings().cancelling_level),
        Some(CancellingLevel::Cozy)
    );
    e.sleep_until_ms(1100).await;
    let readings = e.readings();
    assert!(readings.noise_control.value().is_none());
    assert!(readings.cancelling_level.value().is_none());
    e.sleep_until_ms(20_000).await;
    let readings = e.readings();
    assert_eq!(readings.noise_control, Reading::Error(ReadError::NoReply));
    assert_eq!(
        readings.cancelling_level,
        Reading::Error(ReadError::NoReply)
    );
    e.check();
}
