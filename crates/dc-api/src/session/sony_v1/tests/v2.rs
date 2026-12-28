//! Sony v2 session reads (WH-1000XM5, WF-1000XM5), replayed in lockstep as the v1 tests are.
//!
//! The two fixture files and the streams in [`streams`] are computed by hand from the upstream
//! framing algorithm; their values and support lists are synthetic inputs, not observed. Every
//! expected reading below is derived-upstream: decoded from bytes laid out as the named parse
//! function of sonySocketV2.js reads them (BudsLink c7d169b), except where a comment names our
//! deviation.

use dc_core::WriteState;
use dc_protocol::model::SONY_V2_UUID;
use dc_protocol::sony::frame::MessageType;
use dc_protocol::sony::guard::{DISABLED_COMMANDS, Dialect};
use dc_transport::{Dir, parse, render};

use super::*;
use crate::session::sony_v1::run_sony_v2;
use crate::{
    AutoPowerOff, PairedHost, Speak2ChatSensitivity, Speak2ChatTimeout, SpeakToChatConfig,
    TenBandEqualizer, TenBandPreset,
};

mod firmware;
mod hosts;
mod listed;
mod modes;
mod own;
mod power_off;
mod silence;
mod streams;
mod touch;
mod voice;
mod write;

const XM5_INIT: &str = include_str!("../../../../tests/fixtures/xm5_init_derived.txt");
const WF_INIT: &str = include_str!("../../../../tests/fixtures/wf_xm5_init_derived.txt");

// The reasons a reading is unsupported once the device's support list is known (exact copy).
const NOTHING_LISTED: &str = "the device reported no supported functions";
const NO_BATTERY_FUNCTION: &str = "the device lists no battery function for this part";
const NO_NC_FUNCTION: &str = "the device lists no noise-control function";
// ours: the six-band reading of a ten-band model, whose equalizer is `ten_band_equalizer`.
const TEN_BANDS: &str =
    "Choosing a preset of this model's ten-band equalizer is not supported yet.";
/// The same on a model whose own presets can be chosen.
const TEN_BANDS_APART: &str = "This model has a ten-band equalizer instead.";
/// The models with voice notifications two sources agree on, when the device lists none of them.
const NO_VOICE: &str = "the device lists no voice notifications setting";

/// The last line of `xm5_init_derived.txt`'s host reply: `37 02 00 00`, device seq 0.
const XM5_HOSTS_NONE: &str = "280 in 3e 0e 00 00 00 00 04 37 02 00 00 4b 3c\n";
// derived-upstream: sonySocketV2.js:_parseDeviceList (:1019-1064: `37 02 n {addr17 conn b b b
// nameLen name}*n pb`), the Task 4 two-host list (dc-protocol scrub.rs `v2_device_list`), device
// seq 0 as the line it replaces; c7d169b, computed by hand from the algorithm.
const XM5_HOSTS_TWO: &str = "280 in 3e 0e 00 00 00 00 47 37 02 02 30 32 3a 30 30 3a 30 30 3a 41 41 3a 30 30 3a 30 31 01 00 00 00 0b 44 65 73 6b 20 4c 61 70 74 6f 70 30 32 3a 30 30 3a 30 30 3a 41 41 3a 30 30 3a 30 32 00 00 00 00 0c 50 6f 63 6b 65 74 20 50 68 6f 6e 65 01 4f 3c\n";
const HOST_ADDRESSES: [&str; 2] = ["02:00:00:AA:00:01", "02:00:00:AA:00:02"];
const HOST_NAMES: [&str; 2] = ["Desk Laptop", "Pocket Phone"];

/// The battery reply of `xm5_init_derived.txt` (`23 08 50 00`) and the same with level 0x65.
const RET_BATTERY_80: &str = "100 in 3e 0c 00 00 00 00 04 23 08 50 00 8b 3c\n";
// derived-upstream: sonySocketV2.js:_parseBatteryStatus layout (:286-311), level 0x65 = 101 is
// out of range (upstream clamps it to 100; we report an error, rule A1); computed by hand.
const RET_BATTERY_101: &str = "100 in 3e 0c 00 00 00 00 04 23 08 65 00 a0 3c\n";

// derived-upstream: sonySocketV2.js:handleMessageType1 (POWER_NTFY_STATUS 0x25) and
// _parseBatteryStatus (08 = SINGLE_THD, 3c = 60% escaped as 3d 2c, 01 charging), device seq 1
// (13 replies came before), acknowledged with seq 0 (_encodeAck); c7d169b, computed by hand.
const NTFY_60: &str = "2000 in 3e 0c 01 00 00 00 04 25 08 3d 2c 01 7b 3c\n\
2000 out 3e 01 00 00 00 00 00 01 3c\n";

/// The init stream of a WH-1000XM6: the XM5 one with the adaptive-ambient type
/// ([`streams::XM5_ASM_NA`]), listing the equalizer function 0x57 (type `04`), which is asked and
/// answered with ten bands.
// provenance: derived-doc, a WH-1000XM6 answers `56 04` with `57 04 preset 0a band*10`
// (Sony-Sound-Studio src-tauri/src/discovery.rs L2892, c089ec8f); derived-upstream, 0x57 is
// PRESET_EQ_AND_ERRORCODE (BudsLink sonyConfig.js, c7d169b). The values are synthetic, the frames
// computed by hand from the framing algorithm.
fn xm6_init() -> String {
    let mut text = streams::XM5_ASM_NA.to_owned();
    for (from, to) in [
        (
            "60 in 3e 0c 00 00 00 00 0b 07 00 04 28 00 50 00 6d 00 25 00 2c 3c\n",
            "60 in 3e 0c 00 00 00 00 0b 07 00 04 28 00 57 00 6d 00 25 00 33 3c\n",
        ),
        (
            "90 out 3e 0c 01 00 00 00 02 56 00 65 3c\n",
            "90 out 3e 0c 01 00 00 00 02 56 04 69 3c\n",
        ),
        (
            "120 in 3e 0c 01 00 00 00 0a 57 00 10 06 0a 0c 0d 0a 09 0b c5 3c\n",
            "120 in 3e 0c 01 00 00 00 0e 57 04 a0 0a 08 09 06 06 05 04 06 07 08 0c 67 3c\n",
        ),
    ] {
        assert_eq!(text.matches(from).count(), 1, "{from}");
        text = text.replace(from, to);
    }
    text
}

fn model(name: &str) -> &'static ModelEntry {
    SONY_MODELS.iter().find(|m| m.name == name).unwrap()
}

fn value<T>(value: T, read_at: i64) -> Reading<WriteState<T>> {
    Reading::Value {
        value: WriteState::Confirmed(value),
        freshness: snapshot_at(read_at),
    }
}

fn unsupported<T>(reason: &str) -> Reading<T> {
    Reading::Unsupported {
        reason: reason.to_owned(),
    }
}

/// What a reading is when the wire guard turns its request off (`docs/sony-id-audit.md`): the
/// guard's own reason for that command.
fn turned_off<T>(kind: MessageType, opcode: u8, sub: u8) -> Reading<T> {
    unsupported(disabled_reason(kind, opcode, sub))
}

fn disabled_reason(kind: MessageType, opcode: u8, sub: u8) -> &'static str {
    DISABLED_COMMANDS
        .iter()
        .find(|c| c.dialect == Dialect::V2 && c.kind == kind && c.opcode == opcode && c.sub == sub)
        .unwrap()
        .reason
}

/// The voice notifications of a WH-1000XM5 or WF-1000XM5 whose list names none, as these fixtures' lists: never
/// asked, never written.
fn voice_off() -> Reading<WriteState<bool>> {
    unsupported(NO_VOICE)
}

/// The EBB equalizer (`56 01`) is turned off: never asked, never written.
fn ebb_off() -> Reading<WriteState<Equalizer>> {
    turned_off(MessageType::Command1, 0x56, 0x01)
}

fn part(part: Part, reading: Reading<Battery>) -> PartReading<Battery> {
    PartReading { part, reading }
}

/// As the v1 `start`, driving the session with `run_sony_v2` over the v2 profile.
async fn start_v2(text: &str, model: &'static ModelEntry, disconnect_ms: Option<u64>) -> Harness {
    let fixture = parse(text).unwrap();
    let device = PairedDevice {
        addr: ADDR,
        name: Some("Studio Cans".to_owned()),
        modalias: None,
        uuids: vec![SONY_V2_UUID],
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
                service: SONY_V2_UUID,
            },
        )
        .await
        .unwrap();
    let (state_tx, state) = watch::channel(DeviceSnapshot::not_connected(
        DeviceId::from_bytes(ID),
        Some("Studio Cans".to_owned()),
        Some(model.name),
        Some(model.class),
    ));
    let (commands, rx) = mpsc::channel(COMMAND_CAPACITY);
    let task = tokio::spawn(run_sony_v2(link, model, clock, state_tx, rx));
    Harness {
        transport,
        state,
        commands,
        start,
        task,
    }
}

async fn hosts_done(h: &mut Harness) -> DeviceSnapshot {
    h.until("paired hosts", |s| {
        matches!(s.paired_hosts, Reading::Value { .. })
    })
    .await
}

/// Waits past any write the session could still make, then checks nothing was written that the
/// fixture does not hold, and that the link is up.
async fn quiet_after(h: &Harness, t: u64) {
    h.at(t).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
    assert!(matches!(h.state.borrow().link, LinkState::Connected { .. }));
}

fn xm5() -> &'static ModelEntry {
    model("WH-1000XM5")
}

fn wf() -> &'static ModelEntry {
    model("WF-1000XM5")
}

/// The readings of `xm5_init_derived.txt` other than the battery and the paired hosts.
fn assert_xm5_rest(s: &DeviceSnapshot) {
    // derived-upstream: sonySocketV2.js:_parseDeviceInfoFirmware (:128, 05 02 05 "1.2.3"), at 40
    assert_eq!(
        s.firmware,
        Reading::Value {
            value: "1.2.3".to_owned(),
            freshness: snapshot_at(40),
        }
    );
    // derived-upstream: sonySocketV2.js:_parseAmbientSoundControl (:343, 67 17: type 17, on 01,
    // amb 01 = Ambient, voice 01, level 0c), at 140
    assert_eq!(
        s.listening,
        value(
            NcAsmSetting {
                mode: ListeningMode::Ambient,
                focus_on_voice: true,
                ambient_level: 12,
            },
            140
        )
    );
    // derived-upstream: sonySocketV2.js:_parseEqualizer (:595, 57 00 10 06: Bright, bands wire
    // - 10), sonyConfig.js:EqualizerPreset BRIGHT 0x10, at 120
    assert_eq!(
        s.equalizer,
        value(
            Equalizer {
                preset: EqPreset::Bright,
                bands: [0, 2, 3, 0, -1, 1],
            },
            120
        )
    );
    // wire safety: turned off, so never asked (docs/sony-id-audit.md)
    assert_eq!(s.voice_notifications, voice_off());
    // derived-upstream: sonySocketV2.js:_parseAudioUpsampling (:666, e7 01 01)
    assert_eq!(s.dsee, value(true, 180));
    // derived-upstream: sonySocketV2.js:_parsePauseWhenTakenOff (:864, f7 01 00: disabled 00)
    assert_eq!(s.pause_when_taken_off, value(true, 200));
    // derived-upstream: sonySocketV2.js:_parseAutomaticPowerOff (:896, 27 05 10 00: state 10 =
    // enabled, sonyConfig.js:AutoPowerOffState; the XM5 has no timed power off)
    assert_eq!(s.auto_power_off, value(AutoPowerOff::WhenTakenOff, 220));
    // derived-upstream: sonySocketV2.js:_parseSpeakToChatEnable (:462, f7 0c 01: disable 01)
    assert_eq!(s.speak_to_chat, value(false, 240));
    // derived-upstream: sonySocketV2.js:_parseSpeakToChatConfig (:495, fb 0c 01 02),
    // sonyConfig.js:Speak2ChatSensitivity HIGH 01, Speak2ChatTimeout LONG 02
    assert_eq!(
        s.speak_to_chat_config,
        value(
            SpeakToChatConfig {
                sensitivity: Speak2ChatSensitivity::High,
                timeout: Speak2ChatTimeout::Long,
            },
            260
        )
    );
}

/// The XM5 battery reply: `23 08 50 00`, single (08 = `SINGLE_THD`) 80%, status 00, at 100.
fn xm5_battery() -> Vec<PartReading<Battery>> {
    // derived-upstream: sonySocketV2.js:_parseBatteryStatus (:286-311), sonyConfig.js:BatteryType
    // SINGLE_THD 0x08, BatteryStatus 00 not charging
    single(Reading::Value {
        value: battery(80, false),
        freshness: snapshot_at(100),
    })
}

#[test]
fn v2_streams_parse_and_render_canonically() {
    for text in [
        XM5_INIT,
        WF_INIT,
        streams::WF_UNLISTED,
        streams::XM5_NO_ASM,
        streams::EMPTY_LIST,
        streams::T2_SILENT,
        streams::XM5_NO_EQ,
    ] {
        let fixture = parse(text).unwrap();
        assert_eq!(render(&fixture), text);
        assert_eq!(fixture.header_value("provenance"), Some("derived-upstream"));
    }
}

#[tokio::test(start_paused = true)]
async fn xm5_init_reads_every_value() {
    let mut h = start_v2(XM5_INIT, xm5(), None).await;
    let s = hosts_done(&mut h).await;
    assert_eq!(s.battery, xm5_battery());
    assert_xm5_rest(&s);
    // derived-upstream: sonySocketV2.js:_parseDeviceList (:1019, 37 02 00 00: no hosts, play byte
    // 00), at 280
    assert_eq!(
        s.paired_hosts,
        Reading::Value {
            value: Vec::new(),
            freshness: snapshot_at(280),
        }
    );
    assert_eq!(s.link, LinkState::Connected { since: ms(0) });
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn wf_xm5_init_reads_every_value() {
    let mut h = start_v2(WF_INIT, wf(), None).await;
    let s = hosts_done(&mut h).await;
    // derived-upstream: sonySocketV2.js:_parseBatteryStatus (:286-311): 23 09 46 00 00 00 (09 =
    // DUAL_THD, left 70% status 00, right level 00) at 100; 23 02 32 01 (02 = CASE, 50%,
    // status 01 charging) at 120. Our deviation (rules A1, A2): a bud at level 0 is not
    // reported (upstream skips it and keeps its old level).
    assert_eq!(
        s.battery,
        vec![
            part(
                Part::Left,
                Reading::Value {
                    value: battery(70, false),
                    freshness: snapshot_at(100),
                }
            ),
            part(Part::Right, Reading::Error(ReadError::NotReported)),
            part(
                Part::Case,
                Reading::Value {
                    value: battery(50, true),
                    freshness: snapshot_at(120),
                }
            ),
        ]
    );
    // derived-upstream: sonySocketV2.js:_parseAmbientSoundControl (:343, 67 15: wind type, on 01,
    // amb 00, sub 03 = wind, voice 00, level 00), at 160
    assert_eq!(
        s.listening,
        value(
            NcAsmSetting {
                mode: ListeningMode::Wind,
                focus_on_voice: false,
                ambient_level: 0,
            },
            160
        )
    );
    // wire safety: this device lists the EBB equalizer (51), whose GET `56 01` is turned off
    assert_eq!(s.equalizer, ebb_off());
    // derived-upstream: sonySocketV2.js:_parseDeviceInfoFirmware (:128, "2.0.1"), at 40
    assert_eq!(
        s.firmware,
        Reading::Value {
            value: "2.0.1".to_owned(),
            freshness: snapshot_at(40),
        }
    );
    // wire safety: turned off, so never asked (docs/sony-id-audit.md)
    assert_eq!(s.voice_notifications, voice_off());
    // derived-upstream: _parseAudioUpsampling (:666, e7 01 00)
    assert_eq!(s.dsee, value(false, 200));
    // derived-upstream: _parsePauseWhenTakenOff (:864, f7 01 01: disabled 01)
    assert_eq!(s.pause_when_taken_off, value(false, 220));
    // derived-upstream: _parseAutomaticPowerOff (:896, 27 05 11 00: state 11 = disabled)
    assert_eq!(s.auto_power_off, value(AutoPowerOff::Off, 240));
    // derived-upstream: _parseSpeakToChatEnable (:462, f7 0c 00: disable 00)
    assert_eq!(s.speak_to_chat, value(true, 260));
    // derived-upstream: _parseSpeakToChatConfig (:495, fb 0c 00 01: AUTO, STANDARD)
    assert_eq!(
        s.speak_to_chat_config,
        value(
            SpeakToChatConfig {
                sensitivity: Speak2ChatSensitivity::Auto,
                timeout: Speak2ChatTimeout::Standard,
            },
            280
        )
    );
    // derived-upstream: _parseDeviceList (:1019, 37 02 00 00); the GET was 36 02, since
    // the device lists 0x32 in T2
    assert_eq!(
        s.paired_hosts,
        Reading::Value {
            value: Vec::new(),
            freshness: snapshot_at(300),
        }
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn v2_unlisted_battery_part_is_unsupported() {
    let mut h = start_v2(streams::WF_UNLISTED, wf(), None).await;
    let s = hosts_done(&mut h).await;
    // derived-upstream: sonySocketV2.js:_getCurrentState (:1393-1395): no case GET without 22 or
    // 2A in T1; the reason is ours (rule A1). The buds still read (23 09 46 00 00 00, at 100).
    assert_eq!(
        s.battery,
        vec![
            part(
                Part::Left,
                Reading::Value {
                    value: battery(70, false),
                    freshness: snapshot_at(100),
                }
            ),
            part(Part::Right, Reading::Error(ReadError::NotReported)),
            part(Part::Case, unsupported(NO_BATTERY_FUNCTION)),
        ]
    );
    // derived-upstream: _getCurrentState (:1421-1435): no ASM type listed, no 66 GET
    assert_eq!(s.listening, unsupported(NO_NC_FUNCTION));
    // The stream holds no 22 02, 22 0a or 66 GET: lockstep would record any such write.
    quiet_after(&h, 1000).await;
    assert_eq!(h.state.borrow().battery, s.battery);
}

#[tokio::test(start_paused = true)]
async fn v2_no_asm_listed_is_unsupported() {
    let mut h = start_v2(streams::XM5_NO_ASM, xm5(), None).await;
    let s = hosts_done(&mut h).await;
    // derived-upstream: _getCurrentState (:1421-1435), the reason is ours (rule A1)
    assert_eq!(s.listening, unsupported(NO_NC_FUNCTION));
    assert_eq!(s.battery, xm5_battery());
    // derived-upstream: _getCurrentState (:1401-1412) falls back to EBB (01), whose GET `56 01` is
    // turned off by the wire guard
    assert_eq!(s.equalizer, ebb_off());
    // our deviation (rule A5): `set mode` is refused before any byte is sent (v2::payload has no
    // ASM type to put in the SET); lockstep would record any write
    let outcome = h
        .set(Setting::Listening(NcAsmSetting {
            mode: ListeningMode::Ambient,
            focus_on_voice: false,
            ambient_level: 12,
        }))
        .await;
    assert_eq!(
        outcome.await.unwrap(),
        // derived-upstream: no refusal exists upstream (it sends the SET whatever the list says);
        // ours is the support list's own reason (rule A1), the one the reading shows, never a
        // claim about the model: the WH-1000XM5 does have noise control (BudsLink
        // deviceConfigs/WH-1000XM5.js, c7d169b), this device's list did not name it.
        Err(ApiError::NotSupported {
            reason: NO_NC_FUNCTION
        })
    );
    quiet_after(&h, 1000).await;
    assert_eq!(h.state.borrow().listening, unsupported(NO_NC_FUNCTION));
}

#[tokio::test(start_paused = true)]
async fn v2_empty_support_list_reads_nothing_more() {
    let mut h = start_v2(streams::EMPTY_LIST, xm5(), None).await;
    h.until("battery unsupported", |s| {
        matches!(
            s.battery.first().map(|p| &p.reading),
            Some(Reading::Unsupported { .. })
        )
    })
    .await;
    // derived-upstream: _getCurrentState (:1370-1371) returns on an empty T1 list; no GET follows.
    quiet_after(&h, 30_000).await;
    let s = h.state.borrow().clone();
    // derived-upstream: _parseDeviceInfoFirmware (:128, "1.2.3"), at 40: firmware is asked before
    // the support list (_requestDeviceInfoSupportFunctions :1479-1485)
    assert_eq!(
        s.firmware,
        Reading::Value {
            value: "1.2.3".to_owned(),
            freshness: snapshot_at(40),
        }
    );
    // The reason is ours (rule A1).
    assert_eq!(s.battery, single(unsupported(NOTHING_LISTED)));
    assert_eq!(s.listening, unsupported(NOTHING_LISTED));
    assert_eq!(s.equalizer, unsupported(NOTHING_LISTED));
    assert_eq!(s.voice_notifications, unsupported(NOTHING_LISTED));
    assert_eq!(s.dsee, unsupported(NOTHING_LISTED));
    assert_eq!(s.pause_when_taken_off, unsupported(NOTHING_LISTED));
    assert_eq!(s.auto_power_off, unsupported(NOTHING_LISTED));
    assert_eq!(s.speak_to_chat, unsupported(NOTHING_LISTED));
    assert_eq!(s.speak_to_chat_config, unsupported(NOTHING_LISTED));
    assert_eq!(s.paired_hosts, unsupported(NOTHING_LISTED));
}

#[tokio::test(start_paused = true)]
async fn v2_support2_unanswered_fails_init() {
    let mut h = start_v2(streams::T2_SILENT, xm5(), None).await;
    h.until("battery no reply", |s| {
        s.battery.first().map(|p| &p.reading) == Some(&Reading::Error(ReadError::NoReply))
    })
    .await;
    // derived-upstream: sonySocketBase.js:waitForResponse (5 s, 3 attempts): the third ask was at
    // 10060, so init gives up at 15060; _requestDeviceInfoSupportFunctionsV2 (:1487-1491) then
    // stops the chain, and nothing is asked again.
    assert!(h.now_ms() >= 15_060, "{}", h.now_ms());
    quiet_after(&h, 60_000).await;
    let s = h.state.borrow().clone();
    assert_eq!(
        s.firmware,
        Reading::Value {
            value: "1.2.3".to_owned(),
            freshness: snapshot_at(40),
        }
    );
    let no_reply = Reading::Error(ReadError::NoReply);
    assert_eq!(s.battery, single(no_reply.clone()));
    assert_eq!(s.listening, Reading::Error(ReadError::NoReply));
    assert_eq!(s.equalizer, Reading::Error(ReadError::NoReply));
    // The list that would name them never came.
    assert_eq!(s.voice_notifications, Reading::Error(ReadError::NoReply));
    assert_eq!(s.dsee, Reading::Error(ReadError::NoReply));
    assert_eq!(s.pause_when_taken_off, Reading::Error(ReadError::NoReply));
    assert_eq!(s.auto_power_off, Reading::Error(ReadError::NoReply));
    assert_eq!(s.speak_to_chat, Reading::Error(ReadError::NoReply));
    assert_eq!(s.speak_to_chat_config, Reading::Error(ReadError::NoReply));
    assert_eq!(s.paired_hosts, Reading::Error(ReadError::NoReply));
}

// derived-upstream: sonySocketV2.js:_parseSupportFunctionInfo (:151-164) c7d169b; the list in
// `T1_TRAILING_BYTE` is 6 bytes (`07 00 01 28 00 00`). Refusing it with `InvalidValue` is our
// deviation (rule A8); upstream accepts trailing bytes.
fn support_list_error() -> ReadError {
    ReadError::InvalidValue {
        what: "support list length",
        raw: 6,
    }
}

// Rule A1/A3: a support list the device sent but we cannot read is a typed error, never
// `NoReply` (the device did reply), and init does not burn its 3 x 5 s retries on it. Our
// deviation from upstream, which accepts trailing bytes (docs/upstream-sync.md).
#[tokio::test(start_paused = true)]
async fn v2_t1_list_with_a_trailing_byte_is_a_typed_error() {
    let mut h = start_v2(streams::T1_TRAILING_BYTE, xm5(), None).await;
    h.until("battery error", |s| {
        matches!(
            s.battery.first().map(|p| &p.reading),
            Some(Reading::Error(_))
        )
    })
    .await;
    assert!(h.now_ms() < 5_000, "{}", h.now_ms());
    quiet_after(&h, 60_000).await;
    let s = h.state.borrow().clone();
    assert_eq!(s.battery, single(Reading::Error(support_list_error())));
    assert_eq!(s.listening, Reading::Error(support_list_error()));
    assert_eq!(s.equalizer, Reading::Error(support_list_error()));
    assert_eq!(s.voice_notifications, Reading::Error(support_list_error()));
    assert_eq!(s.dsee, Reading::Error(support_list_error()));
    assert_eq!(s.pause_when_taken_off, Reading::Error(support_list_error()));
    assert_eq!(s.auto_power_off, Reading::Error(support_list_error()));
    assert_eq!(s.speak_to_chat, Reading::Error(support_list_error()));
    assert_eq!(s.speak_to_chat_config, Reading::Error(support_list_error()));
    assert_eq!(s.paired_hosts, Reading::Error(support_list_error()));
    // the firmware reply did arrive
    assert!(matches!(s.firmware, Reading::Value { .. }));
}

#[tokio::test(start_paused = true)]
async fn v2_t2_list_with_a_trailing_byte_is_a_typed_error() {
    let mut h = start_v2(streams::T2_TRAILING_BYTE, xm5(), None).await;
    h.until("battery error", |s| {
        matches!(
            s.battery.first().map(|p| &p.reading),
            Some(Reading::Error(_))
        )
    })
    .await;
    assert!(h.now_ms() < 5_000, "{}", h.now_ms());
    quiet_after(&h, 60_000).await;
    let s = h.state.borrow().clone();
    assert_eq!(s.battery, single(Reading::Error(support_list_error())));
    assert_eq!(s.listening, Reading::Error(support_list_error()));
    assert_eq!(s.paired_hosts, Reading::Error(support_list_error()));
}

// Rule A2: what the previous link's support list ruled out is not known on a new link until
// its own list arrives, so a reconnecting session does not show it.
#[tokio::test(start_paused = true)]
async fn v2_list_reasons_of_the_last_link_are_cleared_on_a_new_link() {
    let device = PairedDevice {
        addr: ADDR,
        name: Some("Studio Cans".to_owned()),
        modalias: None,
        uuids: vec![SONY_V2_UUID],
        connected: true,
        identity_known: true,
    };
    let transport = RecordedTransport::new(device, parse(XM5_INIT).unwrap());
    let link = transport
        .open(
            ADDR,
            LinkProfile::Rfcomm {
                service: SONY_V2_UUID,
            },
        )
        .await
        .unwrap();
    let ten = model("WH-1000XM6");
    let mut snapshot = DeviceSnapshot::not_connected(
        DeviceId::from_bytes(ID),
        Some("Studio Cans".to_owned()),
        Some(ten.name),
        Some(ten.class),
    );
    snapshot.battery = vec![part(ten.parts[0], unsupported(NO_BATTERY_FUNCTION))];
    snapshot.listening = unsupported(NO_NC_FUNCTION);
    snapshot.dsee = unsupported(NOTHING_LISTED);
    snapshot.equalizer = unsupported(TEN_BANDS_APART);
    let (state, _) = watch::channel(snapshot);
    let (_commands, rx) = mpsc::channel(COMMAND_CAPACITY);
    let mut session =
        crate::session::sony_v1::Session::new(link, ten, Clock::fixed(ms(0)), state, rx);
    session.protocol = crate::session::sony_v1::protocol::Protocol::V2 { context: None };
    session.start();
    let s = session.state.borrow().clone();
    assert!(s.battery.is_empty(), "{:?}", s.battery);
    // our rule A1 (specified behaviour, merge with m2-app's NotReadYet): the link is up, so
    // the cleared readings say "not read yet", not "not connected"
    assert_eq!(s.listening, Reading::Error(ReadError::NotReadYet));
    assert_eq!(s.dsee, Reading::Error(ReadError::NotReadYet));
    // not a list reason: the model's own gate stays
    assert_eq!(s.equalizer, unsupported(TEN_BANDS_APART));
}

// Plan Focus 5: a refresh after an init that failed (here, the command-2 list never came) runs
// init again, as on v1, so `initialised` can still become true and the supervisor's backoff
// can start over. In lockstep: the second
// init is the whole of `XM5_INIT` again from 20 s, and any other write is a mismatch.
#[tokio::test(start_paused = true)]
async fn v2_refresh_after_a_failed_init_runs_init_again() {
    let mut h = start_v2(
        &format!("{}{}", streams::T2_SILENT, streams::XM5_REINIT),
        xm5(),
        None,
    )
    .await;
    h.until("battery no reply", |s| {
        s.battery.first().map(|p| &p.reading) == Some(&Reading::Error(ReadError::NoReply))
    })
    .await;
    // init gave up at 15060 (see `v2_support2_unanswered_fails_init`); nothing is written until
    // the refresh, and it is not a plain read: that would ask the battery, not the protocol
    h.at(19_900).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
    assert_eq!(
        h.state.borrow().listening,
        Reading::Error(ReadError::NoReply)
    );
    h.at(20_000).await;
    h.commands.send(SessionCommand::Refresh).await.unwrap();
    let s = hosts_done(&mut h).await;
    // derived-upstream: as `xm5_init_reads_every_value`'s readings, the same replies 20 s on
    assert_eq!(
        s.firmware,
        Reading::Value {
            value: "1.2.3".to_owned(),
            freshness: snapshot_at(20_040),
        }
    );
    assert_eq!(
        s.battery,
        single(Reading::Value {
            value: battery(80, false),
            freshness: snapshot_at(20_100),
        })
    );
    assert_eq!(
        s.equalizer,
        value(
            Equalizer {
                preset: EqPreset::Bright,
                bands: [0, 2, 3, 0, -1, 1],
            },
            20_120
        )
    );
    assert_eq!(
        s.paired_hosts,
        Reading::Value {
            value: Vec::new(),
            freshness: snapshot_at(20_280),
        }
    );
    quiet_after(&h, 40_000).await;
}

#[tokio::test(start_paused = true)]
async fn v2_ten_band_model_reads_its_ten_bands() {
    // The real WH-1000XM6 caps (derived-upstream: deviceConfigs/WH-1000XM6.js, c7d169b): the
    // ten-band equalizer, read as upstream does (_getCurrentState :1414-1415). A gain is the byte
    // minus 6 (_parseEqualizer, L585-665). It has its own reading; the six-band one says why it
    // has no value (ours, rule A1).
    let mut h = start_v2(&xm6_init(), model("WH-1000XM6"), None).await;
    let s = hosts_done(&mut h).await;
    assert_eq!(s.equalizer, unsupported(TEN_BANDS_APART));
    assert_eq!(
        s.ten_band_equalizer,
        Some(value(
            TenBandEqualizer {
                preset: TenBandPreset::Custom,
                bands: [2, 3, 0, 0, -1, -2, 0, 1, 2, 6],
            },
            120
        ))
    );
    assert_eq!(s.battery, xm5_battery());
    // derived-upstream: _parseAmbientSoundControl (:343)
    assert_eq!(
        s.listening,
        value(
            NcAsmSetting {
                mode: ListeningMode::Ambient,
                focus_on_voice: true,
                ambient_level: 12,
            },
            140
        )
    );
    quiet_after(&h, 1000).await;
}

// The six-band reading of a ten-band model has the same reason whether or not a session runs, and
// the write path gives it too (ours, rule A1), never "not on <model>"; its ten-band reading shows
// the error.
#[test]
fn unreadable_ten_band_model_says_why() {
    // derived-upstream: deviceConfigs/WH-1000XM6.js (ten-band equalizer), c7d169b
    let ten = model("WH-1000XM6");
    let mut s = DeviceSnapshot::not_connected(
        DeviceId::from_bytes(ID),
        None,
        Some(ten.name),
        Some(ten.class),
    );
    crate::session::sony_v1::unreadable(&mut s, ten, &ReadError::NotConnected);
    assert_eq!(s.equalizer, unsupported(TEN_BANDS_APART));
    assert_eq!(
        s.ten_band_equalizer,
        Some(Reading::Error(ReadError::NotConnected))
    );
    // a ten-band model whose presets have one source says that instead
    let other = model("LinkBuds Clip");
    crate::session::sony_v1::unreadable(&mut s, other, &ReadError::NotConnected);
    assert_eq!(s.equalizer, unsupported(TEN_BANDS));
    // a six-band model's equalizer is readable, so it shows the error
    let six = xm5();
    crate::session::sony_v1::unreadable(&mut s, six, &ReadError::NotConnected);
    assert_eq!(s.equalizer, Reading::Error(ReadError::NotConnected));
}

#[tokio::test(start_paused = true)]
async fn v2_paired_hosts_expose_no_address() {
    let text = XM5_INIT.replace(XM5_HOSTS_NONE, XM5_HOSTS_TWO);
    assert_ne!(text, XM5_INIT);
    let reply = parse(&text)
        .unwrap()
        .lines
        .into_iter()
        .rev()
        .find(|l| l.dir == Dir::In)
        .unwrap();
    // The addresses are made up (rule E8) and both they and the names are in the reply's bytes.
    assert!(HOST_ADDRESSES.iter().all(|a| a.starts_with("02:00:00:")));
    for needle in HOST_ADDRESSES.iter().chain(HOST_NAMES.iter()) {
        assert!(
            reply
                .bytes
                .windows(needle.len())
                .any(|w| w == needle.as_bytes())
        );
    }
    let mut h = start_v2(&text, xm5(), None).await;
    let s = hosts_done(&mut h).await;
    // derived-upstream: sonySocketV2.js:_parseDeviceList (:1019-1064: 37 02 02, the first host
    // conn 01, the second conn 00, play byte 01 names the last host with conn 01), at 280; the
    // playing rule is ours (a disconnected host is never playing)
    assert_eq!(
        s.paired_hosts,
        Reading::Value {
            value: vec![
                PairedHost {
                    name: "Desk Laptop".to_owned(),
                    connected: true,
                    playing: true,
                },
                PairedHost {
                    name: "Pocket Phone".to_owned(),
                    connected: false,
                    playing: false,
                },
            ],
            freshness: snapshot_at(280),
        }
    );
    let shown = format!("{s:?}");
    for needle in HOST_ADDRESSES.iter().chain(HOST_NAMES.iter()) {
        assert!(!shown.contains(needle), "{shown}");
        assert!(!shown.contains(&needle.to_lowercase()), "{shown}");
    }
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn v2_undecodable_battery_fails_only_the_battery() {
    let text = XM5_INIT.replace(RET_BATTERY_80, RET_BATTERY_101);
    assert_ne!(text, XM5_INIT);
    let mut h = start_v2(&text, xm5(), None).await;
    let s = hosts_done(&mut h).await;
    // our deviation (rule A1): 101% is an error on the single battery, not 100%
    assert_eq!(
        s.battery,
        single(Reading::Error(ReadError::InvalidValue {
            what: "battery level",
            raw: 101,
        }))
    );
    assert_xm5_rest(&s);
    assert_eq!(
        s.paired_hosts,
        Reading::Value {
            value: Vec::new(),
            freshness: snapshot_at(280),
        }
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn v2_pushed_battery_is_live() {
    let mut h = start_v2(&format!("{XM5_INIT}{NTFY_60}"), xm5(), None).await;
    let s = h
        .until("notification", |s| {
            s.battery.first().and_then(|p| p.reading.value()) == Some(&battery(60, true))
        })
        .await;
    // derived-upstream: sonySocketV2.js:handleMessageType1 (0x25 is a notification) at 2000
    assert_eq!(
        s.battery,
        single(Reading::Value {
            value: battery(60, true),
            freshness: Freshness::Live {
                received_at: ms(2000),
            },
        })
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn v2_link_drop_makes_values_stale() {
    let mut h = start_v2(XM5_INIT, xm5(), Some(1500)).await;
    hosts_done(&mut h).await;
    let (s, transport) = h.ended().await;
    // our deviation (rule A2): every value turns stale at the drop time (1500)
    let stale = Freshness::Stale { since: ms(1500) };
    assert_eq!(s.link, LinkState::Lost { at: ms(1500) });
    let is_stale = |freshness: &Freshness| *freshness == stale;
    assert!(matches!(&s.firmware, Reading::Value { freshness, .. } if is_stale(freshness)));
    assert!(
        s.battery
            .iter()
            .all(|p| matches!(&p.reading, Reading::Value { freshness, .. } if is_stale(freshness)))
    );
    assert!(matches!(&s.listening, Reading::Value { freshness, .. } if is_stale(freshness)));
    assert!(matches!(&s.equalizer, Reading::Value { freshness, .. } if is_stale(freshness)));
    assert!(matches!(&s.dsee, Reading::Value { freshness, .. } if is_stale(freshness)));
    assert!(
        matches!(&s.pause_when_taken_off, Reading::Value { freshness, .. } if is_stale(freshness))
    );
    assert!(matches!(&s.auto_power_off, Reading::Value { freshness, .. } if is_stale(freshness)));
    assert!(
        matches!(&s.speak_to_chat_config, Reading::Value { freshness, .. } if is_stale(freshness))
    );
    // never read (turned off), so there is nothing to turn stale
    assert_eq!(s.voice_notifications, voice_off());
    assert!(matches!(&s.paired_hosts, Reading::Value { freshness, .. } if is_stale(freshness)));
    // the value is kept, only its freshness changed
    assert_eq!(
        s.speak_to_chat,
        Reading::Value {
            value: WriteState::Confirmed(false),
            freshness: stale,
        }
    );
    assert_eq!(transport.mismatches(), Vec::<String>::new());
}
