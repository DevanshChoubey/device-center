//! Sennheiser session tests, replayed in lockstep: a request that is missing, repeated or not
//! expected closes the link and fails the test.
//!
//! derived-doc: skurtz97/momentum-anc docs/protocol.md L72-L80 (a real Momentum 4) gives the model
//! id, battery, change and acknowledgement frames verbatim, and the layouts the other Momentum 4
//! answers are built from; sandrolucy/Sennheiser-MOMENTUM-TW4-widget-gaia-protocol README.md
//! L241-L243 gives the subscription frames verbatim, and L121-L134 the battery and charging layouts
//! the Momentum True Wireless 4 answers are built from (its model id frame is ours). Both read
//! 2026-12-05. The times are ours.
//!
//! observed: the other settings' frames are captures of a real Momentum 4 (firmware 3.37.3) in
//! Ariazonaa/momentum-control tests/CapturedPackets at dee4ab1, read 2026-12-21:
//! 2026-09-18_fw3.37.3_stage4-state.json (the questions and answers; the count of paired devices is
//! ours), 2026-09-19_fw3.38.3_autopause.json (`1801`) and, for the changes, the files each test
//! names. The Momentum True Wireless 4 answers to them are built from the layouts of
//! gabors0/smartcontrol-linux docs/PROTOCOL.md L58-L82 at 786b396, a real one, read 2026-12-21.

use std::fmt::Write as _;
use std::sync::Arc;
use std::time::Duration;

use dc_core::{DeviceClass, DeviceId, Part, Timestamp, WriteState};
use dc_protocol::sennheiser::models::SENNHEISER_UUID;
use dc_transport::{BtAddr, LinkProfile, PairedDevice, RecordedTransport, Transport, parse};
use tokio::sync::oneshot;
use tokio::time::{advance, sleep};

use super::*;
use crate::sennheiser::{
    AntiWind, NoiseMode, Prompts, SennheiserSetting, SoundMode, TapSensitivity,
};
use crate::session::COMMAND_CAPACITY;
use crate::snapshot::SettingsSupport;
use crate::{Setting, WriteOutcome};

const ADDR: BtAddr = BtAddr([2, 0, 0, 0, 0, 1]);

const MODEL_ASK: &str = "out ff 03 00 00 04 95 12 06";
/// "M4AEBT PRIDE", as a real Momentum 4 sent it.
const MODEL_M4: &str = "in ff 03 00 0d 04 95 13 06 4d 34 41 45 42 54 20 50 52 49 44 45 00";
const MODEL_TW4: &str = "in ff 04 00 05 04 95 13 06 4d 54 57 34 00";
/// "HD450", an older model of another protocol.
const MODEL_HD450: &str = "in ff 03 00 06 04 95 13 06 48 44 34 35 30 00";
const SUB_BATTERY: &str = "out ff 03 00 01 04 95 00 07 03";
const SUB_NOISE: &str = "out ff 03 00 01 04 95 00 07 0d";
const SUBSCRIBED: &str = "in ff 04 00 00 04 95 01 07";
const BATTERY_ASK: &str = "out ff 03 00 00 04 95 06 03";
const BATTERY_90: &str = "in ff 03 00 01 04 95 07 03 5a";
const BATTERY_TW4: &str = "in ff 04 00 03 04 95 07 03 50 ff 3c";
const CHARGING_ASK: &str = "out ff 03 00 00 04 95 06 02";
const CHARGING_TW4: &str = "in ff 04 00 02 04 95 07 02 01 00";
const NOISE_ASK: &str = "out ff 03 00 00 04 95 1a 05";
const NOISE_ON: &str = "in ff 03 00 01 04 95 1b 05 01";
const NOISE_OFF: &str = "in ff 03 00 01 04 95 1b 05 00";
const NOISE_OFF_REPORT: &str = "in ff 04 00 01 04 95 1a 85 00";
const MODES_ASK: &str = "out ff 03 00 00 04 95 1a 01";
/// Anti-wind automatic, mode 2 off, adaptive on.
const MODES: &str = "in ff 03 00 06 04 95 1b 01 01 02 02 00 03 01";
const MODES_ADAPTIVE_OFF: &str = "in ff 03 00 06 04 95 1b 01 01 02 02 00 03 00";
const TO_NOISE_OFF: &str = "out ff 03 00 01 04 95 1a 04 00";
const NOISE_ACK: &str = "in ff 03 00 00 04 95 1b 04";
const NOISE_REFUSED: &str = "in ff 03 00 00 04 95 1b 84";
const TO_ADAPTIVE_OFF: &str = "out ff 03 00 02 04 95 1a 00 03 00";
const ADAPTIVE_ACK: &str = "in ff 03 00 00 04 95 1b 00";

const SUB_TRANSPARENCY: &str = "out ff 03 00 01 04 95 00 07 0c";
const SUB_EQ: &str = "out ff 03 00 01 04 95 00 07 08";
const DIAL_ASK: &str = "out ff 03 00 00 04 95 1a 03";
const DIAL_100: &str = "in ff 03 00 01 04 95 1b 03 64";
const TRANSPARENCY_ASK: &str = "out ff 03 00 00 04 95 18 05";
const TRANSPARENCY_ON: &str = "in ff 03 00 01 04 95 19 05 01";
const TRANSPARENCY_OFF_TW4: &str = "in ff 04 00 01 04 95 19 05 00";
const PAUSE_ASK: &str = "out ff 03 00 00 04 95 18 01";
const PAUSE_OFF: &str = "in ff 03 00 01 04 95 19 01 00";
const ON_HEAD_ASK: &str = "out ff 03 00 00 04 95 04 01";
const ON_HEAD_ON: &str = "in ff 03 00 01 04 95 05 01 01";
const SMART_PAUSE_ASK: &str = "out ff 03 00 00 04 95 08 0d";
const SMART_PAUSE_OFF: &str = "in ff 03 00 01 04 95 09 0d 00";
const AUTO_ANSWER_ASK: &str = "out ff 03 00 00 04 95 08 0b";
const AUTO_ANSWER_OFF: &str = "in ff 03 00 01 04 95 09 0b 00";
const COMFORT_ASK: &str = "out ff 03 00 00 04 95 08 15";
const COMFORT_ON: &str = "in ff 03 00 01 04 95 09 15 01";
const BASS_ASK: &str = "out ff 03 00 00 04 95 10 09";
const BASS_ON: &str = "in ff 03 00 01 04 95 11 09 01";
const TIMER_ASK: &str = "out ff 03 00 01 04 95 06 01 00";
const TIMER_15: &str = "in ff 03 00 03 04 95 07 01 00 03 84";
const SIDETONE_ASK: &str = "out ff 03 00 00 04 95 08 06";
const SIDETONE_OFF: &str = "in ff 03 00 01 04 95 09 06 00";
const SOUND_ASK: &str = "out ff 03 00 00 04 95 08 04";
const SOUND_EQ: &str = "in ff 03 00 02 04 95 09 04 00 01";
const GAINS_ASK: &str = "out ff 03 00 01 04 95 10 03 00";
const GAINS: &str = "in ff 03 00 05 04 95 11 03 3c 3c 16 16 00";
// observed: Ariazonaa/momentum-control d838ebb, the files named at `dc_protocol::sennheiser::messages`'s tests; the other two
// questions are of the maker's app and their answers are synthetic.
const PROMPTS_ASK: &str = "out ff 03 00 00 04 95 08 02";
const PROMPTS_VOICE: &str = "in ff 03 00 01 04 95 09 02 02";
const TOUCH_ASK: &str = "out ff 03 00 00 04 95 16 07";
/// Not locked.
const TOUCH_ON: &str = "in ff 03 00 01 04 95 17 07 00";
const CODEC_ASK: &str = "out ff 03 00 00 04 95 08 00";
const CODEC_HD: &str = "in ff 03 00 01 04 95 09 00 05";
const PROTECTION_ASK: &str = "out ff 03 00 00 04 95 06 0b";
const PROTECTION_ON: &str = "in ff 03 00 01 04 95 07 0b 01";
const IMMERSIVE_ASK: &str = "out ff 03 00 00 04 95 36 05";
const IMMERSIVE_ON: &str = "in ff 03 00 01 04 95 37 05 01";
const TRACKING_ASK: &str = "out ff 03 00 00 04 95 36 03";
const TRACKING_OFF: &str = "in ff 03 00 01 04 95 37 03 00";
const EQ_CONFIG_ASK: &str = "out ff 03 00 00 04 95 10 00";
const EQ_CONFIG: &str = "in ff 03 00 05 04 95 11 00 05 c4 3c 00 00";
const LATENCY_ASK: &str = "out ff 03 00 00 04 95 08 18";
const LATENCY_OFF: &str = "in ff 03 00 01 04 95 09 18 00";
const TAP_ASK: &str = "out ff 03 00 00 04 95 26 01";
const TAP_MEDIUM: &str = "in ff 03 00 01 04 95 27 01 01";
const LEVEL_ASK: &str = "out ff 03 00 00 04 95 18 03";
const LEVEL_50: &str = "in ff 03 00 01 04 95 19 03 32";
const PAIRED_ASK: &str = "out ff 03 00 00 04 95 14 00";
const PAIRED_ONE: &str = "in ff 03 00 02 04 95 15 00 00 01";
const PAIRED_0_ASK: &str = "out ff 03 00 01 04 95 14 01 00";
/// "PC-A", the capture's own placeholder, connected.
const PAIRED_0: &str = "in ff 03 00 08 04 95 15 01 00 00 01 50 43 2d 41 00";

const SET_NOISE_OFF: Setting = Setting::Sennheiser(SennheiserSetting::NoiseCancelling(false));
const SET_ADAPTIVE_OFF: Setting = Setting::Sennheiser(SennheiserSetting::Adaptive(false));

fn switch(which: Switch, on: bool) -> Setting {
    Setting::Sennheiser(SennheiserSetting::Switch(which, on))
}

type Outcome = Result<WriteOutcome, ApiError>;
const CONFIRMED: Outcome = Ok(WriteOutcome::Confirmed);
const NOT_CONFIRMED: Outcome = Ok(WriteOutcome::NotConfirmed);

/// These questions with their answers, one after the other from `at`, a millisecond each.
fn steps(at: u32, asked: &[(&'static str, &'static str)]) -> Vec<(u32, &'static str)> {
    (at..)
        .zip(asked)
        .flat_map(|(at, (ask, answer))| [(at, *ask), (at.saturating_add(1), *answer)])
        .collect()
}

/// The other values of a Momentum 4, asked for one after the other from `at`; 17 ms in all.
fn m4_settings(at: u32) -> Vec<(u32, &'static str)> {
    let asked = [
        (DIAL_ASK, DIAL_100),
        (TRANSPARENCY_ASK, TRANSPARENCY_ON),
        (PAUSE_ASK, PAUSE_OFF),
        (ON_HEAD_ASK, ON_HEAD_ON),
        (SMART_PAUSE_ASK, SMART_PAUSE_OFF),
        (AUTO_ANSWER_ASK, AUTO_ANSWER_OFF),
        (COMFORT_ASK, COMFORT_ON),
        (BASS_ASK, BASS_ON),
        (TIMER_ASK, TIMER_15),
        (SIDETONE_ASK, SIDETONE_OFF),
        (GAINS_ASK, GAINS),
        (PAIRED_ASK, PAIRED_ONE),
        (SOUND_ASK, SOUND_EQ),
        (PROMPTS_ASK, PROMPTS_VOICE),
        (TOUCH_ASK, TOUCH_ON),
        (CODEC_ASK, CODEC_HD),
        (PAIRED_0_ASK, PAIRED_0),
    ];
    steps(at, &asked)
}

/// The first 81 ms of a Momentum 4 link: model, subscriptions and every value.
fn m4_start() -> Vec<(u32, &'static str)> {
    let mut lines = vec![
        (0, MODEL_ASK),
        (10, MODEL_M4),
        (10, SUB_BATTERY),
        (20, SUBSCRIBED),
        (20, SUB_NOISE),
        (30, SUBSCRIBED),
        (30, BATTERY_ASK),
        (40, BATTERY_90),
        (40, NOISE_ASK),
        (50, NOISE_ON),
        (50, MODES_ASK),
        (60, MODES),
        (60, SUB_TRANSPARENCY),
        (62, SUBSCRIBED),
        (62, SUB_EQ),
        (64, SUBSCRIBED),
    ];
    lines.extend(m4_settings(64));
    lines
}

struct Device {
    transport: RecordedTransport,
    state: watch::Receiver<DeviceSnapshot>,
    commands: mpsc::Sender<SessionCommand>,
}

/// Connects to a device that says `lines`: (milliseconds, frame).
async fn connect(lines: &[(u32, &str)]) -> Device {
    connect_to(None, lines).await
}

/// The same to headphones whose name says which they are.
async fn connect_to(named: Option<&'static str>, lines: &[(u32, &str)]) -> Device {
    let older = named.map(|name| {
        older::model(name)
            .or_else(|| nautilus::model(name))
            .unwrap()
    });
    let service = match older {
        Some(model) if model.is_nautilus() => nautilus::NAUTILUS_UUID,
        Some(_) => older::OLDER_UUID,
        None => SENNHEISER_UUID,
    };
    let mut text = format!("# provenance: derived-doc\n# model: {FAMILY_LABEL}\n");
    for (at, frame) in lines {
        writeln!(text, "{at} {frame}").unwrap();
    }
    let device = PairedDevice {
        addr: ADDR,
        name: Some("MOMENTUM 4".to_owned()),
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
    let mut seed = DeviceSnapshot::not_connected(
        DeviceId::from_bytes([7; 16]),
        None,
        Some(older.map_or(FAMILY_LABEL, |m| m.name)),
        None,
    );
    sennheiser_unreadable(&mut seed, &ReadError::NotConnected);
    let (state_tx, state) = watch::channel(seed);
    let (commands, rx) = mpsc::channel(COMMAND_CAPACITY);
    tokio::spawn(run_sennheiser(link, clock, older, state_tx, rx));
    sleep(Duration::from_millis(100)).await;
    Device {
        transport,
        state,
        commands,
    }
}

impl Device {
    async fn set(&self, setting: Setting) -> Outcome {
        let (tx, rx) = oneshot::channel();
        self.commands
            .send(SessionCommand::Set(setting, tx))
            .await
            .unwrap();
        rx.await.unwrap()
    }

    fn readings(&self) -> SennheiserReadings {
        *self.state.borrow().sennheiser.clone().unwrap()
    }

    fn mode(&self) -> Reading<NoiseMode> {
        let model = crate::sennheiser::model_of(&self.state.borrow()).unwrap();
        self.readings().noise_mode(model).unwrap()
    }

    fn noise(&self) -> Option<WriteState<bool>> {
        self.readings().noise_cancelling.value().cloned()
    }

    fn levels(&self) -> Vec<(Part, Option<u8>, Option<bool>)> {
        let state = self.state.borrow();
        state
            .battery
            .iter()
            .map(|p| {
                let value = p.reading.value();
                (
                    p.part,
                    value.map(|b| b.percent.get()),
                    value.and_then(|b| b.charging),
                )
            })
            .collect()
    }

    /// Everything sent was expected, in this order.
    fn check(&self) {
        assert_eq!(self.transport.mismatches(), Vec::<String>::new());
    }
}

#[tokio::test(start_paused = true)]
async fn a_momentum_4_is_named_and_read() {
    let e = connect(&m4_start()).await;
    {
        let s = e.state.borrow();
        assert_eq!(s.model, Some("Momentum 4 Wireless"));
        assert_eq!(s.class, Some(DeviceClass::Headphones));
        assert_eq!(s.settings, SettingsSupport::CliOnly);
    }
    assert_eq!(e.levels(), [(Part::Single, Some(90), None)]);
    let r = e.readings();
    let read_at = |t| Freshness::Snapshot {
        read_at: Timestamp::from_millis(t),
    };
    assert_eq!(
        r.noise_cancelling,
        Reading::Value {
            value: WriteState::Confirmed(true),
            freshness: read_at(50)
        }
    );
    assert_eq!(r.adaptive.value(), Some(&WriteState::Confirmed(true)));
    assert_eq!(
        r.anti_wind.value(),
        Some(&WriteState::Confirmed(AntiWind::Auto))
    );
    for (switch, on) in [
        (Switch::Transparency, true),
        (Switch::PauseInTransparency, false),
        (Switch::OnHead, true),
        (Switch::SmartPause, false),
        (Switch::AutoAnswer, false),
        (Switch::ComfortCall, true),
        (Switch::BassBoost, true),
    ] {
        assert_eq!(r.switch(switch).value(), Some(&WriteState::Confirmed(on)));
    }
    assert_eq!(
        r.transparency_level.value(),
        Some(&WriteState::Confirmed(100))
    );
    assert_eq!(
        r.auto_power_off.value(),
        Some(&WriteState::Confirmed(PowerOff::Minutes15))
    );
    assert_eq!(
        r.equalizer.value(),
        Some(&WriteState::Confirmed(vec![60, 60, 22, 22, 0]))
    );
    let paired = r.paired_devices.value().unwrap();
    assert_eq!(
        (paired[0].name.as_str(), paired[0].connected),
        ("PC-A", true)
    );
    assert!(!format!("{r:?}").contains("PC-A"));
    e.check();
}

/// Every gain, as the device sends them by itself: 0, +2.0, +2.5, +1.5 and -2.0 decibels.
// provenance: derived-doc, jeffsmith82/sennheiser-controls 6a16264 core/src/gaia.rs L324-L332 (what a real HDB 630
// sent when its reports were asked for), read 2026-12-25; the version byte is this model's.
const CURVE_TW4: &str = "in ff 04 00 05 04 95 10 82 00 14 19 0f ec";

/// What each tap does: play or pause, next, previous, and the volume on a long press. The layout is that of a real Momentum 4
/// (Ariazonaa/momentum-control d838ebb `2026-09-19_fw3.38.3_gesture-write.json` L20-L26); the taps and numbers are those of the
/// maker's app (`dc_protocol::sennheiser::taps`), and which tap does what is made up.
const TAPS: [(&str, &str); 8] = [
    (
        "out ff 03 00 02 04 95 16 01 01 01",
        "in ff 03 00 03 04 95 17 01 01 01 01",
    ),
    (
        "out ff 03 00 02 04 95 16 01 01 02",
        "in ff 03 00 03 04 95 17 01 01 02 02",
    ),
    (
        "out ff 03 00 02 04 95 16 01 01 03",
        "in ff 03 00 03 04 95 17 01 01 03 03",
    ),
    (
        "out ff 03 00 02 04 95 16 01 01 04",
        "in ff 03 00 03 04 95 17 01 01 04 05",
    ),
    (
        "out ff 03 00 02 04 95 16 01 00 01",
        "in ff 03 00 03 04 95 17 01 00 01 01",
    ),
    (
        "out ff 03 00 02 04 95 16 01 00 02",
        "in ff 03 00 03 04 95 17 01 00 02 02",
    ),
    (
        "out ff 03 00 02 04 95 16 01 00 03",
        "in ff 03 00 03 04 95 17 01 00 03 03",
    ),
    (
        "out ff 03 00 02 04 95 16 01 00 04",
        "in ff 03 00 03 04 95 17 01 00 04 04",
    ),
];
/// The same on a Momentum Sport, which has no single tap. Three on the right one switch bass boost.
const TAPS_SPORT: [(&str, &str); 6] = [
    (
        "out ff 03 00 02 04 95 16 01 01 02",
        "in ff 03 00 03 04 95 17 01 01 02 01",
    ),
    (
        "out ff 03 00 02 04 95 16 01 01 03",
        "in ff 03 00 03 04 95 17 01 01 03 12",
    ),
    (
        "out ff 03 00 02 04 95 16 01 01 04",
        "in ff 03 00 03 04 95 17 01 01 04 05",
    ),
    (
        "out ff 03 00 02 04 95 16 01 00 02",
        "in ff 03 00 03 04 95 17 01 00 02 02",
    ),
    (
        "out ff 03 00 02 04 95 16 01 00 03",
        "in ff 03 00 03 04 95 17 01 00 03 15",
    ),
    (
        "out ff 03 00 02 04 95 16 01 00 04",
        "in ff 03 00 03 04 95 17 01 00 04 04",
    ),
];

/// The start of a Momentum True Wireless 4 link, which takes 93 ms.
fn tw4_start() -> Vec<(u32, &'static str)> {
    let mut lines = vec![
        (0, MODEL_ASK),
        (10, MODEL_TW4),
        (10, SUB_BATTERY),
        (20, SUBSCRIBED),
        (20, BATTERY_ASK),
        (30, BATTERY_TW4),
        (30, CHARGING_ASK),
        (40, CHARGING_TW4),
        (40, TRANSPARENCY_ASK),
        (45, TRANSPARENCY_OFF_TW4),
        (45, NOISE_ASK),
        (50, NOISE_ON),
        (50, MODES_ASK),
        // anti-wind at its strongest; what mode 3 says is not read on this model
        (60, "in ff 04 00 06 04 95 1b 01 01 01 02 00 03 00"),
        (60, SUB_NOISE),
        (62, SUBSCRIBED),
        (62, SUB_TRANSPARENCY),
        (64, SUBSCRIBED),
        (64, SUB_EQ),
        (65, CURVE_TW4),
        (66, SUBSCRIBED),
        (66, "out ff 03 00 00 04 95 18 03"),
        (68, "in ff 04 00 01 04 95 19 03 32"),
        (68, BASS_ASK),
        (72, BASS_ON),
        (72, TIMER_ASK),
        (74, TIMER_15),
        (74, SIDETONE_ASK),
        (75, SIDETONE_OFF),
        (75, PAUSE_ASK),
        (76, PAUSE_OFF),
        (76, ON_HEAD_ASK),
        (77, ON_HEAD_ON),
        (77, SMART_PAUSE_ASK),
        (78, SMART_PAUSE_OFF),
        (78, AUTO_ANSWER_ASK),
        (79, AUTO_ANSWER_OFF),
    ];
    let asked = [
        (SOUND_ASK, SOUND_EQ),
        (PROMPTS_ASK, PROMPTS_VOICE),
        (TOUCH_ASK, TOUCH_ON),
        (LATENCY_ASK, LATENCY_OFF),
        (PROTECTION_ASK, PROTECTION_ON),
        (CODEC_ASK, CODEC_HD),
    ];
    lines.extend(steps(79, &asked));
    lines.extend(steps(85, &TAPS));
    lines
}

#[tokio::test(start_paused = true)]
async fn true_wireless_4_reports_three_batteries_and_charging() {
    let e = connect(&tw4_start()).await;
    assert_eq!(e.state.borrow().class, Some(DeviceClass::Earbuds));
    assert_eq!(e.state.borrow().settings, SettingsSupport::CliOnly);
    assert_eq!(
        e.levels(),
        [
            (Part::Left, Some(80), Some(true)),
            (Part::Right, None, None),
            (Part::Case, Some(60), None),
        ]
    );
    assert_eq!(
        e.state.borrow().battery[1].reading,
        Reading::Error(ReadError::NotReported)
    );
    // derived-doc: gabors0/smartcontrol-linux docs/PROTOCOL.md L58-L61 at 786b396 and sandrolucy
    // README.md L144-L146: noise cancelling, transparency and anti-wind work on this model.
    let r = e.readings();
    assert_eq!(e.noise(), Some(WriteState::Confirmed(true)));
    assert_eq!(
        r.anti_wind.value(),
        Some(&WriteState::Confirmed(AntiWind::Max))
    );
    assert_eq!(
        r.transparency_level.value(),
        Some(&WriteState::Confirmed(50))
    );
    // It has no adaptive mode, and the maker's file has no on-head detection for it.
    assert!(matches!(r.adaptive, Reading::Unsupported { .. }));
    // The equalizer comes with the report asked for at the start (gabors0 L31-L32).
    assert_eq!(
        r.equalizer.value(),
        Some(&WriteState::Confirmed(vec![0, 20, 25, 15, -20]))
    );
    for (setting, feature) in [
        (SET_ADAPTIVE_OFF, "adaptive noise cancelling"),
        // Smart pause stood here until 2026-12-26 (`dc_protocol::sennheiser::rests_on`).
        (switch(Switch::OnHead, true), "on-head detection"),
        (
            Setting::Sennheiser(SennheiserSetting::AntiWind(AntiWind::Auto)),
            "automatic anti-wind",
        ),
    ] {
        assert_eq!(
            e.set(setting).await,
            Err(ApiError::FeatureNotOnModel {
                feature,
                model: "Momentum True Wireless 4",
            })
        );
    }
    e.check();
}

#[tokio::test(start_paused = true)]
async fn an_unknown_model_is_not_read() {
    let e = connect(&[(0, MODEL_ASK), (10, MODEL_HD450)]).await;
    sleep(Duration::from_secs(10)).await;
    let s = e.state.borrow().clone();
    assert_eq!(s.model, Some(FAMILY_LABEL));
    assert_eq!(s.settings, SettingsSupport::ReadingsOnly);
    assert!(
        matches!(&s.battery[0].reading, Reading::Unsupported { reason } if reason.contains("HD450"))
    );
    assert!(matches!(
        s.sennheiser.unwrap().noise_cancelling,
        Reading::Unsupported { .. }
    ));
    assert!(matches!(s.link, LinkState::Connected { .. }));
    e.check();
}

#[tokio::test(start_paused = true)]
async fn a_silent_device_is_no_reply_and_stays_connected() {
    let e = connect(&[(0, MODEL_ASK)]).await;
    sleep(Duration::from_secs(6)).await;
    let s = e.state.borrow().clone();
    assert_eq!(s.battery[0].reading, Reading::Error(ReadError::NoReply));
    assert_eq!(
        s.sennheiser.unwrap().noise_cancelling,
        Reading::Error(ReadError::NoReply)
    );
    sleep(Duration::from_secs(600)).await;
    assert!(matches!(e.state.borrow().link, LinkState::Connected { .. }));
    e.check();
}

#[tokio::test(start_paused = true)]
async fn noise_cancelling_is_confirmed_by_reading_it_back() {
    let mut lines = m4_start();
    lines.extend([
        (100, TO_NOISE_OFF),
        (110, NOISE_ACK),
        (110, NOISE_ASK),
        (120, NOISE_OFF),
    ]);
    let e = connect(&lines).await;
    assert_eq!(e.set(SET_NOISE_OFF).await, CONFIRMED);
    assert_eq!(e.noise(), Some(WriteState::Confirmed(false)));
    e.check();
}

#[tokio::test(start_paused = true)]
async fn an_old_value_asks_again_and_a_report_confirms_nothing() {
    let mut lines = m4_start();
    lines.extend([
        (100, TO_NOISE_OFF),
        (110, NOISE_ACK),
        (110, NOISE_ASK),
        // a report nobody asked for, then the read-back with the old value
        (115, NOISE_OFF_REPORT),
        (120, NOISE_ON),
        (1120, NOISE_ASK),
        (1130, NOISE_OFF),
    ]);
    let e = connect(&lines).await;
    let (outcome, ()) = tokio::join!(e.set(SET_NOISE_OFF), async {
        sleep(Duration::from_millis(500)).await;
        assert!(matches!(e.noise(), Some(WriteState::Pending { .. })));
    });
    assert_eq!(outcome, CONFIRMED);
    e.check();
}

#[tokio::test(start_paused = true)]
async fn a_device_that_keeps_the_old_value_says_so() {
    let mut lines = m4_start();
    lines.extend([(100, TO_NOISE_OFF), (110, NOISE_ACK)]);
    for i in 0..5 {
        lines.extend([(110 + i * 1010, NOISE_ASK), (120 + i * 1010, NOISE_ON)]);
    }
    let e = connect(&lines).await;
    assert_eq!(e.set(SET_NOISE_OFF).await, NOT_CONFIRMED);
    assert_eq!(
        e.noise(),
        Some(WriteState::NotConfirmed {
            requested: false,
            last_confirmed: true
        })
    );
    e.check();
}

#[tokio::test(start_paused = true)]
async fn a_refused_change_is_not_confirmed() {
    let mut lines = m4_start();
    lines.extend([(100, TO_NOISE_OFF), (110, NOISE_REFUSED)]);
    let e = connect(&lines).await;
    assert_eq!(e.set(SET_NOISE_OFF).await, NOT_CONFIRMED);
    assert_eq!(
        e.noise(),
        Some(WriteState::NotConfirmed {
            requested: false,
            last_confirmed: true
        })
    );
    e.check();
}

#[tokio::test(start_paused = true)]
async fn without_an_acknowledgement_the_change_runs_out() {
    let mut lines = m4_start();
    lines.push((100, TO_NOISE_OFF));
    let e = connect(&lines).await;
    assert_eq!(e.set(SET_NOISE_OFF).await, NOT_CONFIRMED);
    // nothing else is sent, the change least of all
    sleep(Duration::from_secs(30)).await;
    e.check();
}

#[tokio::test(start_paused = true)]
async fn adaptive_is_confirmed_by_the_modes() {
    let mut lines = m4_start();
    lines.extend([
        (100, TO_ADAPTIVE_OFF),
        (110, ADAPTIVE_ACK),
        (110, MODES_ASK),
        (120, MODES_ADAPTIVE_OFF),
    ]);
    let e = connect(&lines).await;
    assert_eq!(e.set(SET_ADAPTIVE_OFF).await, CONFIRMED);
    let r = e.readings();
    assert_eq!(r.adaptive.value(), Some(&WriteState::Confirmed(false)));
    assert_eq!(
        r.anti_wind.value(),
        Some(&WriteState::Confirmed(AntiWind::Auto))
    );
    e.check();
}

#[tokio::test(start_paused = true)]
async fn a_change_before_any_value_is_refused() {
    // The model is known, and noise cancelling was never answered.
    let e = connect(&[
        (0, MODEL_ASK),
        (10, MODEL_M4),
        (10, SUB_BATTERY),
        (20, SUBSCRIBED),
        (20, SUB_NOISE),
        (30, SUBSCRIBED),
        (30, BATTERY_ASK),
        (40, BATTERY_90),
        (40, NOISE_ASK),
    ])
    .await;
    let early = e.set(SET_NOISE_OFF).await;
    assert_eq!(
        early,
        Err(ApiError::StateUnknown {
            feature: "noise cancelling"
        })
    );
    e.check();
}

#[tokio::test(start_paused = true)]
async fn one_change_at_a_time_and_only_our_own() {
    let mut lines = m4_start();
    lines.push((100, TO_NOISE_OFF));
    let e = connect(&lines).await;
    let (first, second) = tokio::join!(e.set(SET_NOISE_OFF), async {
        advance(Duration::from_millis(5)).await;
        e.set(SET_ADAPTIVE_OFF).await
    });
    assert_eq!(
        (first, second),
        (NOT_CONFIRMED, Err(ApiError::WritePending))
    );
    let other = ApiError::FeatureNotOnModel {
        feature: "Sony headphone settings",
        model: "Momentum 4 Wireless",
    };
    assert_eq!(e.set(Setting::Dsee(true)).await, Err(other));
    e.check();
}

#[tokio::test(start_paused = true)]
async fn a_late_answer_confirms_nothing() {
    let mut lines = m4_start();
    lines.extend([
        // a refresh whose noise question goes unanswered within 5 s
        (100, BATTERY_ASK),
        (110, BATTERY_90),
        (110, NOISE_ASK),
        (5110, MODES_ASK),
        (5120, MODES),
    ]);
    lines.extend(m4_settings(5120));
    lines.extend([
        (5200, TO_NOISE_OFF),
        (5210, NOISE_ACK),
        (5210, NOISE_ASK),
        // the late answer to the refresh has the wanted value; only the next one confirms
        (5220, NOISE_OFF),
        (5240, NOISE_OFF),
    ]);
    let e = connect(&lines).await;
    e.commands.send(SessionCommand::Refresh).await.unwrap();
    sleep(Duration::from_millis(5100)).await;
    let (outcome, ()) = tokio::join!(e.set(SET_NOISE_OFF), async {
        sleep(Duration::from_millis(25)).await;
        assert!(matches!(e.noise(), Some(WriteState::Pending { .. })));
    });
    assert_eq!(outcome, CONFIRMED);
    e.check();
}

#[tokio::test(start_paused = true)]
async fn modes_the_answer_leaves_out_are_not_reported() {
    let mut lines = m4_start();
    for (_, frame) in &mut lines {
        if *frame == MODES {
            // only mode 2, which is not read
            *frame = "in ff 03 00 02 04 95 1b 01 02 00";
        }
    }
    let e = connect(&lines).await;
    let r = e.readings();
    assert_eq!(r.adaptive, Reading::Error(ReadError::NotReported));
    assert_eq!(r.anti_wind, Reading::Error(ReadError::NotReported));
    e.check();
}

#[tokio::test(start_paused = true)]
async fn a_read_back_without_the_adaptive_pair_asks_again() {
    let mut lines = m4_start();
    lines.extend([
        (100, TO_ADAPTIVE_OFF),
        (110, ADAPTIVE_ACK),
        (110, MODES_ASK),
        // anti-wind only: it neither confirms nor clears the change
        (120, "in ff 03 00 02 04 95 1b 01 01 02"),
        (1120, MODES_ASK),
        (1130, MODES_ADAPTIVE_OFF),
    ]);
    let e = connect(&lines).await;
    let (outcome, ()) = tokio::join!(e.set(SET_ADAPTIVE_OFF), async {
        sleep(Duration::from_millis(500)).await;
        assert!(matches!(
            e.readings().adaptive.value(),
            Some(WriteState::Pending { .. })
        ));
    });
    assert_eq!(outcome, CONFIRMED);
    assert_eq!(
        e.readings().adaptive.value(),
        Some(&WriteState::Confirmed(false))
    );
    e.check();
}

#[tokio::test(start_paused = true)]
async fn a_model_id_question_after_the_model_is_known_changes_nothing() {
    // The first question goes unanswered, a refresh asks again, and the late answer to the first
    // names the model; the second question is never answered.
    let mut lines = vec![(0, MODEL_ASK), (5100, MODEL_ASK), (5200, MODEL_M4)];
    lines.extend([
        (10100, SUB_BATTERY),
        (10110, SUBSCRIBED),
        (10110, SUB_NOISE),
        (10120, SUBSCRIBED),
        (10120, BATTERY_ASK),
        (10130, BATTERY_90),
        (10130, NOISE_ASK),
        (10140, NOISE_ON),
        (10140, MODES_ASK),
        (10150, MODES),
        (10150, SUB_TRANSPARENCY),
        (10152, SUBSCRIBED),
        (10152, SUB_EQ),
        (10154, SUBSCRIBED),
    ]);
    lines.extend(m4_settings(10154));
    let e = connect(&lines).await;
    sleep(Duration::from_millis(5000)).await;
    e.commands.send(SessionCommand::Refresh).await.unwrap();
    // just after the second question ran out: what the model has is still to be read
    sleep(Duration::from_millis(5005)).await;
    assert_eq!(
        e.state.borrow().battery[0].reading,
        Reading::Error(ReadError::NotReadYet)
    );
    // and still awaited, though the link is 10 s old
    assert!(e.state.borrow().awaiting_first_read);
    sleep(Duration::from_millis(200)).await;
    assert!(!e.state.borrow().awaiting_first_read);
    assert_eq!(e.state.borrow().model, Some("Momentum 4 Wireless"));
    assert_eq!(e.levels(), [(Part::Single, Some(90), None)]);
    assert_eq!(e.noise(), Some(WriteState::Confirmed(true)));
    e.check();
}

#[tokio::test(start_paused = true)]
async fn when_the_link_ends_nothing_stays_current_or_waiting() {
    let mut lines = m4_start();
    lines.push((100, TO_NOISE_OFF));
    let mut e = connect(&lines).await;
    let (outcome, ()) = tokio::join!(e.set(SET_NOISE_OFF), async {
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
    let noise = s.sennheiser.unwrap().noise_cancelling;
    assert!(matches!(&noise, Reading::Value { freshness, .. } if stale(freshness)));
    for part in &s.battery {
        assert!(matches!(&part.reading, Reading::Value { freshness, .. } if stale(freshness)));
    }
}

// observed: stage6-8-anc-writes.json (a change of the modes puts the dial at 0 and turns
// transparency off) and innerpulsenet/mo4 docs/PROTOCOL.md L451-L453 at c1ab451 (`1A 00 01 01`
// alone, from auto to max).
#[tokio::test(start_paused = true)]
async fn anti_wind_is_confirmed_by_the_modes_and_what_it_moved_is_read() {
    let mut lines = m4_start();
    lines.extend([
        (100, "out ff 03 00 02 04 95 1a 00 01 01"),
        (110, ADAPTIVE_ACK),
        (110, MODES_ASK),
        // the old value first
        (120, MODES),
        (1120, MODES_ASK),
        (1130, "in ff 03 00 06 04 95 1b 01 01 01 02 00 03 00"),
        (1130, DIAL_ASK),
        (1140, "in ff 03 00 01 04 95 1b 03 00"),
        (1140, TRANSPARENCY_ASK),
        (1150, "in ff 03 00 01 04 95 19 05 00"),
    ]);
    let e = connect(&lines).await;
    let set = Setting::Sennheiser(SennheiserSetting::AntiWind(AntiWind::Max));
    assert_eq!(e.set(set).await, CONFIRMED);
    assert_eq!(
        e.readings().anti_wind.value(),
        Some(&WriteState::Confirmed(AntiWind::Max))
    );
    sleep(Duration::from_millis(100)).await;
    let r = e.readings();
    assert_eq!(
        r.transparency_level.value(),
        Some(&WriteState::Confirmed(0))
    );
    assert_eq!(r.transparency.value(), Some(&WriteState::Confirmed(false)));
    e.check();
}

// observed: 2026-09-19_fw3.37.3_eq-band-bass-boost.json, 2026-09-19_fw3.37.3_auto-power-off.json and
// 2026-09-19_fw3.37.3_behavior-setters.json: each change, its acknowledgement and its read-back.
#[tokio::test(start_paused = true)]
async fn the_other_settings_are_confirmed_by_reading_them_back() {
    let mut lines = m4_start();
    lines.extend([
        (100, "out ff 03 00 02 04 95 10 01 04 0a"),
        (110, "in ff 03 00 00 04 95 11 01"),
        (110, GAINS_ASK),
        (120, "in ff 03 00 05 04 95 11 03 3c 3c 16 16 0a"),
        (120, "out ff 03 00 03 04 95 06 00 00 00 00"),
        (130, "in ff 03 00 00 04 95 07 00"),
        (130, TIMER_ASK),
        (140, "in ff 03 00 03 04 95 07 01 00 00 00"),
        (140, "out ff 03 00 01 04 95 08 0c 01"),
        (150, "in ff 03 00 00 04 95 09 0c"),
        (150, SMART_PAUSE_ASK),
        (160, "in ff 03 00 01 04 95 09 0d 01"),
    ]);
    let e = connect(&lines).await;
    for setting in [
        Setting::Sennheiser(SennheiserSetting::EqualizerBand { band: 4, gain: 10 }),
        Setting::Sennheiser(SennheiserSetting::AutoPowerOff(PowerOff::Never)),
        switch(Switch::SmartPause, true),
    ] {
        assert_eq!(e.set(setting).await, CONFIRMED, "{setting:?}");
    }
    let r = e.readings();
    assert_eq!(
        r.equalizer.value(),
        Some(&WriteState::Confirmed(vec![60, 60, 22, 22, 10]))
    );
    assert_eq!(
        r.auto_power_off.value(),
        Some(&WriteState::Confirmed(PowerOff::Never))
    );
    assert_eq!(r.smart_pause.value(), Some(&WriteState::Confirmed(true)));
    e.check();
}

// derived-doc: innerpulsenet/mo4 docs/PROTOCOL.md at c1ab451: the dial is ignored while adaptive is on.
#[tokio::test(start_paused = true)]
async fn a_dial_the_device_ignores_is_not_confirmed() {
    let mut lines = m4_start();
    lines.extend([
        (100, "out ff 03 00 01 04 95 1a 02 1e"),
        (110, "in ff 03 00 00 04 95 1b 02"),
    ]);
    for i in 0..5 {
        lines.extend([(110 + i * 1010, DIAL_ASK), (120 + i * 1010, DIAL_100)]);
    }
    let e = connect(&lines).await;
    let set = Setting::Sennheiser(SennheiserSetting::TransparencyLevel(30));
    assert_eq!(e.set(set).await, NOT_CONFIRMED);
    assert_eq!(
        e.readings().transparency_level.value(),
        Some(&WriteState::NotConfirmed {
            requested: 30,
            last_confirmed: 100
        })
    );
    e.check();
}

// derived-doc: gabors0/smartcontrol-linux docs/PROTOCOL.md L59 (transparency wins over noise
// cancelling) and sandrolucy README.md L146, L151: the two switches do not report each other.
#[tokio::test(start_paused = true)]
async fn on_true_wireless_4_a_change_of_transparency_reads_noise_cancelling_again() {
    let mut lines = tw4_start();
    lines.extend([
        (100, "out ff 03 00 01 04 95 18 04 01"),
        (110, "in ff 04 00 00 04 95 19 04"),
        (110, TRANSPARENCY_ASK),
        (120, "in ff 04 00 01 04 95 19 05 01"),
        (120, NOISE_ASK),
        (130, NOISE_OFF),
        // changed on the earbuds: a report
        (300, "in ff 04 00 01 04 95 18 85 00"),
        (300, NOISE_ASK),
        (310, NOISE_ON),
    ]);
    let e = connect(&lines).await;
    assert_eq!(e.mode().value(), Some(&NoiseMode::NoiseCancelling));
    assert_eq!(e.set(switch(Switch::Transparency, true)).await, CONFIRMED);
    sleep(Duration::from_millis(50)).await;
    assert_eq!(e.mode().value(), Some(&NoiseMode::Transparency));
    assert_eq!(e.noise(), Some(WriteState::Confirmed(false)));
    sleep(Duration::from_millis(200)).await;
    assert_eq!(e.noise(), Some(WriteState::Confirmed(true)));
    let transparency = e.readings().transparency;
    assert_eq!(transparency.value(), Some(&WriteState::Confirmed(false)));
    e.check();
}

/// "ACAEBT SE", an Accentum Wireless, with this answer about transparency; noise cancelling is on.
fn accentum_start(transparency: &'static str) -> Vec<(u32, &'static str)> {
    let mut lines = vec![
        (0, MODEL_ASK),
        (
            10,
            "in ff 03 00 0a 04 95 13 06 41 43 41 45 42 54 20 53 45 00",
        ),
        (10, SUB_BATTERY),
        (20, SUBSCRIBED),
        (20, BATTERY_ASK),
        (30, BATTERY_90),
        (30, TRANSPARENCY_ASK),
        (40, transparency),
        (40, NOISE_ASK),
        (50, NOISE_ON),
        (50, SUB_NOISE),
        (60, SUBSCRIBED),
        (60, SUB_TRANSPARENCY),
        (70, SUBSCRIBED),
        (70, PAUSE_ASK),
        (80, PAUSE_OFF),
        (80, ON_HEAD_ASK),
        (82, ON_HEAD_ON),
        (82, AUTO_ANSWER_ASK),
        (84, AUTO_ANSWER_OFF),
        (84, COMFORT_ASK),
        (86, COMFORT_ON),
        (86, TIMER_ASK),
        (88, TIMER_15),
        (88, SIDETONE_ASK),
        (90, SIDETONE_OFF),
    ];
    // The curve comes with the reports, which are asked for once the equalizer is known.
    lines.extend(steps(
        90,
        &[
            (SOUND_ASK, SOUND_EQ),
            (EQ_CONFIG_ASK, EQ_CONFIG),
            (PROMPTS_ASK, PROMPTS_VOICE),
            (TOUCH_ASK, TOUCH_ON),
            (LATENCY_ASK, LATENCY_OFF),
            (CODEC_ASK, CODEC_HD),
            (SUB_EQ, SUBSCRIBED),
            (BASS_ASK, BASS_ON),
        ],
    ));
    let bass = lines.iter().position(|(_, f)| *f == BASS_ASK).unwrap();
    lines.insert(bass, (97, CURVE_TW4));
    lines
}

// derived-doc: onlyilkr/sennsei docs/PROTOCOL.md L139-L147 at d1f4165 (a real Accentum Wireless SE):
// after `1804 [01]` both switches read 1, and transparency is what is heard; read 2026-12-21.
#[tokio::test(start_paused = true)]
async fn on_an_accentum_transparency_is_shown_over_noise_cancelling() {
    let e = connect(&accentum_start(TRANSPARENCY_ON)).await;
    assert_eq!(e.state.borrow().model, Some("Accentum Wireless"));
    assert_eq!(e.noise(), Some(WriteState::Confirmed(true)));
    assert_eq!(e.mode().value(), Some(&NoiseMode::Transparency));
    // The switch is on already, so confirming it would say what is not heard.
    let on = Setting::Sennheiser(SennheiserSetting::NoiseCancelling(true));
    assert!(matches!(e.set(on).await, Err(ApiError::Refused { .. })));
    e.check();
}

// Rule A1: without an answer about transparency, noise cancelling is not shown as on.
#[tokio::test(start_paused = true)]
async fn noise_cancelling_is_not_known_while_transparency_is_not() {
    for refused in [
        "in ff 03 00 01 04 95 19 85 05",
        "in ff 03 00 01 04 95 19 05 07",
    ] {
        let e = connect(&accentum_start(refused)).await;
        assert!(matches!(e.mode(), Reading::Error(_)));
        let r = e.readings();
        assert!(matches!(r.transparency, Reading::Error(_)));
        assert!(matches!(r.noise_cancelling, Reading::Error(_)));
        e.check();
    }
}

// derived-doc: andr3's note for firmware 2.13.42: `1003` is refused there, with 05.
#[tokio::test(start_paused = true)]
async fn an_equalizer_the_firmware_does_not_have_is_not_changed() {
    let mut lines = m4_start();
    for (_, frame) in &mut lines {
        if *frame == GAINS {
            *frame = "in ff 03 00 01 04 95 11 83 05";
        }
    }
    let e = connect(&lines).await;
    let band = |band, gain| Setting::Sennheiser(SennheiserSetting::EqualizerBand { band, gain });
    assert_eq!(
        e.set(band(0, 10)).await,
        Err(ApiError::StateUnknown {
            feature: "equalizer"
        })
    );
    let invalid = ApiError::InvalidValue {
        what: "equalizer band or gain",
    };
    assert_eq!(e.set(band(5, 0)).await, Err(invalid.clone()));
    assert_eq!(e.set(band(0, -61)).await, Err(invalid));
    e.check();
}

/// `dcx` reads the app's snapshots and sends it settings over the local connection, as JSON.
#[tokio::test(start_paused = true)]
async fn a_snapshot_and_its_settings_survive_json() {
    let e = connect(&m4_start()).await;
    let s = e.state.borrow().clone();
    let json = serde_json::to_string(&s).unwrap();
    assert_eq!(serde_json::from_str::<DeviceSnapshot>(&json).unwrap(), s);
    for setting in [
        SET_NOISE_OFF,
        SET_ADAPTIVE_OFF,
        switch(Switch::BassBoost, true),
        Setting::Sennheiser(SennheiserSetting::AutoPowerOff(PowerOff::Minutes60)),
    ] {
        let json = serde_json::to_string(&setting).unwrap();
        assert_eq!(serde_json::from_str::<Setting>(&json).unwrap(), setting);
    }
    e.check();
}

// Rule A5: a change of anti-wind waits in the reading, and one that is never answered is shown as
// not confirmed, with the last value. derived-doc: docs/sennheiser-id-audit.md, "What confirms a
// write"; the first modes answer has auto (skurtz97/momentum-anc docs/protocol.md L76 at cc9d4a1).
#[tokio::test(start_paused = true)]
async fn an_unanswered_anti_wind_change_is_not_confirmed() {
    let mut lines = m4_start();
    lines.push((100, "out ff 03 00 02 04 95 1a 00 01 01"));
    let e = connect(&lines).await;
    let set = Setting::Sennheiser(SennheiserSetting::AntiWind(AntiWind::Max));
    assert_eq!(e.set(set).await, Ok(WriteOutcome::NotConfirmed));
    assert_eq!(
        e.readings().anti_wind.value(),
        Some(&WriteState::NotConfirmed {
            requested: AntiWind::Max,
            last_confirmed: AntiWind::Auto,
        })
    );
    e.check();
}

// derived-doc: docs/sennheiser-id-audit.md, "Models": what a front end only shows is what the
// session refuses.
#[test]
fn a_setting_is_only_shown_where_the_session_refuses_it() {
    use crate::sennheiser::{SENNHEISER_MODELS, Switch, has_settings, refused};
    let model = |id: &str| SENNHEISER_MODELS.iter().find(|m| m.id == id).unwrap();
    let pause = SennheiserSetting::Switch(Switch::SmartPause, true);
    assert_eq!(refused(model("M4AEBT"), pause), None);
    assert!(
        refused(
            model("HDBT"),
            SennheiserSetting::Switch(Switch::Transparency, true)
        )
        .is_some()
    );
    let auto = SennheiserSetting::AntiWind(AntiWind::Auto);
    assert_eq!(refused(model("M4AEBT"), auto), None);
    assert!(refused(model("M5AEBT"), auto).is_some());
    // Every model has some since 2026-12-26 (the ATW1 and MTW3 had none until then).
    assert!(SENNHEISER_MODELS.iter().all(has_settings));
}

// ---- opened on 2026-12-25 -----------------------------------------------------------------------

fn band(band: u8, gain: i8) -> Setting {
    Setting::Sennheiser(SennheiserSetting::EqualizerBand { band, gain })
}

const BAND_ACK: &str = "in ff 04 00 00 04 95 11 01";

fn curve(e: &Device) -> Option<WriteState<Vec<i8>>> {
    e.readings().equalizer.value().cloned()
}

// provenance: derived-doc, gabors0/smartcontrol-linux 786b396 docs/PROTOCOL.md L31-L32, L64 (a real Momentum True Wireless
// 4): asking for the reports brings the curve, `1001 band gain` changes a band, and the report has every band.
#[tokio::test(start_paused = true)]
async fn a_curve_only_reports_tell_is_confirmed_by_the_report() {
    let mut lines = tw4_start();
    lines.extend([
        (100, "out ff 03 00 02 04 95 10 01 04 0a"),
        // an older report, then the acknowledgement, then the report of the change
        (105, CURVE_TW4),
        (110, BAND_ACK),
        (130, "in ff 04 00 05 04 95 10 82 00 14 19 0f 0a"),
        // the report may come before the acknowledgement
        (130, "out ff 03 00 02 04 95 10 01 00 c4"),
        (135, "in ff 04 00 05 04 95 10 82 c4 14 19 0f 0a"),
        (140, BAND_ACK),
    ]);
    let e = connect(&lines).await;
    assert_eq!(
        curve(&e),
        Some(WriteState::Confirmed(vec![0, 20, 25, 15, -20]))
    );
    assert_eq!(e.set(band(4, 10)).await, CONFIRMED);
    assert_eq!(
        curve(&e),
        Some(WriteState::Confirmed(vec![0, 20, 25, 15, 10]))
    );
    assert_eq!(e.set(band(0, -60)).await, CONFIRMED);
    sleep(Duration::from_millis(50)).await;
    assert_eq!(
        curve(&e),
        Some(WriteState::Confirmed(vec![-60, 20, 25, 15, 10]))
    );
    e.check();
}

// Rule A5: the report is lost, or says something else: not confirmed, and nothing is asked or sent again.
#[tokio::test(start_paused = true)]
async fn a_lost_report_of_a_curve_is_not_confirmed() {
    for (report, now) in [
        (None, -20),
        (Some("in ff 04 00 05 04 95 10 82 00 14 19 0f 05"), 5),
    ] {
        let mut lines = tw4_start();
        lines.extend([(100, "out ff 03 00 02 04 95 10 01 04 0a"), (110, BAND_ACK)]);
        lines.extend(report.map(|frame| (130, frame)));
        let e = connect(&lines).await;
        assert_eq!(e.set(band(4, 10)).await, NOT_CONFIRMED);
        sleep(Duration::from_secs(30)).await;
        assert_eq!(
            curve(&e),
            Some(WriteState::NotConfirmed {
                requested: vec![0, 20, 25, 15, 10],
                last_confirmed: vec![0, 20, 25, 15, now],
            })
        );
        e.check();
    }
}

// Rule A2: a device that has not told its curve is not changed. The firmware before 5.0.0 may be one.
#[tokio::test(start_paused = true)]
async fn a_curve_that_never_came_is_no_reply_and_is_not_changed() {
    let mut lines = tw4_start();
    lines.retain(|(_, frame)| *frame != CURVE_TW4);
    let e = connect(&lines).await;
    assert_eq!(e.readings().equalizer, Reading::Error(ReadError::NoReply));
    assert_eq!(
        e.set(band(0, 10)).await,
        Err(ApiError::StateUnknown {
            feature: "equalizer"
        })
    );
    e.check();
}

/// The start of a link with "M5AEBT Black", whose curve the device sends with `curve`.
fn m5_start(curve: &'static str) -> Vec<(u32, &'static str)> {
    let mut lines = m4_start();
    for (_, frame) in &mut lines {
        if *frame == MODEL_M4 {
            *frame = "in ff 03 00 0d 04 95 13 06 4d 35 41 45 42 54 20 42 6c 61 63 6b 00";
        }
    }
    let after = lines.iter().take_while(|(_, f)| *f != SUB_EQ).count();
    // It asks for the sound mode, and not for the curve.
    lines.truncate(after);
    lines.push((62, SUB_EQ));
    lines.extend([(63, curve), (64, SUBSCRIBED)]);
    lines.extend(steps(
        64,
        &[
            (DIAL_ASK, DIAL_100),
            (TRANSPARENCY_ASK, TRANSPARENCY_ON),
            (PAUSE_ASK, PAUSE_OFF),
            (ON_HEAD_ASK, ON_HEAD_ON),
            (SMART_PAUSE_ASK, SMART_PAUSE_OFF),
            (AUTO_ANSWER_ASK, AUTO_ANSWER_OFF),
            (COMFORT_ASK, COMFORT_ON),
            (BASS_ASK, BASS_ON),
            (TIMER_ASK, TIMER_15),
            (SIDETONE_ASK, SIDETONE_OFF),
            (SOUND_ASK, SOUND_EQ),
            (PAIRED_ASK, PAIRED_ONE),
            (PROMPTS_ASK, PROMPTS_VOICE),
            (TOUCH_ASK, TOUCH_ON),
            (PROTECTION_ASK, PROTECTION_ON),
            (IMMERSIVE_ASK, IMMERSIVE_ON),
            (TRACKING_ASK, TRACKING_OFF),
            (CODEC_ASK, "in ff 04 00 01 04 95 09 00 ff"),
            (PAIRED_0_ASK, PAIRED_0),
        ],
    ));
    lines
}

// provenance: observed by others, a real Momentum 5 on 6.21.5: Scharkenberg/Momentum5 0f02671
// captures/2026-10-15-session3-tier1/frames.json L1913 (the report); the change of a band: Asfax03L/momentum-5-control ee40f99
// docs/MOMENTUM5.md L261 and Ariazonaa/momentum-control 48e6dee M5/m5-6.21.5-hardware.json L830-L867. Read 2026-12-25.
#[tokio::test(start_paused = true)]
async fn the_momentum_5_has_eight_bands() {
    let mut lines = m5_start("in ff 03 00 08 04 95 10 82 f8 00 08 12 14 10 08 00");
    lines.extend([
        (100, "out ff 03 00 02 04 95 10 01 07 ec"),
        (110, "in ff 03 00 00 04 95 11 01"),
        (120, "in ff 03 00 08 04 95 10 82 f8 00 08 12 14 10 08 ec"),
    ]);
    let e = connect(&lines).await;
    assert_eq!(
        curve(&e),
        Some(WriteState::Confirmed(vec![-8, 0, 8, 18, 20, 16, 8, 0]))
    );
    assert_eq!(e.set(band(7, -20)).await, CONFIRMED);
    assert!(e.set(band(8, 0)).await.is_err());
    e.check();
    // Another number of bands is not this model's equalizer.
    let e = connect(&m5_start("in ff 03 00 05 04 95 10 82 f8 00 08 12 14")).await;
    assert!(matches!(
        e.readings().equalizer,
        Reading::Error(ReadError::InvalidValue { raw: 5, .. })
    ));
    assert!(e.set(band(0, 0)).await.is_err());
    e.check();
}

// provenance: derived-doc, onlyilkr/sennsei d1f4165 docs/PROTOCOL.md L114, L156-L159 (a real Accentum Wireless SE), read
// 2026-12-25.
#[tokio::test(start_paused = true)]
async fn an_accentum_takes_the_pause_in_transparency() {
    let mut lines = accentum_start(TRANSPARENCY_ON);
    lines.extend([
        (100, "out ff 03 00 01 04 95 18 00 01"),
        (110, "in ff 03 00 00 04 95 19 00"),
        (110, PAUSE_ASK),
        (120, "in ff 03 00 01 04 95 19 01 01"),
    ]);
    let e = connect(&lines).await;
    let set = switch(Switch::PauseInTransparency, true);
    assert_eq!(e.set(set).await, CONFIRMED);
    e.check();
}

/// The start of a Momentum Sport link, which takes 89 ms.
fn sport_start() -> Vec<(u32, &'static str)> {
    let mut lines = vec![
        (0, MODEL_ASK),
        (
            10,
            "in ff 03 00 11 04 95 13 06 4d 53 50 4f 52 54 31 20 47 72 61 70 68 69 74 65 00",
        ),
        (10, SUB_BATTERY),
        (20, SUBSCRIBED),
        (20, BATTERY_ASK),
        (30, "in ff 03 00 03 04 95 07 03 50 50 64"),
        (30, CHARGING_ASK),
        (40, CHARGING_TW4),
        (40, TRANSPARENCY_ASK),
        (45, TRANSPARENCY_OFF_TW4),
        (45, NOISE_ASK),
        (50, NOISE_ON),
        (50, MODES_ASK),
        (55, "in ff 03 00 06 04 95 1b 01 01 00 02 00 03 00"),
        (55, SUB_NOISE),
        (60, SUBSCRIBED),
        (60, SUB_TRANSPARENCY),
        (65, SUBSCRIBED),
        (65, "out ff 03 00 00 04 95 18 03"),
        (70, "in ff 03 00 01 04 95 19 03 32"),
    ];
    lines.extend(steps(
        70,
        &[
            (PAUSE_ASK, PAUSE_OFF),
            (SMART_PAUSE_ASK, SMART_PAUSE_OFF),
            (AUTO_ANSWER_ASK, AUTO_ANSWER_OFF),
            (TIMER_ASK, TIMER_15),
            (SIDETONE_ASK, SIDETONE_OFF),
            (SOUND_ASK, SOUND_EQ),
            (EQ_CONFIG_ASK, EQ_CONFIG),
            (PROMPTS_ASK, PROMPTS_VOICE),
            (PROTECTION_ASK, PROTECTION_ON),
            (TAP_ASK, TAP_MEDIUM),
            (CODEC_ASK, CODEC_HD),
        ],
    ));
    lines.extend(steps(81, &TAPS_SPORT));
    lines.extend(steps(87, &[(SUB_EQ, SUBSCRIBED), (BASS_ASK, BASS_ON)]));
    lines
}

// provenance: derived-doc, fagostini/Budkeeper 11046fc docs/SPEC.md L138-L161 (a real Momentum Sport on 3.18.51: the answers, and
// the changes read back and listened to), read 2026-12-25.
#[tokio::test(start_paused = true)]
async fn a_momentum_sport_takes_its_noise_control() {
    let mut lines = sport_start();
    lines.extend([
        (100, "out ff 03 00 02 04 95 1a 00 01 01"),
        (105, ADAPTIVE_ACK),
        (105, MODES_ASK),
        (110, "in ff 03 00 06 04 95 1b 01 01 01 02 00 03 00"),
        (110, "out ff 03 00 01 04 95 18 04 01"),
        (115, "in ff 03 00 00 04 95 19 04"),
        (115, TRANSPARENCY_ASK),
        // the switch follows up to 0.4 s later
        (120, "in ff 03 00 01 04 95 19 05 00"),
        (1120, TRANSPARENCY_ASK),
        (1130, TRANSPARENCY_ON),
        (1130, NOISE_ASK),
        (1140, NOISE_ON),
        (1200, "out ff 03 00 01 04 95 18 02 64"),
        (1205, "in ff 03 00 00 04 95 19 02"),
        (1205, LEVEL_ASK),
        (1210, "in ff 03 00 01 04 95 19 03 64"),
        (1210, "out ff 03 00 01 04 95 26 00 02"),
        (1215, "in ff 03 00 00 04 95 27 00"),
        (1215, TAP_ASK),
        (1220, "in ff 03 00 01 04 95 27 01 02"),
    ]);
    let e = connect(&lines).await;
    assert_eq!(e.state.borrow().model, Some("Momentum Sport"));
    assert_eq!(e.state.borrow().settings, SettingsSupport::CliOnly);
    let wind = |w| Setting::Sennheiser(SennheiserSetting::AntiWind(w));
    assert_eq!(e.set(wind(AntiWind::Max)).await, CONFIRMED);
    assert!(e.set(wind(AntiWind::Auto)).await.is_err());
    // Its level has three steps, by the maker's app (earshot 2da98aa `sennheiser.md` L377).
    let level = |l| Setting::Sennheiser(SennheiserSetting::TransparencyLevel(l));
    let none = ApiError::InvalidValue {
        what: "transparency level",
    };
    assert_eq!(e.set(level(30)).await, Err(none));
    assert_eq!(e.set(switch(Switch::Transparency, true)).await, CONFIRMED);
    sleep(Duration::from_millis(50)).await;
    assert_eq!(e.mode().value(), Some(&NoiseMode::Transparency));
    sleep(Duration::from_millis(10)).await;
    assert_eq!(e.set(level(100)).await, CONFIRMED);
    let tap = Setting::Sennheiser(SennheiserSetting::TapSensitivity(TapSensitivity::Low));
    assert_eq!(e.set(tap).await, CONFIRMED);
    e.check();
}

// ---- opened on 2026-12-26 -----------------------------------------------------------------------

fn sidetone(level: u8) -> Setting {
    Setting::Sennheiser(SennheiserSetting::Sidetone(level))
}

fn sound(mode: SoundMode) -> Setting {
    Setting::Sennheiser(SennheiserSetting::SoundMode(mode))
}

const M5_CURVE: &str = "in ff 03 00 08 04 95 10 82 f8 00 08 12 14 10 08 00";

// provenance: observed by others, a real Momentum 5 on 6.21.5: sidetone, Scharkenberg/Momentum5 0f02671
// Momentum5.Tests/Fixtures/captures/2026-10-15-session3-tier1/frames.json L2968-L3121 (each level sent, with its report) and
// Asfax03L/momentum-5-control ee40f99 docs/MOMENTUM5.md L548-L550 (`0906`); the sound mode, Ariazonaa/momentum-control 48e6dee
// M5/m5-6.21.5-hardware.json L725-L740 (set and read back) and Asfax03L L270-L271.
#[tokio::test(start_paused = true)]
async fn a_momentum_5_takes_sidetone_and_the_sound_mode() {
    let mut lines = m5_start(M5_CURVE);
    lines.extend([
        (100, "out ff 03 00 01 04 95 08 05 04"),
        (105, "in ff 04 00 00 04 95 09 05"),
        (105, SIDETONE_ASK),
        // The report alone would not confirm it.
        (107, "in ff 04 00 01 04 95 08 86 04"),
        (110, "in ff 04 00 01 04 95 09 06 04"),
        (110, "out ff 03 00 02 04 95 08 03 00 02"),
        (115, "in ff 03 00 00 04 95 09 03"),
        (115, SOUND_ASK),
        (120, "in ff 03 00 02 04 95 09 04 00 02"),
    ]);
    let e = connect(&lines).await;
    let r = e.readings();
    assert_eq!(r.sidetone.value(), Some(&WriteState::Confirmed(0)));
    let equalizer = WriteState::Confirmed(SoundMode::Equalizer);
    assert_eq!(r.sound_mode.value(), Some(&equalizer));
    let too_loud = ApiError::InvalidValue {
        what: "sidetone level",
    };
    assert_eq!(e.set(sidetone(5)).await, Err(too_loud));
    for mode in [SoundMode::Off, SoundMode::Personal] {
        assert!(e.set(sound(mode)).await.is_err(), "{mode:?}");
    }
    assert_eq!(e.set(sidetone(4)).await, CONFIRMED);
    assert_eq!(e.set(sound(SoundMode::SpeechClarity)).await, CONFIRMED);
    e.check();
}

// ours: the value before a change can always be put back, so a profile of the maker's app (mode 3: Asfax03L L408-L410, a real
// one) or no mode at all is only shown.
#[tokio::test(start_paused = true)]
async fn a_sound_mode_this_app_cannot_put_back_is_not_left() {
    for (now, mode) in [
        ("in ff 03 00 02 04 95 09 04 00 03", SoundMode::Personal),
        ("in ff 03 00 02 04 95 09 04 00 00", SoundMode::Off),
    ] {
        let mut lines = m5_start(M5_CURVE);
        for (_, frame) in &mut lines {
            if *frame == SOUND_EQ {
                *frame = now;
            }
        }
        let e = connect(&lines).await;
        let shown = e.readings().sound_mode;
        assert_eq!(shown.value(), Some(&WriteState::Confirmed(mode)));
        let set = e.set(sound(SoundMode::Equalizer)).await;
        assert!(matches!(set, Err(ApiError::Refused { .. })), "{set:?}");
        e.check();
    }
}

// provenance: derived-doc, the maker's file for the model (`dc_protocol::sennheiser::rests_on`); the answers are synthetic. A
// setting that is not answered is not changed.
#[tokio::test(start_paused = true)]
async fn a_true_wireless_3_takes_what_it_answers() {
    let lines = [
        (0, MODEL_ASK),
        (10, "in ff 04 00 05 04 95 13 06 4d 54 57 33 00"),
        (10, SUB_BATTERY),
        (15, SUBSCRIBED),
        (15, BATTERY_ASK),
        (20, BATTERY_TW4),
        (20, CHARGING_ASK),
        (25, CHARGING_TW4),
        (25, TRANSPARENCY_ASK),
        (30, TRANSPARENCY_OFF_TW4),
        (30, NOISE_ASK),
        (35, NOISE_ON),
        (35, SUB_NOISE),
        (40, SUBSCRIBED),
        (40, SUB_TRANSPARENCY),
        (45, SUBSCRIBED),
        (45, PAUSE_ASK),
        (50, PAUSE_OFF),
        (50, SMART_PAUSE_ASK),
        (55, "in ff 04 00 00 04 95 09 8d"),
        (55, AUTO_ANSWER_ASK),
        (60, AUTO_ANSWER_OFF),
        (60, TIMER_ASK),
        (65, TIMER_15),
        (65, LEVEL_ASK),
        (66, LEVEL_50),
        (66, SOUND_ASK),
        (67, SOUND_EQ),
        (67, PROMPTS_ASK),
        (68, PROMPTS_VOICE),
        (68, TOUCH_ASK),
        (69, TOUCH_ON),
        (69, LATENCY_ASK),
        (70, LATENCY_OFF),
        (70, CODEC_ASK),
        (71, CODEC_HD),
    ];
    let mut lines = lines.to_vec();
    lines.extend(steps(71, &TAPS));
    lines.extend([
        (100, TO_NOISE_OFF),
        (105, NOISE_ACK),
        (105, NOISE_ASK),
        (110, NOISE_OFF),
        (110, TRANSPARENCY_ASK),
        (115, TRANSPARENCY_OFF_TW4),
    ]);
    let e = connect(&lines).await;
    assert_eq!(e.state.borrow().model, Some("Momentum True Wireless 3"));
    let pause = e.set(switch(Switch::SmartPause, true)).await;
    assert!(
        matches!(pause, Err(ApiError::StateUnknown { .. })),
        "{pause:?}"
    );
    assert!(e.set(sidetone(1)).await.is_err(), "its file has none");
    assert_eq!(e.set(SET_NOISE_OFF).await, CONFIRMED);
    sleep(Duration::from_millis(50)).await;
    e.check();
}

// ---- opened on 2026-12-29 -----------------------------------------------------------------------

// provenance: observed by others, a real Momentum 4: Ariazonaa/momentum-control d838ebb tests/CapturedPackets
// 2026-09-19_fw3.37.3_prompts-set.json L13-L27 and _touch-wear-podcast.json L29-L42, L61-L75, read 2026-12-29.
#[tokio::test(start_paused = true)]
async fn a_momentum_4_takes_prompts_touch_controls_and_the_sound_mode() {
    let mut lines = m4_start();
    lines.extend([
        (100, "out ff 03 00 01 04 95 08 01 01"),
        (105, "in ff 03 00 00 04 95 09 01"),
        (105, PROMPTS_ASK),
        (110, "in ff 03 00 01 04 95 09 02 01"),
        // Off is a lock.
        (110, "out ff 03 00 01 04 95 16 06 01"),
        (115, "in ff 03 00 00 04 95 17 06"),
        (115, TOUCH_ASK),
        (120, "in ff 03 00 01 04 95 17 07 01"),
        (120, "out ff 03 00 02 04 95 08 03 00 02"),
        (125, "in ff 03 00 00 04 95 09 03"),
        (125, SOUND_ASK),
        (130, "in ff 03 00 02 04 95 09 04 00 02"),
    ]);
    let e = connect(&lines).await;
    let r = e.readings();
    assert_eq!(r.touch_controls.value(), Some(&WriteState::Confirmed(true)));
    assert_eq!(r.codec.value(), Some(&Codec::AptXHd));
    let prompts = Setting::Sennheiser(SennheiserSetting::Prompts(Prompts::Tones));
    assert_eq!(e.set(prompts).await, CONFIRMED);
    assert_eq!(e.set(switch(Switch::Touch, false)).await, CONFIRMED);
    assert_eq!(e.set(sound(SoundMode::SpeechClarity)).await, CONFIRMED);
    assert_eq!(
        e.readings().touch_controls.value(),
        Some(&WriteState::Confirmed(false))
    );
    // The maker's app hides low latency on it.
    assert!(e.set(switch(Switch::LowLatency, true)).await.is_err());
    e.check();
}

// provenance: observed by others, a real Momentum 5: the same, M5/m5-6.21.5-immersive.json L41-L49, L101-L114 and
// m5-6.21.5-battery-protection.json L21-L29; the codec `ff`, Scharkenberg/momentum5 212e009 frames.json L999.
#[tokio::test(start_paused = true)]
async fn a_momentum_5_takes_immersive_audio_and_spares_its_battery() {
    let mut lines = m5_start(M5_CURVE);
    lines.extend([
        (100, "out ff 03 00 01 04 95 36 04 00"),
        (105, "in ff 03 00 00 04 95 37 04"),
        (105, IMMERSIVE_ASK),
        (110, "in ff 03 00 01 04 95 37 05 00"),
        (110, "out ff 03 00 01 04 95 36 02 01"),
        (115, "in ff 03 00 00 04 95 37 02"),
        (115, TRACKING_ASK),
        (120, "in ff 03 00 01 04 95 37 03 01"),
        (120, "out ff 03 00 01 04 95 06 0a 00"),
        (125, "in ff 03 00 00 04 95 07 0a"),
        (125, PROTECTION_ASK),
        (130, "in ff 03 00 01 04 95 07 0b 00"),
    ]);
    let e = connect(&lines).await;
    assert_eq!(e.readings().codec.value(), Some(&Codec::None));
    for (which, on) in [
        (Switch::Immersive, false),
        (Switch::HeadTracking, true),
        (Switch::BatteryProtection, false),
    ] {
        assert_eq!(e.set(switch(which, on)).await, CONFIRMED, "{which:?}");
    }
    e.check();
}

// provenance: derived-doc, earshot 2da98aa `sennheiser.md` L451-L460 (the maker's app: `1000` first, then `1001` with the curve in
// `1082`); the answer to `1000` is a real Momentum 4's (stage4-state.json L62), the curve a real HDB 630's.
#[tokio::test(start_paused = true)]
async fn an_accentum_that_knows_the_newer_equalizer_takes_a_band() {
    let mut lines = accentum_start(TRANSPARENCY_ON);
    lines.extend([
        (100, "out ff 03 00 02 04 95 10 01 04 0a"),
        (105, "in ff 03 00 00 04 95 11 01"),
        (110, "in ff 04 00 05 04 95 10 82 00 14 19 0f 0a"),
    ]);
    let e = connect(&lines).await;
    let read = Some(WriteState::Confirmed(vec![0, 20, 25, 15, -20]));
    assert_eq!(curve(&e), read);
    assert_eq!(
        e.readings().bass_boost.value(),
        Some(&WriteState::Confirmed(true))
    );
    assert_eq!(e.set(band(4, 10)).await, CONFIRMED);
    e.check();
}

// Older firmware has another equalizer on the same numbers: refused, or another range, or no answer. Nothing of it is asked for,
// a curve that comes anyway is not shown, and nothing is changed.
#[tokio::test(start_paused = true)]
async fn an_older_equalizer_is_neither_read_nor_changed() {
    for answer in [
        Some("in ff 03 00 01 04 95 11 80 05"),
        Some("in ff 03 00 05 04 95 11 00 03 c4 3c 00 00"),
        Some("in ff 03 00 05 04 95 11 00 05 9c 64 00 00"),
        None,
    ] {
        let mut lines = accentum_start(TRANSPARENCY_ON);
        lines.truncate(lines.len() - 5);
        lines.retain(|(_, frame)| *frame != EQ_CONFIG);
        let at = lines.iter().position(|(_, f)| *f == EQ_CONFIG_ASK).unwrap();
        if let Some(answer) = answer {
            lines.insert(at + 1, (92, answer));
        } else {
            for (time, _) in lines.iter_mut().skip(at + 1) {
                *time += 4999;
            }
        }
        lines.push((6000, CURVE_TW4));
        let e = connect(&lines).await;
        sleep(Duration::from_secs(7)).await;
        let r = e.readings();
        for (what, value) in [
            ("equalizer", r.equalizer.value().is_some()),
            ("bass boost", r.bass_boost.value().is_some()),
        ] {
            assert!(!value, "{what} after {answer:?}");
        }
        assert!(matches!(
            e.set(band(0, 10)).await,
            Err(ApiError::StateUnknown { .. })
        ));
        assert!(e.set(switch(Switch::BassBoost, false)).await.is_err());
        e.check();
    }
}

fn tap(press: Press, action: TapAction) -> Setting {
    Setting::Sennheiser(SennheiserSetting::Tap(press, action))
}

// The tap and its function as in [`TAPS`]; a real Momentum 4 took a change of this form and gave it back.
#[tokio::test(start_paused = true)]
async fn a_tap_is_changed_and_read_back() {
    let mut lines = tw4_start();
    lines.extend([
        (100, "out ff 03 00 03 04 95 16 00 01 04 07"),
        (105, "in ff 03 00 00 04 95 17 00"),
        (105, "out ff 03 00 02 04 95 16 01 01 04"),
        (110, "in ff 03 00 03 04 95 17 01 01 04 07"),
    ]);
    let e = connect(&lines).await;
    let shown = |press| e.readings().taps[&press].value().cloned();
    let known = |action| Some(WriteState::Confirmed(action));
    assert_eq!(e.readings().taps.len(), 8);
    assert_eq!(shown(Press::LeftHold), known(TapAction::VolumeDown));
    // The maker's app has volume on a long press alone.
    let volume = e.set(tap(Press::LeftSingle, TapAction::VolumeUp)).await;
    assert!(volume.is_err(), "{volume:?}");
    assert_eq!(
        e.set(tap(Press::LeftHold, TapAction::Assistant)).await,
        CONFIRMED
    );
    assert_eq!(shown(Press::LeftHold), known(TapAction::Assistant));
    assert_eq!(shown(Press::RightHold), known(TapAction::VolumeUp));
    e.check();
}

#[tokio::test(start_paused = true)]
async fn a_refused_question_is_about_its_own_tap() {
    let mut lines = tw4_start();
    for (_, frame) in &mut lines {
        if *frame == TAPS[1].1 {
            *frame = "in ff 03 00 01 04 95 17 81 05";
        }
    }
    let e = connect(&lines).await;
    let taps = e.readings().taps;
    assert_eq!(taps[&Press::LeftDouble], Reading::Error(ReadError::NoReply));
    assert_eq!(taps.values().filter(|r| r.value().is_some()).count(), 7);
    e.check();
}

// What this app could not put back stays: bass boost on a tap needs a firmware that the app does not read.
#[tokio::test(start_paused = true)]
async fn a_tap_that_could_not_be_put_back_is_not_changed() {
    let e = connect(&sport_start()).await;
    assert_eq!(e.readings().taps.len(), 6, "it has no single tap");
    let set = e.set(tap(Press::RightTriple, TapAction::Next)).await;
    assert!(matches!(set, Err(ApiError::Refused { .. })), "{set:?}");
    e.check();
}

// derived-doc: PairFree 67877f4, data/sennheiser/gaia2.json L506-L690 (the file of the HD 450BT) and docs/sennheiser/PROTOCOL.md L49 (the
// frame, and the status that begins an answer). The answers are synthetic; nobody is known to have tried a change on one.
#[tokio::test(start_paused = true)]
async fn an_hd_450bt_takes_the_sound_mode_and_sidetone() {
    let e = connect_to(
        Some("HD 450BT"),
        &[
            (0, "out ff 01 00 00 04 94 01 82"),
            (5, "in ff 01 00 02 04 94 81 82 00 55"),
            (5, "out ff 01 00 00 04 94 07 86"),
            (10, "in ff 01 00 03 04 94 87 86 00 00 01"),
            (10, "out ff 01 00 00 04 94 07 87"),
            (15, "in ff 01 00 02 04 94 87 87 00 00"),
            (100, "out ff 01 00 01 04 94 07 07 02"),
            (105, "in ff 01 00 01 04 94 87 07 00"),
            (105, "out ff 01 00 00 04 94 07 87"),
            (110, "in ff 01 00 02 04 94 87 87 00 02"),
            (110, "out ff 01 00 02 04 94 07 06 00 02"),
            // refused
            (115, "in ff 01 00 01 04 94 87 06 01"),
        ],
    )
    .await;
    assert_eq!(e.state.borrow().model, Some("HD 450BT"));
    assert_eq!(e.levels(), [(Part::Single, Some(85), None)]);
    let r = e.readings();
    assert_eq!(
        r.sound_mode.value(),
        Some(&WriteState::Confirmed(SoundMode::Equalizer))
    );
    assert!(matches!(r.noise_cancelling, Reading::Unsupported { .. }));
    assert_eq!(e.set(sidetone(2)).await, CONFIRMED);
    assert!(e.set(sidetone(3)).await.is_err());
    assert!(e.set(SET_NOISE_OFF).await.is_err());
    assert_eq!(e.set(sound(SoundMode::SpeechClarity)).await, NOT_CONFIRMED);
    e.check();
}

// The same file L1064-L1240, the IE 80S BT: two vendors, and no battery.
#[tokio::test(start_paused = true)]
async fn an_ie_80s_has_no_battery_and_a_timer_of_its_chip() {
    let e = connect_to(
        Some("IE 80S BT"),
        &[
            (0, "out ff 01 00 00 04 94 06 82"),
            (5, "in ff 01 00 02 04 94 86 82 00 01"),
            (5, "out ff 01 00 00 04 94 06 84"),
            (10, "in ff 01 00 02 04 94 86 84 00 00"),
            (10, "out ff 01 00 00 04 94 07 81"),
            (15, "in ff 01 00 02 04 94 87 81 00 02"),
            (15, "out ff 01 00 01 00 0a 01 89 00"),
            (20, "in ff 01 00 04 00 0a 81 89 00 00 07 08"),
            (20, "out ff 01 00 00 04 94 01 84"),
            (25, "in ff 01 00 02 04 94 81 84 00 05"),
            (100, "out ff 01 00 03 00 0a 01 09 00 0e 10"),
            (105, "in ff 01 00 01 00 0a 81 09 00"),
            (105, "out ff 01 00 01 00 0a 01 89 00"),
            (110, "in ff 01 00 04 00 0a 81 89 00 00 0e 10"),
        ],
    )
    .await;
    assert!(matches!(
        e.state.borrow().battery[0].reading,
        Reading::Unsupported { .. }
    ));
    let r = e.readings();
    assert_eq!(r.smart_pause.value(), Some(&WriteState::Confirmed(true)));
    assert_eq!(r.codec.value(), Some(&Codec::AptXHd));
    let hour = Setting::Sennheiser(SennheiserSetting::AutoPowerOff(PowerOff::Minutes60));
    assert_eq!(e.set(hour).await, CONFIRMED);
    e.check();
}

/// A line with a packet of the Momentum 3 and PXC 550s: `body` is the numbers and the payload. The check is computed bit by bit from the
/// source's words, not by our code (PairFree 67877f47 docs/sennheiser/PROTOCOL.md section 4.10). No byte here has to be escaped.
fn packet(direction: &str, body: &str) -> String {
    let bytes: Vec<u8> = body
        .split(' ')
        .map(|b| u8::from_str_radix(b, 16).unwrap())
        .collect();
    let mut crc = 0xFF_u32;
    for bit in bytes
        .iter()
        .flat_map(|b| (0..8).rev().map(move |i| b >> i & 1))
    {
        let over = (crc >> 7) ^ u32::from(bit);
        crc = (crc << 1 & 0xFF) ^ if over == 1 { 7 } else { 0 };
    }
    let start = "2a eb fe 01 00 01 00 00 00";
    format!(
        "{direction} {start} {:02x} 00 {crc:02x} 00 {body} 2a",
        bytes.len()
    )
}

/// Connects to headphones that say these: milliseconds, direction, body.
async fn connect_with_packets(name: &'static str, lines: &[(u32, &str, &str)]) -> Device {
    let lines: Vec<_> = lines
        .iter()
        .map(|(at, direction, body)| (*at, packet(direction, body)))
        .collect();
    let lines: Vec<_> = lines
        .iter()
        .map(|(at, line)| (*at, line.as_str()))
        .collect();
    connect_to(Some(name), &lines).await
}

const fn picked(pick: Pick, place: u8) -> Setting {
    Setting::Sennheiser(SennheiserSetting::Pick(pick, place))
}

const M3_START: [(u32, &str, &str); 12] = [
    (0, "out", "12 00 03 00"),
    (5, "in", "12 00 03 00 55 00"),
    (5, "out", "17 00 09 00"),
    (10, "in", "17 00 09 00 03 00"),
    (10, "out", "08 00 ef 00 01 00 02 00"),
    (15, "in", "08 00 ef 00 01 00 01"),
    (15, "out", "07 00 05 00"),
    (20, "in", "07 00 05 00 01"),
    (20, "out", "07 00 03 00"),
    (25, "in", "07 00 03 00 00 00"),
    (25, "out", "0a 00 10 00"),
    (30, "in", "0a 00 10 00 0a"),
];

// derived-doc: PairFree 67877f47, data/sennheiser/nautilus.json L8-L530 (the file of the Momentum 3) and docs/sennheiser/PROTOCOL.md section
// 4.10. The answers are synthetic; nobody is known to have tried a change on one.
#[tokio::test(start_paused = true)]
async fn a_momentum_3_is_read_and_changed_one_thing_at_a_time() {
    let mut lines = M3_START.to_vec();
    lines.extend([
        (100, "out", "17 00 08 00 04 00"),
        (105, "in", "17 00 08 00 01"),
        (105, "out", "17 00 09 00"),
        (110, "in", "17 00 09 00 04 00"),
        // smart pause: the change and its answer have the numbers of the question
        (110, "out", "08 00 ef 00 01 00 00 00"),
        (115, "in", "08 00 ef 00 01 00 00"),
        (115, "out", "08 00 ef 00 01 00 02 00"),
        (120, "in", "08 00 ef 00 01 00 00"),
        // so the first answer may still be about the change, and the question goes out once more
        (120, "out", "08 00 ef 00 01 00 02 00"),
        (125, "in", "08 00 ef 00 01 00 00"),
        // tones: 2 here, 1 on the newer ones
        (125, "out", "07 00 01 00 02"),
        (130, "in", "07 00 01 00"),
        (130, "out", "07 00 05 00"),
        (135, "in", "07 00 05 00 02"),
    ]);
    let e = connect_with_packets("MOMENTUM 3", &lines).await;
    assert_eq!(e.state.borrow().model, Some("Momentum 3 Wireless"));
    assert_eq!(e.levels(), [(Part::Single, Some(85), None)]);
    let r = e.readings();
    assert_eq!(
        r.picks[&Pick::NoisePlace].value(),
        Some(&WriteState::Confirmed(2))
    );
    assert_eq!(r.smart_pause.value(), Some(&WriteState::Confirmed(true)));
    assert_eq!(r.codec.value(), Some(&Codec::Aac));
    assert_eq!(r.picks.len(), 2);
    for reading in [&r.transparency, &r.noise_cancelling, &r.bass_boost] {
        assert!(matches!(reading, Reading::Unsupported { .. }));
    }
    assert_eq!(e.set(picked(Pick::NoisePlace, 3)).await, CONFIRMED);
    let pause = |on| Setting::Sennheiser(SennheiserSetting::Switch(Switch::SmartPause, on));
    assert_eq!(e.set(pause(false)).await, CONFIRMED);
    let tones = Setting::Sennheiser(SennheiserSetting::Prompts(Prompts::Tones));
    assert_eq!(e.set(tones).await, CONFIRMED);
    // Not on this model, and no such value.
    for refused in [
        picked(Pick::Sound, 1),
        picked(Pick::NoiseMode, 1),
        picked(Pick::NoisePlace, 4),
        SET_NOISE_OFF,
    ] {
        assert!(e.set(refused).await.is_err(), "{refused:?}");
    }
    e.check();
}

const M3_PAUSE_ASK: &str = "08 00 ef 00 01 00 02 00";
const M3_PAUSE_TO_OFF: &str = "08 00 ef 00 01 00 00 00";
const M3_PAUSE_IS_OFF: &str = "08 00 ef 00 01 00 00";
const M3_PAUSE_IS_ON: &str = "08 00 ef 00 01 00 01";

// The answers have no number of their own, and those to the change and to the question for smart pause look the same: a second answer
// to the change, behind the question, is no value.
#[tokio::test(start_paused = true)]
async fn a_late_answer_to_the_change_of_smart_pause_confirms_nothing() {
    let mut lines = M3_START.to_vec();
    lines.extend([
        (100, "out", M3_PAUSE_TO_OFF),
        (105, "in", M3_PAUSE_IS_OFF),
        (105, "out", M3_PAUSE_ASK),
        (110, "in", M3_PAUSE_IS_OFF),
        (110, "out", M3_PAUSE_ASK),
        // The headphones did not make the change.
        (115, "in", M3_PAUSE_IS_ON),
    ]);
    for at in [1115, 2120, 3125, 4130] {
        lines.push((at, "out", M3_PAUSE_ASK));
        lines.push((at + 5, "in", M3_PAUSE_IS_ON));
    }
    let e = connect_with_packets("MOMENTUM 3", &lines).await;
    let pause = Setting::Sennheiser(SennheiserSetting::Switch(Switch::SmartPause, false));
    assert_eq!(e.set(pause).await, NOT_CONFIRMED);
    let shown = e.readings().smart_pause.value().map(|w| *w.shown());
    assert_eq!(shown, Some(true));
    e.check();
}

// The change gets no answer in time. The next question's first answer may be the change's.
#[tokio::test(start_paused = true)]
async fn an_answer_to_an_unanswered_change_of_smart_pause_is_no_value() {
    let mut lines = M3_START.to_vec();
    lines.push((100, "out", M3_PAUSE_TO_OFF));
    for (at, (_, _, body)) in M3_START.iter().enumerate().filter(|(i, _)| i % 2 == 0) {
        let (at, body) = (6000 + 10 * u32::try_from(at).unwrap(), *body);
        lines.push((at, "out", body));
        let answer = M3_START.iter().skip_while(|l| l.2 != body).nth(1).unwrap();
        if body == M3_PAUSE_ASK {
            lines.push((at + 5, "in", M3_PAUSE_IS_OFF));
            lines.push((at + 5, "out", M3_PAUSE_ASK));
        }
        lines.push((at + 10, "in", answer.2));
    }
    let e = connect_with_packets("MOMENTUM 3", &lines).await;
    let pause = Setting::Sennheiser(SennheiserSetting::Switch(Switch::SmartPause, false));
    assert_eq!(e.set(pause).await, NOT_CONFIRMED);
    e.commands.send(SessionCommand::Refresh).await.unwrap();
    sleep(Duration::from_millis(3000)).await;
    let shown = e.readings().smart_pause.value().map(|w| *w.shown());
    assert_eq!(shown, Some(true));
    e.check();
}

// While the switch on the headphones is off they may take the change and keep their mode: read back, it was not made.
#[tokio::test(start_paused = true)]
async fn a_mode_the_headphones_keep_is_not_confirmed() {
    let mut lines = M3_START.to_vec();
    lines.extend([
        (100, "out", "17 00 08 00 01 00"),
        (105, "in", "17 00 08 00 00"),
    ]);
    for at in [105, 1110, 2115, 3120, 4125] {
        lines.push((at, "out", "17 00 09 00"));
        lines.push((at + 5, "in", "17 00 09 00 03 00"));
    }
    let e = connect_with_packets("MOMENTUM 3", &lines).await;
    assert_eq!(e.set(picked(Pick::NoisePlace, 1)).await, NOT_CONFIRMED);
    assert_eq!(
        e.readings().picks[&Pick::NoisePlace].value(),
        Some(&WriteState::NotConfirmed {
            requested: 1,
            last_confirmed: 2
        })
    );
    e.check();
}

// The same file L531-L1143 (PXC 550): the director's settings are read under its number, and changed only while that sound is on.
#[tokio::test(start_paused = true)]
async fn the_directors_settings_need_the_director() {
    let e = connect_with_packets(
        "PXC 550",
        &[
            (0, "out", "12 00 01 00"),
            (5, "in", "12 00 01 00 10 0e 03 00"),
            (5, "out", "17 00 04 00"),
            (10, "in", "17 00 04 00 01 00"),
            (10, "out", "0a 00 08 00"),
            (15, "in", "0a 00 08 00 01 00"),
            (15, "out", "0a 00 ff 00 08 00 04 00"),
            (20, "in", "0a 00 ff 00 08 00 02 00"),
            (20, "out", "0a 00 ff 00 02 00 04 00"),
            (25, "in", "0a 00 ff 00 02 00 00 00"),
            (25, "out", "0a 00 ff 00 04 00 04 00"),
            (30, "in", "0a 00 ff 00 04 00 07 00"),
            (30, "out", "0a 00 ff 00 0a 00 04 00"),
            (35, "in", "0a 00 ff 00 0a 00 01 00"),
            (35, "out", "0a 00 04 00"),
            (40, "in", "0a 00 04 00 00 00"),
            (40, "out", "08 00 ef 00 01 00 02 00"),
            (45, "in", "08 00 ef 00 01 00 01"),
            (45, "out", "07 00 05 00"),
            (50, "in", "07 00 05 00 00"),
            (50, "out", "07 00 03 00"),
            (55, "in", "07 00 03 00 01 00"),
            (100, "out", "0a 00 07 00 04 00"),
            (105, "in", "0a 00 07 00"),
            (105, "out", "0a 00 08 00"),
            (110, "in", "0a 00 08 00 04 00"),
            (110, "out", "0a 00 ff 00 07 00 04 00 03 00"),
            (115, "in", "0a 00 ff 00 07 00"),
            (115, "out", "0a 00 ff 00 08 00 04 00"),
            (120, "in", "0a 00 ff 00 08 00 03 00"),
        ],
    )
    .await;
    assert_eq!(e.levels(), [(Part::Single, Some(60), None)]);
    let r = e.readings();
    assert_eq!(
        r.picks[&Pick::Boost].value(),
        Some(&WriteState::Confirmed(2))
    );
    assert!(matches!(
        r.picks[&Pick::Reverb],
        Reading::Error(ReadError::InvalidValue { raw: 7, .. })
    ));
    assert!(matches!(r.codec, Reading::Unsupported { .. }));
    assert!(matches!(
        e.set(picked(Pick::Boost, 3)).await,
        Err(ApiError::Refused { .. })
    ));
    assert_eq!(e.set(picked(Pick::Sound, Pick::DIRECTOR)).await, CONFIRMED);
    assert_eq!(e.set(picked(Pick::Boost, 3)).await, CONFIRMED);
    e.check();
}
