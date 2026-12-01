//! Sony v2 session reads (WH-1000XM5, WF-1000XM5), replayed in lockstep as the v1 tests are.
//!
//! The two fixture files and the streams in [`streams`] are computed by hand from the upstream
//! framing algorithm; their values and support lists are synthetic inputs, not observed. Every
//! expected reading below is derived-upstream: decoded from bytes laid out as the named parse
//! function of sonySocketV2.js reads them (BudsLink c7d169b), except where a comment names our
//! deviation.

use dc_core::WriteState;
use dc_protocol::model::SONY_V2_UUID;
use dc_transport::{Dir, parse, render};

use super::*;
use crate::session::sony_v1::run_sony_v2;
use crate::{
    AutoPowerOff, PairedHost, Speak2ChatSensitivity, Speak2ChatTimeout, SpeakToChatConfig,
};

mod silence;
mod streams;
mod write;

const XM5_INIT: &str = include_str!("../../../../tests/fixtures/xm5_init_derived.txt");
const WF_INIT: &str = include_str!("../../../../tests/fixtures/wf_xm5_init_derived.txt");

// The reasons a reading is unsupported once the device's support list is known (exact copy).
const NOTHING_LISTED: &str = "the device reported no supported functions";
const NO_BATTERY_FUNCTION: &str = "the device lists no battery function for this part";
const NO_NC_FUNCTION: &str = "the device lists no noise-control function";
const TEN_BANDS: &str = "the ten-band equalizer is not ported yet";

// derived-upstream: sonySocketV2.js:_parseDeviceList (:1019-1064: `37 02 n {addr17 conn b b b
// nameLen name}*n pb`), the Task 4 two-host list (dc-protocol scrub.rs `v2_device_list`), device
// seq 1 (the one after the last device frame of `xm5_init_derived.txt`); c7d169b, computed by
// hand from the algorithm.
const XM5_HOSTS_TWO: &str = "280 in 3e 0e 01 00 00 00 47 37 02 02 30 32 3a 30 30 3a 30 30 3a 41 41 3a 30 30 3a 30 31 01 00 00 00 0b 44 65 73 6b 20 4c 61 70 74 6f 70 30 32 3a 30 30 3a 30 30 3a 41 41 3a 30 30 3a 30 32 00 00 00 00 0c 50 6f 63 6b 65 74 20 50 68 6f 6e 65 01 50 3c\n";
const HOST_ADDRESSES: [&str; 2] = ["02:00:00:AA:00:01", "02:00:00:AA:00:02"];
const HOST_NAMES: [&str; 2] = ["Desk Laptop", "Pocket Phone"];

// derived-upstream: sonySocketV2.js:handleMessageType1 (POWER_NTFY_STATUS 0x25) and
// _parseBatteryStatus (08 = SINGLE_THD, 3c = 60% escaped as 3d 2c, 01 charging), device seq 1
// (the last frame of the init was seq 0), acknowledged with seq 0 (_encodeAck); c7d169b, computed by hand.
const NTFY_60: &str = "2000 in 3e 0c 01 00 00 00 04 25 08 3d 2c 01 7b 3c\n\
2000 out 3e 01 00 00 00 00 00 01 3c\n";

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

/// The paired-hosts list, the voice-notification and the pause-when-taken-off commands, the
/// single and the case battery requests are turned off by the wire guard (rule H,
/// `docs/sony-id-audit.md`): those readings say so, and say why.
fn v2_off<T>(kind: MessageType, opcode: u8, sub: u8) -> Reading<T> {
    turned_off(Dialect::V2, kind, opcode, sub)
}

fn hosts_off() -> Reading<Vec<PairedHost>> {
    v2_off(MessageType::Command2, 0x36, 0x02)
}

fn voice_off() -> Reading<WriteState<bool>> {
    v2_off(MessageType::Command2, 0x46, 0x03)
}

fn pause_off() -> Reading<WriteState<bool>> {
    v2_off(MessageType::Command1, 0xf6, 0x01)
}

fn single_battery_off() -> Vec<PartReading<Battery>> {
    single(v2_off(MessageType::Command1, 0x22, 0x08))
}

/// Waits for the last read of the settings (the speak-to-chat configuration) and for the paired
/// hosts to be marked turned off, which is the end of the init.
async fn init_done_v2(h: &mut Harness) -> DeviceSnapshot {
    h.until("init", |s| {
        matches!(s.speak_to_chat_config, Reading::Value { .. })
            && matches!(s.paired_hosts, Reading::Unsupported { .. })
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
    // Turned off by the wire guard (rule H): BudsLink asks 46 03, Gadgetbridge another id, so
    // the GET is never sent and the reading says so.
    assert_eq!(s.voice_notifications, voice_off());
    // derived-upstream: sonySocketV2.js:_parseAudioUpsampling (:666, e7 01 01)
    assert_eq!(s.dsee, value(true, 180));
    // Turned off by the wire guard (rule H): Gadgetbridge reads it with a different command.
    assert_eq!(s.pause_when_taken_off, pause_off());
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

#[test]
fn v2_streams_parse_and_render_canonically() {
    for text in [
        XM5_INIT,
        WF_INIT,
        streams::WF_UNLISTED,
        streams::XM5_NO_ASM,
        streams::EMPTY_LIST,
        streams::T1_SILENT,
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
    let s = init_done_v2(&mut h).await;
    assert_eq!(s.battery, single_battery_off());
    assert_xm5_rest(&s);
    // Turned off by the wire guard (rule H): Gadgetbridge has no such command, so the list is
    // never asked for (it was `36 02` at 250 before) and the reading says so.
    assert_eq!(s.paired_hosts, hosts_off());
    assert_eq!(s.link, LinkState::Connected { since: ms(0) });
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn wf_xm5_init_reads_every_value() {
    let mut h = start_v2(WF_INIT, wf(), None).await;
    let s = init_done_v2(&mut h).await;
    // derived-upstream: sonySocketV2.js:_parseBatteryStatus (:286-311): 23 09 46 00 00 00 (09 =
    // DUAL_THD, left 70% status 00, right level 00) at 100. Our deviation (rules A1, A2): a bud
    // at level 0 is not reported (upstream skips it and keeps its old level). The case request
    // `22 02` (50% charging at 120 before) is turned off by the wire guard (rule H): Gadgetbridge
    // asks other ids, so it is never sent and the case says so.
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
            part(Part::Case, v2_off(MessageType::Command1, 0x22, 0x02)),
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
    // This model's equalizer is read with type EBB (`56 01`, 57 01 00 06 0a.. OFF, flat, at 140
    // before), which Gadgetbridge does not ask: turned off by the wire guard (rule H).
    assert_eq!(s.equalizer, v2_off(MessageType::Command1, 0x56, 0x01));
    // derived-upstream: sonySocketV2.js:_parseDeviceInfoFirmware (:128, "2.0.1"), at 40
    assert_eq!(
        s.firmware,
        Reading::Value {
            value: "2.0.1".to_owned(),
            freshness: snapshot_at(40),
        }
    );
    // voice notifications and pause when taken off: turned off by the wire guard (rule H)
    assert_eq!(s.voice_notifications, voice_off());
    // derived-upstream: _parseAudioUpsampling (:666, e7 01 00)
    assert_eq!(s.dsee, value(false, 200));
    assert_eq!(s.pause_when_taken_off, pause_off());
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
    // The paired-hosts list (`36 02`, answered `37 02 00 00` at 300 before) is turned off by the
    // wire guard (rule H): Gadgetbridge has no such command.
    assert_eq!(s.paired_hosts, hosts_off());
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn v2_unlisted_battery_part_is_unsupported() {
    let mut h = start_v2(streams::WF_UNLISTED, wf(), None).await;
    let s = init_done_v2(&mut h).await;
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
    let s = init_done_v2(&mut h).await;
    // derived-upstream: _getCurrentState (:1421-1435), the reason is ours (rule A1)
    assert_eq!(s.listening, unsupported(NO_NC_FUNCTION));
    assert_eq!(s.battery, single_battery_off());
    // derived-upstream: _getCurrentState (:1401-1412) falls back to EBB (01): `56 01` (reply `57 01
    // 10 06 ...`, Bright, at 120 before). That request is turned off by the wire guard (rule H):
    // Gadgetbridge asks only type 00, so it is never sent and the reading says so.
    assert_eq!(s.equalizer, v2_off(MessageType::Command1, 0x56, 0x01));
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
async fn v2_support_list_unanswered_fails_init() {
    // This was `v2_support2_unanswered_fails_init`, for the command-2 list. The wire guard turned
    // that request off (docs/sony-id-audit.md), so the app never asks it and cannot fail on it;
    // the same failure is now the command-1 list's, which the app does ask.
    let mut h = start_v2(streams::T1_SILENT, xm5(), None).await;
    h.until("battery no reply", |s| {
        s.battery.first().map(|p| &p.reading) == Some(&Reading::Error(ReadError::NoReply))
    })
    .await;
    // derived-upstream: sonySocketBase.js:waitForResponse (5 s, 3 attempts): the third ask was at
    // 10030, so init gives up at 15030; _requestDeviceInfoSupportFunctions (:1479-1485) then
    // stops the chain, and nothing is asked again.
    assert!(h.now_ms() >= 15_030, "{}", h.now_ms());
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
    // turned off by the wire guard whatever the list says (rule H): never asked, and said so
    assert_eq!(s.voice_notifications, voice_off());
    assert_eq!(s.dsee, Reading::Error(ReadError::NoReply));
    assert_eq!(s.pause_when_taken_off, pause_off());
    assert_eq!(s.auto_power_off, Reading::Error(ReadError::NoReply));
    assert_eq!(s.speak_to_chat, Reading::Error(ReadError::NoReply));
    assert_eq!(s.speak_to_chat_config, Reading::Error(ReadError::NoReply));
    assert_eq!(s.paired_hosts, hosts_off());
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
    // turned off by the wire guard whatever the list says (rule H): never asked, and said so
    assert_eq!(s.voice_notifications, voice_off());
    assert_eq!(s.dsee, Reading::Error(support_list_error()));
    assert_eq!(s.pause_when_taken_off, pause_off());
    assert_eq!(s.auto_power_off, Reading::Error(support_list_error()));
    assert_eq!(s.speak_to_chat, Reading::Error(support_list_error()));
    assert_eq!(s.speak_to_chat_config, Reading::Error(support_list_error()));
    assert_eq!(s.paired_hosts, hosts_off());
    // the firmware reply did arrive
    assert!(matches!(s.firmware, Reading::Value { .. }));
}

// This was `v2_t2_list_with_a_trailing_byte_is_a_typed_error`, for the command-2 support list.
// The wire guard turned that request off (docs/sony-id-audit.md), so the app does not ask it and
// the list can no longer fail the init; the test now holds that no Command 2 frame `06 00` goes
// out after the command-1 list (the stream ends there, so any further frame is a mismatch, and
// the later reads are all frames of other kinds).
#[tokio::test(start_paused = true)]
async fn v2_t2_support_list_is_never_asked() {
    let mut h = start_v2(streams::T2_TRAILING_BYTE, xm5(), None).await;
    h.until("battery turned off", |s| {
        matches!(
            s.battery.first().map(|p| &p.reading),
            Some(Reading::Unsupported { .. })
        )
    })
    .await;
    h.at(20_000).await;
    let asked_t2: Vec<String> = h
        .transport
        .mismatches()
        .into_iter()
        .filter(|m| m.contains("got `3e 0e ") && m.contains(" 06 00 "))
        .collect();
    assert_eq!(asked_t2, Vec::<String>::new());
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
    snapshot.equalizer = unsupported(TEN_BANDS);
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
    assert_eq!(s.equalizer, unsupported(TEN_BANDS));
}

// Plan Focus 5: a refresh after an init that failed (here, the command-2 list never came) runs
// init again, as on v1, so `initialised` can still become true and the supervisor's backoff
// can start over. In lockstep: the second
// init is the whole of `XM5_INIT` again from 20 s, and any other write is a mismatch.
#[tokio::test(start_paused = true)]
async fn v2_refresh_after_a_failed_init_runs_init_again() {
    let mut h = start_v2(
        &format!("{}{}", streams::T1_SILENT, streams::XM5_REINIT),
        xm5(),
        None,
    )
    .await;
    h.until("battery no reply", |s| {
        s.battery.first().map(|p| &p.reading) == Some(&Reading::Error(ReadError::NoReply))
    })
    .await;
    // init gave up at 15030 (see `v2_support_list_unanswered_fails_init`); nothing is written until
    // the refresh, and it is not a plain read: that would ask the battery, not the protocol
    h.at(19_900).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
    assert_eq!(
        h.state.borrow().listening,
        Reading::Error(ReadError::NoReply)
    );
    h.at(20_000).await;
    h.commands.send(SessionCommand::Refresh).await.unwrap();
    let s = init_done_v2(&mut h).await;
    // derived-upstream: as `xm5_init_reads_every_value`'s readings, the same replies 20 s on
    assert_eq!(
        s.firmware,
        Reading::Value {
            value: "1.2.3".to_owned(),
            freshness: snapshot_at(20_040),
        }
    );
    // the single battery request is turned off by the wire guard (rule H), on the second init too
    assert_eq!(s.battery, single_battery_off());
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
    assert_eq!(s.paired_hosts, hosts_off());
    quiet_after(&h, 40_000).await;
}

#[tokio::test(start_paused = true)]
async fn v2_ten_band_model_does_not_read_eq() {
    // The real WH-1000XM6 caps (derived-upstream: deviceConfigs/WH-1000XM6.js, c7d169b): the
    // ten-band equalizer. Our deviation: it is not ported, so it is never read (upstream reads it,
    // _getCurrentState :1414-1415). The reason is ours (rule A1).
    let mut h = start_v2(streams::XM5_NO_EQ, model("WH-1000XM6"), None).await;
    let s = init_done_v2(&mut h).await;
    assert_eq!(s.equalizer, unsupported(TEN_BANDS));
    assert_eq!(s.battery, single_battery_off());
    // derived-upstream: _parseAmbientSoundControl (:343), at 120 here (no EQ exchange before it)
    assert_eq!(
        s.listening,
        value(
            NcAsmSetting {
                mode: ListeningMode::Ambient,
                focus_on_voice: true,
                ambient_level: 12,
            },
            120
        )
    );
    quiet_after(&h, 1000).await;
}

// A ten-band model's equalizer is not ported, whether or not a session runs: the reason is the
// same one the running session and the write path give (ours, rule A1), never "not on <model>".
#[test]
fn unreadable_ten_band_model_says_not_ported() {
    // derived-upstream: deviceConfigs/WH-1000XM6.js (ten-band equalizer), c7d169b
    let ten = model("WH-1000XM6");
    let mut s = DeviceSnapshot::not_connected(
        DeviceId::from_bytes(ID),
        None,
        Some(ten.name),
        Some(ten.class),
    );
    crate::session::sony_v1::unreadable(&mut s, ten, &ReadError::NotConnected);
    assert_eq!(s.equalizer, unsupported(TEN_BANDS));
    // a six-band model's equalizer is readable, so it shows the error
    let six = xm5();
    crate::session::sony_v1::unreadable(&mut s, six, &ReadError::NotConnected);
    assert_eq!(s.equalizer, Reading::Error(ReadError::NotConnected));
}

// The paired-hosts request is turned off by the wire guard (rule H), so the app never asks for
// the list: after the init the reading says it is turned off. This was a test of the list the
// device answers with; the device may still send such a frame on its own, appended here after the
// init and acknowledged (seq 0), and the app handles it as it handled the answer: the list is the
// device's own report (read at 280) and no address or name reaches the snapshot's `Debug`.
#[tokio::test(start_paused = true)]
async fn v2_paired_hosts_expose_no_address() {
    let text = format!("{XM5_INIT}{XM5_HOSTS_TWO}280 out 3e 01 00 00 00 00 00 01 3c\n");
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
    let s = init_done_v2(&mut h).await;
    h.at(1000).await;
    let s2 = h.state.borrow().clone();
    assert_eq!(s.paired_hosts, hosts_off());
    // derived-upstream: sonySocketV2.js:_parseDeviceList (:1019-1064: 37 02 02, the first host
    // conn 01, the second conn 00, play byte 01 names the last host with conn 01), at 280; the
    // playing rule is ours (a disconnected host is never playing)
    assert_eq!(
        s2.paired_hosts,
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
    for shown in [format!("{s:?}"), format!("{s2:?}")] {
        for needle in HOST_ADDRESSES.iter().chain(HOST_NAMES.iter()) {
            assert!(!shown.contains(needle), "{shown}");
            assert!(!shown.contains(&needle.to_lowercase()), "{shown}");
        }
    }
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// The single battery request of the WH-1000XM5 (`22 08`) is turned off by the wire guard (rule H),
// so this runs on the WF-1000XM5, whose dual request (`22 09`) both sources agree on.
const RET_WF_BATTERY_70: &str = "100 in 3e 0c 01 00 00 00 06 23 09 46 00 00 00 85 3c\n";
// derived-upstream: sonySocketV2.js:_parseBatteryStatus layout (:286-311), the left level 0x65 =
// 101 is out of range (upstream clamps it to 100; we report an error, rule A1); computed by hand
// from the framing algorithm, device seq 1 as the line it replaces.
const RET_WF_BATTERY_101: &str = "100 in 3e 0c 01 00 00 00 06 23 09 65 00 00 00 a4 3c\n";

#[tokio::test(start_paused = true)]
async fn v2_undecodable_battery_fails_only_the_battery() {
    let text = WF_INIT.replace(RET_WF_BATTERY_70, RET_WF_BATTERY_101);
    assert_ne!(text, WF_INIT);
    let mut h = start_v2(&text, wf(), None).await;
    let s = init_done_v2(&mut h).await;
    // our deviation (rule A1): 101% is an error, not 100%, and the reply is refused whole, so both
    // buds show it; the case request is turned off
    assert_eq!(
        s.battery,
        vec![
            part(
                Part::Left,
                Reading::Error(ReadError::InvalidValue {
                    what: "battery level",
                    raw: 101,
                })
            ),
            part(
                Part::Right,
                Reading::Error(ReadError::InvalidValue {
                    what: "battery level",
                    raw: 101,
                })
            ),
            part(Part::Case, v2_off(MessageType::Command1, 0x22, 0x02)),
        ]
    );
    // nothing else is touched
    assert_eq!(s.equalizer, v2_off(MessageType::Command1, 0x56, 0x01));
    assert_eq!(s.dsee, value(false, 200));
    assert_eq!(s.auto_power_off, value(AutoPowerOff::Off, 240));
    assert_eq!(s.paired_hosts, hosts_off());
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
    init_done_v2(&mut h).await;
    let (s, transport) = h.ended().await;
    // our deviation (rule A2): every value turns stale at the drop time (1500)
    let stale = Freshness::Stale { since: ms(1500) };
    assert_eq!(s.link, LinkState::Lost { at: ms(1500) });
    let is_stale = |freshness: &Freshness| *freshness == stale;
    assert!(matches!(&s.firmware, Reading::Value { freshness, .. } if is_stale(freshness)));
    // the battery request is turned off (rule H): there is no value to turn stale, and the reading
    // keeps saying why
    assert_eq!(s.battery, single_battery_off());
    assert!(matches!(&s.listening, Reading::Value { freshness, .. } if is_stale(freshness)));
    assert!(matches!(&s.equalizer, Reading::Value { freshness, .. } if is_stale(freshness)));
    assert!(matches!(&s.dsee, Reading::Value { freshness, .. } if is_stale(freshness)));
    assert_eq!(s.pause_when_taken_off, pause_off());
    assert!(matches!(&s.auto_power_off, Reading::Value { freshness, .. } if is_stale(freshness)));
    assert!(
        matches!(&s.speak_to_chat_config, Reading::Value { freshness, .. } if is_stale(freshness))
    );
    assert_eq!(s.voice_notifications, voice_off());
    assert_eq!(s.paired_hosts, hosts_off());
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
