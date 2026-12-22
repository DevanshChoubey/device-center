//! Sony v1 session tests, replayed in lockstep over [`RecordedTransport`].
//!
//! Every fixture line is hand-computed from the upstream framing algorithm
//! (`sonySocketBase.js` `_encodeSonyMessage`: kind, seq, u32 length, payload, sum checksum,
//! escaping of 3C/3D/3E) and ordered as upstream orders its writes: an incoming command is acknowledged
//! before it is handled (`_parseData`), and a device ACK releases the next queued command
//! (`_onAcknowledgeReceived`). Times are milliseconds since the link opened; the test clock
//! follows tokio's paused clock from the same instant, so fixture times are reading times.
//!
//! Lockstep replay makes every write part of the expectation: a resent, missing or extra frame is
//! a mismatch and closes the link.

use std::sync::Arc;
use std::time::Duration;

use dc_core::{
    Battery, Clock, DeviceId, Freshness, LinkState, Part, PartReading, Percent, ReadError, Reading,
    Timestamp, WriteState,
};
use dc_protocol::model::{ModelEntry, SONY_V1_UUID, SonyCaps};
use dc_protocol::sony::models::SONY_MODELS;
use dc_transport::{
    BtAddr, LinkProfile, PairedDevice, RecordedTransport, Transport, parse, render,
};
use tokio::sync::{mpsc, oneshot, watch};
use tokio::task::JoinHandle;
use tokio::time::{Instant, sleep_until, timeout};

use super::run_sony_v1;
use crate::session::{COMMAND_CAPACITY, SessionCommand};
use crate::{
    ApiError, DeviceSnapshot, EqPreset, Equalizer, ListeningMode, NcAsmSetting, Setting, Silence,
    WriteOutcome,
};

mod buds;
mod ordering;
mod settings;
mod silence;
mod stale;
mod v2;

const INIT: &str = include_str!("../../../tests/fixtures/xm4_init_derived.txt");
const NO_EQ_INIT: &str = include_str!("../../../tests/fixtures/no_eq_init_derived.txt");

const ADDR: BtAddr = BtAddr([2, 0, 0, 0, 0, 1]);
const ID: [u8; 16] = [0xab; 16];

// derived-upstream: sonySocketV1.js:handleMessageType1 (COMMON_NTFY_BATTERY_LEVEL 0x13) +
// sonySocketBase.js:_encodeAck, c7d169b, computed by hand from the algorithm.
// NTFY battery single 55% (0x37) not charging, device seq 1 (13 replies came before), acknowledged
// with seq 0.
const NTFY_55: &str = "2000 in 3e 0c 01 00 00 00 04 13 00 37 00 5b 3c\n\
2000 out 3e 01 00 00 00 00 00 01 3c\n";
// derived-upstream: as NTFY_55; then NTFY 60% (0x3c, escaped as 3d 2c) charging (0x01), device
// seq 0, acknowledged with seq 1. It is delivered only after our ACK of the first one was written.
const NTFY_60: &str = "2100 in 3e 0c 00 00 00 00 04 13 00 3d 2c 01 60 3c\n\
2100 out 3e 01 01 00 00 00 00 02 3c\n";

// derived-upstream: sonySocketV1.js:setAmbientSoundControl (WH-1000XM4 has wind noise
// reduction: 68 02 11 02 00 01 00 0c for Ambient, voice off, level 12) then our read-back GET
// (_getAmbientSoundControl, asm type 02); c7d169b, computed by hand from the algorithm.
// Our seq after init is 1 (13 commands were sent). The read-back step is our deviation (rule A5),
// not upstream.
const SET_AMBIENT_12: &str = "1000 out 3e 0c 01 00 00 00 08 68 02 11 02 00 01 00 0c 9f 3c\n\
1010 in 3e 01 00 00 00 00 00 01 3c\n\
1010 out 3e 0c 00 00 00 00 02 66 02 76 3c\n\
1020 in 3e 01 01 00 00 00 00 02 3c\n";
// derived-upstream: sonySocketV1.js:_parseAmbientSoundControl (m0 01, m1 02, m2 00 = Ambient,
// voice 00, level 0c), device seq 1, acknowledged with seq 0; c7d169b, computed by hand.
const RET_AMBIENT_12: &str = "1030 in 3e 0c 01 00 00 00 08 67 02 01 02 00 01 00 0c 8e 3c\n\
1030 out 3e 01 00 00 00 00 00 01 3c\n";

// provenance: derived-upstream, mos9527 commit d9f7a61, which records the exchange with a real
// WH-1000XM4: `58 01 ff 06 <band+10>`, after which it reports `59 01 a0 06 ...` (Manual).
// Read-back _getEqualizer (sonySocketV1.js, c7d169b); framing computed by hand.
const SET_BANDS_ALL_1: &str = "1000 out 3e 0c 01 00 00 00 0a 58 01 ff 06 0b 0b 0b 0b 0b 0b b7 3c\n\
1010 in 3e 01 00 00 00 00 00 01 3c\n\
1010 out 3e 0c 00 00 00 00 02 56 01 65 3c\n\
1020 in 3e 01 01 00 00 00 00 02 3c\n\
1030 in 3e 0c 01 00 00 00 0a 57 01 a0 06 0b 0b 0b 0b 0b 0b 57 3c\n\
1030 out 3e 01 00 00 00 00 00 01 3c\n";

// derived-upstream: sonySocketV1.js:_getCurrentState read order (battery, equalizer, noise
// control), each command released by the previous ACK; c7d169b, computed by hand. Battery 70%.
// Then the settings reads of xm4_init_derived.txt again, as a refresh asks them (our seq and the
// device's are 1 here: the init exchange has 13 commands from each side).
const REFRESH: &str = "3000 out 3e 0c 01 00 00 00 02 10 00 1f 3c\n\
3010 in 3e 01 00 00 00 00 00 01 3c\n\
3010 out 3e 0c 00 00 00 00 02 56 01 65 3c\n\
3020 in 3e 0c 01 00 00 00 04 11 00 46 00 68 3c\n\
3020 out 3e 01 00 00 00 00 00 01 3c\n\
3030 in 3e 01 01 00 00 00 00 02 3c\n\
3030 out 3e 0c 01 00 00 00 02 66 02 77 3c\n\
3040 in 3e 0c 00 00 00 00 0a 57 01 a1 06 0a 0c 0d 0a 09 0b 56 3c\n\
3040 out 3e 01 01 00 00 00 00 02 3c\n\
3050 in 3e 01 00 00 00 00 00 01 3c\n\
3060 in 3e 0c 01 00 00 00 08 67 02 01 02 02 01 00 00 84 3c\n\
3060 out 3e 01 00 00 00 00 00 01 3c\n\
3060 out 3e 0e 00 00 00 00 03 46 01 01 59 3c\n\
3070 in 3e 01 01 00 00 00 00 02 3c\n\
3070 out 3e 0c 01 00 00 00 02 e6 02 f7 3c\n\
3080 in 3e 0e 00 00 00 00 04 47 01 01 01 5c 3c\n\
3080 out 3e 01 01 00 00 00 00 02 3c\n\
3090 in 3e 01 00 00 00 00 00 01 3c\n\
3090 out 3e 0c 00 00 00 00 02 f6 03 07 3c\n\
3100 in 3e 0c 01 00 00 00 04 e7 02 00 00 fa 3c\n\
3100 out 3e 01 00 00 00 00 00 01 3c\n\
3110 in 3e 01 01 00 00 00 00 02 3c\n\
3110 out 3e 0c 01 00 00 00 02 f6 04 09 3c\n\
3120 in 3e 0c 00 00 00 00 04 f7 03 00 01 0b 3c\n\
3120 out 3e 01 01 00 00 00 00 02 3c\n\
3130 in 3e 01 00 00 00 00 00 01 3c\n\
3130 out 3e 0c 00 00 00 00 02 f6 05 09 3c\n\
3140 in 3e 0c 01 00 00 00 05 f7 04 01 10 00 1e 3c\n\
3140 out 3e 01 00 00 00 00 00 01 3c\n\
3150 in 3e 01 01 00 00 00 00 02 3c\n\
3150 out 3e 0c 01 00 00 00 02 fa 05 0e 3c\n\
3160 in 3e 0c 00 00 00 00 04 f7 05 01 00 0d 3c\n\
3160 out 3e 01 01 00 00 00 00 02 3c\n\
3170 in 3e 01 00 00 00 00 00 01 3c\n\
3170 out 3e 0e 00 00 00 00 02 36 01 47 3c\n\
3180 in 3e 0c 01 00 00 00 06 fb 05 00 01 00 02 16 3c\n\
3180 out 3e 01 00 00 00 00 00 01 3c\n\
3190 in 3e 01 01 00 00 00 00 02 3c\n\
3200 in 3e 0e 00 00 00 00 3f 37 01 02 30 32 3a 30 30 3a 30 30 3a 61 61 3a 30 30 3a 30 31 01 0b 54 65 73 74 20 4c 61 70 74 6f 70 30 32 3a 30 30 3a 30 30 3a 61 61 3a 30 30 3a 30 32 00 0a 54 65 73 74 20 50 68 6f 6e 65 01 17 3c\n\
3200 out 3e 01 01 00 00 00 00 02 3c\n";

// derived-upstream: sonySocketBase.js:waitForResponse(protocolInfo, 5 s, 3 attempts) with
// _encodeSonyMessage toggling our seq on every command (0, 1, 0); c7d169b, computed by hand.
const NO_REPLY: &str = "# provenance: derived-upstream\n\
0 out 3e 0c 00 00 00 00 02 00 00 0e 3c\n\
10 in 3e 01 01 00 00 00 00 02 3c\n\
5000 out 3e 0c 01 00 00 00 02 00 00 0f 3c\n\
5010 in 3e 01 00 00 00 00 00 01 3c\n\
10000 out 3e 0c 00 00 00 00 02 00 00 0e 3c\n\
10010 in 3e 01 01 00 00 00 00 02 3c\n";

/// The init reply `11 00 48 00` (72%) in [`INIT`].
const RET_BATTERY_72: &str = "80 in 3e 0c 01 00 00 00 04 11 00 48 00 6a 3c\n";
// derived-upstream: sonySocketV1.js:_parseBatteryStatus layout; level 0x65 = 101 is out of range
// (upstream clamps to 100; we report an error, rule A1); c7d169b, computed by hand.
const RET_BATTERY_101: &str = "80 in 3e 0c 01 00 00 00 04 11 00 65 00 87 3c\n";

fn xm4() -> &'static ModelEntry {
    SONY_MODELS.iter().find(|m| m.name == "WH-1000XM4").unwrap()
}

/// A fictional model: the XM4 without the six-band equalizer and without wind noise reduction.
fn test_cans() -> &'static ModelEntry {
    let base = xm4();
    Box::leak(Box::new(ModelEntry {
        name: "Test Cans",
        caps: SonyCaps {
            equalizer_six_bands: false,
            wind_noise_reduction: false,
            ..base.caps
        },
        ..*base
    }))
}

fn ms(t: i64) -> Timestamp {
    Timestamp::from_millis(t)
}

fn snapshot_at(t: i64) -> Freshness {
    Freshness::Snapshot { read_at: ms(t) }
}

fn nc_off_voice() -> NcAsmSetting {
    NcAsmSetting {
        mode: ListeningMode::NoiseCancelling,
        focus_on_voice: false,
        ambient_level: 0,
    }
}

fn ambient_12() -> NcAsmSetting {
    NcAsmSetting {
        mode: ListeningMode::Ambient,
        focus_on_voice: false,
        ambient_level: 12,
    }
}

fn battery(percent: u8, charging: bool) -> Battery {
    Battery {
        percent: Percent::new(percent).unwrap(),
        charging: Some(charging),
    }
}

fn single(reading: Reading<Battery>) -> Vec<PartReading<Battery>> {
    vec![PartReading {
        part: Part::Single,
        reading,
    }]
}

struct Harness {
    transport: RecordedTransport,
    state: watch::Receiver<DeviceSnapshot>,
    commands: mpsc::Sender<SessionCommand>,
    start: Instant,
    task: JoinHandle<super::SessionEnd>,
}

async fn start(text: &str, model: &'static ModelEntry, disconnect_ms: Option<u64>) -> Harness {
    start_seeded(text, model, disconnect_ms, |s| s).await
}

/// As [`start`], with the seed snapshot changed by `seed` before the session starts.
async fn start_seeded(
    text: &str,
    model: &'static ModelEntry,
    disconnect_ms: Option<u64>,
    seed: impl FnOnce(DeviceSnapshot) -> DeviceSnapshot,
) -> Harness {
    let fixture = parse(text).unwrap();
    let device = PairedDevice {
        addr: ADDR,
        name: Some("Studio Cans".to_owned()),
        modalias: None,
        uuids: vec![SONY_V1_UUID],
        connected: true,
        identity_known: true,
    };
    let mut transport = RecordedTransport::new(device, fixture);
    if let Some(ms) = disconnect_ms {
        transport = transport.disconnect_at(ms);
    }
    let start = Instant::now();
    let clock = Clock::from_source(Arc::new(move || {
        Timestamp::from_millis(i64::try_from(start.elapsed().as_millis()).unwrap())
    }));
    let link = transport
        .open(
            ADDR,
            LinkProfile::Rfcomm {
                service: SONY_V1_UUID,
            },
        )
        .await
        .unwrap();
    let (state_tx, state) = watch::channel(seed(DeviceSnapshot::not_connected(
        DeviceId::from_bytes(ID),
        Some("Studio Cans".to_owned()),
        Some(model.name),
        Some(model.class),
    )));
    let (commands, rx) = mpsc::channel(COMMAND_CAPACITY);
    let task = tokio::spawn(run_sony_v1(link, model, clock, state_tx, rx));
    Harness {
        transport,
        state,
        commands,
        start,
        task,
    }
}

impl Harness {
    async fn until(
        &mut self,
        what: &str,
        condition: impl FnMut(&DeviceSnapshot) -> bool,
    ) -> DeviceSnapshot {
        let result = timeout(Duration::from_secs(120), self.state.wait_for(condition))
            .await
            .map(|r| r.map(|s| s.clone()));
        match result {
            Ok(Ok(snapshot)) => snapshot,
            Ok(Err(_)) => panic!("session ended before {what}: {:?}", *self.state.borrow()),
            Err(elapsed) => panic!("{elapsed} waiting for {what}: {:?}", *self.state.borrow()),
        }
    }

    async fn init_done(&mut self) -> DeviceSnapshot {
        self.until("init", |s| matches!(s.listening, Reading::Value { .. }))
            .await
    }

    async fn at(&self, t: u64) {
        sleep_until(self.start.checked_add(Duration::from_millis(t)).unwrap()).await;
    }

    fn now_ms(&self) -> u128 {
        self.start.elapsed().as_millis()
    }

    async fn set(&self, setting: Setting) -> oneshot::Receiver<Result<WriteOutcome, ApiError>> {
        let (tx, rx) = oneshot::channel();
        self.commands
            .send(SessionCommand::Set(setting, tx))
            .await
            .unwrap();
        rx
    }

    async fn ended(self) -> (DeviceSnapshot, RecordedTransport) {
        timeout(Duration::from_secs(120), self.task)
            .await
            .unwrap()
            .unwrap();
        let snapshot = self.state.borrow().clone();
        (snapshot, self.transport)
    }
}

#[test]
fn fixtures_render_canonically() {
    for text in [INIT, NO_EQ_INIT] {
        let fixture = parse(text).unwrap();
        assert_eq!(render(&fixture), text);
        assert_eq!(fixture.header_value("provenance"), Some("derived-upstream"));
    }
}

#[tokio::test(start_paused = true)]
async fn init_reads_battery_mode_eq_firmware() {
    let mut h = start(INIT, xm4(), None).await;
    let s = h.init_done().await;
    // derived-upstream: sonySocketV1.js:_parseBatteryStatus (11 00 48 00: single, 72%, status 00
    // not charging), reply at fixture time 80, c7d169b
    assert_eq!(
        s.battery,
        single(Reading::Value {
            value: battery(72, false),
            freshness: snapshot_at(80),
        })
    );
    // derived-upstream: sonySocketV1.js:_parseAmbientSoundControl (01 02 02 = NC on a wind model,
    // voice 00, level 00), reply at 120, c7d169b
    assert_eq!(
        s.listening,
        Reading::Value {
            value: WriteState::Confirmed(nc_off_voice()),
            freshness: snapshot_at(120),
        }
    );
    // derived-upstream: sonySocketV1.js:_parseEqualizer (a1 = Custom1, bands wire - 10), at 100
    assert_eq!(
        s.equalizer,
        Reading::Value {
            value: WriteState::Confirmed(Equalizer {
                preset: EqPreset::Custom1,
                bands: [0, 2, 3, 0, -1, 1],
            }),
            freshness: snapshot_at(100),
        }
    );
    // derived-upstream: sonySocketV1.js:_parseDeviceInfoFirmware ("2.5.0"), reply at 40
    assert_eq!(
        s.firmware,
        Reading::Value {
            value: "2.5.0".to_owned(),
            freshness: snapshot_at(40),
        }
    );
    // our deviation (rule D3): the link shows connected from the session's start
    assert_eq!(s.link, LinkState::Connected { since: ms(0) });
    assert_eq!(s.name.as_deref(), Some("Studio Cans"));
    assert_eq!(s.model, Some("WH-1000XM4"));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn acks_every_incoming_command() {
    // The second NTFY is delivered only after the ACK (seq 0) of the first was written.
    let mut h = start(&format!("{INIT}{NTFY_55}{NTFY_60}"), xm4(), None).await;
    let s = h
        .until("second notification", |s| {
            s.battery.first().and_then(|p| p.reading.value()) == Some(&battery(60, true))
        })
        .await;
    // derived-upstream: sonySocketV1.js:_parseBatteryStatus (3c = 60%, status 01 charging), 2100
    assert_eq!(
        s.battery,
        single(Reading::Value {
            value: battery(60, true),
            freshness: Freshness::Live {
                received_at: ms(2100),
            },
        })
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn notification_is_live() {
    let mut h = start(&format!("{INIT}{NTFY_55}"), xm4(), None).await;
    let s = h
        .until("notification", |s| {
            s.battery.first().and_then(|p| p.reading.value()) == Some(&battery(55, false))
        })
        .await;
    // derived-upstream: sonySocketV1.js:handleMessageType1 (0x13 is a notification) at 2000
    assert_eq!(
        s.battery,
        single(Reading::Value {
            value: battery(55, false),
            freshness: Freshness::Live {
                received_at: ms(2000),
            },
        })
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn write_confirmed_by_read_back() {
    let mut h = start(
        &format!("{INIT}{SET_AMBIENT_12}{RET_AMBIENT_12}"),
        xm4(),
        None,
    )
    .await;
    h.init_done().await;
    h.at(1000).await;
    let outcome = h.set(Setting::Listening(ambient_12())).await;
    let pending = h
        .until("pending", |s| {
            matches!(
                s.listening,
                Reading::Value {
                    value: WriteState::Pending { .. },
                    ..
                }
            )
        })
        .await;
    // our deviation (rule A5), not upstream: pending shows the last confirmed value until the
    // device reports; the write was sent at 1000
    assert_eq!(
        pending.listening,
        Reading::Value {
            value: WriteState::Pending {
                requested: ambient_12(),
                last_confirmed: nc_off_voice(),
                since: ms(1000),
            },
            freshness: snapshot_at(120),
        }
    );
    assert_eq!(outcome.await.unwrap(), Ok(WriteOutcome::Confirmed));
    let s = h.state.borrow().clone();
    // derived-upstream: sonySocketV1.js:_parseAmbientSoundControl of the read-back reply at 1030
    assert_eq!(
        s.listening,
        Reading::Value {
            value: WriteState::Confirmed(ambient_12()),
            freshness: snapshot_at(1030),
        }
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn write_without_answer_is_not_confirmed_and_not_resent() {
    let mut h = start(&format!("{INIT}{SET_AMBIENT_12}"), xm4(), None).await;
    h.init_done().await;
    h.at(1000).await;
    let outcome = h.set(Setting::Listening(ambient_12())).await;
    assert_eq!(outcome.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    // our deviation (rule A5), not upstream: the read-back GET went out at 1010 and gets 5 s
    // (sonySocketBase.js:waitForResponse default timeout)
    assert_eq!(h.now_ms(), 6010);
    let s = h.state.borrow().clone();
    assert_eq!(
        s.listening,
        Reading::Value {
            value: WriteState::NotConfirmed {
                requested: ambient_12(),
                last_confirmed: nc_off_voice(),
            },
            freshness: snapshot_at(120),
        }
    );
    // our deviation (rule A5), not upstream: the SET is never re-sent; lockstep replay would
    // record a second SET as a mismatch.
    h.at(30_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
    assert!(!h.task.is_finished());
}

#[tokio::test(start_paused = true)]
async fn link_drop_during_write() {
    let mut h = start(&format!("{INIT}{SET_AMBIENT_12}"), xm4(), Some(1500)).await;
    h.init_done().await;
    h.at(1000).await;
    let outcome = h.set(Setting::Listening(ambient_12())).await;
    assert_eq!(outcome.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    let (s, transport) = h.ended().await;
    // our deviation (rule A2), not upstream: every value turns stale at the drop time (1500)
    let stale = Freshness::Stale { since: ms(1500) };
    assert_eq!(s.link, LinkState::Lost { at: ms(1500) });
    assert_eq!(
        s.listening,
        Reading::Value {
            value: WriteState::NotConfirmed {
                requested: ambient_12(),
                last_confirmed: nc_off_voice(),
            },
            freshness: stale,
        }
    );
    assert_eq!(
        s.battery,
        single(Reading::Value {
            value: battery(72, false),
            freshness: stale,
        })
    );
    assert!(matches!(s.equalizer, Reading::Value { freshness, .. } if freshness == stale));
    assert!(matches!(s.firmware, Reading::Value { freshness, .. } if freshness == stale));
    assert_eq!(transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn feature_not_on_model_is_refused() {
    let mut h = start(NO_EQ_INIT, test_cans(), None).await;
    let s = h.init_done().await;
    // our deviation (rule A10), not upstream: a feature off in the model table is Unsupported
    assert_eq!(
        s.equalizer,
        Reading::Unsupported {
            reason: "Equalizer is not on Test Cans".to_owned(),
        }
    );
    let outcome = h.set(Setting::EqPreset(EqPreset::BassBoost)).await;
    assert_eq!(
        outcome.await.unwrap(),
        Err(ApiError::FeatureNotOnModel {
            feature: "Equalizer",
            model: "Test Cans",
        })
    );
    // derived-upstream: sonySocketV1.js:setAmbientSoundControl has no wind code without
    // windNoiseReduction; Request::payload refuses it, and nothing is sent
    let wind = NcAsmSetting {
        mode: ListeningMode::Wind,
        ..nc_off_voice()
    };
    let outcome = h.set(Setting::Listening(wind)).await;
    assert_eq!(
        outcome.await.unwrap(),
        Err(ApiError::FeatureNotOnModel {
            feature: "wind noise reduction",
            model: "Test Cans",
        })
    );
    // derived-upstream: sonySocketV1.js:_parseAmbientSoundControl accepts levels 0..=20 only
    let loud = NcAsmSetting {
        ambient_level: 21,
        ..ambient_12()
    };
    let outcome = h.set(Setting::Listening(loud)).await;
    assert_eq!(
        outcome.await.unwrap(),
        Err(ApiError::InvalidValue {
            what: "ambient level"
        })
    );
    // Nothing was written: the fixture has no line for any of these.
    h.at(10_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn bad_value_marks_reading_error_and_continues() {
    let text = INIT.replace(RET_BATTERY_72, RET_BATTERY_101);
    assert_ne!(text, INIT);
    let mut h = start(&format!("{text}{NTFY_55}"), xm4(), None).await;
    let s = h.init_done().await;
    // our deviation (rule A1), not upstream: upstream clamps 101 to 100
    assert_eq!(
        s.battery,
        single(Reading::Error(ReadError::InvalidValue {
            what: "battery level",
            raw: 101,
        }))
    );
    let s = h
        .until("notification", |s| {
            s.battery.first().and_then(|p| p.reading.value()).is_some()
        })
        .await;
    assert_eq!(
        s.battery,
        single(Reading::Value {
            value: battery(55, false),
            freshness: Freshness::Live {
                received_at: ms(2000),
            },
        })
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn init_without_reply_reports_no_reply() {
    let mut h = start(NO_REPLY, xm4(), None).await;
    let s = h
        .until("init failure", |s| {
            s.firmware == Reading::Error(ReadError::NoReply)
        })
        .await;
    // derived-upstream: sonySocketBase.js:waitForResponse gives up after 3 attempts of 5 s
    assert_eq!(h.now_ms(), 15_000);
    assert_eq!(s.battery, single(Reading::Error(ReadError::NoReply)));
    assert_eq!(s.listening, Reading::Error(ReadError::NoReply));
    assert_eq!(s.equalizer, Reading::Error(ReadError::NoReply));
    assert_eq!(s.link, LinkState::Connected { since: ms(0) });
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn eq_bands_write_confirmed() {
    let mut h = start(&format!("{INIT}{SET_BANDS_ALL_1}"), xm4(), None).await;
    h.init_done().await;
    h.at(1000).await;
    let outcome = h.set(Setting::EqBands([1; 6])).await;
    assert_eq!(outcome.await.unwrap(), Ok(WriteOutcome::Confirmed));
    let s = h.state.borrow().clone();
    // provenance: as SET_BANDS_ALL_1 (a0 = Manual, 0b - 10 = 1), read back at 1030
    assert_eq!(
        s.equalizer,
        Reading::Value {
            value: WriteState::Confirmed(Equalizer {
                preset: EqPreset::Manual,
                bands: [1; 6],
            }),
            freshness: snapshot_at(1030),
        }
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// Only the bands were asked for, so a device that reports them under another preset has applied
// them; one that kept its old bands (what a WH-1000XM4 does with a frame it drops: mos9527 commit
// d9f7a61) has not. The replies are synthetic, laid out as RET in SET_BANDS_ALL_1.
#[tokio::test(start_paused = true)]
async fn eq_bands_are_decided_by_the_bands_reported() {
    const RET: &str = "3e 0c 01 00 00 00 0a 57 01 a0 06 0b 0b 0b 0b 0b 0b 57 3c";
    for (reply, want) in [
        (
            "3e 0c 01 00 00 00 0a 57 01 a1 06 0b 0b 0b 0b 0b 0b 58 3c",
            WriteOutcome::Confirmed,
        ),
        (
            "3e 0c 01 00 00 00 0a 57 01 a1 06 0a 0c 0d 0a 09 0b 57 3c",
            WriteOutcome::NotConfirmed,
        ),
    ] {
        assert_eq!(SET_BANDS_ALL_1.matches(RET).count(), 1);
        let text = format!("{INIT}{}", SET_BANDS_ALL_1.replace(RET, reply));
        let mut h = start(&text, xm4(), None).await;
        h.init_done().await;
        h.at(1000).await;
        let outcome = h.set(Setting::EqBands([1; 6])).await;
        assert_eq!(outcome.await.unwrap(), Ok(want));
        assert_eq!(h.transport.mismatches(), Vec::<String>::new());
    }
}

#[tokio::test(start_paused = true)]
async fn refresh_reads_state_again() {
    let mut h = start(&format!("{INIT}{REFRESH}"), xm4(), None).await;
    h.init_done().await;
    h.at(3000).await;
    h.commands.send(SessionCommand::Refresh).await.unwrap();
    let s = h
        .until("refreshed", |s| {
            matches!(s.listening, Reading::Value { freshness, .. } if freshness == snapshot_at(3060))
        })
        .await;
    // derived-upstream: sonySocketV1.js:_parseBatteryStatus (46 = 70%) at 3020
    assert_eq!(
        s.battery,
        single(Reading::Value {
            value: battery(70, false),
            freshness: snapshot_at(3020),
        })
    );
    assert!(
        matches!(s.equalizer, Reading::Value { freshness, .. } if freshness == snapshot_at(3040))
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn close_marks_values_stale() {
    let mut h = start(INIT, xm4(), None).await;
    h.init_done().await;
    h.at(500).await;
    h.commands.send(SessionCommand::Close).await.unwrap();
    let (s, transport) = h.ended().await;
    // our deviation (rule A2): closing turns every value stale and the link not connected
    assert_eq!(
        s.link,
        LinkState::NotConnected {
            last_seen: Some(ms(500)),
        }
    );
    assert_eq!(
        s.battery,
        single(Reading::Value {
            value: battery(72, false),
            freshness: Freshness::Stale { since: ms(500) },
        })
    );
    assert_eq!(transport.mismatches(), Vec::<String>::new());
}

// derived-upstream: sonySocketBase.js:waitForResponse(supportFunctions, 5 s, 3 attempts),
// c7d169b, computed by hand: the init exchange of [`INIT`] up to the device's ACK of the
// support-functions GET (sent at 30, seq 0), then no reply; the GET is re-asked at 5030 (seq 1)
// and 10030 (seq 0). The firmware reply (2.5.0) arrived at 40.
fn support_never_answered() -> String {
    let head: String = INIT
        .lines()
        .take_while(|l| !l.starts_with("60 "))
        .flat_map(|l| [l, "\n"])
        .collect();
    format!(
        "{head}5030 out 3e 0c 01 00 00 00 02 06 00 15 3c\n\
10030 out 3e 0c 00 00 00 00 02 06 00 14 3c\n"
    )
}

// derived-upstream: sonySocketV1.js:_parseProtocolInfo needs the major and minor bytes; a reply
// with only the opcode (`01`, length 1, checksum 0c+01+01 = 0e) is too short. It is acknowledged
// (seq 1) and must not satisfy the ask, so the GET is re-asked at 5000 with seq 1
// (sonySocketBase.js:waitForResponse); c7d169b, computed by hand.
const BAD_PROTOCOL_INFO: &str = "# provenance: derived-upstream\n\
0 out 3e 0c 00 00 00 00 02 00 00 0e 3c\n\
10 in 3e 01 01 00 00 00 00 02 3c\n\
20 in 3e 0c 00 00 00 00 01 01 0e 3c\n\
20 out 3e 01 01 00 00 00 00 02 3c\n\
5000 out 3e 0c 01 00 00 00 02 00 00 0f 3c\n";

#[tokio::test(start_paused = true)]
async fn set_before_state_known_is_state_unknown_and_full_queue_is_too_many_requests() {
    let mut h = start(NO_REPLY, xm4(), None).await;
    h.at(100).await;
    // Init is still waiting on the device: nine Sets arrive; the first COMMAND_CAPACITY are held
    // back, the next one is refused.
    let mut held = Vec::new();
    for _ in 0..COMMAND_CAPACITY {
        held.push(h.set(Setting::Listening(ambient_12())).await);
    }
    let refused = h.set(Setting::Listening(ambient_12())).await;
    // our deviation (rule B3): the queue being full is said as such, not "a write is pending"
    assert_eq!(refused.await.unwrap(), Err(ApiError::TooManyRequests));
    // Init fails (no reply); the held Sets then find no current noise-control value.
    for outcome in held {
        assert_eq!(
            outcome.await.unwrap(),
            Err(ApiError::StateUnknown {
                feature: "noise control"
            })
        );
    }
    h.until("init failure", |s| {
        s.listening == Reading::Error(ReadError::NoReply)
    })
    .await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn failed_init_keeps_firmware_already_received() {
    let mut h = start(&support_never_answered(), xm4(), None).await;
    let s = h
        .until("init failure", |s| {
            s.battery == single(Reading::Error(ReadError::NoReply))
        })
        .await;
    // derived-upstream: sonySocketBase.js:waitForResponse gives up 5 s after the third ask (10030)
    assert_eq!(h.now_ms(), 15_030);
    // derived-upstream: sonySocketV1.js:_parseDeviceInfoFirmware ("2.5.0"), reply at 40
    assert_eq!(
        s.firmware,
        Reading::Value {
            value: "2.5.0".to_owned(),
            freshness: snapshot_at(40),
        }
    );
    assert_eq!(s.listening, Reading::Error(ReadError::NoReply));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn undecodable_protocol_info_does_not_answer_the_ask() {
    let h = start(BAD_PROTOCOL_INFO, xm4(), None).await;
    // Lockstep: going on to the firmware GET at 20 would be a mismatch; the re-ask at 5000 is the
    // next out line.
    h.at(5_100).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
    assert!(!h.task.is_finished());
}

#[tokio::test(start_paused = true)]
async fn seeded_values_are_stale_from_the_start() {
    let seed = |mut s: DeviceSnapshot| {
        s.battery = single(Reading::Value {
            value: battery(40, false),
            freshness: Freshness::Live {
                received_at: ms(-500),
            },
        });
        s.firmware = Reading::Value {
            value: "2.4.0".to_owned(),
            freshness: snapshot_at(-400),
        };
        s
    };
    let mut h = start_seeded(NO_REPLY, xm4(), None, seed).await;
    // our rule A2: whatever the caller seeds is not current once the session runs
    let s = h
        .until("session start", |s| {
            matches!(s.link, LinkState::Connected { .. })
        })
        .await;
    assert_eq!(
        s.battery,
        single(Reading::Value {
            value: battery(40, false),
            freshness: Freshness::Stale { since: ms(0) },
        })
    );
    assert_eq!(
        s.firmware,
        Reading::Value {
            value: "2.4.0".to_owned(),
            freshness: Freshness::Stale { since: ms(0) },
        }
    );
}

#[tokio::test(start_paused = true)]
async fn busy_readings_stop_saying_busy_when_the_session_starts() {
    // The supervisor showed every reading `Error(ControlChannelBusy)` while another app held the
    // channel; now the open succeeded and this session holds it.
    let seed = |mut s: DeviceSnapshot| {
        s.battery = single(Reading::Error(ReadError::ControlChannelBusy));
        s.listening = Reading::Error(ReadError::ControlChannelBusy);
        s.equalizer = Reading::Error(ReadError::ControlChannelBusy);
        s.firmware = Reading::Error(ReadError::ControlChannelBusy);
        s
    };
    let mut h = start_seeded(NO_REPLY, xm4(), None, seed).await;
    let s = h
        .until("session start", |s| {
            matches!(s.link, LinkState::Connected { .. })
        })
        .await;
    // Mid-init (nothing answered yet): our rule A1, not upstream. "Another app is using the
    // control channel" is false while we hold it; the readings show what a session shows before
    // its first reply on a fresh link: every reading, and the battery part that was busy, is
    // not read yet (`ReadError::NotReadYet`; before it existed this test saw the part dropped
    // and `NotConnected`, which under a connected link was misleading). No value is guessed.
    assert_eq!(s.link, LinkState::Connected { since: ms(0) });
    assert_eq!(s.battery, single(Reading::Error(ReadError::NotReadYet)));
    assert_eq!(s.listening, Reading::Error(ReadError::NotReadYet));
    assert_eq!(s.equalizer, Reading::Error(ReadError::NotReadYet));
    assert_eq!(s.firmware, Reading::Error(ReadError::NotReadYet));
}

#[tokio::test(start_paused = true)]
async fn busy_reset_keeps_unsupported_and_other_errors() {
    // Only the busy readings change (to not read yet); a feature the model lacks stays
    // Unsupported, and another error is left for the session to replace.
    let seed = |mut s: DeviceSnapshot| {
        s.battery = single(Reading::Error(ReadError::NoReply));
        s.listening = Reading::Error(ReadError::ControlChannelBusy);
        s.firmware = Reading::Error(ReadError::ControlChannelBusy);
        s
    };
    let mut h = start_seeded(NO_REPLY, test_cans(), None, seed).await;
    let s = h
        .until("session start", |s| {
            matches!(s.link, LinkState::Connected { .. })
        })
        .await;
    assert_eq!(s.battery, single(Reading::Error(ReadError::NoReply)));
    assert_eq!(s.listening, Reading::Error(ReadError::NotReadYet));
    assert_eq!(
        s.equalizer,
        Reading::Unsupported {
            reason: "Equalizer is not on Test Cans".to_owned(),
        }
    );
    assert_eq!(s.firmware, Reading::Error(ReadError::NotReadYet));
}

mod protocol;

// The protocol info is asked for three times, 5 s each: the readings are awaited until the last.
#[tokio::test(start_paused = true)]
async fn the_readings_are_awaited_until_the_last_attempt_ends() {
    let h = start(NO_REPLY, xm4(), None).await;
    h.at(14_000).await;
    assert!(h.state.borrow().awaiting_first_read);
    h.at(15_100).await;
    assert!(!h.state.borrow().awaiting_first_read);
}

/// Noise cancelling set at 2000 ms: `nc` is the mode asked for with the level the reading shows.
// derived-upstream: sonySocketV1.js:setAmbientSoundControl (level 0 in noise cancelling), then our
// read-back; c7d169b. The level 0 reply is observed: mos9527@6d6296ad tests/WH-1000XM3-4.5.2
// (`67 02 01 02 02 01 00 00`). Framing computed by hand.
const SET_NC: &str = "2000 out 3e 0c 01 00 00 00 08 68 02 11 02 02 01 00 00 95 3c\n\
2010 in 3e 01 00 00 00 00 00 01 3c\n\
2010 out 3e 0c 00 00 00 00 02 66 02 76 3c\n\
2020 in 3e 01 01 00 00 00 00 02 3c\n\
2030 in 3e 0c 00 00 00 00 08 67 02 01 02 02 01 00 00 83 3c\n\
2030 out 3e 01 01 00 00 00 00 02 3c\n";

// provenance: ours. In noise cancelling a v1 device reports level 0 (see [`SET_NC`]), so the
// level it last confirmed in Ambient on this link is what switching back must send, not 1.
#[tokio::test(start_paused = true)]
async fn switching_back_to_ambient_keeps_the_level_confirmed_there() {
    let back = SET_AMBIENT_12
        .replace("1000 ", "3000 ")
        .replace("1010 ", "3010 ")
        .replace("1020 ", "3020 ")
        + &RET_AMBIENT_12.replace("1030 ", "3030 ");
    let text = format!("{INIT}{SET_AMBIENT_12}{RET_AMBIENT_12}{SET_NC}{back}");
    let mut h = start(&text, xm4(), None).await;
    h.init_done().await;
    h.at(1000).await;
    let set = h.set(Setting::Listening(ambient_12())).await;
    assert_eq!(set.await.unwrap(), Ok(WriteOutcome::Confirmed));
    for (at, mode) in [
        (2000, ListeningMode::NoiseCancelling),
        (3000, ListeningMode::Ambient),
    ] {
        h.at(at).await;
        // What every front end asks for: the mode, with the rest as the reading shows it.
        let shown = *h.state.borrow().listening.value().unwrap().shown();
        let set = h
            .set(Setting::Listening(NcAsmSetting { mode, ..shown }))
            .await;
        assert_eq!(set.await.unwrap(), Ok(WriteOutcome::Confirmed));
    }
    assert_eq!(
        h.state.borrow().listening.value(),
        Some(&WriteState::Confirmed(ambient_12()))
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// provenance: ours: a level is never invented. None was confirmed in Ambient on this link, so the
// lowest one is sent, as upstream does (sonySocketV1.js:setAmbientSoundControl `Math.max(1, level)`,
// c7d169b).
#[tokio::test(start_paused = true)]
async fn ambient_with_no_level_seen_is_sent_as_before() {
    let text = format!(
        "{INIT}1000 out 3e 0c 01 00 00 00 08 68 02 11 02 00 01 00 01 94 3c\n\
1010 in 3e 01 00 00 00 00 00 01 3c\n\
1010 out 3e 0c 00 00 00 00 02 66 02 76 3c\n\
1020 in 3e 01 01 00 00 00 00 02 3c\n\
1030 in 3e 0c 01 00 00 00 08 67 02 01 02 00 01 00 01 83 3c\n\
1030 out 3e 01 00 00 00 00 00 01 3c\n"
    );
    let mut h = start(&text, xm4(), None).await;
    h.init_done().await;
    h.at(1000).await;
    let shown = *h.state.borrow().listening.value().unwrap().shown();
    let set = h
        .set(Setting::Listening(NcAsmSetting {
            mode: ListeningMode::Ambient,
            ..shown
        }))
        .await;
    assert_eq!(set.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}
