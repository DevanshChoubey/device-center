//! Sennheiser devices through the device manager (helpers come from the parent module).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration-test helpers outside #[test] functions"
)]

use crate::helpers::*;

use std::sync::Arc;

use dc_api::sennheiser::{
    AntiWind, AudioMode, AutoPowerOff, Codec, Crossfeed, SennheiserReadings, SennheiserSetting,
    Wear,
};
use dc_api::testing::{self, ReplayOptions};
use dc_api::{ApiError, DeviceSnapshot, Setting, SettingsSupport};
use dc_core::{
    Battery, Brand, DeviceClass, Freshness, LinkState, Part, Percent, ReadError, Reading,
    WriteState,
};
use dc_protocol::model::SENNHEISER_UUID;
use dc_transport::{BtAddr, PairedDevice, RecordedTransport, parse};

const BUDS_PRO_INIT: &str = include_str!("../fixtures/buds_pro_init_derived.txt");

/// A paired Sennheiser that is not connected: the UUID is the only fact the OS has.
fn sennheiser_device(connected: bool) -> PairedDevice {
    PairedDevice {
        addr: BtAddr([2, 0, 0, 0, 0, 7]),
        // A name no table knows: recognition is by service UUID alone.
        name: Some("Quiet Cans".to_owned()),
        modalias: None,
        // derived-upstream: senhBuds/senhBudsConfig.js (the RFCOMM service UUID), c7d169b
        uuids: vec![SENNHEISER_UUID],
        connected,
    }
}

fn sennheiser_transport(connected: bool) -> Arc<Scripted> {
    let recorded = RecordedTransport::new(sennheiser_device(connected), parse("").unwrap());
    // the recorded transport reports a device connected until it is told otherwise
    recorded.set_connected(connected);
    let scripted = Scripted::new(recorded, 0);
    *scripted.modalias.lock().unwrap() = None;
    Arc::new(scripted)
}

fn reading_errors(r: &SennheiserReadings) -> Vec<Option<&ReadError>> {
    fn e<T>(reading: &Reading<T>) -> Option<&ReadError> {
        match reading {
            Reading::Error(error) => Some(error),
            Reading::Value { .. } | Reading::Unsupported { .. } => None,
        }
    }
    let mut errors: Vec<_> = r.wear.iter().map(|w| e(&w.reading)).collect();
    errors.extend([
        e(&r.anc),
        e(&r.anti_wind),
        e(&r.adaptive),
        e(&r.noise_level),
        e(&r.audio_mode),
        e(&r.eq),
        e(&r.bass_boost),
        e(&r.crossfeed),
        e(&r.sidetone),
        e(&r.comfort_call),
        e(&r.pause_on_transparency),
        e(&r.on_head_detection),
        e(&r.smart_pause),
        e(&r.auto_answer),
        e(&r.auto_power_off),
        e(&r.codec),
    ]);
    errors
}

#[tokio::test(start_paused = true)]
async fn uuid_alone_is_sennheiser() {
    let mut h = start(sennheiser_transport(false));
    let s = h.first("listing", |_| true).await;
    assert_eq!(s.brand, Some(Brand::Sennheiser));
    // The model is learned after the first connect (owner ruling 1), never guessed from a name.
    assert_eq!(s.model, None);
    assert_eq!(s.name.as_deref(), Some("Quiet Cans"));
    assert_eq!(s.settings, SettingsSupport::CliOnly);
    assert_eq!(s.galaxy, None);
    assert!(s.sennheiser.is_some());
}

#[tokio::test(start_paused = true)]
async fn not_connected_readings() {
    let mut h = start(sennheiser_transport(false));
    let s = h.first("listing", |_| true).await;
    let r = s.sennheiser.expect("a Sennheiser device has readings");
    // our rule A1: nothing was read, and the device is not connected: no value, and the reason
    // is that it is not connected
    assert!(
        reading_errors(&r)
            .iter()
            .all(|e| *e == Some(&ReadError::NotConnected)),
        "{r:?}"
    );
    assert_eq!(s.battery.len(), 0);
    assert_eq!(s.firmware, Reading::Error(ReadError::NotConnected));
    // every Sony-only field says it is not available on this brand
    assert!(matches!(s.listening, Reading::Unsupported { .. }));
    assert!(matches!(s.dsee, Reading::Unsupported { .. }));
}

#[tokio::test(start_paused = true)]
async fn replay_header_sennheiser() {
    let text = "# provenance: derived-upstream\n# protocol: sennheiser\n\
                # address: 02:00:00:00:00:01\n# name: Quiet Cans\n";
    let mut h = start(testing::recorded(text, ReplayOptions::default()).unwrap());
    let s = h.first("listing", |_| true).await;
    assert_eq!(s.brand, Some(Brand::Sennheiser));
    assert_eq!(h.manager().protocol_header(&s.id), Some("sennheiser"));
    // a Sony device still has no header, and a Sennheiser fixture needs no `model` line
    let mut h = start(Arc::new(xm4(INIT)));
    let s = h.first("listing", |_| true).await;
    assert_eq!(h.manager().protocol_header(&s.id), None);
}

#[tokio::test(start_paused = true)]
async fn replay_header_rejects_an_unknown_protocol() {
    let text = "# protocol: bose\n# address: 02:00:00:00:00:01\n";
    assert!(testing::recorded(text, ReplayOptions::default()).is_err());
}

#[tokio::test(start_paused = true)]
async fn other_brands_refuse_sennheiser_setting() {
    // our rule A3: a Sony session and a Galaxy session have no Sennheiser settings, and send nothing
    let setting = Setting::Sennheiser(SennheiserSetting::Anc(true));
    let transport = xm4(INIT);
    let mut h = start(Arc::new(transport.clone()));
    let s = h.first("init", init_done).await;
    h.at(500).await;
    let ticket = h.manager().set(&s.id, setting);
    assert_eq!(
        answer(&ticket).await,
        Err(ApiError::FeatureNotOnModel {
            feature: "Sennheiser settings",
            model: "WH-1000XM4",
        })
    );
    h.at(1_000).await;
    assert_eq!(transport.mismatches(), Vec::<String>::new());

    let galaxy = testing::recorded(BUDS_PRO_INIT, ReplayOptions::default()).unwrap();
    let mut h = start(galaxy);
    let s: DeviceSnapshot = h
        .first("the noise-control push", |s| {
            s.galaxy
                .as_ref()
                .is_some_and(|g| g.noise_control.value().is_some())
        })
        .await;
    let ticket = h.manager().set(&s.id, setting);
    assert_eq!(
        answer(&ticket).await,
        Err(ApiError::FeatureNotOnModel {
            feature: "Sennheiser settings",
            model: "Galaxy Buds Pro",
        })
    );
}

const MOMENTUM4: &str = include_str!("../fixtures/sennheiser_momentum4_init_derived.txt");
const HDB630: &str = include_str!("../fixtures/sennheiser_hdb630_init_derived.txt");
const MTW4: &str = include_str!("../fixtures/sennheiser_mtw4_init_derived.txt");
const UNKNOWN: &str = include_str!("../fixtures/sennheiser_unknown_model_derived.txt");

/// A recorded Sennheiser device replaying `text` (the fixture's headers name the device).
fn replay(text: &str) -> RecordedTransport {
    RecordedTransport::new(sennheiser_device(true), parse(text).unwrap())
}

/// One frame as a fixture line writes it: `ff 03 <len> <vendor> <command> <payload>`.
fn frame(command: u16, payload: &[u8]) -> String {
    let len = u16::try_from(payload.len()).unwrap();
    let mut bytes = vec![0xff, 0x03];
    bytes.extend(len.to_be_bytes());
    bytes.extend(0x0495_u16.to_be_bytes());
    bytes.extend(command.to_be_bytes());
    bytes.extend(payload);
    bytes
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// `text` with the first reply line carrying `reply_command` swapped for `line`.
fn with_reply(text: &str, reply_command: u16, line: &str) -> String {
    let [hi, lo] = reply_command.to_be_bytes().map(|b| format!("{b:02x}"));
    let mut done = false;
    let lines: Vec<String> = text
        .lines()
        .map(|l| {
            let tokens: Vec<_> = l.split(' ').collect();
            let is_reply = tokens.get(1) == Some(&"in")
                && tokens.get(8..10) == Some(&[hi.as_str(), lo.as_str()][..]);
            if is_reply && !done {
                done = true;
                format!("{} in {line}", tokens.first().unwrap())
            } else {
                l.to_owned()
            }
        })
        .collect();
    assert!(done, "no reply to {reply_command:#06x} in the fixture");
    lines.join("\n") + "\n"
}

fn percent(p: u8) -> Percent {
    Percent::new(p).unwrap()
}

fn confirmed<T: Clone>(reading: &Reading<WriteState<T>>) -> Option<T> {
    match reading.value()? {
        WriteState::Confirmed(v) => Some(v.clone()),
        WriteState::Pending { .. } | WriteState::NotConfirmed { .. } => None,
    }
}

fn gone<T>(reading: &Reading<T>) -> bool {
    matches!(reading, Reading::Unsupported { .. })
}

fn is_snapshot<T>(reading: &Reading<T>) -> bool {
    matches!(
        reading,
        Reading::Value {
            freshness: Freshness::Snapshot { .. },
            ..
        }
    )
}

#[tokio::test(start_paused = true)]
async fn momentum4_init_order() {
    // derived-upstream: senhBudsSocket.js:520-598 (model id, registration, then the reads in
    // order), c7d169b: lockstep replay, so any other byte, in any other order, is a mismatch
    let transport = replay(MOMENTUM4);
    let mut h = start(Arc::new(transport.clone()));
    h.first("the codec", |s| {
        s.sennheiser
            .as_ref()
            .is_some_and(|r| r.codec.value().is_some())
    })
    .await;
    h.at(1_000).await;
    assert_eq!(transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn momentum4_snapshot() {
    let mut h = start(Arc::new(replay(MOMENTUM4)));
    let s = h
        .first("the codec", |s| {
            s.sennheiser
                .as_ref()
                .is_some_and(|r| r.codec.value().is_some())
        })
        .await;
    assert_eq!(s.model, Some("Momentum Wireless 4"));
    assert_eq!(s.class, Some(DeviceClass::Headphones));
    assert_eq!(s.parts, &[Part::Single]);
    assert_eq!(s.settings, SettingsSupport::CliOnly);
    assert_eq!(s.firmware.value().map(String::as_str), Some("1.2.3"));
    let battery = s.battery.first().unwrap();
    assert_eq!(battery.part, Part::Single);
    assert_eq!(
        battery.reading.value(),
        Some(&Battery {
            percent: percent(80),
            charging: Some(true),
        })
    );
    assert!(is_snapshot(&battery.reading));
    let r = s.sennheiser.unwrap();
    let wear = r.wear.first().unwrap();
    assert_eq!(
        (wear.part, wear.reading.value()),
        (Part::Single, Some(&Wear::OnHead))
    );
    assert_eq!(confirmed(&r.anc), Some(true));
    assert_eq!(confirmed(&r.anti_wind), Some(AntiWind::Auto));
    assert_eq!(confirmed(&r.adaptive), Some(true));
    assert_eq!(confirmed(&r.noise_level), Some(50));
    assert_eq!(confirmed(&r.audio_mode), Some(AudioMode::Eq));
    assert_eq!(confirmed(&r.eq), Some([0, 20, 25, 15, -20]));
    assert_eq!(confirmed(&r.bass_boost), Some(false));
    assert_eq!(confirmed(&r.sidetone), Some(2));
    assert_eq!(confirmed(&r.comfort_call), Some(true));
    assert_eq!(confirmed(&r.on_head_detection), Some(true));
    assert_eq!(confirmed(&r.smart_pause), Some(false));
    assert_eq!(confirmed(&r.auto_answer), Some(true));
    assert_eq!(confirmed(&r.auto_power_off), Some(AutoPowerOff::Min15));
    assert_eq!(r.codec.value(), Some(&Codec::Aac));
    // the Momentum 4 has neither crossfeed nor pause on transparency
    assert!(gone(&r.crossfeed));
    assert!(gone(&r.pause_on_transparency));
}

#[tokio::test(start_paused = true)]
async fn hdb630_crossfeed_and_peq_mode() {
    let mut h = start(Arc::new(replay(HDB630)));
    let s = h
        .first("the codec", |s| {
            s.sennheiser
                .as_ref()
                .is_some_and(|r| r.codec.value().is_some())
        })
        .await;
    assert_eq!(s.model, Some("HDB 630"));
    let r = s.sennheiser.unwrap();
    assert_eq!(confirmed(&r.crossfeed), Some(Crossfeed::Off));
    assert_eq!(confirmed(&r.audio_mode), Some(AudioMode::Peq));
    assert_eq!(confirmed(&r.pause_on_transparency), Some(true));
    assert_eq!(confirmed(&r.auto_power_off), Some(AutoPowerOff::Min30));
    let battery = s.battery.first().unwrap();
    assert_eq!(
        battery.reading.value(),
        Some(&Battery {
            percent: percent(60),
            charging: Some(false),
        })
    );
    assert_eq!(
        r.wear.first().unwrap().reading.value(),
        Some(&Wear::NotOnHead)
    );
}

#[tokio::test(start_paused = true)]
async fn mtw4_battery_parts() {
    let transport = replay(MTW4);
    let mut h = start(Arc::new(transport.clone()));
    let s = h
        .first("the in-ear state", |s| {
            s.sennheiser.as_ref().is_some_and(|r| {
                !r.wear.is_empty() && r.wear.iter().all(|w| w.reading.value().is_some())
            })
        })
        .await;
    assert_eq!(s.model, Some("Momentum True Wireless 4"));
    assert_eq!(s.class, Some(DeviceClass::Earbuds));
    assert_eq!(s.parts, &[Part::Left, Part::Right, Part::Case]);
    let levels: Vec<_> = s
        .battery
        .iter()
        .map(|b| (b.part, b.reading.value().copied()))
        .collect();
    let battery = |p: u8, charging: bool| {
        Some(Battery {
            percent: percent(p),
            charging: Some(charging),
        })
    };
    assert_eq!(
        levels,
        vec![
            (Part::Left, battery(70, false)),
            (Part::Right, battery(65, true)),
            (Part::Case, battery(40, false)),
        ]
    );
    let r = s.sennheiser.unwrap();
    let wear: Vec<_> = r
        .wear
        .iter()
        .map(|w| (w.part, w.reading.value().copied()))
        .collect();
    assert_eq!(
        wear,
        vec![
            (Part::Left, Some(Wear::OnHead)),
            (Part::Right, Some(Wear::NotOnHead)),
        ]
    );
    // a basic model has no settings to read, and nothing more was asked for
    assert!(gone(&r.anc) && gone(&r.eq) && gone(&r.auto_power_off) && gone(&r.codec));
    h.at(1_000).await;
    assert_eq!(transport.mismatches(), Vec::<String>::new());
    // the notification at 300 ms with the case at 0: not reporting, never 0 %
    let s = h.devices().remove(0);
    let case = s.battery.iter().find(|b| b.part == Part::Case).unwrap();
    assert_eq!(case.reading, Reading::Error(ReadError::NotReported));
    let left = s.battery.iter().find(|b| b.part == Part::Left).unwrap();
    assert_eq!(
        left.reading,
        Reading::Value {
            value: Battery {
                percent: percent(70),
                charging: Some(false),
            },
            freshness: Freshness::Live {
                received_at: ms(300)
            },
        }
    );
}

#[tokio::test(start_paused = true)]
async fn battery_noti_is_live() {
    let mut h = start(Arc::new(replay(MOMENTUM4)));
    let s = h
        .first("the notification", |s| {
            s.battery
                .first()
                .is_some_and(|b| b.reading.value().is_some_and(|v| v.percent == percent(79)))
        })
        .await;
    assert_eq!(
        s.battery.first().unwrap().reading,
        Reading::Value {
            value: Battery {
                percent: percent(79),
                // the charging state is the last one the device said: it has not said otherwise
                charging: Some(true),
            },
            freshness: Freshness::Live {
                received_at: ms(400)
            },
        }
    );
}

#[tokio::test(start_paused = true)]
async fn wrong_length_battery_on_headband() {
    // our rule: a headband has one level; three is not a reading (exact lengths, A1)
    let text = with_reply(MOMENTUM4, 0x0703, &frame(0x0703, &[70, 65, 40]));
    let mut h = start(Arc::new(replay(&text)));
    let s = h
        .first("the codec", |s| {
            s.sennheiser
                .as_ref()
                .is_some_and(|r| r.codec.value().is_some())
        })
        .await;
    assert_eq!(
        s.battery.first().unwrap().reading,
        Reading::Error(ReadError::InvalidValue {
            what: "battery level count",
            raw: 3
        })
    );
}

#[tokio::test(start_paused = true)]
async fn undecodable_reply_is_an_invalid_value() {
    // an anc status of 7 is neither 0 nor 1
    let text = with_reply(MOMENTUM4, 0x1b05, &frame(0x1b05, &[7]));
    let mut h = start(Arc::new(replay(&text)));
    let s = h
        .first("the codec", |s| {
            s.sennheiser
                .as_ref()
                .is_some_and(|r| r.codec.value().is_some())
        })
        .await;
    assert_eq!(
        s.sennheiser.unwrap().anc,
        Reading::Error(ReadError::InvalidValue {
            what: "anc status",
            raw: 7
        })
    );
}

#[tokio::test(start_paused = true)]
async fn error_reply_marks_unsupported() {
    // derived-upstream: senhBudsSocket.js:86-111 (an error reply is the request | 0x0180), c7d169b
    let text = with_reply(MOMENTUM4, 0x1b05, &frame(0x1b85, &[]));
    let mut h = start(Arc::new(replay(&text)));
    let s = h
        .first("the codec", |s| {
            s.sennheiser
                .as_ref()
                .is_some_and(|r| r.codec.value().is_some())
        })
        .await;
    let r = s.sennheiser.unwrap();
    assert_eq!(
        r.anc,
        Reading::Unsupported {
            reason: "the device rejected the request".to_owned()
        }
    );
    // the other readings are untouched
    assert_eq!(confirmed(&r.noise_level), Some(50));
}

#[tokio::test(start_paused = true)]
async fn no_model_reply_is_no_reply_and_a_late_one_still_starts_the_init() {
    // the model id is answered 6 s late: the first 5 s say nobody answered, then the init runs
    let text: String = MTW4
        .lines()
        .map(|l| match l.split_once(' ') {
            Some((time, rest)) if rest.starts_with("in ") => {
                format!("{} {rest}", time.parse::<u64>().unwrap() + 6_000)
            }
            _ => l.to_owned(),
        })
        .collect::<Vec<_>>()
        .join("\n");
    let transport = replay(&text);
    let mut h = start(Arc::new(transport.clone()));
    let s = h
        .first("no reply", |s| {
            s.firmware == Reading::Error(ReadError::NoReply)
        })
        .await;
    assert_eq!(s.model, None);
    assert!(h.now_ms() >= 5_000);
    let s = h
        .first("the late model", |s| {
            s.model == Some("Momentum True Wireless 4")
        })
        .await;
    assert_eq!(s.link, LinkState::Connected { since: ms(0) });
    let s = h
        .first("the late battery", |s| {
            s.battery.iter().all(|b| b.reading.value().is_some())
        })
        .await;
    assert_eq!(s.battery.len(), 3);
    assert_eq!(transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn unknown_model_id() {
    // MTW3 is not a ported model (owner ruling 3)
    let transport = replay(UNKNOWN);
    let mut h = start(Arc::new(transport.clone()));
    let s = h
        .first("not recognised", |s| {
            s.firmware == Reading::Error(ReadError::ModelNotRecognised)
        })
        .await;
    assert_eq!(s.model, None);
    assert_eq!(s.settings, SettingsSupport::NotSupported);
    let r = s.sennheiser.unwrap();
    assert!(
        reading_errors(&r)
            .iter()
            .all(|e| *e == Some(&ReadError::ModelNotRecognised)),
        "{r:?}"
    );
    // nothing was sent after the model id: the replay would record any further byte
    h.at(10_000).await;
    assert_eq!(transport.mismatches(), Vec::<String>::new());
}

#[test]
fn serial_never_requested() {
    // derived-upstream: senhBudsSocket.js:196-200, :613-616 (the serial is a QCOM request), c7d169b
    for text in [MOMENTUM4, HDB630, MTW4, UNKNOWN] {
        for line in text.lines().filter(|l| l.split(' ').nth(1) == Some("out")) {
            let vendor: Vec<_> = line.split(' ').skip(6).take(2).collect();
            assert_eq!(vendor, ["04", "95"], "{line}");
        }
    }
}

#[tokio::test(start_paused = true)]
async fn reconnect_keeps_model_not_values() {
    let transport = replay(MOMENTUM4).disconnect_at(1_000);
    let mut h = start(Arc::new(transport.clone()));
    h.first("the codec", |s| {
        s.sennheiser
            .as_ref()
            .is_some_and(|r| r.codec.value().is_some())
    })
    .await;
    // the link drops: the model stays, no value is live
    let s = h
        .first("stale", |s| {
            s.battery.first().is_some_and(|b| {
                matches!(
                    b.reading,
                    Reading::Value {
                        freshness: Freshness::Stale { .. },
                        ..
                    }
                )
            })
        })
        .await;
    assert_eq!(s.model, Some("Momentum Wireless 4"));
    let r = s.sennheiser.unwrap();
    assert!(matches!(
        r.anc,
        Reading::Value {
            freshness: Freshness::Stale { .. },
            ..
        }
    ));
    // and the manager reconnects and reads them again on the new link
    let s = h
        .first("read again", |s| {
            s.sennheiser.as_ref().is_some_and(|r| is_snapshot(&r.codec))
                && matches!(s.link, LinkState::Connected { .. })
        })
        .await;
    assert_eq!(s.model, Some("Momentum Wireless 4"));
    assert_eq!(transport.mismatches(), Vec::<String>::new());
}

// ---- writes (T8) ----

/// One scripted line: `<ms> <out|in> <frame>`.
fn line(ms: u32, direction: &str, command: u16, payload: &[u8]) -> String {
    format!("{ms} {direction} {}", frame(command, payload))
}

/// `base` followed by `extra` lines.
fn script(base: &str, extra: &[String]) -> String {
    let mut text = base.to_owned();
    for l in extra {
        text.push_str(l);
        text.push('\n');
    }
    text
}

/// What one write did: the answer, the snapshot after it, and the replay's mismatches.
struct Written {
    outcome: Result<dc_api::WriteOutcome, ApiError>,
    snapshot: DeviceSnapshot,
    mismatches: Vec<String>,
}

/// Starts `text`, lets the init finish, asks for `setting` at 1 s and waits for the answer.
async fn write_once(text: &str, setting: SennheiserSetting) -> Written {
    let transport = replay(text);
    let mut h = start(Arc::new(transport.clone()));
    let s = h
        .first("the codec", |s| {
            s.sennheiser
                .as_ref()
                .is_some_and(|r| r.codec.value().is_some())
        })
        .await;
    h.at(1_000).await;
    let ticket = h.manager().set(&s.id, Setting::Sennheiser(setting));
    let outcome = answer(&ticket).await;
    h.at(20_000).await;
    let snapshot = h.first("after the write", |_| true).await;
    Written {
        outcome,
        snapshot,
        mismatches: transport.mismatches(),
    }
}

const GET_ANC: u16 = 0x1a05;
const SET_ANC: u16 = 0x1a04;

#[tokio::test(start_paused = true)]
async fn anc_off_confirmed() {
    // derived-upstream: senhBudsSocket.js:748-757 (the SET), :86-111 (reply = request | 0x0100),
    // c7d169b; the read-back is our rule (plan T8): SET, its reply, one GET, its reply
    let text = script(
        MOMENTUM4,
        &[
            line(1_000, "out", SET_ANC, &[0]),
            line(1_010, "in", 0x1b04, &[]),
            line(1_020, "out", GET_ANC, &[]),
            line(1_030, "in", 0x1b05, &[0]),
        ],
    );
    let w = write_once(&text, SennheiserSetting::Anc(false)).await;
    assert_eq!(w.outcome, Ok(dc_api::WriteOutcome::Confirmed));
    assert_eq!(w.mismatches, Vec::<String>::new());
    let r = w.snapshot.sennheiser.unwrap();
    assert_eq!(confirmed(&r.anc), Some(false));
}

#[tokio::test(start_paused = true)]
async fn noise_level_confirmed_by_noti() {
    // derived-upstream: senhBudsConfig.js (NOISE_LEVEL_SET 0x1a02, its NOTI is GET | 0x0080),
    // c7d169b. The notification comes before the SET reply, so no read-back is sent: the
    // lockstep replay has no GET line and would record one as a mismatch.
    let text = script(
        MOMENTUM4,
        &[
            line(1_000, "out", 0x1a02, &[70]),
            line(1_005, "in", 0x1a83, &[70]),
            line(1_010, "in", 0x1b02, &[]),
        ],
    );
    let w = write_once(&text, SennheiserSetting::NoiseLevel(70)).await;
    assert_eq!(w.outcome, Ok(dc_api::WriteOutcome::Confirmed));
    assert_eq!(w.mismatches, Vec::<String>::new());
    let r = w.snapshot.sennheiser.unwrap();
    assert_eq!(confirmed(&r.noise_level), Some(70));
}

#[tokio::test(start_paused = true)]
async fn eq_band_confirmed() {
    // derived-upstream: senhBudsSocket.js:824-834 (EQ band SET `[band, gain]`), c7d169b; band 4
    // at -25 tenths is 0xe7. Our EQ read is one GET [00] answering all five bands.
    let text = script(
        MOMENTUM4,
        &[
            line(1_000, "out", 0x1001, &[4, 0xe7]),
            line(1_010, "in", 0x1101, &[]),
            line(1_020, "out", 0x1002, &[0]),
            line(1_030, "in", 0x1102, &[0, 0x14, 0x19, 0x0f, 0xe7]),
        ],
    );
    let w = write_once(
        &text,
        SennheiserSetting::EqBand {
            index: 4,
            gain_tenths: -25,
        },
    )
    .await;
    assert_eq!(w.outcome, Ok(dc_api::WriteOutcome::Confirmed));
    assert_eq!(w.mismatches, Vec::<String>::new());
    let r = w.snapshot.sennheiser.unwrap();
    assert_eq!(confirmed(&r.eq), Some([0, 20, 25, 15, -25]));
}

#[tokio::test(start_paused = true)]
async fn auto_power_off_60_confirmed() {
    // derived-upstream: senhBudsConfig.js (AUTO_POWER_OFF_SET 0x0600, seconds as u16 after a zero
    // byte), c7d169b: 60 min is 3600 s = 0x0e10
    let text = script(
        MOMENTUM4,
        &[
            line(1_000, "out", 0x0600, &[0, 0x0e, 0x10]),
            line(1_010, "in", 0x0700, &[]),
            line(1_020, "out", 0x0601, &[0]),
            line(1_030, "in", 0x0701, &[0, 0x0e, 0x10]),
        ],
    );
    let w = write_once(&text, SennheiserSetting::AutoPowerOff(AutoPowerOff::Min60)).await;
    assert_eq!(w.outcome, Ok(dc_api::WriteOutcome::Confirmed));
    assert_eq!(w.mismatches, Vec::<String>::new());
    let r = w.snapshot.sennheiser.unwrap();
    assert_eq!(confirmed(&r.auto_power_off), Some(AutoPowerOff::Min60));
}

#[tokio::test(start_paused = true)]
async fn differing_readback_not_confirmed() {
    // the device says noise cancelling is still on: not confirmed, the device value is shown,
    // and exactly one SET went out
    let text = script(
        MOMENTUM4,
        &[
            line(1_000, "out", SET_ANC, &[0]),
            line(1_010, "in", 0x1b04, &[]),
            line(1_020, "out", GET_ANC, &[]),
            line(1_030, "in", 0x1b05, &[1]),
        ],
    );
    let w = write_once(&text, SennheiserSetting::Anc(false)).await;
    assert_eq!(w.outcome, Ok(dc_api::WriteOutcome::NotConfirmed));
    assert_eq!(w.mismatches, Vec::<String>::new());
    let r = w.snapshot.sennheiser.unwrap();
    assert_eq!(confirmed(&r.anc), Some(true));
}

#[tokio::test(start_paused = true)]
async fn error_reply_not_confirmed() {
    // derived-upstream: senhBudsSocket.js:86-111 (an error reply is the request | 0x0180), c7d169b
    let text = script(
        MOMENTUM4,
        &[
            line(1_000, "out", SET_ANC, &[0]),
            line(1_010, "in", 0x1b84, &[]),
        ],
    );
    let w = write_once(&text, SennheiserSetting::Anc(false)).await;
    assert_eq!(w.outcome, Ok(dc_api::WriteOutcome::NotConfirmed));
    // nothing was sent after the refused SET: no resend, no read-back
    assert_eq!(w.mismatches, Vec::<String>::new());
    let r = w.snapshot.sennheiser.unwrap();
    assert!(matches!(
        r.anc.value(),
        Some(WriteState::NotConfirmed {
            requested: false,
            last_confirmed: true
        })
    ));
}

#[tokio::test(start_paused = true)]
async fn timeout_not_confirmed() {
    // no reply at all: after PACE one read-back goes out, and 5 s after the SET the write is not
    // confirmed. The SET is never sent again (the replay has one SET line).
    let text = script(
        MOMENTUM4,
        &[
            line(1_000, "out", SET_ANC, &[0]),
            line(1_250, "out", GET_ANC, &[]),
        ],
    );
    let w = write_once(&text, SennheiserSetting::Anc(false)).await;
    assert_eq!(w.outcome, Ok(dc_api::WriteOutcome::NotConfirmed));
    assert_eq!(w.mismatches, Vec::<String>::new());
    let r = w.snapshot.sennheiser.unwrap();
    assert!(matches!(
        r.anc.value(),
        Some(WriteState::NotConfirmed {
            requested: false,
            last_confirmed: true
        })
    ));
}

/// Starts `text` and asks for `setting` once the init is done; the replay must see no byte.
async fn refused(text: &str, setting: SennheiserSetting) -> ApiError {
    let transport = replay(text);
    let mut h = start(Arc::new(transport.clone()));
    let s = h
        .first("the in-ear state", |s| {
            s.sennheiser.as_ref().is_some_and(|r| {
                !r.wear.is_empty() && r.wear.iter().all(|w| w.reading.value().is_some())
            })
        })
        .await;
    h.at(1_000).await;
    let ticket = h.manager().set(&s.id, Setting::Sennheiser(setting));
    let error = answer(&ticket).await.unwrap_err();
    h.at(2_000).await;
    assert_eq!(transport.mismatches(), Vec::<String>::new());
    error
}

#[tokio::test(start_paused = true)]
async fn crossfeed_on_momentum4_refused() {
    assert_eq!(
        refused(MOMENTUM4, SennheiserSetting::Crossfeed(Crossfeed::Low)).await,
        ApiError::FeatureNotOnModel {
            feature: "crossfeed",
            model: "Momentum Wireless 4",
        }
    );
}

#[tokio::test(start_paused = true)]
async fn noise_level_101_refused() {
    assert_eq!(
        refused(MOMENTUM4, SennheiserSetting::NoiseLevel(101)).await,
        ApiError::InvalidValue {
            what: "noise level"
        }
    );
}

#[tokio::test(start_paused = true)]
async fn values_the_model_does_not_offer_are_refused() {
    // derived-upstream: deviceConfigs/MomentumWireless4.js (audioModes without PEQ, five sidetone
    // levels, EQ range 6 dB), c7d169b
    let cases = [
        (SennheiserSetting::AudioMode(AudioMode::Peq), "audio mode"),
        (SennheiserSetting::Sidetone(5), "sidetone level"),
        (
            SennheiserSetting::EqBand {
                index: 5,
                gain_tenths: 0,
            },
            "eq band",
        ),
        (
            SennheiserSetting::EqBand {
                index: 0,
                gain_tenths: 61,
            },
            "eq gain",
        ),
        (
            SennheiserSetting::AntiWind(AntiWind::Unknown(9)),
            "anti wind",
        ),
    ];
    for (setting, what) in cases {
        assert_eq!(
            refused(MOMENTUM4, setting).await,
            ApiError::InvalidValue { what },
            "{setting:?}"
        );
    }
}

#[tokio::test(start_paused = true)]
async fn second_write_while_pending_refused() {
    let text = script(MOMENTUM4, &[line(1_000, "out", SET_ANC, &[0])]);
    let transport = replay(&text);
    let mut h = start(Arc::new(transport.clone()));
    let s = h
        .first("the codec", |s| {
            s.sennheiser
                .as_ref()
                .is_some_and(|r| r.codec.value().is_some())
        })
        .await;
    h.at(1_000).await;
    let first = h
        .manager()
        .set(&s.id, Setting::Sennheiser(SennheiserSetting::Anc(false)));
    h.at(1_100).await;
    let second = h.manager().set(
        &s.id,
        Setting::Sennheiser(SennheiserSetting::BassBoost(true)),
    );
    assert_eq!(answer(&second).await, Err(ApiError::WritePending));
    // the first is still waiting, shown as pending, and the second sent nothing
    assert_eq!(first.poll(), None);
    let s = h.first("pending", |_| true).await;
    assert!(matches!(
        s.sennheiser.unwrap().anc.value(),
        Some(WriteState::Pending {
            requested: false,
            last_confirmed: true,
            ..
        })
    ));
}

#[tokio::test(start_paused = true)]
async fn basic_model_refuses_every_setting() {
    // derived-upstream: senhBudsConfig.js:11-19 (the MTW4 config enables nothing beyond battery),
    // c7d169b
    let settings = [
        (SennheiserSetting::Anc(true), "noise cancelling"),
        (
            SennheiserSetting::Adaptive(true),
            "adaptive noise cancelling",
        ),
        (SennheiserSetting::AntiWind(AntiWind::Max), "anti-wind"),
        (SennheiserSetting::NoiseLevel(10), "noise level"),
        (SennheiserSetting::AudioMode(AudioMode::Eq), "audio mode"),
        (
            SennheiserSetting::EqBand {
                index: 0,
                gain_tenths: 0,
            },
            "equalizer",
        ),
        (SennheiserSetting::BassBoost(true), "bass boost"),
        (SennheiserSetting::Crossfeed(Crossfeed::Low), "crossfeed"),
        (SennheiserSetting::Sidetone(1), "sidetone"),
        (SennheiserSetting::ComfortCall(true), "comfort calls"),
        (
            SennheiserSetting::PauseOnTransparency(true),
            "pause on transparency",
        ),
        (
            SennheiserSetting::OnHeadDetection(true),
            "on-head detection",
        ),
        (SennheiserSetting::SmartPause(true), "smart pause"),
        (SennheiserSetting::AutoAnswer(true), "auto answer"),
        (
            SennheiserSetting::AutoPowerOff(AutoPowerOff::Never),
            "auto power off",
        ),
    ];
    for (setting, feature) in settings {
        assert_eq!(
            refused(MTW4, setting).await,
            ApiError::FeatureNotOnModel {
                feature,
                model: "Momentum True Wireless 4",
            },
            "{setting:?}"
        );
    }
}

#[tokio::test(start_paused = true)]
async fn unknown_model_refuses_writes() {
    let transport = replay(UNKNOWN);
    let mut h = start(Arc::new(transport.clone()));
    let s = h
        .first("not recognised", |s| {
            s.firmware == Reading::Error(ReadError::ModelNotRecognised)
        })
        .await;
    h.at(1_000).await;
    let ticket = h
        .manager()
        .set(&s.id, Setting::Sennheiser(SennheiserSetting::Anc(true)));
    assert_eq!(
        answer(&ticket).await,
        Err(ApiError::NotSupported {
            reason: "this device's model is not recognised"
        })
    );
    h.at(2_000).await;
    assert_eq!(transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn eq_band_needs_bands_read_on_this_link() {
    // the equaliser reply has the wrong length: the bands are an InvalidValue, so a band cannot be
    // built on them (the other four gains would be guessed)
    let text = with_reply(MOMENTUM4, 0x1102, &frame(0x1102, &[0, 1]));
    assert_eq!(
        refused(
            &text,
            SennheiserSetting::EqBand {
                index: 0,
                gain_tenths: 10
            }
        )
        .await,
        ApiError::StateUnknown {
            feature: "equalizer"
        }
    );
}

#[tokio::test(start_paused = true)]
async fn link_drop_while_pending_is_not_confirmed() {
    let text = script(MOMENTUM4, &[line(1_000, "out", SET_ANC, &[0])]);
    let transport = replay(&text).disconnect_at(1_100);
    let mut h = start(Arc::new(transport.clone()));
    let s = h
        .first("the codec", |s| {
            s.sennheiser
                .as_ref()
                .is_some_and(|r| r.codec.value().is_some())
        })
        .await;
    h.at(1_000).await;
    let ticket = h
        .manager()
        .set(&s.id, Setting::Sennheiser(SennheiserSetting::Anc(false)));
    assert_eq!(
        answer(&ticket).await,
        Ok(dc_api::WriteOutcome::NotConfirmed)
    );
    let s = h
        .first("stale", |s| {
            s.sennheiser.as_ref().is_some_and(|r| {
                matches!(
                    r.anc,
                    Reading::Value {
                        freshness: Freshness::Stale { .. },
                        ..
                    }
                )
            })
        })
        .await;
    // never shown as the requested value: the last confirmed one, stale
    assert!(matches!(
        s.sennheiser.unwrap().anc.value(),
        Some(WriteState::NotConfirmed {
            requested: false,
            last_confirmed: true
        })
    ));
}

#[tokio::test(start_paused = true)]
async fn write_waits_for_an_unanswered_read_of_its_setting() {
    // A refresh asks for the noise-cancelling state; its reply comes after PACE (250 ms). A write
    // asked for meanwhile must not go out before that reply, or the reply could be taken for the
    // effect of the SET (rule: no write while a read of the same setting is unanswered).
    // The refresh lines are the init's reads (120 to 280 ms), moved to 1 s; the anc pair is split.
    let start_at = MOMENTUM4
        .lines()
        .position(|l| l.ends_with("out ff 03 00 00 04 95 12 02"))
        .unwrap();
    let init: Vec<&str> = MOMENTUM4
        .lines()
        .skip(start_at)
        .take_while(|l| !l.starts_with("400 "))
        .collect();
    let reads: Vec<(&str, &str)> = init.chunks(2).map(|pair| (pair[0], pair[1])).collect();
    let mut extra = Vec::new();
    let mut late = String::new();
    for (i, (out, reply)) in reads.iter().enumerate() {
        let at = 1_000 + u32::try_from(i).unwrap() * 300;
        let rest = |l: &str| l.split_once(' ').unwrap().1.to_owned();
        extra.push(format!("{at} {}", rest(out)));
        if rest(out).ends_with("1a 05") {
            // the late reply: anc is on
            late = format!(
                "{} {}",
                1_000 + u32::try_from(reads.len()).unwrap() * 300 + 100,
                rest(reply)
            );
        } else {
            extra.push(format!("{} {}", at + 10, rest(reply)));
        }
    }
    extra.push(late);
    extra.extend([
        line(9_000, "out", SET_ANC, &[0]),
        line(9_010, "in", 0x1b04, &[]),
        line(9_020, "out", GET_ANC, &[]),
        line(9_030, "in", 0x1b05, &[0]),
    ]);
    let text = script(MOMENTUM4, &extra);
    let transport = replay(&text);
    let mut h = start(Arc::new(transport.clone()));
    let s = h
        .first("the codec", |s| {
            s.sennheiser
                .as_ref()
                .is_some_and(|r| r.codec.value().is_some())
        })
        .await;
    h.at(1_000).await;
    let _ = h.manager().refresh(&s.id);
    // the anc read is the fifth: out at 2.2 s and unanswered; the write is asked for then
    h.at(2_300).await;
    let ticket = h
        .manager()
        .set(&s.id, Setting::Sennheiser(SennheiserSetting::Anc(false)));
    assert_eq!(answer(&ticket).await, Ok(dc_api::WriteOutcome::Confirmed));
    h.at(30_000).await;
    assert_eq!(transport.mismatches(), Vec::<String>::new());
}
