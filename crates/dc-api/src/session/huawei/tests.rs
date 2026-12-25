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
use crate::session::COMMAND_CAPACITY;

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

/// Connects to earbuds of this name that say what `lines` replay.
async fn connect(name: &str, lines: &[(u32, &str)]) -> Device {
    let mut text = "# provenance: derived-doc\n".to_owned();
    for (at, frame) in lines {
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
    tokio::spawn(run_huawei(link, clock, model, state_tx, rx));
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
        self.state.borrow().huawei.clone().unwrap()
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
