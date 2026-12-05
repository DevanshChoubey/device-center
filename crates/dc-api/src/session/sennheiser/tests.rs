//! Sennheiser session tests, replayed in lockstep: a request that is missing, repeated or not
//! expected closes the link and fails the test.
//!
//! derived-doc: skurtz97/momentum-anc docs/protocol.md L72-L80 (a real Momentum 4) gives the model
//! id, battery, change and acknowledgement frames verbatim, and the layouts the other Momentum 4
//! answers are built from; sandrolucy/Sennheiser-MOMENTUM-TW4-widget-gaia-protocol README.md
//! L241-L243 gives the subscription frames verbatim, and L121-L134 the battery and charging layouts
//! the Momentum True Wireless 4 answers are built from (its model id frame is ours). Both read
//! 2026-12-05. The times are ours.

use std::fmt::Write as _;
use std::sync::Arc;
use std::time::Duration;

use dc_core::{DeviceClass, DeviceId, Part, Timestamp, WriteState};
use dc_protocol::sennheiser::models::SENNHEISER_UUID;
use dc_transport::{BtAddr, LinkProfile, PairedDevice, RecordedTransport, Transport, parse};
use tokio::sync::oneshot;
use tokio::time::{advance, sleep};

use super::*;
use crate::sennheiser::{AntiWind, SennheiserSetting};
use crate::session::COMMAND_CAPACITY;
use crate::snapshot::SettingsSupport;
use crate::{Setting, WriteOutcome};

const ADDR: BtAddr = BtAddr([2, 0, 0, 0, 0, 1]);

const MODEL_ASK: &str = "out ff 03 00 00 04 95 12 06";
/// "M4AEBT PRIDE", as a real Momentum 4 sent it.
const MODEL_M4: &str = "in ff 03 00 0d 04 95 13 06 4d 34 41 45 42 54 20 50 52 49 44 45 00";
const MODEL_TW4: &str = "in ff 04 00 05 04 95 13 06 4d 54 57 34 00";
const MODEL_HDB: &str = "in ff 03 00 05 04 95 13 06 48 44 42 54 00";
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

const SET_NOISE_OFF: Setting = Setting::Sennheiser(SennheiserSetting::NoiseCancelling(false));
const SET_ADAPTIVE_OFF: Setting = Setting::Sennheiser(SennheiserSetting::Adaptive(false));

type Outcome = Result<WriteOutcome, ApiError>;
const CONFIRMED: Outcome = Ok(WriteOutcome::Confirmed);
const NOT_CONFIRMED: Outcome = Ok(WriteOutcome::NotConfirmed);

/// The first 60 ms of a Momentum 4 link: model, subscriptions and every value.
fn m4_start() -> Vec<(u32, &'static str)> {
    vec![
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
    ]
}

struct Device {
    transport: RecordedTransport,
    state: watch::Receiver<DeviceSnapshot>,
    commands: mpsc::Sender<SessionCommand>,
}

/// Connects to a device that says `lines`: (milliseconds, frame).
async fn connect(lines: &[(u32, &str)]) -> Device {
    let mut text = format!("# provenance: derived-doc\n# model: {FAMILY_LABEL}\n");
    for (at, frame) in lines {
        writeln!(text, "{at} {frame}").unwrap();
    }
    let device = PairedDevice {
        addr: ADDR,
        name: Some("MOMENTUM 4".to_owned()),
        modalias: None,
        uuids: vec![SENNHEISER_UUID],
        connected: true,
        identity_known: true,
    };
    let transport = RecordedTransport::new(device, parse(&text).unwrap());
    let profile = LinkProfile::Rfcomm {
        service: SENNHEISER_UUID,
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
        None,
    );
    sennheiser_unreadable(&mut seed, &ReadError::NotConnected);
    let (state_tx, state) = watch::channel(seed);
    let (commands, rx) = mpsc::channel(COMMAND_CAPACITY);
    tokio::spawn(run_sennheiser(link, clock, state_tx, rx));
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
        self.state.borrow().sennheiser.clone().unwrap()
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
    assert_eq!(r.anti_wind.value(), Some(&AntiWind::Auto));
    e.check();
}

#[tokio::test(start_paused = true)]
async fn true_wireless_4_reports_three_batteries_and_charging() {
    let e = connect(&[
        (0, MODEL_ASK),
        (10, MODEL_TW4),
        (10, SUB_BATTERY),
        (20, SUBSCRIBED),
        (20, BATTERY_ASK),
        (30, BATTERY_TW4),
        (30, CHARGING_ASK),
        (40, CHARGING_TW4),
    ])
    .await;
    assert_eq!(e.state.borrow().class, Some(DeviceClass::Earbuds));
    assert_eq!(e.state.borrow().settings, SettingsSupport::ReadingsOnly);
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
    assert!(matches!(
        e.readings().noise_cancelling,
        Reading::Unsupported { .. }
    ));
    let refused = e.set(SET_NOISE_OFF).await;
    assert_eq!(
        refused,
        Err(ApiError::FeatureNotOnModel {
            feature: "noise cancelling",
            model: "Momentum True Wireless 4",
        })
    );
    e.check();
}

#[tokio::test(start_paused = true)]
async fn an_unknown_model_is_not_read() {
    let e = connect(&[(0, MODEL_ASK), (10, MODEL_HDB)]).await;
    sleep(Duration::from_secs(10)).await;
    let s = e.state.borrow().clone();
    assert_eq!(s.model, Some(FAMILY_LABEL));
    assert_eq!(s.settings, SettingsSupport::ReadingsOnly);
    assert!(
        matches!(&s.battery[0].reading, Reading::Unsupported { reason } if reason.contains("HDBT"))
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
    assert_eq!(e.noise(), Some(WriteState::Confirmed(true)));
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
    assert_eq!(r.anti_wind.value(), Some(&AntiWind::Auto));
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
    lines.truncate(lines.len() - 1);
    // only mode 2, which is not read
    lines.push((60, "in ff 03 00 02 04 95 1b 01 02 00"));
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
    ]);
    let e = connect(&lines).await;
    sleep(Duration::from_millis(5000)).await;
    e.commands.send(SessionCommand::Refresh).await.unwrap();
    // just after the second question ran out: what the model has is still to be read
    sleep(Duration::from_millis(5005)).await;
    assert_eq!(
        e.state.borrow().battery[0].reading,
        Reading::Error(ReadError::NotReadYet)
    );
    sleep(Duration::from_millis(200)).await;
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

/// `dcx` reads the app's snapshots and sends it settings over the local connection, as JSON.
#[tokio::test(start_paused = true)]
async fn a_snapshot_and_its_settings_survive_json() {
    let e = connect(&m4_start()).await;
    let s = e.state.borrow().clone();
    let json = serde_json::to_string(&s).unwrap();
    assert_eq!(serde_json::from_str::<DeviceSnapshot>(&json).unwrap(), s);
    for setting in [SET_NOISE_OFF, SET_ADAPTIVE_OFF] {
        let json = serde_json::to_string(&setting).unwrap();
        assert_eq!(serde_json::from_str::<Setting>(&json).unwrap(), setting);
    }
    e.check();
}
