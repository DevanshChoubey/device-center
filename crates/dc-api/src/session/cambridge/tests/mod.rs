//! Cambridge Audio session tests, replayed in lockstep over [`RecordedTransport`].
//!
//! The fixture lines are frames laid out per the upstream parsers (`cambridgeBudsSocket.js`
//! :100-265), with values that are fictional, and our requests, which are the frames of the
//! `dc-protocol` messages tests. Times are milliseconds since the link opened; the test clock
//! follows tokio's paused clock from the same instant, so fixture times are reading times.
//!
//! Lockstep replay makes every write part of the expectation: an extra, missing or re-sent frame
//! is a mismatch and closes the link. `out` lines carry no deadline, so the pacing is checked on a
//! hand-built link instead (`init_sends_upstream_frames_in_order_100ms_apart`).

use std::fmt::Write as _;
use std::sync::Arc;
use std::time::Duration;

use dc_core::{
    Battery, Clock, DeviceId, Freshness, Part, Percent, ReadError, Reading, Timestamp, WriteState,
};
use dc_protocol::cambridge::models::{CAMBRIDGE_MODELS, CambridgeModel};
use dc_protocol::model::SPP_UUID;
use dc_transport::{BtAddr, LinkProfile, PairedDevice, RecordedTransport, Transport, parse};
use tokio::sync::{mpsc, oneshot, watch};
use tokio::task::JoinHandle;
use tokio::time::{Instant, sleep_until, timeout};

use super::run_cambridge;
use crate::cambridge_snapshot::cambridge_unreadable;
use crate::session::sony_v1::SessionEnd;
use crate::session::{COMMAND_CAPACITY, SessionCommand};
use crate::{ApiError, DeviceSnapshot, Setting, WriteOutcome};

mod overlap;
mod reads;
mod replies;
mod writes;

pub(super) const INIT: &str = include_str!("../../../../tests/fixtures/a100_init_derived.txt");
pub(super) const BUILTIN: &str =
    include_str!("../../../../tests/fixtures/a100_builtin_eq_derived.txt");

const ADDR: BtAddr = BtAddr([2, 0, 0, 0, 0, 0x0c]);
const ID: [u8; 16] = [0xcd; 16];

pub(super) fn a100() -> &'static CambridgeModel {
    &CAMBRIDGE_MODELS[0]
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

pub(super) fn battery(percent: u8) -> Battery {
    Battery {
        percent: Percent::new(percent).unwrap(),
        charging: None,
    }
}

pub(super) fn confirmed<T>(value: T, freshness: Freshness) -> Reading<WriteState<T>> {
    Reading::Value {
        value: WriteState::Confirmed(value),
        freshness,
    }
}

/// The text of an EQ bands reply for `gains` (a 51-byte payload: `00 06`, then a 7-byte record per
/// band, `index 00 00 00 00 hi lo`).
// derived-upstream: cambridgeBudsSocket.js :194-205 (record layout), c7d169b.
pub(super) fn eq_reply(gains: [i16; 7]) -> String {
    let mut text = String::from("ff 04 00 33 00 1d 0b 05 00 06");
    for (i, gain) in gains.iter().enumerate() {
        let [hi, lo] = gain.to_be_bytes();
        let _ = write!(text, " {i:02x} 00 00 00 00 {hi:02x} {lo:02x}");
    }
    text
}

/// `INIT` with its last line (the status push at 3000 ms) replaced by `tail`.
pub(super) fn init_then(tail: &str) -> String {
    let cut = INIT.rfind("3000 in").unwrap();
    format!("{}{tail}", &INIT[..cut])
}

pub(super) struct Harness {
    pub(super) transport: RecordedTransport,
    pub(super) state: watch::Receiver<DeviceSnapshot>,
    pub(super) commands: mpsc::Sender<SessionCommand>,
    start: Instant,
    task: JoinHandle<SessionEnd>,
}

fn clock_from(start: Instant) -> Clock {
    Clock::from_source(Arc::new(move || {
        Timestamp::from_millis(i64::try_from(start.elapsed().as_millis()).unwrap())
    }))
}

fn seed() -> DeviceSnapshot {
    let mut seed = DeviceSnapshot::not_connected(
        DeviceId::from_bytes(ID),
        Some("Melomania A100 Desk".to_owned()),
        Some(a100().name),
        Some(dc_core::DeviceClass::Earbuds),
    );
    // seeded as the manager seeds a Cambridge device before its first link
    cambridge_unreadable(&mut seed, a100(), &ReadError::NotConnected);
    seed
}

pub(super) async fn start(text: &str, disconnect_ms: Option<u64>) -> Harness {
    start_with(text, disconnect_ms, seed()).await
}

/// Like [`start`], with the snapshot the session starts from (the last link's, for a reconnect).
pub(super) async fn start_with(
    text: &str,
    disconnect_ms: Option<u64>,
    seed: DeviceSnapshot,
) -> Harness {
    let device = PairedDevice {
        addr: ADDR,
        name: Some("Melomania A100 Desk".to_owned()),
        modalias: None,
        uuids: vec![SPP_UUID],
        connected: true,
    };
    let mut transport = RecordedTransport::new(device, parse(text).unwrap());
    if let Some(ms) = disconnect_ms {
        transport = transport.disconnect_at(ms);
    }
    let start = Instant::now();
    let clock = clock_from(start);
    let link = transport
        .open(ADDR, LinkProfile::Rfcomm { service: SPP_UUID })
        .await
        .unwrap();
    let (state_tx, state) = watch::channel(seed);
    let (commands, rx) = mpsc::channel(COMMAND_CAPACITY);
    let task = tokio::spawn(run_cambridge(link, a100(), clock, state_tx, rx));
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

    /// Waits until the last init reply (the codec list, read at 2700 ms) is applied.
    pub(super) async fn init_done(&mut self) -> DeviceSnapshot {
        self.until("the codec reply", |s| {
            s.cambridge
                .as_ref()
                .is_some_and(|c| c.ldac.value().is_some())
        })
        .await
    }

    pub(super) async fn at(&self, t: u64) {
        sleep_until(self.start.checked_add(Duration::from_millis(t)).unwrap()).await;
    }

    pub(super) fn snapshot(&self) -> DeviceSnapshot {
        self.state.borrow().clone()
    }

    pub(super) async fn set(
        &self,
        setting: crate::cambridge_snapshot::CambridgeSetting,
    ) -> oneshot::Receiver<Result<WriteOutcome, ApiError>> {
        let (tx, rx) = oneshot::channel();
        self.commands
            .send(SessionCommand::Set(Setting::Cambridge(setting), tx))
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

pub(super) fn part_battery(s: &DeviceSnapshot, part: Part) -> Option<&Reading<Battery>> {
    s.battery
        .iter()
        .find(|p| p.part == part)
        .map(|p| &p.reading)
}

#[test]
fn fixtures_render_canonically() {
    for text in [INIT, BUILTIN] {
        let fixture = parse(text).unwrap();
        assert_eq!(dc_transport::render(&fixture), text);
        assert_eq!(fixture.header_value("provenance"), Some("derived-upstream"));
        assert_eq!(fixture.header_value("model"), Some("Melomania A100"));
    }
}

#[test]
fn fixture_has_the_28_init_frames_and_no_slot_write() {
    use dc_transport::Dir;
    let fixture = parse(INIT).unwrap();
    let outs: Vec<_> = fixture
        .lines
        .iter()
        .filter(|l| l.dir == Dir::Out)
        .map(|l| l.bytes.clone())
        .collect();
    assert_eq!(outs.len(), 28);
    // no SET_SELECTED_EQ_PRESET (0a 03) at connect (plan call 2)
    assert!(outs.iter().all(|b| b.get(6..8) != Some(&[0x0a, 0x03][..])));
}
