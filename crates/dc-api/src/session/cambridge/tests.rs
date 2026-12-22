//! Melomania A100 session tests, replayed in lockstep: a request that is missing, repeated or not
//! expected closes the link and fails the test.
//!
//! derived-doc: every frame is one that Sa1-t/a100-anc-widget documents from a real A100 (see
//! `docs/cambridge-id-audit.md`), read 2026-12-05. The times are ours.

use std::fmt::Write as _;
use std::sync::Arc;
use std::time::Duration;

use dc_core::{DeviceClass, DeviceId, Timestamp, WriteState};
use dc_protocol::cambridge::messages::NoiseControl;
use dc_protocol::model::SPP_UUID;
use dc_transport::{BtAddr, LinkProfile, PairedDevice, RecordedTransport, Transport, parse};
use tokio::sync::oneshot;
use tokio::time::{advance, sleep};

use super::*;
use crate::cambridge::{CambridgeSetting, MODEL};
use crate::session::COMMAND_CAPACITY;
use crate::{Setting, WriteOutcome};

const ADDR: BtAddr = BtAddr([2, 0, 0, 0, 0, 1]);

/// What is sent, and what the earbuds send.
const ASK: &str = "out ff 03 00 00 0b 9e 02 09";
const OFF: &str = "in ff 03 00 01 0b 9e 03 09 00";
const ON: &str = "in ff 03 00 01 0b 9e 03 09 01";
const SET_ON: &str = "out ff 03 00 01 0b 9e 02 08 01";
const SET_ON_ACK: &str = "in ff 03 00 01 0b 9e 03 08 01";
const BATTERY: &str = "in ff 03 00 09 0b 9e 01 03 01 00 00 00 62 64 4e 00 00";
const TO_ANC: &str = "out ff 03 00 01 0b 9e 00 0e 01";
const ANC: &str = "in ff 03 00 01 0b 9e 01 0e 01";
const TO_OFF: &str = "out ff 03 00 01 0b 9e 00 0e 00";
const NOISE_OFF: &str = "in ff 03 00 01 0b 9e 01 0e 00";

const SET_MONO: Setting = Setting::Cambridge(CambridgeSetting::Mono(true));
const SET_ANC: Setting = Setting::Cambridge(CambridgeSetting::NoiseControl(
    NoiseControl::NoiseCancelling,
));
const SET_OFF: Setting = Setting::Cambridge(CambridgeSetting::NoiseControl(NoiseControl::Off));

type Outcome = Result<WriteOutcome, ApiError>;
const CONFIRMED: Outcome = Ok(WriteOutcome::Confirmed);
const NOT_CONFIRMED: Outcome = Ok(WriteOutcome::NotConfirmed);

struct Earbuds {
    transport: RecordedTransport,
    state: watch::Receiver<DeviceSnapshot>,
    commands: mpsc::Sender<SessionCommand>,
}

/// Connects to earbuds that say `lines`: (milliseconds, frame).
async fn connect(lines: &[(u32, &str)]) -> Earbuds {
    let mut text = format!("# provenance: derived-doc\n# model: {MODEL}\n");
    for (at, frame) in lines {
        writeln!(text, "{at} {frame}").unwrap();
    }
    let device = PairedDevice {
        addr: ADDR,
        name: Some(MODEL.to_owned()),
        modalias: None,
        uuids: vec![SPP_UUID],
        connected: true,
        identity_known: true,
    };
    let transport = RecordedTransport::new(device, parse(&text).unwrap());
    let profile = LinkProfile::Rfcomm { service: SPP_UUID };
    let link = transport.open(ADDR, profile).await.unwrap();
    let start = Instant::now();
    let clock = Clock::from_source(Arc::new(move || {
        Timestamp::from_millis(i64::try_from(start.elapsed().as_millis()).unwrap())
    }));
    let mut seed = DeviceSnapshot::not_connected(
        DeviceId::from_bytes([7; 16]),
        None,
        Some(MODEL),
        Some(DeviceClass::Earbuds),
    );
    cambridge_unreadable(&mut seed, &ReadError::NotConnected);
    let (state_tx, state) = watch::channel(seed);
    let (commands, rx) = mpsc::channel(COMMAND_CAPACITY);
    tokio::spawn(run_cambridge(link, clock, state_tx, rx));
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

    fn mono(&self) -> Reading<WriteState<bool>> {
        self.state.borrow().cambridge.clone().unwrap().mono
    }

    /// The last value of mono the earbuds reported on this link.
    fn mono_shown(&self) -> Option<bool> {
        self.mono().value().map(|v| *v.shown())
    }

    fn levels(&self) -> Vec<Option<u8>> {
        let state = self.state.borrow();
        let percent = |b: &Battery| b.percent.get();
        state
            .battery
            .iter()
            .map(|p| p.reading.value().map(percent))
            .collect()
    }

    /// Everything sent was expected, in this order.
    fn check(&self) {
        assert_eq!(self.transport.mismatches(), Vec::<String>::new());
    }
}

#[tokio::test(start_paused = true)]
async fn reads_batteries_and_mono() {
    let e = connect(&[(0, ASK), (10, OFF), (20, BATTERY)]).await;
    assert_eq!(e.levels(), [Some(98), Some(100), Some(78)]);
    let at = |t| Timestamp::from_millis(t);
    let freshness = Freshness::Snapshot { read_at: at(10) };
    let value = WriteState::Confirmed(false);
    assert_eq!(e.mono(), Reading::Value { value, freshness });
    let left = e.state.borrow().battery[0].reading.clone();
    assert!(matches!(
        left,
        Reading::Value { freshness: Freshness::Live { received_at }, .. } if received_at == at(20)
    ));
    e.check();
}

#[tokio::test(start_paused = true)]
async fn silent_earbuds_are_not_reported_and_stay_connected() {
    let e = connect(&[(0, ASK), (9000, BATTERY)]).await;
    assert_eq!(e.mono(), Reading::Error(ReadError::NotReadYet));
    sleep(Duration::from_secs(6)).await;
    assert_eq!(e.mono(), Reading::Error(ReadError::NoReply));
    for part in &e.state.borrow().battery {
        assert_eq!(part.reading, Reading::Error(ReadError::NotReported));
    }
    let unknown = ApiError::StateUnknown {
        feature: "mono setting",
    };
    assert_eq!(e.set(SET_MONO).await, Err(unknown));
    // A message that comes late counts, and silence is no reason to call them gone (rule H6).
    sleep(Duration::from_secs(600)).await;
    assert_eq!(e.levels(), [Some(98), Some(100), Some(78)]);
    let state = e.state.borrow().clone();
    assert!(matches!(state.link, LinkState::Connected { .. }));
    assert_eq!(state.silence, crate::Silence::Answering);
    e.check();
}

#[tokio::test(start_paused = true)]
async fn noise_control_is_confirmed_by_the_same_mode_only() {
    let e = connect(&[
        (0, ASK),
        (10, OFF),
        (50, TO_ANC),
        (60, BATTERY),
        (70, ANC),
        (80, TO_OFF),
        // an old acknowledgement again, and nothing for this change
        (90, ANC),
    ])
    .await;
    assert_eq!(e.set(SET_ANC).await, CONFIRMED);
    sleep(Duration::from_millis(50)).await;
    assert_eq!(e.set(SET_OFF).await, NOT_CONFIRMED);
    let reading = e.state.borrow().cambridge.clone().unwrap().noise_control;
    assert!(matches!(reading, Reading::Unsupported { .. }));
    e.check();
}

#[tokio::test(start_paused = true)]
async fn a_late_acknowledgement_does_not_confirm_a_later_change() {
    let e = connect(&[
        (0, ASK),
        (10, OFF),
        (50, TO_ANC),
        (5100, TO_OFF),
        (10200, TO_ANC),
        // the answers to the first two
        (10300, ANC),
        (10400, NOISE_OFF),
    ])
    .await;
    assert_eq!(e.set(SET_ANC).await, NOT_CONFIRMED);
    assert_eq!(e.set(SET_OFF).await, NOT_CONFIRMED);
    assert_eq!(e.set(SET_ANC).await, NOT_CONFIRMED);
    e.check();

    // With no other mode in between it does not matter which change it answers.
    let e = connect(&[
        (0, ASK),
        (10, OFF),
        (50, TO_ANC),
        (5100, TO_ANC),
        (5200, ANC),
    ])
    .await;
    assert_eq!(e.set(SET_ANC).await, NOT_CONFIRMED);
    assert_eq!(e.set(SET_ANC).await, CONFIRMED);
    e.check();
}

#[tokio::test(start_paused = true)]
async fn mono_is_confirmed_by_reading_it_back() {
    let e = connect(&[
        (0, ASK),
        (10, OFF),
        (50, SET_ON),
        (50, ASK),
        (60, SET_ON_ACK),
        (70, OFF),
        (1070, ASK),
        (1080, ON),
    ])
    .await;
    assert_eq!(e.set(SET_MONO).await, CONFIRMED);
    assert_eq!(e.mono_shown(), Some(true));
    e.check();
}

#[tokio::test(start_paused = true)]
async fn an_acknowledgement_alone_does_not_confirm_mono() {
    let e = connect(&[
        (0, ASK),
        (10, OFF),
        (50, SET_ON),
        (50, ASK),
        (60, SET_ON_ACK),
    ])
    .await;
    assert_eq!(e.set(SET_MONO).await, NOT_CONFIRMED);
    let Reading::Value { value, .. } = e.mono() else {
        panic!("{:?}", e.mono());
    };
    let not_confirmed = WriteState::NotConfirmed {
        requested: true,
        last_confirmed: false,
    };
    assert_eq!(value, not_confirmed);
    e.check();
}

#[tokio::test(start_paused = true)]
async fn earbuds_that_keep_the_old_value_say_so() {
    let mut lines = vec![(0, ASK), (10, OFF), (50, SET_ON)];
    for i in 0..5 {
        lines.extend([(50 + i * 1010, ASK), (60 + i * 1010, OFF)]);
    }
    let e = connect(&lines).await;
    assert_eq!(e.set(SET_MONO).await, NOT_CONFIRMED);
    assert!(matches!(
        e.mono(),
        Reading::Value {
            value: WriteState::NotConfirmed {
                requested: true,
                last_confirmed: false,
            },
            ..
        }
    ));
    e.check();
}

#[tokio::test(start_paused = true)]
async fn an_answer_from_before_the_change_does_not_confirm_mono() {
    let e = connect(&[
        (0, ASK),
        (10, OFF),
        (50, ASK),
        (60, SET_ON),
        (60, ASK),
        // the answer to the refresh, then to the question after the change
        (70, ON),
        (80, OFF),
        (1080, ASK),
        (1090, ON),
    ])
    .await;
    e.commands.send(SessionCommand::Refresh).await.unwrap();
    sleep(Duration::from_millis(10)).await;
    let (outcome, ()) = tokio::join!(e.set(SET_MONO), async {
        sleep(Duration::from_millis(500)).await;
        assert!(matches!(
            e.mono(),
            Reading::Value {
                value: WriteState::Pending { .. },
                ..
            }
        ));
    });
    assert_eq!(outcome, CONFIRMED);
    e.check();
}

#[tokio::test(start_paused = true)]
async fn an_update_nobody_asked_for_is_shown_live() {
    let e = connect(&[(0, ASK), (10, OFF), (100, ON)]).await;
    sleep(Duration::from_millis(100)).await;
    assert!(matches!(
        e.mono(),
        Reading::Value {
            value: WriteState::Confirmed(true),
            freshness: Freshness::Live { .. }
        }
    ));
    e.check();
}

#[tokio::test(start_paused = true)]
async fn one_change_at_a_time_and_only_our_own() {
    let e = connect(&[(0, ASK), (10, OFF), (50, TO_ANC)]).await;
    let (first, second) = tokio::join!(e.set(SET_ANC), async {
        advance(Duration::from_millis(5)).await;
        e.set(SET_MONO).await
    });
    assert_eq!(
        (first, second),
        (NOT_CONFIRMED, Err(ApiError::WritePending))
    );
    let other = ApiError::FeatureNotOnModel {
        feature: "Sony headphone settings",
        model: MODEL,
    };
    assert_eq!(e.set(Setting::Dsee(true)).await, Err(other));
    e.check();
}

#[tokio::test(start_paused = true)]
async fn when_the_link_ends_nothing_stays_current_or_waiting() {
    let mut e = connect(&[(0, ASK), (10, OFF), (20, BATTERY), (50, TO_ANC)]).await;
    let (outcome, ()) = tokio::join!(e.set(SET_ANC), async {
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
    let mono = s.cambridge.unwrap().mono;
    assert!(matches!(&mono, Reading::Value { freshness, .. } if stale(freshness)));
    for part in &s.battery {
        assert!(matches!(&part.reading, Reading::Value { freshness, .. } if stale(freshness)));
    }
}

/// `dcx` reads the app's snapshots and sends it settings over the local connection, as JSON.
#[tokio::test(start_paused = true)]
async fn a_snapshot_and_its_settings_survive_json() {
    let e = connect(&[(0, ASK), (10, ON), (20, BATTERY)]).await;
    assert_eq!(e.levels(), [Some(98), Some(100), Some(78)]);
    assert!(matches!(
        e.mono(),
        Reading::Value {
            value: WriteState::Confirmed(true),
            ..
        }
    ));
    let s = e.state.borrow().clone();
    let json = serde_json::to_string(&s).unwrap();
    assert_eq!(serde_json::from_str::<DeviceSnapshot>(&json).unwrap(), s);
    for setting in [SET_MONO, SET_ANC, SET_OFF] {
        let json = serde_json::to_string(&setting).unwrap();
        assert_eq!(serde_json::from_str::<Setting>(&json).unwrap(), setting);
    }
    e.check();
}
