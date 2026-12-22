//! Pixel Buds session tests, replayed in lockstep over [`RecordedTransport`].
//!
//! The fixture lines are the frames of the Task 4 vectors (laid out per the upstream parsers and
//! encoders, CRCs computed by an independent script) plus our requests. Times are milliseconds
//! since the link opened; the test clock follows tokio's paused clock from the same instant, so
//! fixture times are reading times.
//!
//! Lockstep replay makes every write part of the expectation: an extra, missing or re-sent frame
//! is a mismatch and closes the link.

use std::fmt::Write as _;
use std::sync::Arc;
use std::time::Duration;

use dc_core::{
    Battery, Clock, DeviceId, Freshness, Part, PartReading, Percent, ReadError, Reading, Timestamp,
    WriteState,
};
use dc_protocol::model::GOOGLE_MAESTRO_UUID;
use dc_protocol::pixel::models::{PIXEL_BUDS, PixelModel};
use dc_transport::{BtAddr, Dir, LinkProfile, PairedDevice, RecordedTransport, Transport, parse};
use tokio::sync::{mpsc, oneshot, watch};
use tokio::task::JoinHandle;
use tokio::time::{Instant, sleep_until, timeout};

use super::run_pixel;
use crate::pixel::PixelReadings;
use crate::pixel::PixelSetting;
use crate::pixel_snapshot::pixel_unreadable;
use crate::session::sony_v1::SessionEnd;
use crate::session::{COMMAND_CAPACITY, SessionCommand};
use crate::{ApiError, DeviceSnapshot, Setting, WriteOutcome};

mod confirm;
mod more;
mod reads;
mod writes;

pub(super) const INIT: &str =
    include_str!("../../../../tests/fixtures/pixel_buds_init_derived.txt");

const ADDR: BtAddr = BtAddr([2, 0, 0, 0, 0, 1]);
const ID: [u8; 16] = [0xcd; 16];

// derived-upstream: googleBudsProtocol.js and googleBudsConfig.js, c7d169b, computed by an independent script; the software info, channel 18, versions 1.2.300 (response, call id 0xffffffff).
pub(super) const SW_INFO: &str = "7e 00 2b 03 08 01 10 12 1d ea 71 de 7d 5e 25 44 fa 99 71 2a 21 0a 09 0a 07 31 2e 32 2e 33 30 30 12 09 0a 07 31 2e 32 2e 33 30 30 1a 09 0a 07 31 2e 32 2e 33 30 30 30 00 38 ff ff ff ff 0f 53 98 ce 22 7e";
// derived-upstream: googleBudsProtocol.js and googleBudsConfig.js, c7d169b, computed by an independent script; SubscribeRuntimeInfo, call id 1.
pub(super) const SUB_RUNTIME: &str =
    "7e 00 2b 03 08 00 10 12 1d ea 71 de 7d 5e 25 90 82 1e e6 2a 00 30 00 38 01 af f7 cf 5d 7e";
// derived-upstream: googleBudsProtocol.js and googleBudsConfig.js, c7d169b, computed by an independent script; SubscribeSettingsChanges, with our call id 0 (upstream: 4).
pub(super) const SUB_SETTINGS: &str =
    "7e 00 2b 03 08 00 10 12 1d ea 71 de 7d 5e 25 f5 ad 21 28 2a 00 30 00 38 00 78 e0 81 80 7e";
// derived-upstream: googleBudsProtocol.js and googleBudsConfig.js, c7d169b, computed by an independent script; ReadSetting 12 (gesture loop), call id 3.
pub(super) const READ_12: &str = "7e 00 2b 03 08 00 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 02 20 0c 30 00 38 03 e1 cf 7d 5d 14 7e";
// derived-upstream: googleBudsProtocol.js and googleBudsConfig.js, c7d169b, computed by an independent script; ReadSetting 13 (ANC state), call id 2.
pub(super) const READ_13: &str = "7e 00 2b 03 08 00 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 02 20 0d 30 00 38 02 c7 d6 1a 5e 7e";
// derived-upstream: googleBudsProtocol.js and googleBudsConfig.js, c7d169b, computed by an independent script; ReadSetting 15 (volume EQ), call id 5.
pub(super) const READ_15: &str = "7e 00 2b 03 08 00 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 02 20 0f 30 00 38 05 04 10 be ba 7e";
// derived-upstream: googleBudsProtocol.js and googleBudsConfig.js, c7d169b, computed by an independent script; ReadSetting 16 (current EQ), call id 6.
pub(super) const READ_16: &str = "7e 00 2b 03 08 00 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 02 20 10 30 00 38 06 ed 41 07 c1 7e";
// derived-upstream: googleBudsProtocol.js and googleBudsConfig.js, c7d169b, computed by an independent script; ReadSetting 18 (last saved EQ), call id 7.
pub(super) const READ_18: &str = "7e 00 2b 03 08 00 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 02 20 12 30 00 38 07 1b 22 c0 cc 7e";
// derived-upstream: googleBudsProtocol.js and googleBudsConfig.js, c7d169b, computed by an independent script; the gesture loop with active, off and aware in it, adaptive not.
pub(super) const GESTURE: &str = "7e 00 2b 03 08 01 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 0c 22 0a 62 08 08 01 10 01 18 01 20 00 30 00 38 03 25 e8 47 82 7e";
// derived-upstream: googleBudsProtocol.js and googleBudsConfig.js, c7d169b, computed by an independent script; the ANC state 2 (active), call id 2.
pub(super) const ANC2: &str = "7e 00 2b 03 08 01 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 04 22 02 68 02 30 00 38 02 eb 66 6a 53 7e";
// derived-upstream: googleBudsProtocol.js and googleBudsConfig.js, c7d169b, computed by an independent script; volume EQ on, call id 5.
pub(super) const VOL_ON: &str = "7e 00 2b 03 08 01 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 04 22 02 78 01 30 00 38 05 03 8b 78 89 7e";
// derived-upstream: googleBudsProtocol.js and googleBudsConfig.js, c7d169b, computed by an independent script; the current EQ [5,3,0,0,0], call id 6.
pub(super) const EQ_5300: &str = "7e 00 2b 03 08 01 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 1e 22 1c 82 01 19 0d 00 00 a0 40 15 00 00 40 40 1d 00 00 00 00 25 00 00 00 00 2d 00 00 00 00 30 00 38 06 3b 53 70 dd 7e";
// derived-upstream: googleBudsProtocol.js and googleBudsConfig.js, c7d169b, computed by an independent script; the last saved EQ [-1,0,4,2,0], call id 7.
pub(super) const LAST_SAVED: &str = "7e 00 2b 03 08 01 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 1e 22 1c 92 01 19 0d 00 00 80 bf 15 00 00 00 00 1d 00 00 80 40 25 00 00 00 40 2d 00 00 00 00 30 00 38 07 dc 6d 3b ed 7e";
// derived-upstream: googleBudsProtocol.js and googleBudsConfig.js, c7d169b, computed by an independent script; a refused read of setting 18: a response with status 9, call id 7.
pub(super) const LAST_SAVED_FP: &str =
    "7e 00 2b 03 08 01 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 00 30 09 38 07 7d 5e 93 ef 87 7e";
// derived-upstream: googleBudsProtocol.js and googleBudsConfig.js, c7d169b, computed by an independent script; a settings push with ANC state 3 (aware), call id 4.
pub(super) const STREAM_ANC3: &str = "7e 00 2b 03 08 07 10 12 1d ea 71 de 7d 5e 25 f5 ad 21 28 2a 04 22 02 68 03 30 00 38 04 5c b1 ae c0 7e";
// derived-upstream: googleBudsProtocol.js and googleBudsConfig.js, c7d169b, computed by an independent script; a server stream of an unknown method 0x12345678, call id 9.
pub(super) const UNKNOWN_STREAM: &str =
    "7e 00 2b 03 08 07 10 12 1d ea 71 de 7d 5e 25 78 56 34 12 2a 00 30 00 38 09 32 c9 73 8c 7e";
// derived-upstream: googleBudsProtocol.js and googleBudsConfig.js, c7d169b, computed by an independent script; the gesture loop with all four fields set.
pub(super) const GESTURE_ADAPTIVE: &str = "7e 00 2b 03 08 01 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 0c 22 0a 62 08 08 01 10 01 18 01 20 01 30 00 38 03 95 c1 27 bf 7e";
// derived-upstream: googleBudsProtocol.js and googleBudsConfig.js, c7d169b, computed by an independent script; a gesture loop whose active flag is 2.
pub(super) const GESTURE_BAD: &str = "7e 00 2b 03 08 01 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 06 22 04 62 02 08 02 30 00 38 03 3c b4 7b 38 7e";
// derived-upstream: googleBudsProtocol.js and googleBudsConfig.js, c7d169b, computed by an independent script; the ANC state 4 (adaptive), call id 2.
pub(super) const ANC4: &str = "7e 00 2b 03 08 01 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 04 22 02 68 04 30 00 38 02 4b 93 2a dc 7e";
// derived-upstream: googleBudsProtocol.js and googleBudsConfig.js, c7d169b, computed by an independent script; the ANC state 9, which is not one of the four.
pub(super) const ANC9: &str = "7e 00 2b 03 08 01 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 04 22 02 68 09 30 00 38 02 fa 57 ba 24 7e";
// derived-upstream: googleBudsProtocol.js and googleBudsConfig.js, c7d169b, computed by an independent script; an ANC reply to call id 9, which nobody asked.
pub(super) const ANC2_CALL9: &str = "7e 00 2b 03 08 01 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 04 22 02 68 02 30 00 38 09 63 bf b8 c4 7e";
// derived-upstream: googleBudsProtocol.js and googleBudsConfig.js, c7d169b, computed by an independent script; an OK reply to the ANC read that does not carry the setting.
pub(super) const READ13_EMPTY: &str =
    "7e 00 2b 03 08 01 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 00 30 00 38 02 7d 5e 5c 54 f8 7e";
// derived-upstream: googleBudsProtocol.js and googleBudsConfig.js, c7d169b, computed by an independent script; the current EQ [1,1,1,1,1], call id 6.
pub(super) const EQ_11111: &str = "7e 00 2b 03 08 01 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 1e 22 1c 82 01 19 0d 00 00 80 3f 15 00 00 80 3f 1d 00 00 80 3f 25 00 00 80 3f 2d 00 00 80 3f 30 00 38 06 88 dd ef 81 7e";
// derived-upstream: googleBudsProtocol.js and googleBudsConfig.js, c7d169b, computed by an independent script; the last saved EQ [1,1,1,1,1], call id 7.
pub(super) const LAST_SAVED_11111: &str = "7e 00 2b 03 08 01 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 1e 22 1c 92 01 19 0d 00 00 80 3f 15 00 00 80 3f 1d 00 00 80 3f 25 00 00 80 3f 2d 00 00 80 3f 30 00 38 07 f7 83 b1 eb 7e";
// derived-upstream: googleBudsProtocol.js and googleBudsConfig.js, c7d169b, computed by an independent script; volume EQ 2, which is not 0 or 1.
pub(super) const VOL_BAD: &str = "7e 00 2b 03 08 01 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 04 22 02 78 02 30 00 38 05 d3 f1 d8 ce 7e";
// derived-upstream: googleBudsProtocol.js and googleBudsConfig.js, c7d169b, computed by an independent script; a runtime push without a battery (no field 6).
pub(super) const RUNTIME_EMPTY: &str =
    "7e 00 2b 03 08 07 10 12 1d ea 71 de 7d 5e 25 90 82 1e e6 2a 00 30 00 38 01 e4 7c f1 17 7e";
// derived-upstream: googleBudsProtocol.js and googleBudsConfig.js, c7d169b, computed by an independent script; a software info naming channel 12, which is not a candidate.
pub(super) const SW_NON_CANDIDATE: &str = "7e 00 2b 03 08 01 10 0c 1d ea 71 de 7d 5e 25 44 fa 99 71 2a 21 0a 09 0a 07 31 2e 32 2e 33 30 30 12 09 0a 07 31 2e 32 2e 33 30 30 1a 09 0a 07 31 2e 32 2e 33 30 30 30 00 38 ff ff ff ff 0f 37 bb 64 30 7e";
// derived-upstream: googleBudsProtocol.js and googleBudsConfig.js, c7d169b, computed by an independent script; a settings push with ANC state 4 (adaptive).
pub(super) const STREAM_ANC4: &str = "7e 00 2b 03 08 07 10 12 1d ea 71 de 7d 5e 25 f5 ad 21 28 2a 04 22 02 68 04 30 00 38 04 4c 6d 8e 72 7e";
// derived-upstream: googleBudsProtocol.js and googleBudsConfig.js, c7d169b, computed by an independent script; a settings push with call id 9, which is not our subscription.
pub(super) const STREAM_CALL9: &str = "7e 00 2b 03 08 07 10 12 1d ea 71 de 7d 5e 25 f5 ad 21 28 2a 04 22 02 68 03 30 00 38 09 e1 cd 1f be 7e";
// derived-upstream: googleBudsProtocol.js and googleBudsConfig.js, c7d169b, computed by an independent script; a software info with versions 1.2.300 once and 1.2.301 twice.
pub(super) const SW_TWO_VERSIONS: &str = "7e 00 2b 03 08 01 10 12 1d ea 71 de 7d 5e 25 44 fa 99 71 2a 21 0a 09 0a 07 31 2e 32 2e 33 30 30 12 09 0a 07 31 2e 32 2e 33 30 31 1a 09 0a 07 31 2e 32 2e 33 30 31 30 00 38 ff ff ff ff 0f 56 b7 d2 50 7e";

// derived-upstream: googleBudsProtocol.js, c7d169b, computed by an independent script; a runtime push with the case first: left 72 not charging, right 65 charging, case 40 not charging.
pub(super) const RUNTIME_FULL: &str = "7e 00 2b 03 08 07 10 12 1d ea 71 de 7d 5e 25 90 82 1e e6 2a 14 32 12 0a 04 08 28 10 01 12 04 08 48 10 01 1a 04 08 41 10 02 30 00 38 01 fa 08 2b 6a 7e";

// derived-upstream: googleBudsProtocol.js and googleBudsConfig.js, c7d169b, computed by an independent script; out write anc=1 (call id 101).
pub(super) const W_ANC1: &str = "7e 00 2b 03 08 00 10 12 1d ea 71 de 7d 5e 25 1d 9a 8c 9e 2a 04 22 02 68 01 30 00 38 65 e0 bf f8 e1 7e";
// derived-upstream: googleBudsProtocol.js and googleBudsConfig.js, c7d169b, computed by an independent script; out write anc=4 (call id 101).
pub(super) const W_ANC4: &str = "7e 00 2b 03 08 00 10 12 1d ea 71 de 7d 5e 25 1d 9a 8c 9e 2a 04 22 02 68 04 30 00 38 65 90 30 18 29 7e";
// derived-upstream: googleBudsProtocol.js and googleBudsConfig.js, c7d169b, computed by an independent script; in write reply, status OK (call id 101).
pub(super) const W_OK: &str =
    "7e 00 2b 03 08 01 10 12 1d ea 71 de 7d 5e 25 1d 9a 8c 9e 2a 00 30 00 38 65 ae 9d 33 76 7e";
// derived-upstream: googleBudsProtocol.js and googleBudsConfig.js, c7d169b, computed by an independent script; in write reply, SERVER_ERROR status 9 (call id 101).
pub(super) const W_SE: &str =
    "7e 00 2b 03 08 05 10 12 1d ea 71 de 7d 5e 25 1d 9a 8c 9e 2a 00 30 09 38 65 c3 ab 8a 90 7e";
// derived-upstream: googleBudsProtocol.js and googleBudsConfig.js, c7d169b, computed by an independent script; in write reply SERVER_ERROR status 9 with call id 99, which nobody awaits.
pub(super) const W_OK_99: &str =
    "7e 00 2b 03 08 05 10 12 1d ea 71 de 7d 5e 25 1d 9a 8c 9e 2a 00 30 09 38 63 f6 0e e9 79 7e";
// derived-upstream: googleBudsProtocol.js and googleBudsConfig.js, c7d169b, computed by an independent script; out ReadSetting 13 (read-back, call id 102).
pub(super) const RB_13: &str = "7e 00 2b 03 08 00 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 02 20 0d 30 00 38 66 86 73 c5 14 7e";
// derived-upstream: googleBudsProtocol.js and googleBudsConfig.js, c7d169b, computed by an independent script; in read-back, ANC state 1 (call id 102).
pub(super) const RB_ANC1: &str = "7e 00 2b 03 08 01 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 04 22 02 68 01 30 00 38 66 7a b9 15 5e 7e";
// derived-upstream: googleBudsProtocol.js and googleBudsConfig.js, c7d169b, computed by an independent script; in read-back, ANC state 2 (call id 102).
pub(super) const RB_ANC2: &str = "7e 00 2b 03 08 01 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 04 22 02 68 02 30 00 38 66 aa c3 b5 19 7e";
// derived-upstream: googleBudsProtocol.js and googleBudsConfig.js, c7d169b, computed by an independent script; in read-back, ANC state 4 (call id 102).
pub(super) const RB_ANC4: &str = "7e 00 2b 03 08 01 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 04 22 02 68 04 30 00 38 66 0a 36 f5 96 7e";
// derived-upstream: googleBudsProtocol.js and googleBudsConfig.js, c7d169b, computed by an independent script; in settings push, ANC state 1 (call id 4).
pub(super) const STREAM_ANC1: &str = "7e 00 2b 03 08 07 10 12 1d ea 71 de 7d 5e 25 f5 ad 21 28 2a 04 22 02 68 01 30 00 38 04 3c e2 6e ba 7e";
// provenance: derived-doc: the gains are Google's own Balanced, seen on real buds: tedsluis/opencontrolpixelbudspro2
// 29ca74d PROTOCOL.md:980 (Pro 2) and nikhil-prabhu/BarBuds dd376d8 fixtures.rs:99 (Pro). The packet around them is
// derived-upstream: googleBudsProtocol.js, c7d169b. Computed by an independent script (Python's zlib.crc32 and struct);
// out write EQ [-3.5,0.5,1,-1,2.5] (call id 101).
pub(super) const W_EQ_BAL: &str = "7e 00 2b 03 08 00 10 12 1d ea 71 de 7d 5e 25 1d 9a 8c 9e 2a 1e 22 1c 82 01 19 0d 00 00 60 c0 15 00 00 00 3f 1d 00 00 80 3f 25 00 00 80 bf 2d 00 00 20 40 30 00 38 65 dc 4d f6 57 7e";
// derived-upstream: googleBudsProtocol.js and googleBudsConfig.js, c7d169b, computed by an independent script; out ReadSetting 16 (read-back, call id 102).
pub(super) const RB_16: &str = "7e 00 2b 03 08 00 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 02 20 10 30 00 38 66 b5 20 b5 8c 7e";
// provenance: derived-doc: the gains are Google's own Balanced, seen on real buds: tedsluis/opencontrolpixelbudspro2
// 29ca74d PROTOCOL.md:980 (Pro 2) and nikhil-prabhu/BarBuds dd376d8 fixtures.rs:99 (Pro). The packet around them is
// derived-upstream: googleBudsProtocol.js, c7d169b. Computed by an independent script (Python's zlib.crc32 and struct);
// in read-back, EQ [-3.5,0.5,1,-1,2.5] (call id 102).
pub(super) const RB_EQ_BAL: &str = "7e 00 2b 03 08 01 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 1e 22 1c 82 01 19 0d 00 00 60 c0 15 00 00 00 3f 1d 00 00 80 3f 25 00 00 80 bf 2d 00 00 20 40 30 00 38 66 f0 fd da 7f 7e";
// derived-upstream: googleBudsProtocol.js and googleBudsConfig.js, c7d169b, computed by an independent script; out write EQ [-1,0,4,2,0] (call id 101).
pub(super) const W_EQ_LAST: &str = "7e 00 2b 03 08 00 10 12 1d ea 71 de 7d 5e 25 1d 9a 8c 9e 2a 1e 22 1c 82 01 19 0d 00 00 80 bf 15 00 00 00 00 1d 00 00 80 40 25 00 00 00 40 2d 00 00 00 00 30 00 38 65 d7 e2 fb e2 7e";
// derived-upstream: googleBudsProtocol.js and googleBudsConfig.js, c7d169b, computed by an independent script; in read-back, EQ [-1,0,4,2,0] (call id 102).
pub(super) const RB_EQ_LAST: &str = "7e 00 2b 03 08 01 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 1e 22 1c 82 01 19 0d 00 00 80 bf 15 00 00 00 00 1d 00 00 80 40 25 00 00 00 40 2d 00 00 00 00 30 00 38 66 fb 52 d7 ca 7e";
// derived-upstream: googleBudsProtocol.js and googleBudsConfig.js, c7d169b, computed by an independent script; out write volume EQ off (call id 101).
pub(super) const W_VOL_OFF: &str = "7e 00 2b 03 08 00 10 12 1d ea 71 de 7d 5e 25 1d 9a 8c 9e 2a 04 22 02 78 00 30 00 38 65 cb 94 4e df 7e";
// derived-upstream: googleBudsProtocol.js and googleBudsConfig.js, c7d169b, computed by an independent script; out ReadSetting 15 (read-back, call id 102).
pub(super) const RB_15: &str = "7e 00 2b 03 08 00 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 02 20 0f 30 00 38 66 e6 20 05 6e 7e";
// derived-upstream: googleBudsProtocol.js and googleBudsConfig.js, c7d169b, computed by an independent script; in read-back, volume EQ off (call id 102).
pub(super) const RB_VOL_OFF: &str = "7e 00 2b 03 08 01 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 04 22 02 78 00 30 00 38 66 51 92 a3 60 7e";
// derived-upstream: googleBudsProtocol.js and googleBudsConfig.js, c7d169b, computed by an independent script; out write anc=3 (call id 103).
pub(super) const W2_ANC3: &str = "7e 00 2b 03 08 00 10 12 1d ea 71 de 7d 5e 25 1d 9a 8c 9e 2a 04 22 02 68 03 30 00 38 67 ac 8d 36 75 7e";
// derived-upstream: googleBudsProtocol.js and googleBudsConfig.js, c7d169b, computed by an independent script; in write reply, status OK (call id 103).
pub(super) const W2_OK: &str =
    "7e 00 2b 03 08 01 10 12 1d ea 71 de 7d 5e 25 1d 9a 8c 9e 2a 00 30 00 38 67 82 fc 3d 98 7e";
// derived-upstream: googleBudsProtocol.js and googleBudsConfig.js, c7d169b, computed by an independent script; out ReadSetting 13 (read-back, call id 104).
pub(super) const RB2_13: &str = "7e 00 2b 03 08 00 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 02 20 0d 30 00 38 68 81 5e 7d 5d f3 7e";
// derived-upstream: googleBudsProtocol.js and googleBudsConfig.js, c7d169b, computed by an independent script; in read-back, ANC state 3 (call id 104).
pub(super) const RB2_ANC3: &str = "7e 00 2b 03 08 01 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 04 22 02 68 03 30 00 38 68 1d c7 6d c3 7e";
// derived-upstream: googleBudsProtocol.js and googleBudsConfig.js, c7d169b, computed by an independent script (it reproduces LAST_SAVED_FP and W_SE from their templates); a ReadSetting reply of type SERVER_ERROR, status 9, call id 7 (the last saved EQ).
pub(super) const LAST_SAVED_SE: &str =
    "7e 00 2b 03 08 05 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 00 30 09 38 07 9c 9e 87 6e 7e";
// derived-upstream: same script; a SubscribeRuntimeInfo reply of type SERVER_ERROR, status 9, call id 1.
pub(super) const RUNTIME_SE: &str =
    "7e 00 2b 03 08 05 10 12 1d ea 71 de 7d 5e 25 90 82 1e e6 2a 00 30 09 38 01 9a 41 94 6c 7e";
// derived-upstream: same script; a ReadSetting reply of type SERVER_ERROR, status 9, call id 102 (the read-back of the first write).
pub(super) const RB_SE: &str =
    "7e 00 2b 03 08 05 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 00 30 09 38 66 52 cf 32 54 7e";
// derived-upstream: same script; a ReadSetting RESPONSE, status OK, with call id 101 (a write's id).
pub(super) const READ_AS_WRITE_ID: &str =
    "7e 00 2b 03 08 01 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 00 30 00 38 65 85 a8 82 2b 7e";

/// The lines of the init exchange before any push: the buds' software info, our two
/// subscriptions and the five reads with their replies (the Task 7 fixture, without its pushes).
const BASE: [(u64, Dir, &str); 14] = [
    (0, Dir::In, SW_INFO),
    (1, Dir::Out, SUB_RUNTIME),
    (2, Dir::Out, SUB_SETTINGS),
    (40, Dir::In, RUNTIME_FULL),
    (41, Dir::Out, READ_12),
    (80, Dir::In, GESTURE),
    (81, Dir::Out, READ_13),
    (120, Dir::In, ANC2),
    (121, Dir::Out, READ_15),
    (160, Dir::In, VOL_ON),
    (161, Dir::Out, READ_16),
    (200, Dir::In, EQ_5300),
    (201, Dir::Out, READ_18),
    (240, Dir::In, LAST_SAVED),
];

/// A fixture: the init exchange shifted to start at `t0`, with the frames named in `swap`
/// replaced (`(from, to)`), then `tail` (absolute times).
pub(super) fn init(t0: u64, swap: &[(&str, &str)], tail: &[(u64, Dir, &str)]) -> String {
    let mut text = String::from("# provenance: derived-upstream\n");
    let base = BASE.iter().map(|(dt, dir, hex)| {
        let hex = swap
            .iter()
            .find(|(from, _)| from == hex)
            .map_or(*hex, |(_, to)| *to);
        (t0.saturating_add(*dt), *dir, hex)
    });
    for (t, dir, hex) in base.chain(tail.iter().copied()) {
        let dir = match dir {
            Dir::In => "in",
            Dir::Out => "out",
        };
        writeln!(text, "{t} {dir} {hex}").unwrap();
    }
    text
}

pub(super) fn ms(t: i64) -> Timestamp {
    Timestamp::from_millis(t)
}

pub(super) fn snapshot_at(t: i64) -> Freshness {
    Freshness::Snapshot { read_at: ms(t) }
}

pub(super) fn live_at(t: i64) -> Freshness {
    Freshness::Live { received_at: ms(t) }
}

pub(super) fn battery(percent: u8, charging: Option<bool>) -> Battery {
    Battery {
        percent: Percent::new(percent).unwrap(),
        charging,
    }
}

pub(super) fn confirmed<T>(value: T, freshness: Freshness) -> Reading<WriteState<T>> {
    Reading::Value {
        value: WriteState::Confirmed(value),
        freshness,
    }
}

pub(super) fn value<T>(value: T, freshness: Freshness) -> Reading<T> {
    Reading::Value { value, freshness }
}

pub(super) fn part_battery(s: &DeviceSnapshot, part: Part) -> Option<&Reading<Battery>> {
    s.battery
        .iter()
        .find(|p| p.part == part)
        .map(|p| &p.reading)
}

pub(super) fn parts_value(
    left: Reading<Battery>,
    right: Reading<Battery>,
    case: Reading<Battery>,
) -> Vec<PartReading<Battery>> {
    vec![
        PartReading {
            part: Part::Left,
            reading: left,
        },
        PartReading {
            part: Part::Right,
            reading: right,
        },
        PartReading {
            part: Part::Case,
            reading: case,
        },
    ]
}

pub(super) fn pixel(s: &DeviceSnapshot) -> &PixelReadings {
    s.pixel.as_ref().unwrap()
}

pub(super) struct Harness {
    pub(super) transport: RecordedTransport,
    pub(super) state: watch::Receiver<DeviceSnapshot>,
    pub(super) commands: mpsc::Sender<SessionCommand>,
    start: Instant,
    task: JoinHandle<SessionEnd>,
}

pub(super) async fn start(text: &str, disconnect_ms: Option<u64>) -> Harness {
    start_seeded(text, disconnect_ms, |_| {}).await
}

/// Like [`start`], with `seed` run on the snapshot the session finds at link start (what an
/// earlier link left behind).
pub(super) async fn start_seeded(
    text: &str,
    disconnect_ms: Option<u64>,
    seed_with: impl FnOnce(&mut DeviceSnapshot),
) -> Harness {
    start_on(&PIXEL_BUDS, text, disconnect_ms, seed_with).await
}

/// Like [`start_seeded`], on a given model.
pub(super) async fn start_on(
    model: &'static PixelModel,
    text: &str,
    disconnect_ms: Option<u64>,
    seed_with: impl FnOnce(&mut DeviceSnapshot),
) -> Harness {
    let device = PairedDevice {
        addr: ADDR,
        name: Some("Pocket Buds".to_owned()),
        modalias: None,
        uuids: vec![GOOGLE_MAESTRO_UUID],
        connected: true,
        identity_known: true,
    };
    let mut transport = RecordedTransport::new(device, parse(text).unwrap());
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
                service: GOOGLE_MAESTRO_UUID,
            },
        )
        .await
        .unwrap();
    // seeded as the manager seeds a Pixel device before its first link
    let mut seed = DeviceSnapshot::not_connected(
        DeviceId::from_bytes(ID),
        Some("Pocket Buds".to_owned()),
        Some(model.name),
        Some(dc_core::DeviceClass::Earbuds),
    );
    pixel_unreadable(&mut seed, model, &ReadError::NotConnected);
    seed_with(&mut seed);
    let (state_tx, state) = watch::channel(seed);
    let (commands, rx) = mpsc::channel(COMMAND_CAPACITY);
    let task = tokio::spawn(run_pixel(link, model, clock, state_tx, rx));
    Harness {
        transport,
        state,
        commands,
        start,
        task,
    }
}

impl Harness {
    pub(super) async fn until(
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

    /// Waits until the last read of the init chain is applied.
    pub(super) async fn init_done(&mut self) -> DeviceSnapshot {
        self.until("the last saved EQ", |s| {
            s.pixel
                .as_ref()
                .is_some_and(|p| p.last_saved_eq.value().is_some())
        })
        .await
    }

    pub(super) async fn at(&self, t: u64) {
        sleep_until(self.start.checked_add(Duration::from_millis(t)).unwrap()).await;
    }

    /// Asks for a setting; the answer comes on the returned channel.
    pub(super) async fn set(
        &self,
        setting: PixelSetting,
    ) -> oneshot::Receiver<Result<WriteOutcome, ApiError>> {
        let (tx, rx) = oneshot::channel();
        self.commands
            .send(SessionCommand::Set(Setting::Pixel(setting), tx))
            .await
            .unwrap();
        rx
    }

    pub(super) async fn refresh(&self) {
        self.commands.send(SessionCommand::Refresh).await.unwrap();
    }

    pub(super) async fn ended(self) -> (DeviceSnapshot, RecordedTransport, SessionEnd) {
        let end = timeout(Duration::from_secs(120), self.task)
            .await
            .unwrap()
            .unwrap();
        let snapshot = self.state.borrow().clone();
        (snapshot, self.transport, end)
    }
}

#[test]
fn fixture_is_the_task_vectors() {
    // The buds speak first: no `out` line precedes the first `in`, and our requests are the two
    // subscriptions and the five reads, never a GetSoftwareInfo (plan call 2).
    let fixture = parse(INIT).unwrap();
    assert_eq!(fixture.header_value("model"), Some("Pixel Buds"));
    assert_eq!(fixture.lines.first().map(|l| l.dir), Some(Dir::In));
    let hex = |bytes: &[u8]| {
        bytes
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<Vec<_>>()
            .join(" ")
    };
    let outs: Vec<_> = fixture
        .lines
        .iter()
        .filter(|l| l.dir == Dir::Out)
        .map(|l| hex(&l.bytes))
        .collect();
    assert_eq!(
        outs,
        [
            SUB_RUNTIME,
            SUB_SETTINGS,
            READ_12,
            READ_13,
            READ_15,
            READ_16,
            READ_18
        ]
    );
}
