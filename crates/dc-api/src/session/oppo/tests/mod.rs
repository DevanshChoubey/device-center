//! OPPO-family session tests, replayed in lockstep over [`RecordedTransport`].
//!
//! The three init fixtures are exchanges laid out per the upstream parsers (see their headers),
//! computed by an independent script. The variants are built by [`Script`], whose encoder is a
//! second, independent re-derivation of the frame layout (`_encode`, opoBudsSocket.js:150-176):
//! `script_matches_the_fixture` checks it against the fixture, so neither is our protocol code.
//!
//! Lockstep replay makes every write part of the expectation: an extra, missing or re-sent frame
//! is a mismatch and closes the link.

use crate::saved_curves::Curves;
use std::fmt::Write as _;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use dc_core::{
    Battery, Brand, Clock, DeviceId, Freshness, Part, Percent, ReadError, Reading, Timestamp,
    WriteState,
};
use dc_protocol::model::{OPPO_UUID, Uuid128};
use dc_protocol::oppo::models::{Bass, FAMILY_LABEL};
use dc_transport::{
    BtAddr, Dir, LinkProfile, PairedDevice, RecordedTransport, Transport, parse, render,
};
use tokio::sync::{mpsc, oneshot, watch};
use tokio::task::JoinHandle;
use tokio::time::{Instant, sleep_until, timeout};

use super::run_oppo;
use crate::oppo::oppo_unreadable;
use crate::session::sony_v1::SessionEnd;
use crate::session::{COMMAND_CAPACITY, SessionCommand};
use crate::{ApiError, DeviceSnapshot, Setting, WriteOutcome};

mod answers;
mod bass;
mod confirm;
mod curve;
mod enco;
mod find;
mod gestures;
mod hosts;
mod nord;
mod nord3;
mod nord3pro;
mod paced;
mod parts;
mod reads;
mod realme;
mod shared;
mod sound;
mod unconfirmed;
mod writes;

pub(super) const AIR7: &str = include_str!("../../../../tests/fixtures/oppo_air7_init_derived.txt");
pub(super) const BUDS4: &str =
    include_str!("../../../../tests/fixtures/oppo_buds4_init_derived.txt");
pub(super) const WIRELESS3: &str =
    include_str!("../../../../tests/fixtures/oppo_wireless3_init_derived.txt");

const ADDR: BtAddr = BtAddr([2, 0, 0, 0, 0, 1]);
const ID: [u8; 16] = [0xab; 16];

/// The events we subscribe to, with their count first: the register payload. The maker's app asks for these three
/// (derived-private: PN-OPPO-25).
const REGISTER: [u8; 4] = [0x03, 0x01, 0x02, 0x03];

/// How long the session waits for a reply, and for the acknowledgement of the registration.
const WAIT: u64 = 5000;
const REGISTER_WAIT: u64 = 500;

pub(super) fn ms(t: i64) -> Timestamp {
    Timestamp::from_millis(t)
}

pub(super) fn snapshot_at(t: i64) -> Freshness {
    Freshness::Snapshot { read_at: ms(t) }
}

pub(super) fn live_at(t: i64) -> Freshness {
    Freshness::Live { received_at: ms(t) }
}

pub(super) fn battery(percent: u8, charging: bool) -> Battery {
    Battery {
        percent: Percent::new(percent).unwrap(),
        charging: Some(charging),
    }
}

pub(super) fn hex_of(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// A frame: `AA, 7 + len, 00, 00, cmd lo, cmd hi, seq, len lo, len hi, payload`
/// (`_encode`, opoBudsSocket.js:150-176), written out again here on purpose. From 128 on the length
/// takes two bytes, low seven bits first with bit 7 set (captured on a Buds Air 7 Pro,
/// `docs/oppo-id-audit.md`).
pub(super) fn raw(command: u16, seq: u8, payload: &[u8]) -> Vec<u8> {
    let len = u16::try_from(payload.len()).unwrap();
    let body = 7usize.saturating_add(payload.len());
    let mut out = vec![0xAA];
    if body < 128 {
        out.push(u8::try_from(body).unwrap());
    } else {
        out.push(u8::try_from(body & 0x7F).unwrap() | 0x80);
        out.push(u8::try_from(body >> 7).unwrap());
    }
    out.extend([
        0,
        0,
        u8::try_from(command & 0xFF).unwrap(),
        u8::try_from(command >> 8).unwrap(),
        seq,
        u8::try_from(len & 0xFF).unwrap(),
        u8::try_from(len >> 8).unwrap(),
    ]);
    out.extend_from_slice(payload);
    out
}

/// One request of an init exchange and what the device answers.
#[derive(Clone)]
pub(super) struct Step {
    command: u16,
    payload: Vec<u8>,
    seq: u8,
    /// `None`: no reply.
    reply: Option<Vec<u8>>,
    /// The sequence number the reply carries.
    reply_seq: u8,
    /// Milliseconds from the request to the reply.
    delay: u64,
    /// The time the request is expected to go out, when it is not "after the previous one".
    at: Option<u64>,
}

/// An init exchange: the requests we expect, the replies the device gives, and pushes after.
#[derive(Clone)]
pub(super) struct Script {
    pub(super) steps: Vec<Step>,
    /// Frames the device pushes: time, bytes.
    pub(super) pushes: Vec<(u64, Vec<u8>)>,
    /// Lines placed by hand: time, direction (0 out, 1 in), bytes. An `out` here is a frame the
    /// session must send at that point of the exchange (an answer to the earbuds' own request).
    pub(super) extra: Vec<(u64, u8, Vec<u8>)>,
    model: &'static str,
    /// The product id the script's earbuds name.
    pid: u32,
    /// The device answers with its own sequence numbers and control byte `04` (`own_seq`); from
    /// the product id on, the session takes those replies.
    own_seq: bool,
    /// Where the custom equalizer read goes, once the init's end is known: after the gestures,
    /// before the hearing profile.
    pub(super) custom_at: Option<usize>,
}

fn step(command: u16, payload: &[u8], reply: &[u8]) -> Step {
    Step {
        command,
        payload: payload.to_vec(),
        seq: 0,
        reply: Some(reply.to_vec()),
        reply_seq: 0,
        delay: 10,
        at: None,
    }
}

/// A gesture table reply: status `00`, the count, the entries (derived-private: PN-OPPO-248).
pub(super) fn gesture_reply(entries: &[[u8; 4]]) -> Vec<u8> {
    let mut out = vec![0x00, u8::try_from(entries.len()).unwrap()];
    for entry in entries {
        out.extend(entry);
    }
    out
}

/// The table the scripts' earbuds report unless a test says otherwise: the layout of PN-OPPO-248,
/// synthetic functions. Each bud, button `01`: single tap play/pause, double tap next, triple tap
/// previous, hold the noise cycle.
pub(super) const SYNTHETIC_TABLE: [[u8; 4]; 8] = [
    [0x01, 0x01, 0x01, 0x01],
    [0x01, 0x01, 0x02, 0x06],
    [0x01, 0x01, 0x03, 0x05],
    [0x01, 0x01, 0x04, 0x08],
    [0x02, 0x01, 0x01, 0x01],
    [0x02, 0x01, 0x02, 0x06],
    [0x02, 0x01, 0x03, 0x05],
    [0x02, 0x01, 0x04, 0x08],
];

/// The Buds 4's table as captured (derived-private: PN-OPPO-248): left `01:00 02:11 03:00 04:08
/// 06:00 05:07`, left on-call `02:00 03:00 06:00`, right `01:00 02:00 03:00 04:08 06:00 05:07`,
/// right on-call `02:00 03:00 06:00`.
pub(super) const BUDS4_TABLE: [[u8; 4]; 18] = [
    [0x01, 0x01, 0x01, 0x00],
    [0x01, 0x01, 0x02, 0x11],
    [0x01, 0x01, 0x03, 0x00],
    [0x01, 0x01, 0x04, 0x08],
    [0x01, 0x01, 0x06, 0x00],
    [0x01, 0x01, 0x05, 0x07],
    [0x01, 0x06, 0x02, 0x00],
    [0x01, 0x06, 0x03, 0x00],
    [0x01, 0x06, 0x06, 0x00],
    [0x02, 0x01, 0x01, 0x00],
    [0x02, 0x01, 0x02, 0x00],
    [0x02, 0x01, 0x03, 0x00],
    [0x02, 0x01, 0x04, 0x08],
    [0x02, 0x01, 0x06, 0x00],
    [0x02, 0x01, 0x05, 0x07],
    [0x02, 0x06, 0x02, 0x00],
    [0x02, 0x06, 0x03, 0x00],
    [0x02, 0x06, 0x06, 0x00],
];

/// A custom equalizer list, synthetic in the layout of derived-private: PN-OPPO-368: status `00`,
/// one preset, not selected, `FA 06`, id 4, "C", two bands (62 Hz -6, 16000 Hz +6).
pub(super) const CUSTOM_LIST: [u8; 15] = [
    0x00, 0x01, 0x00, 0xFA, 0x06, 0x04, 0x01, b'C', 0x02, 0x3E, 0x00, 0xFA, 0x80, 0x3E, 0x06,
];

/// A dual connection device list, synthetic in the layout of derived-private: PN-OPPO-415: status
/// `00`, one device, address 02:00:00:00:00:21 (written reversed), `len` 0e, state 02
/// (connected), flags 01 (this device), "Desk Laptop".
pub(super) const HOSTS_LIST: [u8; 23] = [
    0x00, 0x01, 0x21, 0x00, 0x00, 0x00, 0x00, 0x02, 0x0E, 0x02, 0x01, 0x0B, b'D', b'e', b's', b'k',
    b' ', b'L', b'a', b'p', b't', b'o', b'p',
];

/// The hearing profile's own read: one switch, `0B` (derived-private: PN-OPPO-372; `0x010D`
/// payload `<count> <ids>`, PN-OPPO-30).
pub(super) const HEARING_QUERY: [u8; 2] = [0x01, 0x0B];
/// Its answer, synthetic: status `00`, one pair, `0B` off.
pub(super) const HEARING_OFF: [u8; 4] = [0x00, 0x01, 0x0B, 0x00];

/// One bass level, as `_parseBassLevel` (opoBudsSocket.js:605-640) reads it: status `00`, from -5 to 5, now 2.
pub(super) const BASS_ONE: [u8; 4] = [0x00, 0xFB, 0x05, 0x02];
/// Three levels, synthetic in the layout of `PairFree`'s `docs/oneplus/PROTOCOL.md` L255 (629c134): status `00`, the count,
/// then lowest, highest, level and tone of each: from -5 to 5, low 1, middle 0, high -2.
pub(super) const BASS_THREE: [u8; 14] = [
    0x00, 0x03, 0xFB, 0x05, 0x01, 0x01, 0xFB, 0x05, 0x00, 0x02, 0xFB, 0x05, 0xFE, 0x03,
];

fn feature_reply(pairs: &[(u8, u8)]) -> Vec<u8> {
    let mut out = vec![0x00, u8::try_from(pairs.len()).unwrap()];
    for (id, value) in pairs {
        out.extend([*id, *value]);
    }
    out
}

fn feature_request(ids: &[u8]) -> Vec<u8> {
    let mut out = vec![u8::try_from(ids.len()).unwrap()];
    out.extend_from_slice(ids);
    out
}

impl Script {
    /// The head every model shares: handshake, register, product id (`pid`), version.
    fn head(model: &'static str, pid: [u8; 3]) -> Self {
        let mut product = vec![0x00];
        product.extend(pid);
        let mut version = vec![0x00, 0x00];
        version.extend(b"BT,1.2.3.4\0");
        Self {
            steps: vec![
                step(0x0100, &[], &[0x00]),
                step(0x0205, &REGISTER, &[0x00]),
                step(0x0103, &[], &product),
                step(0x0105, &[], &version),
            ],
            pushes: Vec::new(),
            extra: Vec::new(),
            model,
            pid: u32::from(pid[0]) | u32::from(pid[1]) << 8 | u32::from(pid[2]) << 16,
            own_seq: false,
            custom_at: None,
        }
        .numbered()
    }

    fn numbered(mut self) -> Self {
        self.renumber();
        self
    }

    fn renumber(&mut self) {
        let own = self.own_seq;
        for (i, s) in self.steps.iter_mut().enumerate() {
            s.seq = u8::try_from(i.saturating_add(1)).unwrap();
            // the device's own counter, never one of ours
            s.reply_seq = if own { s.seq | 0x80 } else { s.seq };
        }
    }

    /// The same exchange from earbuds that answer with their own sequence number and control byte
    /// `04` (derived-private: PN-OPPO-144, PN-OPPO-150).
    pub(super) fn with_own_seq(mut self) -> Self {
        self.own_seq = true;
        self.numbered()
    }

    fn push_step(mut self, s: Step) -> Self {
        self.steps.push(s);
        self.numbered()
    }

    /// The end of the init: for a model with gestures, the gesture table read (`0108`, no payload),
    /// answered with `table`; then, for a model with the hearing profile, its own switch read
    /// (`010D 01 0B`), answered off ([`HEARING_OFF`]). The custom equalizer list is read only where
    /// the handshake's bitmap lists it, which no script's does unless a test adds it.
    pub(super) fn with_gestures_of(self, table: &[[u8; 4]]) -> Self {
        let model = dc_protocol::oppo::models::model_by_product_id(self.pid);
        let mut script = self.with_bass();
        script = if model.is_some_and(|m| m.gestures().is_some()) {
            script.push_step(step(0x0108, &[], &gesture_reply(table)))
        } else {
            script
        };
        script.custom_at = Some(script.steps.len());
        if model.is_some_and(|m| m.has(dc_protocol::oppo::models::Feature::HearingProfile)) {
            script.push_step(step(0x010D, &HEARING_QUERY, &HEARING_OFF))
        } else {
            script
        }
    }

    /// The bass read of a model that has one, answered with [`BASS_ONE`] or [`BASS_THREE`].
    fn with_bass(self) -> Self {
        match self.bass_step() {
            Some(read) if self.steps.iter().all(|s| s.command != read.command) => {
                self.push_step(read)
            }
            _ => self,
        }
    }

    fn bass_step(&self) -> Option<Step> {
        let model = dc_protocol::oppo::models::model_by_product_id(self.pid)?;
        model.bass().map(|bass| match bass {
            Bass::Level => step(0x0124, &[], &BASS_ONE),
            Bass::Tones => step(0x012C, &[], &BASS_THREE),
        })
    }

    /// [`Self::with_gestures_of`] the synthetic table.
    pub(super) fn with_gestures(self) -> Self {
        self.with_gestures_of(&SYNTHETIC_TABLE)
    }

    /// The Realme Buds Air 7 of the Air 7 fixture.
    pub(super) fn air7() -> Self {
        let ids = [0x04, 0x06, 0x11, 0x1a, 0x09, 0x1b, 0x18, 0x1d, 0x08];
        let pairs: Vec<(u8, u8)> = ids.iter().map(|id| (*id, u8::from(*id != 0x06))).collect();
        let mut script = Self::head("Realme Buds Air 7", [0x12, 0x48, 0x06])
            .push_step(step(0x0106, &[], &[0x00, 3, 1, 0x48, 2, 0xC1, 3, 0x28]))
            .push_step(step(0x010C, &[1, 1], &[0x00, 1, 1, 0x08]))
            .push_step(step(0x010D, &feature_request(&ids), &feature_reply(&pairs)))
            .push_step(step(0x010F, &[], &[0x00, 0x01]))
            .with_gestures();
        script.pushes.push((900, raw(0x0204, 0, &[1, 1, 1, 0x47])));
        script
    }

    /// The Realme Buds Air 8: no vocal enhancement, no dynamic bass.
    pub(super) fn air8() -> Self {
        let ids = [0x04, 0x06, 0x11, 0x1a, 0x1b, 0x18, 0x08];
        let pairs: Vec<(u8, u8)> = ids.iter().map(|id| (*id, 1)).collect();
        Self::head("Realme Buds Air 8", [0x12, 0x68, 0x06])
            .push_step(step(0x0106, &[], &[0x00, 3, 1, 0x48, 2, 0x41, 3, 0x28]))
            .push_step(step(0x010C, &[1, 1], &[0x00, 1, 1, 0x08]))
            .push_step(step(0x010D, &feature_request(&ids), &feature_reply(&pairs)))
            .push_step(step(0x010F, &[], &[0x00, 0x00]))
            .with_gestures()
    }

    /// The `OnePlus` Buds 4 of the Buds 4 fixture.
    pub(super) fn buds4() -> Self {
        let ids = [0x04, 0x06, 0x11, 0x1b, 0x18, 0x1d];
        let values = [1, 1, 0, 1, 1, 1];
        let pairs: Vec<(u8, u8)> = ids.iter().copied().zip(values).collect();
        let mut version = vec![0x00, 0x00];
        version.extend(b"BT,2.0.1.9\0");
        let mut script = Self::head("OnePlus Buds 4", [0x14, 0x54, 0x06])
            .push_step(step(0x0106, &[], &[0x00, 3, 1, 0x50, 2, 0x4b, 3, 0x3c]))
            .push_step(step(0x010C, &[1, 1], &[0x00, 1, 1, 0x10, 0x00]))
            .push_step(step(0x010D, &feature_request(&ids), &feature_reply(&pairs)))
            .push_step(step(0x010F, &[], &[0x00, 0x02]))
            .push_step(step(0x0124, &[], &[0x00, 0xfb, 0x05, 0x02]))
            .with_gestures_of(&BUDS4_TABLE);
        script.reply(0x0105, &version);
        script.pushes.push((900, raw(0x0204, 0, &[3, 1, 1, 0, 1])));
        script
    }

    /// A product id that is not in the table: the exchange ends after the version.
    pub(super) fn unlisted() -> Self {
        Self::head("OPPO, OnePlus, Realme or DIZO earbuds", [0x56, 0x34, 0x12])
    }

    /// The step of `command`, to change.
    pub(super) fn step_mut(&mut self, command: u16) -> &mut Step {
        self.steps
            .iter_mut()
            .find(|s| s.command == command)
            .unwrap()
    }

    /// The reply to `command`. A handshake answer whose bitmap lists custom equalizer curves (bit
    /// 34) on a model that has them adds their read at the init's end, answered with
    /// [`CUSTOM_LIST`]; one that does not removes it. The same for the dual connection list (bit
    /// 29, a model with switch `11`), read last, answered with [`HOSTS_LIST`].
    pub(super) fn reply(&mut self, command: u16, reply: &[u8]) {
        self.step_mut(command).reply = Some(reply.to_vec());
        if command == 0x0100 {
            self.place_bass_read(reply);
            self.place_custom_read(reply);
            self.place_hosts_read(reply);
        }
    }

    /// Bit 38 is byte 4 after the status, bit 6; bit 54 is byte 6, bit 6. An answer without the byte leaves the read.
    fn place_bass_read(&mut self, handshake: &[u8]) {
        let Some(read) = self.bass_step() else {
            return;
        };
        let byte = if read.command == 0x0124 { 5 } else { 7 };
        let listed = handshake.get(byte).is_none_or(|b| b & 0x40 != 0);
        let there = self.steps.iter().position(|s| s.command == read.command);
        if let (Some(at), false) = (there, listed) {
            self.steps.remove(at);
            self.custom_at = self.custom_at.map(|n| n.saturating_sub(1));
            self.renumber();
        }
    }

    fn place_hosts_read(&mut self, handshake: &[u8]) {
        let has = dc_protocol::oppo::models::model_by_product_id(self.pid)
            .is_some_and(|m| m.has(dc_protocol::oppo::models::Feature::DualConnection));
        // Bit 29: byte 3 after the status, bit 5 (derived-private: PN-OPPO-418).
        let listed = handshake.get(4).is_some_and(|b| b & 0x20 != 0);
        let Some(mut at) = self.custom_at else {
            return;
        };
        // After the custom list and the hearing profile, where they are read.
        if self.steps.get(at).is_some_and(|s| s.command == 0x0122) {
            at = at.saturating_add(1);
        }
        if self
            .steps
            .get(at)
            .is_some_and(|s| s.command == 0x010D && s.payload == HEARING_QUERY)
        {
            at = at.saturating_add(1);
        }
        let there = self.steps.get(at).is_some_and(|s| s.command == 0x0112);
        if has && listed && !there {
            self.steps.insert(at, step(0x0112, &[], &HOSTS_LIST));
        } else if !(has && listed) && there {
            self.steps.remove(at);
        }
        self.renumber();
    }

    fn place_custom_read(&mut self, handshake: &[u8]) {
        let has = dc_protocol::oppo::models::model_by_product_id(self.pid)
            .is_some_and(dc_protocol::oppo::models::OppoModel::has_custom_eq);
        // Bit 34: byte 4 after the status, bit 2 (derived-private: PN-OPPO-369).
        let listed = handshake.get(5).is_some_and(|b| b & 0x04 != 0);
        let Some(at) = self.custom_at else {
            return;
        };
        let there = self.steps.get(at).is_some_and(|s| s.command == 0x0122);
        if has && listed && !there {
            self.steps.insert(at, step(0x0122, &[], &CUSTOM_LIST));
        } else if !(has && listed) && there {
            self.steps.remove(at);
        }
        self.renumber();
    }

    pub(super) fn no_reply(&mut self, command: u16) {
        self.step_mut(command).reply = None;
    }

    /// The fixture text.
    pub(super) fn text(&self) -> String {
        let mut lines: Vec<(u64, u8, Vec<u8>)> = Vec::new();
        let mut t = 0u64;
        // Before the product id names the model, a reply with another number is not taken.
        let mut named = false;
        for s in &self.steps {
            named = named || s.command == 0x0103;
            if let Some(at) = s.at {
                t = at;
            }
            lines.push((t, 0, raw(s.command, s.seq, &s.payload)));
            // A reply counts only inside the wait and with the request's sequence number; otherwise
            // the session moves on after the wait.
            let wait = if s.command == 0x0205 {
                REGISTER_WAIT
            } else {
                WAIT
            };
            let own = self.own_seq && named;
            let counts = s.delay < wait && (s.reply_seq == s.seq || own);
            if let Some(reply) = &s.reply {
                let mut frame = raw(s.command | 0x8000, s.reply_seq, reply);
                if self.own_seq {
                    frame[2] = 0x04;
                }
                lines.push((t.saturating_add(s.delay), 1, frame));
            }
            t = t.saturating_add(if s.reply.is_some() && counts {
                s.delay.saturating_add(10)
            } else {
                wait
            });
        }
        for (at, bytes) in &self.pushes {
            lines.push((*at, 1, bytes.clone()));
        }
        lines.extend(self.extra.iter().cloned());
        lines.sort_by_key(|(t, dir, _)| (*t, *dir));
        let mut text = format!(
            "# provenance: derived-upstream\n# model: {}\n# address: 02:00:00:00:00:01\n# name: Studio Cans\n",
            self.model
        );
        for (t, dir, bytes) in lines {
            let dir = if dir == 0 { "out" } else { "in" };
            let _ = writeln!(text, "{t} {dir} {}", hex_of(&bytes));
        }
        text
    }
}

pub(super) struct Harness {
    pub(super) transport: RecordedTransport,
    pub(super) state: watch::Receiver<DeviceSnapshot>,
    pub(super) commands: mpsc::Sender<SessionCommand>,
    start: Instant,
    task: JoinHandle<SessionEnd>,
}

pub(super) async fn start(text: &str, disconnect_ms: Option<u64>) -> Harness {
    start_from(text, disconnect_ms, None, OPPO_UUID).await
}

/// A later link of the same device: the session starts on the snapshot an earlier link left.
/// Boxed: a snapshot is large, and the future holds one.
pub(super) fn start_after(
    earlier: DeviceSnapshot,
    text: &str,
    disconnect_ms: Option<u64>,
) -> Pin<Box<dyn Future<Output = Harness> + '_>> {
    Box::pin(start_from(text, disconnect_ms, Some(earlier), OPPO_UUID))
}

/// [`start`] with a place to keep curves before they change.
pub(super) fn start_keeping(
    text: &str,
    disconnect_ms: Option<u64>,
    curves: Curves,
) -> Pin<Box<dyn Future<Output = Harness> + '_>> {
    Box::pin(start_with(text, disconnect_ms, None, OPPO_UUID, curves))
}

async fn start_from(
    text: &str,
    disconnect_ms: Option<u64>,
    earlier: Option<DeviceSnapshot>,
    service: Uuid128,
) -> Harness {
    start_with(text, disconnect_ms, earlier, service, Curves::default()).await
}

async fn start_with(
    text: &str,
    disconnect_ms: Option<u64>,
    earlier: Option<DeviceSnapshot>,
    service: Uuid128,
    curves: Curves,
) -> Harness {
    let device = PairedDevice {
        addr: ADDR,
        name: Some("Studio Cans".to_owned()),
        modalias: None,
        uuids: vec![service],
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
        .open(ADDR, LinkProfile::Rfcomm { service })
        .await
        .unwrap();
    // seeded as the manager seeds an OPPO-family device before its first link
    let seed = earlier.unwrap_or_else(|| {
        let mut seed = DeviceSnapshot::not_connected(
            DeviceId::from_bytes(ID),
            Some("Studio Cans".to_owned()),
            Some(FAMILY_LABEL),
            Some(dc_core::DeviceClass::Earbuds),
        );
        oppo_unreadable(&mut seed, &ReadError::NotConnected);
        seed
    });
    let (state_tx, state) = watch::channel(seed);
    let (commands, rx) = mpsc::channel(COMMAND_CAPACITY);
    let task = tokio::spawn(run_oppo(link, service, clock, state_tx, rx, curves));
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

    /// Waits until the model is known and the last read of the init has been applied: no
    /// reading is still "not read yet" (or "not connected", before the session started).
    pub(super) async fn init_done(&mut self) -> DeviceSnapshot {
        fn pending<T>(r: &Reading<T>) -> bool {
            matches!(
                r,
                Reading::Error(ReadError::NotReadYet | ReadError::NotConnected)
            )
        }
        self.until("every reading read or failed", |s| {
            s.model != Some(FAMILY_LABEL)
                && s.oppo.as_ref().is_some_and(|o| {
                    !pending(&o.noise_control)
                        && !pending(&o.eq_preset)
                        && !pending(&o.bass_level)
                        && !pending(&o.bass_tones)
                        && !pending(&o.game_mode)
                        && o.gestures.all().all(|(_, _, r)| !pending(r))
                        && !pending(&o.custom_eq)
                        && !pending(&o.hearing_profile)
                        && !pending(&o.hosts)
                })
                && s.battery.iter().all(|p| !pending(&p.reading))
        })
        .await
    }

    pub(super) async fn at(&self, t: u64) {
        sleep_until(self.start.checked_add(Duration::from_millis(t)).unwrap()).await;
    }

    pub(super) async fn set(
        &self,
        setting: Setting,
    ) -> oneshot::Receiver<Result<WriteOutcome, ApiError>> {
        let (tx, rx) = oneshot::channel();
        self.commands
            .send(SessionCommand::Set(setting, tx))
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

pub(super) fn part_battery(s: &DeviceSnapshot, part: Part) -> &Reading<Battery> {
    &s.battery.iter().find(|p| p.part == part).unwrap().reading
}

pub(super) fn confirmed<T>(value: T, freshness: Freshness) -> Reading<WriteState<T>> {
    Reading::Value {
        value: WriteState::Confirmed(value),
        freshness,
    }
}

pub(super) fn brand_of(s: &DeviceSnapshot) -> Option<Brand> {
    s.brand
}

#[test]
fn fixtures_render_canonically() {
    for (text, model) in [
        (AIR7, "Realme Buds Air 7"),
        (BUDS4, "OnePlus Buds 4"),
        (WIRELESS3, "Realme Buds Wireless 3"),
    ] {
        let fixture = parse(text).unwrap();
        assert_eq!(render(&fixture), text);
        assert_eq!(fixture.header_value("provenance"), Some("derived-upstream"));
        assert_eq!(fixture.header_value("model"), Some(model));
    }
}

/// The frames of a fixture, without their times.
fn frames_of(text: &str) -> Vec<(Dir, Vec<u8>)> {
    parse(text)
        .unwrap()
        .lines
        .iter()
        .map(|l| (l.dir, l.bytes.clone()))
        .collect()
}

#[test]
fn script_matches_the_fixture() {
    // Two independent derivations of the same frames: the fixtures come from the scratch
    // encoder script, the variants of the tests from `raw`.
    assert_eq!(frames_of(&Script::air7().text()), frames_of(AIR7));
    assert_eq!(frames_of(&Script::buds4().text()), frames_of(BUDS4));
}

#[test]
fn air7_fixture_requests_are_the_upstream_frames() {
    // derived-upstream: opoBudsSocket.js `_encode` :150-176 and `postConnectInitialization`
    // :41-84, c7d169b; the hand-computed frames of the plan (version, battery, noise, EQ).
    let outs: Vec<String> = frames_of(AIR7)
        .into_iter()
        .filter(|(d, _)| *d == Dir::Out)
        .map(|(_, b)| hex_of(&b))
        .collect();
    assert_eq!(outs[3], "aa 07 00 00 05 01 04 00 00");
    assert_eq!(outs[4], "aa 07 00 00 06 01 05 00 00");
    assert_eq!(outs[5], "aa 09 00 00 0c 01 06 02 00 01 01");
    assert_eq!(outs[7], "aa 07 00 00 0f 01 08 00 00");
    // Ours, not upstream: the gesture table read with no payload (derived-private: PN-OPPO-248),
    // `aa 07 00 00 08 01 0a 00 00` (command 0108, sequence 10).
    // Before it, the three bass levels: command 012C, no payload.
    assert_eq!(outs[8], "aa 07 00 00 2c 01 09 00 00");
    assert_eq!(outs[9], "aa 07 00 00 08 01 0a 00 00");
    assert_eq!(outs.len(), 10);
}
