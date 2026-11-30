//! Sennheiser devices through the device manager (helpers come from the parent module).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration-test helpers outside #[test] functions"
)]

use crate::helpers::*;

mod reconnect;
mod writes;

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
async fn an_empty_model_id_reply_is_a_typed_reading_not_no_reply() {
    // the device answers the model id request, but with nothing: that is an answer, not silence
    // derived-upstream: senhBudsSocket.js:496-508 (the model id is the first word of the payload;
    // an empty payload names no model), c7d169b
    let text = with_reply(MTW4, 0x1306, &frame(0x1306, &[]));
    let mut h = start(Arc::new(replay(&text)));
    let s = h
        .first("the model is not recognised", |s| {
            s.firmware == Reading::Error(ReadError::ModelNotRecognised)
        })
        .await;
    assert!(h.now_ms() < 5_000);
    assert_eq!(s.model, None);
    assert_eq!(s.settings, SettingsSupport::NotSupported);
}

#[tokio::test(start_paused = true)]
async fn an_error_reply_to_the_model_id_is_a_typed_reading_not_no_reply() {
    // derived-upstream: senhBudsSocket.js:86-111 (an error reply is the request | 0x0180), c7d169b
    let text = with_reply(MTW4, 0x1306, &frame(0x1386, &[]));
    let mut h = start(Arc::new(replay(&text)));
    let s = h
        .first("the model is not recognised", |s| {
            s.firmware == Reading::Error(ReadError::ModelNotRecognised)
        })
        .await;
    assert!(h.now_ms() < 5_000);
    assert_eq!(s.model, None);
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
