//! Edifier session tests, replayed in lockstep: a frame that is missing, repeated or not expected
//! closes the link and fails the test.
//!
//! observed: `tests/fixtures/edifier_x5_pro_observed.txt` (an X5 Pro, firmware 1.0.1, BudsLink
//! pull request 76, 2026-08-17) gives every request, the answers at connect, three noise control
//! changes and the reports that follow them. The other frames are built from those layouts with
//! values and times of ours (their sum bytes computed); the group `10` report is from
//! `HyperEars`' W860NB PRO capture (`docs/edifier-bes-protocol.md` L103, 361d279).

use std::fmt::Write as _;
use std::sync::Arc;
use std::time::Duration;

use dc_core::{DeviceId, Timestamp};
use dc_protocol::edifier::messages::NoiseMode;
use dc_protocol::edifier::models::{EDIFIER_UUID, MANUFACTURER, NOTIFY, WRITE};
use dc_transport::{BtAddr, LinkProfile, PairedDevice, RecordedTransport, Transport, parse};
use tokio::sync::oneshot;
use tokio::time::sleep;

use super::*;
use crate::edifier::edifier_unreadable;
use crate::session::COMMAND_CAPACITY;
use crate::snapshot::SettingsSupport;

const ADDR: BtAddr = BtAddr([2, 0, 0, 0, 0, 1]);
const OBSERVED: &str = include_str!("../../../tests/fixtures/edifier_x5_pro_observed.txt");

const ASK_VERSION: &str = "out aa ec c6 00 00 5c";
const ASK_STATE: &str = "out aa ec f2 00 00 88";
const ASK_NOISE: &str = "out aa ec cc 00 00 62";
const VERSION_101: &str = "in bb ec c6 00 03 a4 a5 a4 5d";
/// Left 100%, right 100%, no case, as the X5 Pro sent it.
const STATE_X5: &str = "in bb ec f2 00 06 a6 c1 c1 a5 a6 b4 c6";
/// No left earbud, right 81%, case 52%.
const STATE_CASE: &str = "in bb ec f2 00 06 a6 a5 f4 91 a7 b4 ca";
/// Left 101%, right 50%.
const STATE_BAD: &str = "in bb ec f2 00 06 a6 c0 97 a5 a6 b4 9b";
const STATE_SHORT: &str = "in bb ec f2 00 03 a6 97 97 70";
const NC: &str = "in bb ec cc 00 02 b2 a4 cb";
const AMBIENT: &str = "in bb ec cc 00 02 b2 a7 ce";
const OFF: &str = "in bb ec cc 00 02 b2 a6 cd";
const MODE_9: &str = "in bb ec cc 00 02 b2 ac d3";
const GROUP_10: &str = "in bb ec cc 00 02 b5 a0 ca";
const ACK_OFF: &str = "in bb ec c1 00 02 b2 a6 c2";
const TO_OFF: &str = "out aa ec c1 00 02 b2 a6 b1";
const TO_AMBIENT: &str = "out aa ec c1 00 02 b2 a7 b2";

const SET_OFF: Setting = Setting::Edifier(EdifierSetting::NoiseControl(NoiseMode::Off));
const SET_AMBIENT: Setting = Setting::Edifier(EdifierSetting::NoiseControl(NoiseMode::Ambient));
const SET_NC: Setting = Setting::Edifier(EdifierSetting::NoiseControl(NoiseMode::NoiseCancelling));

type Outcome = Result<WriteOutcome, ApiError>;
const CONFIRMED: Outcome = Ok(WriteOutcome::Confirmed);
const NOT_CONFIRMED: Outcome = Ok(WriteOutcome::NotConfirmed);

/// The requests at connect and the X5 Pro's answers.
fn start() -> Vec<(u32, &'static str)> {
    vec![
        (0, ASK_VERSION),
        (0, ASK_STATE),
        (0, ASK_NOISE),
        (100, VERSION_101),
        (110, STATE_X5),
        (120, NC),
    ]
}

struct Device {
    transport: RecordedTransport,
    state: watch::Receiver<DeviceSnapshot>,
    opened: Instant,
    commands: mpsc::Sender<SessionCommand>,
}

/// A fixture of `lines`. Frames built from the observed layouts are not themselves observed, so
/// every such fixture is `derived-doc`; only the X5 Pro log replay is `observed`.
fn text_of(lines: &[(u32, &str)]) -> String {
    let mut text = "# provenance: derived-doc\n".to_owned();
    for (at, frame) in lines {
        writeln!(text, "{at} {frame}").unwrap();
    }
    text
}

/// Connects to earbuds that say what `text` replays.
async fn connect_text(text: &str) -> Device {
    let device = PairedDevice {
        addr: ADDR,
        name: Some("EDIFIER X5 Pro".to_owned()),
        modalias: None,
        uuids: vec![EDIFIER_UUID],
        connected: true,
        identity_known: true,
    };
    let transport = RecordedTransport::new(device, parse(text).unwrap());
    let profile = LinkProfile::Gatt {
        claim: dc_protocol::address::AddressClaim::Starts(MANUFACTURER),
        service: None,
        notify: NOTIFY,
        write: WRITE,
        asides: &[],
        discover: true,
    };
    let opened = Instant::now();
    let link = transport.open(ADDR, profile).await.unwrap();
    let start = opened;
    let clock = Clock::from_source(Arc::new(move || {
        Timestamp::from_millis(i64::try_from(start.elapsed().as_millis()).unwrap())
    }));
    let mut seed = DeviceSnapshot::not_connected(
        DeviceId::from_bytes([7; 16]),
        None,
        Some(crate::edifier::FAMILY_LABEL),
        None,
    );
    edifier_unreadable(&mut seed, &ReadError::NotConnected);
    seed.settings = SettingsSupport::CliOnly;
    let (state_tx, state) = watch::channel(seed);
    let (commands, rx) = mpsc::channel(COMMAND_CAPACITY);
    tokio::spawn(run_edifier(link, clock, state_tx, rx));
    sleep(Duration::from_millis(200)).await;
    Device {
        transport,
        state,
        opened,
        commands,
    }
}

async fn connect(lines: &[(u32, &str)]) -> Device {
    connect_text(&text_of(lines)).await
}

impl Device {
    /// Sleeps until `ms` after the link opened, the time base of the fixture's lines.
    async fn sleep_until_ms(&self, ms: u64) {
        let at = self.opened.checked_add(Duration::from_millis(ms)).unwrap();
        tokio::time::sleep_until(at).await;
    }

    async fn set(&self, setting: Setting) -> Outcome {
        let (tx, rx) = oneshot::channel();
        self.commands
            .send(SessionCommand::Set(setting, tx))
            .await
            .unwrap();
        rx.await.unwrap()
    }

    fn noise_reading(&self) -> Reading<WriteState<NoiseMode>> {
        self.state.borrow().edifier.clone().unwrap().noise_control
    }

    fn noise(&self) -> Option<WriteState<NoiseMode>> {
        self.noise_reading().value().cloned()
    }

    fn batteries(&self) -> Vec<(Part, Result<u8, ReadError>)> {
        let state = self.state.borrow();
        state
            .battery
            .iter()
            .map(|p| {
                let level = match &p.reading {
                    Reading::Value { value, .. } => {
                        assert_eq!(value.charging, None, "charging is never read");
                        Ok(value.percent.get())
                    }
                    Reading::Error(e) => Err(e.clone()),
                    Reading::Unsupported { reason } => panic!("{reason}"),
                };
                (p.part, level)
            })
            .collect()
    }

    /// Everything sent was expected, in this order.
    fn check(&self) {
        assert_eq!(self.transport.mismatches(), Vec::<String>::new());
    }
}

#[tokio::test(start_paused = true)]
async fn the_observed_x5_pro_link_is_read_and_each_change_confirmed_by_its_report() {
    let e = connect_text(OBSERVED).await;
    {
        let s = e.state.borrow();
        assert!(matches!(s.link, LinkState::Connected { .. }));
        assert_eq!(
            s.firmware,
            Reading::Value {
                value: "1.0.1".to_owned(),
                freshness: Freshness::Snapshot {
                    read_at: Timestamp::from_millis(119)
                }
            }
        );
    }
    assert_eq!(
        e.batteries(),
        [
            (Part::Left, Ok(100)),
            (Part::Right, Ok(100)),
            (Part::Case, Err(ReadError::NotReported)),
        ]
    );
    assert_eq!(
        e.noise_reading(),
        Reading::Value {
            value: WriteState::Confirmed(NoiseMode::NoiseCancelling),
            freshness: Freshness::Live {
                received_at: Timestamp::from_millis(137)
            }
        }
    );
    // The changes go out when the log has them; each report of the new mode confirms it.
    for (at, setting, mode) in [
        (7464, SET_OFF, NoiseMode::Off),
        (12684, SET_AMBIENT, NoiseMode::Ambient),
        (17312, SET_NC, NoiseMode::NoiseCancelling),
    ] {
        e.sleep_until_ms(at).await;
        assert_eq!(e.set(setting).await, CONFIRMED, "{mode:?}");
        assert_eq!(e.noise(), Some(WriteState::Confirmed(mode)));
    }
    sleep(Duration::from_millis(3000)).await;
    e.check();
}

#[tokio::test(start_paused = true)]
async fn an_answer_without_a_report_asks_once_more_and_that_report_confirms() {
    let mut lines = start();
    lines.extend([
        (1000, TO_OFF),
        (1050, ACK_OFF),
        (1050, ASK_NOISE),
        (1100, OFF),
    ]);
    let e = connect(&lines).await;
    e.sleep_until_ms(1000).await;
    assert_eq!(e.set(SET_OFF).await, CONFIRMED);
    assert_eq!(e.noise(), Some(WriteState::Confirmed(NoiseMode::Off)));
    e.check();
}

#[tokio::test(start_paused = true)]
async fn another_mode_reported_is_not_a_confirmation() {
    let mut lines = start();
    // The answer comes with no report of Off, so the session asks once more.
    lines.extend([
        (1000, TO_OFF),
        (1050, AMBIENT),
        (1060, ACK_OFF),
        (1060, ASK_NOISE),
        (1100, AMBIENT),
    ]);
    let e = connect(&lines).await;
    e.sleep_until_ms(1000).await;
    assert_eq!(e.set(SET_OFF).await, NOT_CONFIRMED);
    // The device said where it is: that is shown, and that the change was not made.
    assert_eq!(
        e.noise(),
        Some(WriteState::NotConfirmed {
            requested: NoiseMode::Off,
            last_confirmed: NoiseMode::Ambient
        })
    );
    e.check();
}

#[tokio::test(start_paused = true)]
async fn a_change_nothing_answers_runs_out() {
    let mut lines = start();
    lines.push((1000, TO_AMBIENT));
    let e = connect(&lines).await;
    e.sleep_until_ms(1000).await;
    assert_eq!(e.set(SET_AMBIENT).await, NOT_CONFIRMED);
    assert!(!matches!(
        e.noise(),
        Some(WriteState::Confirmed(NoiseMode::Ambient))
    ));
    e.check();
}

#[tokio::test(start_paused = true)]
async fn the_mode_already_reported_is_confirmed_without_sending() {
    let e = connect(&start()).await;
    assert_eq!(e.set(SET_NC).await, CONFIRMED);
    sleep(Duration::from_millis(1000)).await;
    e.check();
}

#[tokio::test(start_paused = true)]
async fn a_change_before_any_report_is_refused() {
    let e = connect(&[(0, ASK_VERSION), (0, ASK_STATE), (0, ASK_NOISE)]).await;
    assert_eq!(
        e.set(SET_OFF).await,
        Err(ApiError::StateUnknown {
            feature: "noise control"
        })
    );
    e.check();
}

#[tokio::test(start_paused = true)]
async fn a_silent_device_is_no_reply_and_stays_connected() {
    let e = connect(&[(0, ASK_VERSION), (0, ASK_STATE), (0, ASK_NOISE)]).await;
    assert_eq!(e.noise_reading(), Reading::Error(ReadError::NotReadYet));
    sleep(Duration::from_millis(5000)).await;
    let s = e.state.borrow().clone();
    assert!(matches!(s.link, LinkState::Connected { .. }));
    for part in &s.battery {
        assert_eq!(part.reading, Reading::Error(ReadError::NoReply));
    }
    assert_eq!(s.firmware, Reading::Error(ReadError::NoReply));
    assert_eq!(
        s.edifier.unwrap().noise_control,
        Reading::Error(ReadError::NoReply)
    );
    e.check();
}

#[tokio::test(start_paused = true)]
async fn another_group_is_unsupported_and_never_changed() {
    let mut lines = start();
    lines[5] = (120, GROUP_10);
    let e = connect(&lines).await;
    assert!(matches!(e.noise_reading(), Reading::Unsupported { .. }));
    assert_eq!(
        e.set(SET_OFF).await,
        Err(ApiError::FeatureNotOnModel {
            feature: "noise control",
            model: "Edifier headphones or earbuds"
        })
    );
    sleep(Duration::from_millis(1000)).await;
    e.check();
}

#[tokio::test(start_paused = true)]
async fn an_unknown_mode_and_odd_levels_are_errors_not_values() {
    let e = connect(&[
        (0, ASK_VERSION),
        (0, ASK_STATE),
        (0, ASK_NOISE),
        (110, STATE_BAD),
        (120, MODE_9),
    ])
    .await;
    assert_eq!(
        e.batteries(),
        [
            (
                Part::Left,
                Err(ReadError::InvalidValue {
                    what: "battery level",
                    raw: 101
                })
            ),
            (Part::Right, Ok(50)),
            (Part::Case, Err(ReadError::NotReported)),
        ]
    );
    assert_eq!(
        e.noise_reading(),
        Reading::Error(ReadError::InvalidValue {
            what: "noise control mode",
            raw: 9
        })
    );
    e.check();
}

#[tokio::test(start_paused = true)]
async fn the_earbuds_report_changes_on_their_own_and_a_refresh_asks_again() {
    let mut lines = start();
    lines.extend([
        (1000, STATE_CASE),
        (1000, AMBIENT),
        (2000, ASK_STATE),
        (2000, ASK_NOISE),
        (2050, STATE_SHORT),
        (2050, OFF),
    ]);
    let e = connect(&lines).await;
    e.sleep_until_ms(1100).await;
    assert_eq!(
        e.batteries(),
        [
            (Part::Left, Err(ReadError::NotReported)),
            (Part::Right, Ok(81)),
            (Part::Case, Ok(52)),
        ]
    );
    assert_eq!(e.noise(), Some(WriteState::Confirmed(NoiseMode::Ambient)));
    e.sleep_until_ms(2000).await;
    e.commands.send(SessionCommand::Refresh).await.unwrap();
    sleep(Duration::from_millis(100)).await;
    let what = ReadError::InvalidValue {
        what: "device state length",
        raw: 3,
    };
    assert_eq!(
        e.batteries(),
        [
            (Part::Left, Err(what.clone())),
            (Part::Right, Err(what.clone())),
            (Part::Case, Err(what)),
        ]
    );
    assert_eq!(e.noise(), Some(WriteState::Confirmed(NoiseMode::Off)));
    e.check();
}

#[tokio::test(start_paused = true)]
async fn a_lost_link_leaves_every_value_stale() {
    let e = connect(&start()).await;
    drop(e.commands);
    sleep(Duration::from_millis(100)).await;
    let s = e.state.borrow().clone();
    assert!(matches!(s.link, LinkState::NotConnected { .. }));
    assert!(matches!(
        s.edifier.unwrap().noise_control,
        Reading::Value {
            freshness: Freshness::Stale { .. },
            ..
        }
    ));
    assert!(matches!(
        s.firmware,
        Reading::Value {
            freshness: Freshness::Stale { .. },
            ..
        }
    ));
}

// provenance: derived-doc: edifier-atom-max investigacao-edifier-atom-max.md (b8dd216) L54, L116 and
// edifier-fit900nb docs/fit900nb-protocol.md (259d49b) L197, L280: these models send plain payloads.
// The sum bytes are computed from the layout; the version `01 00 01` is a value of ours.
#[tokio::test(start_paused = true)]
async fn an_unknown_model_that_does_not_scramble_shows_errors_and_is_never_changed() {
    let e = connect(&[
        (0, ASK_VERSION),
        (0, ASK_STATE),
        (0, ASK_NOISE),
        (100, "in bb ec c6 00 03 01 00 01 72"),
        (110, "in bb ec f2 00 06 04 00 00 60 00 00 03"),
        (120, "in bb ec cc 00 03 10 05 07 92"),
    ])
    .await;
    let plain = |raw| ReadError::InvalidValue {
        what: "payload encoding",
        raw,
    };
    assert_eq!(e.state.borrow().firmware, Reading::Error(plain(0x01)));
    assert_eq!(
        e.batteries(),
        [Part::Left, Part::Right, Part::Case].map(|part| (part, Err(plain(0x04))))
    );
    assert_eq!(e.noise_reading(), Reading::Error(plain(0x10)));
    assert_eq!(
        e.set(SET_OFF).await,
        Err(ApiError::StateUnknown {
            feature: "noise control"
        })
    );
    sleep(Duration::from_millis(1000)).await;
    e.check();
}
