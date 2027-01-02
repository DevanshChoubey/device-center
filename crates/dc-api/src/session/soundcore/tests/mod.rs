//! Soundcore session tests, replayed in lockstep over [`RecordedTransport`].
//!
//! The device frames are the state, LDAC and host list frames of the protocol crate's message
//! tests (built with upstream's own `buildPacket` under node, c7d169b, from a fictional state
//! body); the requests are the frames upstream sends, with checksums summed by hand. Times are
//! milliseconds since the link opened; the test clock follows tokio's paused clock from the
//! same instant, so fixture times are reading times.
//!
//! Lockstep replay makes every write part of the expectation: an extra, missing or re-sent frame
//! is a mismatch and closes the link.

use std::sync::Arc;
use std::time::Duration;

use dc_core::{
    Battery, Clock, DeviceId, Freshness, Part, Percent, ReadError, Reading, Timestamp, WriteState,
};
use dc_protocol::model::SPP_UUID;
use dc_protocol::soundcore::frame::{Direction, Frame, decode_frame, encode};
use dc_protocol::soundcore::models::{SOUNDCORE_MODELS, SoundcoreModel};
use dc_transport::{BtAddr, LinkProfile, PairedDevice, RecordedTransport, Transport, parse};
use tokio::sync::{mpsc, oneshot, watch};
use tokio::task::JoinHandle;
use tokio::time::{Instant, sleep_until, timeout};

use super::run_soundcore;
use crate::session::sony_v1::SessionEnd;
use crate::session::{COMMAND_CAPACITY, SessionCommand};
use crate::soundcore::soundcore_unreadable;
use crate::{ApiError, DeviceSnapshot, Setting, WriteOutcome};

mod controls;
mod headphones;
mod immersive;
mod noise_options;
mod offer;
mod older_firmware;
mod opened;
mod other_model;
mod read_back;
mod reads;
mod recorded;
mod repeats;
mod rows;
mod silence;
mod writes;

const ADDR: BtAddr = BtAddr([2, 0, 0, 0, 0, 7]);
const ID: [u8; 16] = [0xab; 16];

// derived-upstream: soundcoreSocket.js _handleState :133-171 and deviceConfigs/Liberty-4-NC.js,
// c7d169b: a fictional state body built with upstream's buildPacket (the frame of the protocol
// crate's `liberty_state_decodes`).
pub(super) const STATE: &str = "09 ff 00 00 01 01 01 a9 00 00 01 04 03 00 01 30 38 2e 36 31 30 38 2e 36 30 33 39 34 37 46 49 43 54 49 4f 4e 30 30 30 30 31 00 00 00 00 00 02 00 a0 96 82 78 78 78 78 78 78 00 ff ff ff ff ff ff ff ff ff ff 00 00 ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff 00 00 00 00 00 ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff 00 00 00 01 06 01 06 01 03 01 02 01 04 01 04 01 0f 01 f5 33 00 32 00 01 00 01 00 00 00 00 00 00 00 05 00 01 00 00 01 00 00 01 00 00 5a 00 01 00 01 02 00 01 00 d5";
// derived-upstream: soundcoreSocket.js :113 and the request builders (GET_STATE `01 01`, GET_LDAC
// `01 7f`, GET_DEVICES `0b 01`, empty body), c7d169b; checksums summed by hand.
pub(super) const OUT_STATE: &str = "08 ee 00 00 00 01 01 0a 00 02";
pub(super) const OUT_LDAC: &str = "08 ee 00 00 00 01 7f 0a 00 80";
pub(super) const OUT_HOSTS: &str = "08 ee 00 00 00 0b 01 0a 00 0c";
// derived-upstream: soundcoreConfig.js Rsp.LDAC (`01 7f`, one body byte), c7d169b: LDAC off.
pub(super) const LDAC_OFF: &str = "09 ff 00 00 01 01 7f 0b 00 00 94";
// derived-upstream: soundcoreConfig.js decodeDualDevices :115-139, c7d169b: page 1 of 1 with
// "Desk Laptop" (connected) and "Pocket Phone".
pub(super) const HOSTS: &str = "09 ff 00 00 01 0b 01 35 00 01 01 13 01 02 00 00 00 00 0a 44 65 73 6b 20 4c 61 70 74 6f 70 16 00 02 00 00 00 00 0b 50 6f 63 6b 65 74 20 50 68 6f 6e 65 00 00 26";
// derived-upstream: the sound modes push (`06 01`), the frame of the protocol crate's
// `sound_modes_push_decodes`: transparency, vocal, adaptive.
pub(super) const MODES_PUSH: &str = "09 ff 00 00 01 06 01 11 00 01 32 01 01 00 01 00 57";

/// The standard fixture of a Liberty 4 NC: the three requests, each answered.
pub(super) fn init() -> String {
    format!(
        "# provenance: derived-upstream\n100 out {OUT_STATE}\n140 in {STATE}\n\
         350 out {OUT_LDAC}\n400 in {LDAC_OFF}\n600 out {OUT_HOSTS}\n650 in {HOSTS}\n"
    )
}

pub(super) fn liberty() -> &'static SoundcoreModel {
    SOUNDCORE_MODELS.first().unwrap()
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

pub(super) fn hex_of(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<Vec<_>>()
        .join(" ")
}

pub(super) fn bytes_of(hex: &str) -> Vec<u8> {
    hex.split_whitespace()
        .map(|b| u8::from_str_radix(b, 16).unwrap())
        .collect()
}

/// The body of the state frame, to change in tests.
pub(super) fn state_body() -> Vec<u8> {
    decode_frame(Direction::DeviceToHost, &bytes_of(STATE))
        .unwrap()
        .body
}

/// A device frame line body for `command` and `body`.
pub(super) fn frame_hex(command: u16, body: Vec<u8>) -> String {
    hex_of(&encode(Direction::DeviceToHost, &Frame { command, body }).unwrap())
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

pub(super) fn part_battery(s: &DeviceSnapshot, part: Part) -> Option<&Reading<Battery>> {
    s.battery
        .iter()
        .find(|p| p.part == part)
        .map(|p| &p.reading)
}

pub(super) struct Harness {
    pub(super) transport: RecordedTransport,
    pub(super) state: watch::Receiver<DeviceSnapshot>,
    pub(super) commands: mpsc::Sender<SessionCommand>,
    start: Instant,
    task: JoinHandle<SessionEnd>,
}

pub(super) async fn start(text: &str, disconnect_ms: Option<u64>) -> Harness {
    start_model(liberty(), text, disconnect_ms).await
}

/// [`start`] for a model of the table.
pub(super) async fn start_model(
    model: &'static SoundcoreModel,
    text: &str,
    disconnect_ms: Option<u64>,
) -> Harness {
    let vendor = model.vendor_uuid();
    let device = PairedDevice {
        addr: ADDR,
        name: Some("Pocket Earbuds".to_owned()),
        modalias: None,
        uuids: vec![SPP_UUID, vendor],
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
        .open(ADDR, LinkProfile::Rfcomm { service: vendor })
        .await
        .unwrap();
    // seeded as the manager seeds a Soundcore device before its first link
    let mut seed = DeviceSnapshot::not_connected(
        DeviceId::from_bytes(ID),
        Some("Pocket Earbuds".to_owned()),
        Some(model.name),
        Some(crate::soundcore::class(model)),
    );
    soundcore_unreadable(&mut seed, model, &ReadError::NotConnected);
    let (state_tx, state) = watch::channel(seed);
    let (commands, rx) = mpsc::channel(COMMAND_CAPACITY);
    let task = tokio::spawn(run_soundcore(link, model, clock, state_tx, rx));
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

    /// Waits until the state of the init exchange is applied.
    pub(super) async fn state_done(&mut self) -> DeviceSnapshot {
        self.until("the state", |s| {
            s.soundcore
                .as_ref()
                .is_some_and(|r| r.ambient.value().is_some())
        })
        .await
    }

    /// Waits until the whole init exchange is applied, the host list included.
    pub(super) async fn init_done(&mut self) -> DeviceSnapshot {
        self.until("the host list", |s| {
            s.soundcore
                .as_ref()
                .is_some_and(|r| r.hosts.value().is_some())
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
