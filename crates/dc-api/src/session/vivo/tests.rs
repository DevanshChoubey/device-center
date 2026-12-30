//! vivo session tests, replayed in lockstep: a request that is missing, repeated or not expected
//! closes the link and fails the test.
//!
//! provenance: derived-doc, all read 2026-12-21. vivo TWS 4: `tests/fixtures/vivo_tws_4_init_derived.txt`
//! (its header names the sources), and the read-back of a change from ex1side/vivo-tws
//! docs/superpowers/specs/2026-12-07-vivo-tws-design.md L69-L76 at 1394938. vivo TWS 5:
//! Star-ZER0/Pods-Protocol-Reverse-Engineering handmade/vivo-Protocol.txt L7-L20 at 7c5c566. vivo TWS
//! Air3 Pro: silverpoetry/HyperEars docs/vivo-tws-air3-pro-protocol.md L19-L24 at 4b5ab1a. The values
//! that a change ends on, the error status and the times are ours. The equalizer, game mode and wear
//! detection of the TWS 5 and the wear detection of the Air3 Pro: the maker's app, read 2026-12-25
//! (`dc_protocol::vivo::guard::WRITES` has the places), in the layout of the captured frames.

use std::fmt::Write as _;
use std::sync::Arc;
use std::time::Duration;

use dc_core::{DeviceId, Part, Timestamp, WriteState};
use dc_protocol::vivo::models::{VIVO_UUID, model_by_name};
use dc_transport::{BtAddr, LinkProfile, PairedDevice, RecordedTransport, Transport, parse};
use tokio::sync::oneshot;
use tokio::time::sleep;

use super::*;
use crate::session::COMMAND_CAPACITY;
use crate::snapshot::SettingsSupport;
use crate::vivo::{EqPreset, NoiseLevel, NoiseMode, Place, Places, TransparencyKind, VivoSetting};
use crate::{Setting, WriteOutcome};

const ADDR: BtAddr = BtAddr([2, 0, 0, 0, 0, 1]);
const TWS_4: &str = include_str!("../../../tests/fixtures/vivo_tws_4_init_derived.txt");

const HELLO: &str = "out ff 04 00 00 00 0a 03 00";
const HELLO_BACK: &str = "in ff 03 00 04 00 0a 83 00 00 03 03 01";
const BATTERY: &str = "out ff 04 00 00 00 1b 02 07";
const BATTERY_83: &str = "in ff 03 00 05 00 1b 82 07 00 53 52 5f 00";
const MODEL: &str = "out ff 03 00 00 00 1b 02 1b";
const MODEL_TWS_4: &str =
    "in ff 03 00 12 00 1b 82 1b 00 08 44 50 44 32 33 32 37 41 07 51 43 43 33 30 38 31";
const NOISE: &str = "out ff 03 00 00 00 1b 02 30";
const NOISE_OFF: &str = "in ff 03 00 04 00 1b 82 30 00 01 01 01";
const NOISE_ON: &str = "in ff 03 00 04 00 1b 82 30 00 00 01 01";
const TO_NOISE_ON: &str = "out ff 03 00 03 00 1b 01 30 00 01 01";
const NOISE_ACK: &str = "in ff 03 00 04 00 1b 81 30 00 00 01 01";
const NOISE_REFUSED: &str = "in ff 03 00 01 00 1b 81 30 01";

type Outcome = Result<WriteOutcome, ApiError>;
const CONFIRMED: Outcome = Ok(WriteOutcome::Confirmed);
const NOT_CONFIRMED: Outcome = Ok(WriteOutcome::NotConfirmed);

const fn noise(mode: NoiseMode) -> Setting {
    Setting::Vivo(VivoSetting::NoiseControl(mode))
}

struct Device {
    transport: RecordedTransport,
    state: watch::Receiver<DeviceSnapshot>,
    commands: mpsc::Sender<SessionCommand>,
}

/// Connects to `name`, which says `text` and then `lines`: (milliseconds, frame).
async fn connect_to(name: &str, text: &str, lines: &[(u32, &str)]) -> Device {
    let model = model_by_name(name).unwrap();
    let mut text = text.to_owned();
    for (at, frame) in lines {
        writeln!(text, "{at} {frame}").unwrap();
    }
    let device = PairedDevice {
        addr: ADDR,
        name: Some(name.to_owned()),
        modalias: None,
        uuids: vec![VIVO_UUID],
        connected: true,
        identity_known: true,
    };
    let transport = RecordedTransport::new(device, parse(&text).unwrap());
    let profile = LinkProfile::Rfcomm { service: VIVO_UUID };
    let link = transport.open(ADDR, profile).await.unwrap();
    let start = Instant::now();
    let clock = Clock::from_source(Arc::new(move || {
        Timestamp::from_millis(i64::try_from(start.elapsed().as_millis()).unwrap())
    }));
    let id = DeviceId::from_bytes([7; 16]);
    let mut seed = DeviceSnapshot::not_connected(id, None, Some(model.name), None);
    vivo_unreadable(&mut seed, model, &ReadError::NotConnected);
    let (state_tx, state) = watch::channel(seed);
    let (commands, rx) = mpsc::channel(COMMAND_CAPACITY);
    tokio::spawn(run_vivo(link, model, clock, state_tx, rx));
    sleep(Duration::from_millis(200)).await;
    Device {
        transport,
        state,
        commands,
    }
}

/// A TWS 4 that is read, then says `lines`.
async fn tws_4(lines: &[(u32, &str)]) -> Device {
    connect_to("vivo TWS 4", TWS_4, lines).await
}

/// A device that says only `lines`.
async fn connect(name: &str, lines: &[(u32, &str)]) -> Device {
    let head = format!("# provenance: derived-doc\n# model: {name}\n");
    connect_to(name, &head, lines).await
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

    fn readings(&self) -> VivoReadings {
        self.state.borrow().vivo.clone().unwrap()
    }

    fn noise(&self) -> Option<WriteState<NoiseMode>> {
        self.readings().noise_control.value().cloned()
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
async fn a_tws_4_is_read_and_asked_for_reports() {
    let e = tws_4(&[]).await;
    assert_eq!(
        e.levels(),
        [
            (Part::Left, Some(100)),
            (Part::Right, Some(95)),
            (Part::Case, None)
        ]
    );
    let s = e.state.borrow().clone();
    assert_eq!(s.settings, SettingsSupport::CliOnly);
    assert_eq!(s.battery[2].reading, Reading::Error(ReadError::NotReported));
    assert_eq!(
        s.firmware,
        Reading::Value {
            value: "2.60.1".to_owned(),
            freshness: Freshness::Live {
                received_at: Timestamp::from_millis(140)
            }
        }
    );
    let v = s.vivo.unwrap();
    assert_eq!(
        v.noise_control,
        Reading::Value {
            value: WriteState::Confirmed(NoiseMode::Off),
            freshness: Freshness::Snapshot {
                read_at: Timestamp::from_millis(40)
            }
        }
    );
    assert_eq!(
        v.noise_level.value(),
        Some(&WriteState::Confirmed(NoiseLevel::Mild))
    );
    assert_eq!(
        v.transparency.value(),
        Some(&WriteState::Confirmed(TransparencyKind::Standard))
    );
    assert_eq!(
        v.equalizer.value(),
        Some(&WriteState::Confirmed(EqPreset::Bass))
    );
    assert_eq!(v.game_mode.value(), Some(&WriteState::Confirmed(true)));
    assert_eq!(v.wear_detection.value(), Some(&WriteState::Confirmed(true)));
    assert_eq!(
        v.places.value(),
        Some(&Places {
            left: Place::Out,
            right: Place::Worn
        })
    );
    e.check();
}

#[tokio::test(start_paused = true)]
async fn a_change_of_the_mode_carries_the_levels_back_and_is_read_back() {
    let e = tws_4(&[
        (200, TO_NOISE_ON),
        // A report nobody asked for confirms nothing, and neither does the acknowledgement.
        (205, NOISE_ON),
        (210, NOISE_ACK),
        (210, NOISE),
        (400, NOISE_ON),
    ])
    .await;
    let (outcome, ()) = tokio::join!(e.set(noise(NoiseMode::NoiseCancelling)), async {
        sleep(Duration::from_millis(100)).await;
        assert!(matches!(e.noise(), Some(WriteState::Pending { .. })));
    });
    assert_eq!(outcome, CONFIRMED);
    assert_eq!(
        e.noise(),
        Some(WriteState::Confirmed(NoiseMode::NoiseCancelling))
    );
    e.check();
}

#[tokio::test(start_paused = true)]
async fn earbuds_that_only_acknowledge_have_not_changed() {
    let mut lines = vec![(200, TO_NOISE_ON), (210, NOISE_ACK)];
    for i in 0..5 {
        lines.extend([(210 + i * 1010, NOISE), (220 + i * 1010, NOISE_OFF)]);
    }
    let e = tws_4(&lines).await;
    assert_eq!(
        e.set(noise(NoiseMode::NoiseCancelling)).await,
        NOT_CONFIRMED
    );
    assert_eq!(
        e.noise(),
        Some(WriteState::NotConfirmed {
            requested: NoiseMode::NoiseCancelling,
            last_confirmed: NoiseMode::Off,
        })
    );
    e.check();
}

#[tokio::test(start_paused = true)]
async fn a_change_refused_or_never_answered_is_not_confirmed() {
    let kept = Some(WriteState::NotConfirmed {
        requested: NoiseMode::NoiseCancelling,
        last_confirmed: NoiseMode::Off,
    });
    for lines in [
        &[(200, TO_NOISE_ON), (210, NOISE_REFUSED)][..],
        &[(200, TO_NOISE_ON)],
    ] {
        let e = tws_4(lines).await;
        assert_eq!(
            e.set(noise(NoiseMode::NoiseCancelling)).await,
            NOT_CONFIRMED
        );
        assert_eq!(e.noise(), kept);
        // Sent once.
        sleep(Duration::from_secs(20)).await;
        e.check();
    }
}

#[tokio::test(start_paused = true)]
async fn a_level_changes_only_in_its_mode() {
    let e = tws_4(&[
        (150, NOISE_ON),
        (200, "out ff 03 00 03 00 1b 01 30 00 05 01"),
        (210, "in ff 03 00 04 00 1b 81 30 00 00 05 01"),
        (210, NOISE),
        (220, "in ff 03 00 04 00 1b 82 30 00 00 05 01"),
    ])
    .await;
    assert_eq!(
        e.set(Setting::Vivo(VivoSetting::Transparency(
            TransparencyKind::Voice
        )))
        .await,
        Err(ApiError::Refused {
            reason: "the kind of transparency can be changed only while transparency is on",
        })
    );
    assert_eq!(
        e.set(Setting::Vivo(VivoSetting::NoiseLevel(NoiseLevel::Unknown(
            4
        ))))
        .await,
        Err(ApiError::InvalidValue {
            what: "noise cancelling level",
        })
    );
    assert_eq!(
        e.set(Setting::Vivo(VivoSetting::NoiseLevel(NoiseLevel::Plane)))
            .await,
        CONFIRMED
    );
    assert_eq!(
        e.readings().noise_level.value(),
        Some(&WriteState::Confirmed(NoiseLevel::Plane))
    );
    e.check();
}

#[tokio::test(start_paused = true)]
async fn a_level_nobody_knows_is_shown_and_never_sent_back() {
    let e = tws_4(&[(150, "in ff 03 00 04 00 1b 82 30 00 01 04 01")]).await;
    assert_eq!(
        e.readings().noise_level.value(),
        Some(&WriteState::Confirmed(NoiseLevel::Unknown(4)))
    );
    assert!(matches!(
        e.set(noise(NoiseMode::NoiseCancelling)).await,
        Err(ApiError::Refused { .. })
    ));
    e.check();
}

#[tokio::test(start_paused = true)]
async fn the_other_settings_are_read_back_too() {
    let e = tws_4(&[
        (200, "out ff 03 00 01 00 1b 01 18 05"),
        (210, "in ff 03 00 02 00 1b 81 18 00 05"),
        (210, "out ff 03 00 00 00 1b 02 18"),
        (220, "in ff 03 00 02 00 1b 82 18 00 05"),
        (220, "out ff 03 00 01 00 1b 01 51 00"),
        (230, "in ff 03 00 02 00 1b 81 51 00 00"),
        (230, "out ff 03 00 00 00 1b 02 51"),
        (240, "in ff 03 00 02 00 1b 82 51 00 00"),
        (240, "out ff 03 00 01 00 1b 01 03 00"),
        (250, "in ff 03 00 02 00 1b 81 03 00 00"),
        (250, "out ff 03 00 00 00 1b 02 03"),
        (260, "in ff 03 00 02 00 1b 82 03 00 00"),
    ])
    .await;
    for setting in [
        VivoSetting::Equalizer(EqPreset::Audiobook),
        VivoSetting::GameMode(false),
        VivoSetting::WearDetection(false),
    ] {
        assert_eq!(e.set(Setting::Vivo(setting)).await, CONFIRMED);
    }
    // The preset only the TWS 5 Hi-Fi has is refused before anything is sent.
    assert_eq!(
        e.set(Setting::Vivo(VivoSetting::Equalizer(EqPreset::MasterHiFi)))
            .await,
        Err(ApiError::InvalidValue { what: "equalizer" })
    );
    e.check();
}

#[expect(clippy::too_many_lines, reason = "one row per frame")]
#[tokio::test(start_paused = true)]
async fn a_tws_5_is_asked_the_version_4_way() {
    let e = connect(
        "vivo TWS 5",
        &[
            (0, HELLO),
            (10, HELLO_BACK),
            (10, BATTERY),
            (20, BATTERY_83),
            (20, "out ff 04 00 00 00 1b 02 1b"),
            (
                30,
                "in ff 04 00 12 00 1b 82 1b 00 08 44 50 44 32 35 32 33 41 07 51 43 43 33 30 38 31",
            ),
            (30, "out ff 04 00 01 00 1b 02 30 00"),
            (40, "in ff 04 00 04 00 1b 82 30 00 00 03 01"),
            // equalizer, game mode, wear detection and where the earbuds are
            (40, "out ff 04 00 00 00 1b 02 18"),
            (50, "in ff 04 00 02 00 1b 82 18 00 00"),
            (50, "out ff 04 00 00 00 1b 02 51"),
            (60, "in ff 04 00 02 00 1b 82 51 00 00"),
            (60, "out ff 04 00 00 00 1b 02 03"),
            (70, "in ff 04 00 02 00 1b 82 03 00 01"),
            (70, "out ff 04 00 00 00 1b 02 0d"),
            (80, "in ff 04 00 02 00 1b 82 0d 00 0c"),
            (200, "out ff 04 00 03 00 1b 01 30 02 03 01"),
            (210, "in ff 04 00 04 00 1b 81 30 00 02 03 01"),
            (210, "out ff 04 00 01 00 1b 02 30 00"),
            (220, "in ff 04 00 04 00 1b 82 30 00 02 03 01"),
            // voices, then back to noise cancelling with both presets kept, then the level "bus"
            (220, "out ff 04 00 03 00 1b 01 30 02 03 02"),
            (230, "in ff 04 00 04 00 1b 81 30 00 02 03 02"),
            (230, "out ff 04 00 01 00 1b 02 30 00"),
            (240, "in ff 04 00 04 00 1b 82 30 00 02 03 02"),
            (240, "out ff 04 00 03 00 1b 01 30 00 03 02"),
            (250, "in ff 04 00 04 00 1b 81 30 00 00 03 02"),
            (250, "out ff 04 00 01 00 1b 02 30 00"),
            (260, "in ff 04 00 04 00 1b 82 30 00 00 03 02"),
            (260, "out ff 04 00 03 00 1b 01 30 00 07 02"),
            (270, "in ff 04 00 04 00 1b 81 30 00 00 07 02"),
            (270, "out ff 04 00 01 00 1b 02 30 00"),
            (280, "in ff 04 00 04 00 1b 82 30 00 00 07 02"),
            // the preset for audiobooks, game mode on, wear detection off
            (280, "out ff 04 00 01 00 1b 01 18 05"),
            (290, "in ff 04 00 02 00 1b 81 18 00 05"),
            (290, "out ff 04 00 00 00 1b 02 18"),
            (300, "in ff 04 00 02 00 1b 82 18 00 05"),
            (300, "out ff 04 00 01 00 1b 01 51 01"),
            (310, "in ff 04 00 02 00 1b 81 51 00 01"),
            (310, "out ff 04 00 00 00 1b 02 51"),
            (320, "in ff 04 00 02 00 1b 82 51 00 01"),
            (320, "out ff 04 00 01 00 1b 01 03 00"),
            (330, "in ff 04 00 02 00 1b 81 03 00 00"),
            (330, "out ff 04 00 00 00 1b 02 03"),
            (340, "in ff 04 00 02 00 1b 82 03 00 00"),
        ],
    )
    .await;
    let v = e.readings();
    assert!(matches!(
        v.noise_level,
        Reading::Value {
            value: WriteState::Confirmed(NoiseLevel::Adaptive),
            ..
        }
    ));
    assert!(matches!(
        v.equalizer,
        Reading::Value {
            value: WriteState::Confirmed(EqPreset::Standard),
            ..
        }
    ));
    assert_eq!(
        e.state.borrow().firmware,
        Reading::Error(ReadError::NotReported)
    );
    assert_eq!(e.set(noise(NoiseMode::Transparency)).await, CONFIRMED);
    for setting in [
        VivoSetting::Transparency(TransparencyKind::Voice),
        VivoSetting::NoiseControl(NoiseMode::NoiseCancelling),
        VivoSetting::NoiseLevel(NoiseLevel::Bus),
        VivoSetting::Equalizer(EqPreset::Audiobook),
        VivoSetting::GameMode(true),
        VivoSetting::WearDetection(false),
    ] {
        assert_eq!(e.set(Setting::Vivo(setting)).await, CONFIRMED);
    }
    e.check();
}

#[tokio::test(start_paused = true)]
async fn an_air3_pro_gets_its_fixed_bytes() {
    let e = connect(
        "vivo TWS Air3 Pro",
        &[
            (0, HELLO),
            (10, HELLO_BACK),
            (10, BATTERY),
            (20, BATTERY_83),
            (20, MODEL),
            (
                30,
                "in ff 03 00 12 00 1b 82 1b 00 08 44 50 44 32 34 33 31 41 07 51 43 43 33 30 38 31",
            ),
            (30, NOISE),
            (40, "in ff 03 00 04 00 1b 82 30 00 01 04 00"),
            (40, "out ff 03 00 00 00 1b 02 18"),
            (50, "in ff 03 00 02 00 1b 82 18 00 01"),
            (50, "out ff 03 00 00 00 1b 02 51"),
            (60, "in ff 03 00 02 00 1b 82 51 00 00"),
            (60, "out ff 03 00 00 00 1b 02 03"),
            (70, "in ff 03 00 02 00 1b 82 03 00 01"),
            (70, "out ff 03 00 00 00 1b 02 0d"),
            (80, "in ff 03 00 02 00 1b 82 0d 00 0c"),
            (200, "out ff 03 00 03 00 1b 01 30 02 04 00"),
            (210, "in ff 03 00 04 00 1b 81 30 00 02 04 00"),
            (210, NOISE),
            (220, "in ff 03 00 04 00 1b 82 30 00 02 04 00"),
            // game mode on: taken, then read back
            (220, "out ff 03 00 01 00 1b 01 51 01"),
            (230, "in ff 03 00 02 00 1b 81 51 00 01"),
            (230, "out ff 03 00 00 00 1b 02 51"),
            (240, "in ff 03 00 02 00 1b 82 51 00 01"),
        ],
    )
    .await;
    assert_eq!(
        e.levels(),
        [
            (Part::Left, Some(83)),
            (Part::Right, Some(82)),
            (Part::Case, Some(95))
        ]
    );
    // The two bytes after the mode are no level here.
    assert!(matches!(
        e.readings().noise_level,
        Reading::Unsupported { .. }
    ));
    assert_eq!(e.set(noise(NoiseMode::Transparency)).await, CONFIRMED);
    assert_eq!(
        e.set(Setting::Vivo(VivoSetting::GameMode(true))).await,
        CONFIRMED
    );
    e.check();
}

#[tokio::test(start_paused = true)]
async fn another_model_code_ends_the_requests() {
    let e = connect(
        "vivo TWS 3e",
        &[
            (0, HELLO),
            (10, HELLO_BACK),
            (10, BATTERY),
            (20, BATTERY_83),
            (20, MODEL),
            (30, MODEL_TWS_4),
            // Nothing it says after that is shown.
            (50, NOISE_ON),
            (60, BATTERY_83),
        ],
    )
    .await;
    let s = e.state.borrow().clone();
    assert_eq!(s.settings, SettingsSupport::NotSupported);
    for part in &s.battery {
        assert!(
            matches!(&part.reading, Reading::Unsupported { reason } if reason.contains("another model"))
        );
    }
    assert!(matches!(
        s.vivo.unwrap().noise_control,
        Reading::Unsupported { .. }
    ));
    assert!(e.set(noise(NoiseMode::Off)).await.is_err());
    e.commands.send(SessionCommand::Refresh).await.unwrap();
    sleep(Duration::from_secs(10)).await;
    assert!(matches!(e.state.borrow().link, LinkState::Connected { .. }));
    e.check();
}

#[tokio::test(start_paused = true)]
async fn earbuds_that_do_not_greet_are_sent_nothing_more() {
    let e = connect("vivo TWS 4", &[(0, HELLO)]).await;
    sleep(Duration::from_secs(60)).await;
    let s = e.state.borrow().clone();
    assert!(matches!(s.link, LinkState::Connected { .. }));
    assert_eq!(s.battery[0].reading, Reading::Error(ReadError::NoReply));
    assert_eq!(s.firmware, Reading::Error(ReadError::NoReply));
    let v = s.vivo.unwrap();
    assert_eq!(v.noise_control, Reading::Error(ReadError::NoReply));
    assert_eq!(v.places, Reading::Error(ReadError::NoReply));
    assert_eq!(
        e.set(noise(NoiseMode::Off)).await,
        Err(ApiError::StateUnknown {
            feature: "noise control",
        })
    );
    e.check();
}

#[tokio::test(start_paused = true)]
async fn the_name_stands_when_the_model_question_is_not_answered() {
    let e = connect(
        "vivo TWS Air3 Pro",
        &[
            (0, HELLO),
            (10, HELLO_BACK),
            (10, BATTERY),
            (20, BATTERY_83),
            (20, MODEL),
            (5020, NOISE),
            (5030, "in ff 03 00 04 00 1b 82 30 00 01 04 00"),
            (5030, "out ff 03 00 00 00 1b 02 18"),
            (10_030, "out ff 03 00 00 00 1b 02 51"),
            (15_030, "out ff 03 00 00 00 1b 02 03"),
            (20_030, "out ff 03 00 00 00 1b 02 0d"),
        ],
    )
    .await;
    // Not shown before the model is checked.
    assert_eq!(e.noise(), None);
    sleep(Duration::from_secs(20)).await;
    assert_eq!(e.noise(), Some(WriteState::Confirmed(NoiseMode::Off)));
    assert_eq!(e.readings().equalizer, Reading::Error(ReadError::NoReply));
    e.check();
}

#[tokio::test(start_paused = true)]
async fn a_closed_session_leaves_stale_values() {
    let e = tws_4(&[]).await;
    e.commands.send(SessionCommand::Close).await.unwrap();
    sleep(Duration::from_millis(50)).await;
    let s = e.state.borrow().clone();
    assert!(matches!(s.link, LinkState::NotConnected { .. }));
    assert!(matches!(
        s.vivo.unwrap().noise_control,
        Reading::Value {
            freshness: Freshness::Stale { .. },
            ..
        }
    ));
}

// The questions go one at a time after the greeting, each with its own 5 s; after a greeting that
// came too late the readings are awaited again.
#[tokio::test(start_paused = true)]
async fn the_readings_are_awaited_after_a_late_greeting() {
    let e = connect(
        "vivo TWS Air3 Pro",
        &[
            (0, HELLO),
            (6000, HELLO_BACK),
            (6000, BATTERY),
            (11_000, MODEL),
            (16_000, NOISE),
            (21_000, "out ff 03 00 00 00 1b 02 18"),
            (26_000, "out ff 03 00 00 00 1b 02 51"),
            (31_000, "out ff 03 00 00 00 1b 02 03"),
            (36_000, "out ff 03 00 00 00 1b 02 0d"),
        ],
    )
    .await;
    sleep(Duration::from_millis(5500)).await;
    assert!(!e.state.borrow().awaiting_first_read);
    assert_eq!(
        e.readings().noise_control,
        Reading::Error(ReadError::NoReply)
    );
    sleep(Duration::from_millis(9500)).await;
    assert!(e.state.borrow().awaiting_first_read);
    assert_eq!(
        e.readings().noise_control,
        Reading::Error(ReadError::NotReadYet)
    );
    sleep(Duration::from_secs(60)).await;
    assert!(!e.state.borrow().awaiting_first_read);
    e.check();
}

// A TWS 5 whose firmware answers none of what only the maker's list gives it, and one with a preset
// that is not on its list. provenance: the frames of the test above; the silence is ours.
#[tokio::test(start_paused = true)]
async fn what_a_tws_5_does_not_answer_is_no_reply_and_cannot_be_changed() {
    let start = [
        (0, HELLO),
        (10, HELLO_BACK),
        (10, BATTERY),
        (20, BATTERY_83),
        (20, "out ff 04 00 00 00 1b 02 1b"),
        (
            30,
            "in ff 04 00 12 00 1b 82 1b 00 08 44 50 44 32 35 32 33 41 07 51 43 43 33 30 38 31",
        ),
        (30, "out ff 04 00 01 00 1b 02 30 00"),
        (40, "in ff 04 00 04 00 1b 82 30 00 00 03 01"),
        (40, "out ff 04 00 00 00 1b 02 18"),
    ];
    let mut silent = start.to_vec();
    silent.extend([
        (5040, "out ff 04 00 00 00 1b 02 51"),
        (10_040, "out ff 04 00 00 00 1b 02 03"),
        (15_040, "out ff 04 00 00 00 1b 02 0d"),
    ]);
    let e = connect("vivo TWS 5", &silent).await;
    sleep(Duration::from_secs(25)).await;
    let v = e.readings();
    assert_eq!(v.equalizer, Reading::Error(ReadError::NoReply));
    assert_eq!(v.game_mode, Reading::Error(ReadError::NoReply));
    assert_eq!(v.wear_detection, Reading::Error(ReadError::NoReply));
    assert_eq!(v.places, Reading::Error(ReadError::NoReply));
    assert!(matches!(v.noise_control, Reading::Value { .. }));
    assert_eq!(
        e.set(Setting::Vivo(VivoSetting::GameMode(true))).await,
        Err(ApiError::StateUnknown {
            feature: "game mode"
        })
    );
    e.check();

    let mut other = start.to_vec();
    other.extend([
        (50, "in ff 04 00 02 00 1b 82 18 00 0b"),
        (50, "out ff 04 00 00 00 1b 02 51"),
        (60, "in ff 04 00 02 00 1b 82 51 00 00"),
        (60, "out ff 04 00 00 00 1b 02 03"),
        (70, "in ff 04 00 02 00 1b 82 03 00 01"),
        (70, "out ff 04 00 00 00 1b 02 0d"),
        (80, "in ff 04 00 02 00 1b 82 0d 00 0c"),
    ]);
    let e = connect("vivo TWS 5", &other).await;
    assert!(matches!(
        e.set(Setting::Vivo(VivoSetting::Equalizer(EqPreset::Bass)))
            .await,
        Err(ApiError::Refused { .. })
    ));
    e.check();
}

// The models of the maker's list, spoken to in the version their greeting names. provenance:
// derived-doc: champlus/vivo-tws-mac docs/PROTOCOL.md L52-L54 at 1069d84 (the version in the answer),
// the frame layout of the captured TWS 4 frames, and the maker's `tws_config` (Kyocius/CurryPods at
// 0eaa22f) for what each model has, read 2026-12-30. The reported values are ours.

#[tokio::test(start_paused = true)]
async fn a_listed_model_is_spoken_to_in_the_version_it_names_and_gets_back_what_it_reported() {
    let e = connect(
        "vivo TWS 3 Pro",
        &[
            (0, HELLO),
            (10, HELLO_BACK),
            (10, "out ff 03 00 00 00 1b 02 07"),
            (20, BATTERY_83),
            (20, MODEL),
            (5020, NOISE),
            (5030, "in ff 03 00 04 00 1b 82 30 00 01 04 00"),
            (5030, "out ff 03 00 00 00 1b 02 18"),
            (10_030, "out ff 03 00 00 00 1b 02 03"),
            (15_030, "out ff 03 00 00 00 1b 02 0d"),
            (25_000, "out ff 03 00 03 00 1b 01 30 00 04 00"),
            (25_010, "in ff 03 00 04 00 1b 81 30 00 00 04 00"),
            (25_010, NOISE),
            (25_020, "in ff 03 00 04 00 1b 82 30 00 00 04 00"),
        ],
    )
    .await;
    sleep(Duration::from_secs(25)).await;
    assert_eq!(e.levels()[0], (Part::Left, Some(83)));
    assert_eq!(e.noise(), Some(WriteState::Confirmed(NoiseMode::Off)));
    let v = e.readings();
    assert!(matches!(v.noise_level, Reading::Unsupported { .. }));
    assert!(matches!(v.game_mode, Reading::Unsupported { .. }));
    assert_eq!(e.set(noise(NoiseMode::NoiseCancelling)).await, CONFIRMED);
    e.check();
}

#[tokio::test(start_paused = true)]
async fn a_listed_model_that_names_version_four_is_asked_in_it() {
    let e = connect(
        "vivo TWS 2e",
        &[
            (0, HELLO),
            (10, "in ff 04 00 04 00 0a 83 00 00 04 03 01"),
            (10, BATTERY),
            (20, BATTERY_83),
            (20, "out ff 04 00 00 00 1b 02 1b"),
            (5020, "out ff 04 00 00 00 1b 02 18"),
        ],
    )
    .await;
    sleep(Duration::from_secs(20)).await;
    assert!(matches!(
        e.readings().noise_control,
        Reading::Unsupported { .. }
    ));
    assert!(e.set(noise(NoiseMode::Off)).await.is_err());
    e.check();
}

#[tokio::test(start_paused = true)]
async fn a_listed_model_that_names_no_spoken_version_is_sent_nothing_more() {
    let e = connect(
        "iQOO TWS 2",
        &[
            (0, HELLO),
            (10, "in ff 03 00 04 00 0a 83 00 00 02 03 01"),
            (50, BATTERY_83),
            (60, NOISE_ON),
        ],
    )
    .await;
    e.commands.send(SessionCommand::Refresh).await.unwrap();
    sleep(Duration::from_secs(20)).await;
    let s = e.state.borrow().clone();
    assert_eq!(s.settings, SettingsSupport::NotSupported);
    for part in &s.battery {
        assert!(matches!(&part.reading, Reading::Unsupported { .. }));
    }
    assert!(e.set(noise(NoiseMode::Off)).await.is_err());
    e.check();
}

#[tokio::test(start_paused = true)]
async fn headphones_are_not_asked_for_a_battery() {
    let e = connect(
        "vivo Headphones",
        &[
            (0, HELLO),
            (10, HELLO_BACK),
            (10, MODEL),
            (5010, "out ff 03 00 01 00 1b 02 30 00"),
        ],
    )
    .await;
    sleep(Duration::from_secs(5)).await;
    let s = e.state.borrow().clone();
    assert!(matches!(s.battery[0].reading, Reading::Unsupported { .. }));
    assert_eq!(s.battery.len(), 1);
    e.check();
}
