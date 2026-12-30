//! AirPods session tests, replayed in lockstep: a packet that is missing, repeated or not expected
//! closes the link and fails the test.
//!
//! derived-doc: librepods-org/librepods `docs/AAP Definitions.md` (commit 89356c0, read
//! 2026-12-05) gives the handshake (L9), the request for reports (L41) and a battery report of a
//! real AirPods Pro 2 (L71) verbatim, and the layouts of the noise control (L98) and conversational
//! awareness (L144) reports the other packets are built from; a change is answered with the same
//! packet (L206). steam3d/MagicPodsCore (commit 31714b4) gives the single battery of headphones
//! (`AapBatteryType.h`:11). The times are ours.

use std::fmt::Write as _;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use dc_core::{DeviceClass, DeviceId, Part, Timestamp};
use dc_protocol::airpods::models::{AAP_PSM, AIRPODS_MODELS, AIRPODS_UUID};
use dc_transport::{
    BtAddr, LinkProfile, PairedDevice, RecordedTransport, Transport, TransportError, parse,
};
use tokio::sync::oneshot;
use tokio::time::sleep;

use super::*;
use crate::session::COMMAND_CAPACITY;
use crate::snapshot::SettingsSupport;

mod real_device;
mod tune;

const ADDR: BtAddr = BtAddr([2, 0, 0, 0, 0, 1]);

const HANDSHAKE: &str = "out 00 00 04 00 01 00 02 00 00 00 00 00 00 00 00 00";
const HANDSHAKE_ACK: &str = "in 01 00 04 00";
const NOTIFY: &str = "out 04 00 04 00 0f 00 ff ff ff ff";
/// Right 100% not charging, left 99% charging, case 17% not charging, as an AirPods Pro 2 sent it.
const BATTERY_PRO2: &str = "in 04 00 04 00 04 00 03 02 01 64 02 01 04 01 63 01 01 08 01 11 02 01";
/// Headphones: one battery, 80%, charging.
const BATTERY_MAX: &str = "in 04 00 04 00 04 00 01 01 01 50 01 01";
const NC: &str = "in 04 00 04 00 09 00 0d 02 00 00 00";
const TRANSPARENCY: &str = "in 04 00 04 00 09 00 0d 03 00 00 00";
const ADAPTIVE: &str = "in 04 00 04 00 09 00 0d 04 00 00 00";
const CA_REASON: &str = "the earbuds report it only when they connect, not when it changes";
const UNKNOWN_MODE: &str = "in 04 00 04 00 09 00 0d 09 00 00 00";
const CA_ON: &str = "in 04 00 04 00 09 00 28 01 00 00 00";
const TO_TRANSPARENCY: &str = "out 04 00 04 00 09 00 0d 03 00 00 00";
const TO_OFF: &str = "out 04 00 04 00 09 00 0d 01 00 00 00";

const SET_TRANSPARENCY: Setting =
    Setting::Airpods(AirpodsSetting::NoiseControl(NoiseMode::Transparency));
const SET_NC: Setting = Setting::Airpods(AirpodsSetting::NoiseControl(NoiseMode::NoiseCancelling));
const SET_OFF: Setting = Setting::Airpods(AirpodsSetting::NoiseControl(NoiseMode::Off));
const SET_ADAPTIVE: Setting = Setting::Airpods(AirpodsSetting::NoiseControl(NoiseMode::Adaptive));

type Outcome = Result<WriteOutcome, ApiError>;
const CONFIRMED: Outcome = Ok(WriteOutcome::Confirmed);
const NOT_CONFIRMED: Outcome = Ok(WriteOutcome::NotConfirmed);

fn model(name: &str) -> &'static AirpodsModel {
    AIRPODS_MODELS.iter().find(|m| m.name == name).unwrap()
}

/// The first 270 ms of an AirPods Pro 2 link: handshake, the request, and its reports.
fn pro2_start() -> Vec<(u32, &'static str)> {
    vec![
        (0, HANDSHAKE),
        (10, HANDSHAKE_ACK),
        (250, NOTIFY),
        (260, BATTERY_PRO2),
        (260, NC),
        (260, CA_ON),
    ]
}

struct Device {
    transport: RecordedTransport,
    second: Option<RecordedTransport>,
    reopened: Arc<AtomicUsize>,
    state: watch::Receiver<DeviceSnapshot>,
    commands: mpsc::Sender<SessionCommand>,
}

/// Connects to a device of `name` that says `lines`: (milliseconds, packet).
async fn connect(name: &str, lines: &[(u32, &str)]) -> Device {
    connect_twice(name, lines, None).await
}

/// A transport of `model` that says `lines` on every link opened.
fn transport(model: &AirpodsModel, lines: &[(u32, &str)]) -> RecordedTransport {
    let name = model.name;
    let mut text = format!("# provenance: derived-doc\n# model: {name}\n");
    for (at, packet) in lines {
        writeln!(text, "{at} {packet}").unwrap();
    }
    let device = PairedDevice {
        addr: ADDR,
        name: Some("AirPods".to_owned()),
        modalias: Some(format!("bluetooth:v004Cp{:04X}d0000", model.product_id)),
        uuids: vec![AIRPODS_UUID],
        connected: true,
        identity_known: true,
    };
    RecordedTransport::new(device, parse(&text).unwrap())
}

/// As [`connect`]; `second` is what the next accessory link says, `None` that none opens.
async fn connect_twice(
    name: &str,
    lines: &[(u32, &str)],
    second: Option<&[(u32, &str)]>,
) -> Device {
    let model = model(name);
    let second = second.map(|lines| self::transport(model, lines));
    let again = second.clone();
    let reopened = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&reopened);
    let reopen: Reopen = Box::new(move || {
        count.fetch_add(1, Ordering::SeqCst);
        let again = again.clone();
        Box::pin(async move {
            match again {
                Some(t) => t.open(ADDR, LinkProfile::L2cap { psm: AAP_PSM }).await,
                None => Err(TransportError::NotConnected),
            }
        })
    });
    let transport = self::transport(model, lines);
    let link = transport
        .open(ADDR, LinkProfile::L2cap { psm: AAP_PSM })
        .await
        .unwrap();
    let start = Instant::now();
    let clock = Clock::from_source(Arc::new(move || {
        Timestamp::from_millis(i64::try_from(start.elapsed().as_millis()).unwrap())
    }));
    let mut seed = DeviceSnapshot::not_connected(
        DeviceId::from_bytes([7; 16]),
        None,
        Some(model.name),
        Some(crate::airpods::class(model)),
    );
    airpods_unreadable(&mut seed, model, &ReadError::NotConnected);
    seed.settings = crate::airpods::settings_support(model);
    let (state_tx, state) = watch::channel(seed);
    let (commands, rx) = mpsc::channel(COMMAND_CAPACITY);
    tokio::spawn(run_airpods(link, reopen, clock, model, state_tx, rx));
    sleep(Duration::from_millis(300)).await;
    Device {
        transport,
        second,
        reopened,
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

    fn readings(&self) -> AirpodsReadings {
        self.state.borrow().airpods.clone().unwrap()
    }

    fn noise(&self) -> Option<WriteState<NoiseMode>> {
        self.readings().noise_control.value().cloned()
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
        if let Some(second) = &self.second {
            assert_eq!(second.mismatches(), Vec::<String>::new());
        }
    }
}

#[tokio::test(start_paused = true)]
async fn an_airpods_pro_2_is_read_from_its_reports() {
    let e = connect("AirPods Pro 2nd Gen", &pro2_start()).await;
    {
        let s = e.state.borrow();
        assert_eq!(s.class, Some(DeviceClass::Earbuds));
        assert_eq!(s.settings, SettingsSupport::CliOnly);
        assert!(matches!(s.link, LinkState::Connected { .. }));
    }
    assert_eq!(
        e.levels(),
        [
            (Part::Left, Some(99), Some(true)),
            (Part::Right, Some(100), Some(false)),
            (Part::Case, Some(17), Some(false)),
        ]
    );
    let live = Freshness::Live {
        received_at: Timestamp::from_millis(260),
    };
    let r = e.readings();
    assert_eq!(
        r.noise_control,
        Reading::Value {
            value: WriteState::Confirmed(NoiseMode::NoiseCancelling),
            freshness: live
        }
    );
    // librepods L138: conversational awareness is reported once, after the request for reports,
    // and never when it changes, so a value read at connect cannot be shown as current (rule A1).
    assert_eq!(
        r.conversational_awareness,
        Reading::Unsupported {
            reason: CA_REASON.to_owned()
        }
    );
    e.check();
}

#[tokio::test(start_paused = true)]
async fn headphones_have_one_battery_and_adaptive_is_read() {
    let e = connect(
        "AirPods Max",
        &[
            (0, HANDSHAKE),
            (10, HANDSHAKE_ACK),
            (250, NOTIFY),
            (260, BATTERY_MAX),
            (260, ADAPTIVE),
        ],
    )
    .await;
    assert_eq!(e.levels(), [(Part::Single, Some(80), Some(true))]);
    assert_eq!(e.noise(), Some(WriteState::Confirmed(NoiseMode::Adaptive)));
    assert!(matches!(
        e.readings().conversational_awareness,
        Reading::Unsupported { .. }
    ));
    e.check();
}

#[tokio::test(start_paused = true)]
async fn a_silent_device_is_no_reply_and_stays_connected() {
    let e = connect(
        "AirPods Pro 2nd Gen",
        &[(0, HANDSHAKE), (10, HANDSHAKE_ACK), (250, NOTIFY)],
    )
    .await;
    assert_eq!(
        e.readings().noise_control,
        Reading::Error(ReadError::NotReadYet)
    );
    sleep(Duration::from_millis(5000)).await;
    let s = e.state.borrow().clone();
    assert!(matches!(s.link, LinkState::Connected { .. }));
    for part in &s.battery {
        assert_eq!(part.reading, Reading::Error(ReadError::NoReply));
    }
    let r = s.airpods.unwrap();
    assert_eq!(r.noise_control, Reading::Error(ReadError::NoReply));
    assert_eq!(
        r.conversational_awareness,
        Reading::Unsupported {
            reason: CA_REASON.to_owned()
        }
    );
    e.check();
}

#[tokio::test(start_paused = true)]
async fn a_part_not_connected_has_no_level_and_a_part_left_out_keeps_its_value() {
    let mut lines = pro2_start();
    // the right earbud goes away; then a report of the left earbud alone
    lines.extend([
        (400, "in 04 00 04 00 04 00 01 02 01 ff 04 01"),
        (500, "in 04 00 04 00 04 00 01 04 01 62 02 01"),
    ]);
    let e = connect("AirPods Pro 2nd Gen", &lines).await;
    sleep(Duration::from_millis(300)).await;
    let s = e.state.borrow().clone();
    assert_eq!(
        s.battery[0].reading.value().map(|b| b.percent.get()),
        Some(98)
    );
    assert_eq!(s.battery[1].reading, Reading::Error(ReadError::NotReported));
    assert_eq!(
        s.battery[2].reading,
        Reading::Value {
            value: Battery {
                percent: Percent::new(17).unwrap(),
                charging: Some(false)
            },
            freshness: Freshness::Live {
                received_at: Timestamp::from_millis(260)
            }
        }
    );
    e.check();
}

#[tokio::test(start_paused = true)]
async fn a_battery_report_that_does_not_add_up_is_invalid() {
    let mut lines = pro2_start();
    lines.push((400, "in 04 00 04 00 04 00 02 04 01 50 01 01"));
    let e = connect("AirPods Pro 2nd Gen", &lines).await;
    sleep(Duration::from_millis(200)).await;
    for part in &e.state.borrow().battery {
        assert!(matches!(
            part.reading,
            Reading::Error(ReadError::InvalidValue { raw: 12, .. })
        ));
    }
    e.check();
}

#[tokio::test(start_paused = true)]
async fn a_change_is_confirmed_by_the_report_of_the_mode() {
    let mut lines = pro2_start();
    lines.extend([(400, TO_TRANSPARENCY), (420, TRANSPARENCY)]);
    let e = connect("AirPods Pro 2nd Gen", &lines).await;
    sleep(Duration::from_millis(100)).await;
    let (outcome, ()) = tokio::join!(e.set(SET_TRANSPARENCY), async {
        sleep(Duration::from_millis(10)).await;
        assert!(matches!(
            e.noise(),
            Some(WriteState::Pending {
                requested: NoiseMode::Transparency,
                last_confirmed: NoiseMode::NoiseCancelling,
                ..
            })
        ));
    });
    assert_eq!(outcome, CONFIRMED);
    assert_eq!(
        e.noise(),
        Some(WriteState::Confirmed(NoiseMode::Transparency))
    );
    e.check();
}

#[tokio::test(start_paused = true)]
async fn another_mode_keeps_the_change_waiting_and_ends_it_unconfirmed() {
    let mut lines = pro2_start();
    // the device answers with adaptive, as librepods saw without the features packet
    lines.extend([(400, TO_TRANSPARENCY), (420, ADAPTIVE), (430, UNKNOWN_MODE)]);
    let e = connect("AirPods Pro 2nd Gen", &lines).await;
    sleep(Duration::from_millis(100)).await;
    let (outcome, ()) = tokio::join!(e.set(SET_TRANSPARENCY), async {
        sleep(Duration::from_millis(100)).await;
        assert!(matches!(
            e.noise(),
            Some(WriteState::Pending {
                last_confirmed: NoiseMode::Adaptive,
                ..
            })
        ));
    });
    assert_eq!(outcome, NOT_CONFIRMED);
    assert_eq!(
        e.noise(),
        Some(WriteState::NotConfirmed {
            requested: NoiseMode::Transparency,
            last_confirmed: NoiseMode::Adaptive
        })
    );
    e.check();
}

#[tokio::test(start_paused = true)]
async fn without_a_report_the_change_runs_out() {
    let mut lines = pro2_start();
    lines.push((400, TO_TRANSPARENCY));
    let e = connect("AirPods Pro 2nd Gen", &lines).await;
    sleep(Duration::from_millis(100)).await;
    assert_eq!(e.set(SET_TRANSPARENCY).await, NOT_CONFIRMED);
    assert_eq!(
        e.noise(),
        Some(WriteState::NotConfirmed {
            requested: NoiseMode::Transparency,
            last_confirmed: NoiseMode::NoiseCancelling
        })
    );
    // nothing is sent again
    sleep(Duration::from_secs(30)).await;
    e.check();
}

#[tokio::test(start_paused = true)]
async fn the_mode_the_device_reported_needs_nothing_sent() {
    let e = connect("AirPods Pro 2nd Gen", &pro2_start()).await;
    assert_eq!(e.set(SET_NC).await, CONFIRMED);
    assert_eq!(
        e.noise(),
        Some(WriteState::Confirmed(NoiseMode::NoiseCancelling))
    );
    sleep(Duration::from_secs(1)).await;
    e.check();
}

#[tokio::test(start_paused = true)]
async fn adaptive_off_without_its_setting_and_unknown_state_are_refused() {
    let e = connect("AirPods Pro 2nd Gen", &pro2_start()).await;
    let not_on = |feature| {
        Err(ApiError::FeatureNotOnModel {
            feature,
            model: "AirPods Pro 2nd Gen",
        })
    };
    assert_eq!(e.set(SET_ADAPTIVE).await, not_on("adaptive noise control"));
    // off is a mode there only while a listening mode setting we cannot read is on
    assert_eq!(e.set(SET_OFF).await, not_on("noise control off"));
    e.check();

    // before any report
    let e = connect(
        "AirPods Pro",
        &[(0, HANDSHAKE), (10, HANDSHAKE_ACK), (250, NOTIFY)],
    )
    .await;
    assert_eq!(
        e.set(SET_OFF).await,
        Err(ApiError::StateUnknown {
            feature: "noise control"
        })
    );
    e.check();
}

#[tokio::test(start_paused = true)]
async fn off_is_sent_to_a_model_that_offers_it() {
    let lines = [
        (0, HANDSHAKE),
        (10, HANDSHAKE_ACK),
        (250, NOTIFY),
        (260, NC),
        (400, TO_OFF),
        (410, "in 04 00 04 00 09 00 0d 01 00 00 00"),
    ];
    let e = connect("AirPods Pro", &lines).await;
    sleep(Duration::from_millis(100)).await;
    assert_eq!(e.set(SET_OFF).await, CONFIRMED);
    assert_eq!(e.noise(), Some(WriteState::Confirmed(NoiseMode::Off)));
    e.check();
}

#[tokio::test(start_paused = true)]
async fn a_model_without_noise_control_ignores_its_reports_and_refuses_changes() {
    let e = connect(
        "Beats Flex",
        &[
            (0, HANDSHAKE),
            (10, HANDSHAKE_ACK),
            (250, NOTIFY),
            (260, BATTERY_MAX),
            (260, NC),
        ],
    )
    .await;
    assert_eq!(e.state.borrow().settings, SettingsSupport::ReadingsOnly);
    assert_eq!(e.state.borrow().class, Some(DeviceClass::Other));
    assert!(matches!(
        e.readings().noise_control,
        Reading::Unsupported { .. }
    ));
    assert_eq!(
        e.set(SET_NC).await,
        Err(ApiError::FeatureNotOnModel {
            feature: "noise control",
            model: "Beats Flex"
        })
    );
    e.check();
}

#[tokio::test(start_paused = true)]
async fn one_change_at_a_time_and_only_our_own() {
    let mut lines = pro2_start();
    lines.extend([(400, TO_TRANSPARENCY), (420, TRANSPARENCY)]);
    let e = connect("AirPods Pro 2nd Gen", &lines).await;
    sleep(Duration::from_millis(100)).await;
    let (first, second) = tokio::join!(e.set(SET_TRANSPARENCY), async {
        sleep(Duration::from_millis(5)).await;
        e.set(SET_NC).await
    });
    assert_eq!(first, CONFIRMED);
    assert_eq!(second, Err(ApiError::WritePending));
    let sony = Setting::Dsee(true);
    assert!(matches!(
        e.set(sony).await,
        Err(ApiError::FeatureNotOnModel { .. })
    ));
    e.check();
}

#[tokio::test(start_paused = true)]
async fn when_the_link_ends_nothing_stays_current_or_waiting() {
    let mut lines = pro2_start();
    lines.push((400, TO_TRANSPARENCY));
    let mut e = connect("AirPods Pro 2nd Gen", &lines).await;
    sleep(Duration::from_millis(100)).await;
    let (outcome, ()) = tokio::join!(e.set(SET_TRANSPARENCY), async {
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
    let noise = s.airpods.unwrap().noise_control;
    assert!(matches!(&noise, Reading::Value { freshness, .. } if stale(freshness)));
    for part in &s.battery {
        assert!(matches!(&part.reading, Reading::Value { freshness, .. } if stale(freshness)));
    }
}

// provenance: observed (upstream capture of AirPods Pro 3), GreenPods docs/protocol-research.md:1030-1090
// at cd171e5: a bud taken out is reported as 01 00, then, 0.9 s later and untouched, as 00 01, as the
// role moves to the other bud. 04 is in no source.
#[tokio::test(start_paused = true)]
async fn ear_detection_is_live_and_does_not_flicker_when_the_role_moves() {
    let mut lines = pro2_start();
    lines.extend([
        (400, "in 04 00 04 00 06 00 00 00"),
        (500, "in 04 00 04 00 06 00 01 00"),
        (1400, "in 04 00 04 00 06 00 00 01"),
        (2000, "in 04 00 04 00 06 00 00 04"),
        (3000, "in 04 00 04 00 06 00 02 02"),
    ]);
    let mut e = connect("AirPods Pro 3rd Gen", &lines).await;
    let at = |ms| Freshness::Live {
        received_at: Timestamp::from_millis(ms),
    };
    let ear = |e: &Device| e.readings().ear_detection;
    let value = |value, ms| Reading::Value {
        value,
        freshness: at(ms),
    };
    assert_eq!(ear(&e), Reading::Error(ReadError::NotReadYet));
    sleep(Duration::from_millis(150)).await;
    assert_eq!(ear(&e), value([Placement::InEar, Placement::InEar], 400));
    sleep(Duration::from_millis(100)).await;
    let one_out = [Placement::InEar, Placement::OutOfEar];
    assert_eq!(ear(&e), value(one_out, 500));
    sleep(Duration::from_millis(900)).await;
    assert_eq!(ear(&e), value(one_out, 1400));
    sleep(Duration::from_millis(600)).await;
    assert_eq!(
        ear(&e),
        Reading::Error(ReadError::InvalidValue {
            what: "ear detection",
            raw: 4
        })
    );
    sleep(Duration::from_millis(1000)).await;
    let in_case = [Placement::InCase, Placement::InCase];
    assert_eq!(ear(&e), value(in_case, 3000));
    e.check();

    // the link ends: no longer current
    e.transport.set_connected(false);
    e.state
        .wait_for(|s| matches!(s.link, LinkState::Lost { .. }))
        .await
        .unwrap();
    assert!(matches!(
        ear(&e),
        Reading::Value { value, freshness: Freshness::Stale { .. } } if value == in_case
    ));
}

// No source shows a report before an earbud moves, so its absence is not a missing reply.
#[tokio::test(start_paused = true)]
async fn without_an_ear_detection_report_it_is_not_read_yet() {
    let e = connect("AirPods Pro 2nd Gen", &pro2_start()).await;
    sleep(Duration::from_secs(10)).await;
    assert_eq!(
        e.readings().ear_detection,
        Reading::Error(ReadError::NotReadYet)
    );
    e.check();
}

#[tokio::test(start_paused = true)]
async fn headphones_ignore_an_ear_detection_report() {
    let e = connect(
        "AirPods Max",
        &[
            (0, HANDSHAKE),
            (250, NOTIFY),
            (260, BATTERY_MAX),
            (260, "in 04 00 04 00 06 00 00 00"),
        ],
    )
    .await;
    assert_eq!(
        e.readings().ear_detection,
        Reading::Unsupported {
            reason: "AirPods Max is not known to report ear detection".to_owned()
        }
    );
    e.check();
}

// provenance: derived-upstream, CAPod PodModel.kt:538-545 and MagicPodsCore
// AapPressAndHoldAirPodModeAncCapability.cpp:123 give the Powerbeats Pro 2 noise control; the packets
// are those of every model.
#[tokio::test(start_paused = true)]
async fn powerbeats_pro_2_noise_control_is_changed_once_it_reported_a_mode() {
    let lines = [
        (0, HANDSHAKE),
        (10, HANDSHAKE_ACK),
        (250, NOTIFY),
        (260, NC),
        (400, TO_TRANSPARENCY),
        (420, TRANSPARENCY),
    ];
    let e = connect("Powerbeats Pro 2", &lines).await;
    sleep(Duration::from_millis(100)).await;
    assert_eq!(e.set(SET_TRANSPARENCY).await, CONFIRMED);
    e.check();

    let silent = connect(
        "Powerbeats Pro 2",
        &[(0, HANDSHAKE), (10, HANDSHAKE_ACK), (250, NOTIFY)],
    )
    .await;
    assert_eq!(
        silent.set(SET_TRANSPARENCY).await,
        Err(ApiError::StateUnknown {
            feature: "noise control"
        })
    );
    silent.check();
}

/// `dcx` reads the app's snapshots and sends it settings over the local connection, as JSON.
#[tokio::test(start_paused = true)]
async fn a_snapshot_and_its_settings_survive_json() {
    let e = connect("AirPods Pro 2nd Gen", &pro2_start()).await;
    let s = e.state.borrow().clone();
    let json = serde_json::to_string(&s).unwrap();
    assert_eq!(serde_json::from_str::<DeviceSnapshot>(&json).unwrap(), s);
    let json = serde_json::to_string(&SET_TRANSPARENCY).unwrap();
    assert_eq!(
        serde_json::from_str::<Setting>(&json).unwrap(),
        SET_TRANSPARENCY
    );
    e.check();
}
