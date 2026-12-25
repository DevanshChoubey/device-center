//! The protocol seam: which reading an undecodable payload belongs to, per protocol.
//!
//! The v1 table is what the session did before the seam; the rows below come from the upstream
//! opcode tables, not from running the code.

use dc_protocol::sony::frame::MessageType;
use dc_protocol::sony::v1::BatteryKind;

use super::super::protocol::{Failed, Protocol};
use super::super::values::Want;
use crate::{ListeningMode, NcAsmSetting};

const C1: MessageType = MessageType::Command1;
const C2: MessageType = MessageType::Command2;

type Rows = Vec<(MessageType, Vec<u8>, Option<Failed>)>;

/// Adds one row for each opcode of `ops` (normally the reply and the notification opcode), each
/// followed by `tail`.
fn both(rows: &mut Rows, kind: MessageType, ops: [u8; 2], tail: &[u8], want: Option<Failed>) {
    for op in ops {
        let mut payload = vec![op];
        payload.extend_from_slice(tail);
        rows.push((kind, payload, want));
    }
}

/// Adds one row: `opcode` followed by `tail`.
fn one(rows: &mut Rows, kind: MessageType, opcode: u8, tail: &[u8], want: Option<Failed>) {
    let mut payload = vec![opcode];
    payload.extend_from_slice(tail);
    rows.push((kind, payload, want));
}

/// Asserts every row against [`Protocol::failed_reading`].
fn check(protocol: &Protocol, rows: &Rows) {
    for (kind, payload, want) in rows {
        assert_eq!(
            protocol.failed_reading(*kind, payload),
            *want,
            "{kind:?} {payload:02x?}"
        );
    }
}

// The rows of `v1_failed_reading_table_is_unchanged` (provenance on that test).
fn v1_rows_1(rows: &mut Rows) {
    one(rows, C1, 0x05, &[0x02], Some(Failed::Firmware));
    both(
        rows,
        C1,
        [0x11, 0x13],
        &[0x00],
        Some(Failed::Battery(Some(BatteryKind::Single))),
    );
    both(
        rows,
        C1,
        [0x11, 0x13],
        &[0x01],
        Some(Failed::Battery(Some(BatteryKind::Dual))),
    );
    both(
        rows,
        C1,
        [0x11, 0x13],
        &[0x02],
        Some(Failed::Battery(Some(BatteryKind::Case))),
    );
    // A battery type code outside 00..02 (or none): every battery the model has.
    both(rows, C1, [0x11, 0x13], &[0x08], Some(Failed::Battery(None)));
    both(rows, C1, [0x11, 0x13], &[], Some(Failed::Battery(None)));
    both(rows, C1, [0x67, 0x69], &[0x01], Some(Failed::Listening));
    both(rows, C1, [0x57, 0x59], &[0x01], Some(Failed::Equalizer));
    both(
        rows,
        C1,
        [0xf7, 0xf9],
        &[0x03],
        Some(Failed::Setting(Want::PauseWhenTakenOff)),
    );
}

fn v1_rows_2(rows: &mut Rows) {
    both(
        rows,
        C1,
        [0xf7, 0xf9],
        &[0x04],
        Some(Failed::Setting(Want::AutoPowerOff)),
    );
    both(
        rows,
        C1,
        [0xf7, 0xf9],
        &[0x05],
        Some(Failed::Setting(Want::SpeakToChat)),
    );
    both(rows, C1, [0xf7, 0xf9], &[0x06], None);
    both(rows, C1, [0xf7, 0xf9], &[], None);
    both(
        rows,
        C1,
        [0xfb, 0xfd],
        &[0x05],
        Some(Failed::Setting(Want::SpeakToChatConfig)),
    );
    both(rows, C1, [0xfb, 0xfd], &[0x04], None);
    both(rows, C1, [0xe7, 0xe9], &[0x01], None);
    // provenance: observed, WH-1000XM3 firmware 4.5.2, mos9527 tests/ (6d6296a): DSEE is type 02;
    // 01 is the connection mode, and voice detail 02 is the language.
    both(rows, C2, [0x47, 0x49], &[0x01, 0x02], None);
    both(
        rows,
        C1,
        [0xe7, 0xe9],
        &[0x02],
        Some(Failed::Setting(Want::Dsee)),
    );
    both(
        rows,
        C2,
        [0x47, 0x49],
        &[0x01, 0x01],
        Some(Failed::Setting(Want::VoiceNotifications)),
    );
}

fn v1_rows_3(rows: &mut Rows) {
    both(
        rows,
        C2,
        [0x37, 0x39],
        &[0x01],
        Some(Failed::Setting(Want::PairedHosts)),
    );
    // Unknown opcodes, opcodes of the other command family, empty payloads and non-command
    // frames belong to no reading.
    both(rows, C1, [0x7e, 0x7e], &[], None);
    both(rows, C1, [0x37, 0x39], &[0x01], None);
    both(rows, C2, [0x05, 0x11], &[0x02], None);
    one(rows, MessageType::Ack, 0x05, &[], None);
    one(rows, MessageType::Unknown(7), 0x05, &[], None);
}

// derived-upstream: sonyConfig.js:PayloadTypeV1T1 (:221-262), PayloadTypeV1T2 (:264-), c7d169b
// for the opcodes (CONNECT_RET_DEVICE_INFO 05, COMMON_RET/NTFY_BATTERY_LEVEL 11/13,
// NC_ASM_RET/NTFY_PARAM 67/69, EQ_EBB_RET/NTFY_PARAM 57/59, SYSTEM_RET/NTFY_PARAM F7/F9,
// SYSTEM_RET/NTFY_EXTENDED_PARAM FB/FD, AUDIO_RET/NTFY_PARAM E7/E9, PERI_RET/NTFY_PARAM 37/39,
// VPT_RET/NTFY_PARAM 47/49) and BatteryType (:76-83) for the battery codes 00/01/02;
// sonySocketV1.js:handleMessageType1 (:848-878) for the system parameter ids (F7/F9: 03 pause,
// 04 auto power off, 05 speak-to-chat; FB/FD: 05 speak-to-chat configuration; E7/E9: 01 audio).
#[test]
fn v1_failed_reading_table_is_unchanged() {
    let mut rows: Rows = Vec::new();
    v1_rows_1(&mut rows);
    v1_rows_2(&mut rows);
    v1_rows_3(&mut rows);
    check(&Protocol::V1, &rows);
    // No payload at all.
    assert_eq!(Protocol::V1.failed_reading(C1, &[]), None);
}

// The rows of `v2_failed_reading_table` (provenance on that test).
fn v2_rows_1(rows: &mut Rows) {
    one(rows, C1, 0x05, &[0x02], Some(Failed::Firmware));
    both(
        rows,
        C1,
        [0x23, 0x25],
        &[0x00],
        Some(Failed::Battery(Some(BatteryKind::Single))),
    );
    both(
        rows,
        C1,
        [0x23, 0x25],
        &[0x01],
        Some(Failed::Battery(Some(BatteryKind::Dual))),
    );
    both(
        rows,
        C1,
        [0x23, 0x25],
        &[0x02],
        Some(Failed::Battery(Some(BatteryKind::Case))),
    );
    both(
        rows,
        C1,
        [0x23, 0x25],
        &[0x08],
        Some(Failed::Battery(Some(BatteryKind::Single))),
    );
    both(
        rows,
        C1,
        [0x23, 0x25],
        &[0x09],
        Some(Failed::Battery(Some(BatteryKind::Dual))),
    );
    both(
        rows,
        C1,
        [0x23, 0x25],
        &[0x0a],
        Some(Failed::Battery(Some(BatteryKind::Case))),
    );
    both(rows, C1, [0x23, 0x25], &[0x07], Some(Failed::Battery(None)));
    both(rows, C1, [0x23, 0x25], &[], Some(Failed::Battery(None)));
}

fn v2_rows_2(rows: &mut Rows) {
    // 11/13 are the v1 battery opcodes: no reading on v2.
    both(rows, C1, [0x11, 0x13], &[0x00], None);
    both(rows, C1, [0x67, 0x69], &[0x15], Some(Failed::Listening));
    // `payload[1]` 30 is the ambient-sound button, not the control (:1170): the noise control
    // cycle, read since the touch controls feature.
    both(
        rows,
        C1,
        [0x67, 0x69],
        &[0x30],
        Some(Failed::Setting(Want::NcCycle)),
    );
    both(rows, C1, [0x57, 0x59], &[0x01], Some(Failed::Equalizer));
    both(
        rows,
        C1,
        [0x27, 0x29],
        &[0x05],
        Some(Failed::Setting(Want::AutoPowerOff)),
    );
    both(
        rows,
        C1,
        [0xf7, 0xf9],
        &[0x01],
        Some(Failed::Setting(Want::PauseWhenTakenOff)),
    );
    both(
        rows,
        C1,
        [0xf7, 0xf9],
        &[0x0C],
        Some(Failed::Setting(Want::SpeakToChat)),
    );
    // Sub 03 is the touch sensor functions on v2 (`_parseButtonModesLeftRight`, :1181-1187),
    // read since the touch controls feature; v1's id 03 (pause) means nothing here.
    both(
        rows,
        C1,
        [0xf7, 0xf9],
        &[0x03],
        Some(Failed::Setting(Want::TouchFunctions)),
    );
    both(
        rows,
        C1,
        [0xfb, 0xfd],
        &[0x0C],
        Some(Failed::Setting(Want::SpeakToChatConfig)),
    );
}

fn v2_rows_3(rows: &mut Rows) {
    both(rows, C1, [0xfb, 0xfd], &[0x05], None);
    both(
        rows,
        C1,
        [0xe7, 0xe9],
        &[0x01],
        Some(Failed::Setting(Want::Dsee)),
    );
    both(rows, C1, [0xe7, 0xe9], &[0x02], None);
    both(
        rows,
        C2,
        [0x47, 0x49],
        &[0x03],
        Some(Failed::Setting(Want::VoiceNotifications)),
    );
    // 01 since 2026-12-25 (`dc_protocol::sony::v2::opened_tests`); 20 is their volume.
    both(
        rows,
        C2,
        [0x47, 0x49],
        &[0x01],
        Some(Failed::Setting(Want::VoiceNotifications)),
    );
    both(rows, C2, [0x47, 0x49], &[0x20], None);
    both(
        rows,
        C2,
        [0x37, 0x39],
        &[0x00],
        Some(Failed::Setting(Want::PairedHosts)),
    );
    both(
        rows,
        C2,
        [0x37, 0x39],
        &[0x02],
        Some(Failed::Setting(Want::PairedHosts)),
    );
    // Sub-type 01 is the source switch, not ported.
    both(rows, C2, [0x37, 0x39], &[0x01], None);
    both(rows, C1, [0x7e, 0x7e], &[], None);
}

// derived-upstream: sonyConfig.js:PayloadTypeV2T1 (:318-357), PayloadTypeV2T2 (:359-), c7d169b
// (CONNECT_RET_DEVICE_INFO 05, POWER_RET/NTFY_STATUS 23/25, POWER_RET/NTFY_PARAM 27/29,
// EQEBB_RET/NTFY_PARAM 57/59, NCASM_RET/NTFY_PARAM 67/69, SYSTEM_RET/NTFY_PARAM F7/F9,
// SYSTEM_RET/NTFY_EXT_PARAM FB/FD, AUDIO_RET/NTFY_PARAM E7/E9, PERI_RET/NTFY_PARAM 37/39,
// VOICE_GUIDANCE_RET/NTFY_PARAM 47/49) and BatteryType (:76-83); sub-types as the `V2` decoder
// reads them (sonySocketV2.js:handleMessageType1 :1131-1231, handleMessageType2 :1233-).
#[test]
fn v2_failed_reading_table() {
    let mut rows: Rows = Vec::new();
    v2_rows_1(&mut rows);
    v2_rows_2(&mut rows);
    v2_rows_3(&mut rows);
    check(&Protocol::V2 { context: None }, &rows);
    assert_eq!(Protocol::V2 { context: None }.failed_reading(C1, &[]), None);
}

// derived-upstream: sonySocketV1.js:setAmbientSoundControl sends the level as 0 outside Ambient
// and Off; sonySocketV2.js:setAmbientSoundControl :443 sends `Math.max(1, level)` in every mode,
// c7d169b.
#[test]
fn as_sent_follows_the_protocol() {
    let nc = NcAsmSetting {
        mode: ListeningMode::NoiseCancelling,
        focus_on_voice: false,
        ambient_level: 0,
    };
    assert_eq!(Protocol::V1.as_sent(nc).ambient_level, 0);
    assert_eq!(Protocol::V2 { context: None }.as_sent(nc).ambient_level, 1);
}
