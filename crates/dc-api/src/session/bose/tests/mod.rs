//! Bose session tests, replayed in lockstep over [`RecordedTransport`].
//!
//! The fixtures are init exchanges laid out per the upstream parsers (see their headers), with
//! synthetic values. Times are milliseconds since the link opened; the test clock follows tokio's
//! paused clock from the same instant, so fixture times are reading times.
//!
//! Lockstep replay makes every write part of the expectation: an extra, missing or re-sent frame
//! is a mismatch and closes the link.

use std::sync::Arc;
use std::time::Duration;

use dc_core::{
    Battery, Clock, DeviceId, Freshness, Part, PartReading, Percent, ReadError, Reading, Timestamp,
    WriteState,
};
use dc_protocol::bose::models::{BoseModel, BoseModelId, model_by_id};
use dc_protocol::model::{BOSE_UUID, SPP_UUID};
use dc_transport::{
    BtAddr, Dir, LinkProfile, PairedDevice, RecordedTransport, Transport, parse, render,
};
use tokio::sync::{mpsc, oneshot, watch};
use tokio::task::JoinHandle;
use tokio::time::{Instant, sleep_until, timeout};

use super::{HOLD_MAX, run_held};
use crate::bose_snapshot::bose_unreadable;
use crate::session::sony_v1::SessionEnd;
use crate::session::{COMMAND_CAPACITY, SessionCommand};
use crate::{ApiError, DeviceSnapshot, Setting, WriteOutcome};

mod confirm;
mod device;
mod level;
mod reads;
mod writes;

pub(super) const QCUE: &str =
    include_str!("../../../../tests/fixtures/qc_ultra_earbuds_init_derived.txt");
pub(super) const QC35II: &str = include_str!("../../../../tests/fixtures/qc35_ii_init_derived.txt");
pub(super) const ULTRA_HEADPHONES: &str =
    include_str!("../../../../tests/fixtures/qc_ultra_headphones_init_derived.txt");
pub(super) const QCH2: &str =
    include_str!("../../../../tests/fixtures/qc_headphones_2_init_derived.txt");

const ADDR: BtAddr = BtAddr([2, 0, 0, 0, 0, 1]);
const ID: [u8; 16] = [0xb0; 16];

pub(super) fn model(id: BoseModelId) -> &'static BoseModel {
    model_by_id(id)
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

pub(super) fn part_battery(s: &DeviceSnapshot, part: Part) -> Option<&Reading<Battery>> {
    s.battery
        .iter()
        .find(|p| p.part == part)
        .map(|p| &p.reading)
}

pub(super) fn in_ear(s: &DeviceSnapshot) -> Vec<(Part, Reading<bool>)> {
    s.bose
        .as_ref()
        .unwrap()
        .in_ear
        .iter()
        .map(|p: &PartReading<bool>| (p.part, p.reading.clone()))
        .collect()
}

pub(super) struct Harness {
    pub(super) transport: RecordedTransport,
    pub(super) state: watch::Receiver<DeviceSnapshot>,
    pub(super) commands: mpsc::Sender<SessionCommand>,
    start: Instant,
    task: JoinHandle<SessionEnd>,
}

pub(super) async fn start(text: &str, id: BoseModelId, disconnect_ms: Option<u64>) -> Harness {
    start_held(text, id, disconnect_ms, HOLD_MAX).await
}

pub(super) async fn start_held(
    text: &str,
    id: BoseModelId,
    disconnect_ms: Option<u64>,
    hold_max: Duration,
) -> Harness {
    let model = model(id);
    let device = PairedDevice {
        addr: ADDR,
        name: Some("Pocket Buds".to_owned()),
        modalias: None,
        uuids: vec![BOSE_UUID, SPP_UUID],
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
        .open(ADDR, LinkProfile::Rfcomm { service: SPP_UUID })
        .await
        .unwrap();
    // seeded as the manager seeds a Bose device before its first link
    let mut seed = DeviceSnapshot::not_connected(
        DeviceId::from_bytes(ID),
        Some("Pocket Buds".to_owned()),
        Some(model.name),
        Some(model.class),
    );
    bose_unreadable(&mut seed, model, &ReadError::NotConnected);
    let (state_tx, state) = watch::channel(seed);
    let (commands, rx) = mpsc::channel(COMMAND_CAPACITY);
    let task = tokio::spawn(run_held(link, model, clock, state_tx, rx, hold_max));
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

/// The init of the QCUE fixture `text`, applied up to its last reply.
pub(super) async fn qcue_init(text: &str) -> (Harness, DeviceSnapshot) {
    let mut h = start(text, BoseModelId::QcUltraEarbuds, None).await;
    let s = h
        .until("the voice prompts", |s| {
            s.bose
                .as_ref()
                .is_some_and(|b| b.voice_prompts.value().is_some())
        })
        .await;
    (h, s)
}

/// The init of the QC35 II fixture `text`, applied up to its last reply.
pub(super) async fn qc35_init(text: &str) -> (Harness, DeviceSnapshot) {
    let mut h = start(text, BoseModelId::Qc35Ii, None).await;
    let s = h
        .until("the auto power off", |s| {
            s.bose
                .as_ref()
                .is_some_and(|b| b.auto_power_off.value().is_some())
        })
        .await;
    (h, s)
}

#[test]
fn bose_streams_parse_and_render_canonically() {
    for (text, model) in [
        (QCUE, "QuietComfort Ultra Earbuds"),
        (QC35II, "QuietComfort 35 II"),
        (QCH2, "QuietComfort Headphones (2nd Gen)"),
    ] {
        let fixture = parse(text).unwrap();
        assert_eq!(render(&fixture), text);
        assert_eq!(fixture.header_value("provenance"), Some("derived-upstream"));
        assert_eq!(fixture.header_value("model"), Some(model));
        assert_eq!(fixture.header_value("address"), Some("02:00:00:00:00:01"));
    }
}

/// The function ids of the frames we send in `text`.
fn out_functions(text: &str) -> Vec<u16> {
    parse(text)
        .unwrap()
        .lines
        .iter()
        .filter(|l| l.dir == Dir::Out)
        .map(|l| u16::from_be_bytes([l.bytes[0], l.bytes[1]]))
        .collect()
}

// derived-upstream: boseBudsSocket.js _getConfiguration :370-431 asks for the serial (0007), the
// audio-mode lists (1F01..), buttons (0109), routing and pairing mode (0404, 040C, 0408), c7d169b;
// our deviation (plan call 5) is that the init never does, but for the buttons, which are asked since 2026-12-28.
#[test]
fn init_never_asks_serial_or_lists() {
    for text in [QCUE, QC35II, QCH2] {
        for function in out_functions(text) {
            assert!(
                ![
                    0x0007, 0x0102, 0x0404, 0x040C, 0x0408, 0x1F01, 0x1F02, 0x1F05, 0x1F08
                ]
                .contains(&function),
                "{function:04x}"
            );
        }
    }
}

#[test]
fn reply_times_follow_the_fixture_rule() {
    // request n at 21 n, reply at 21 n + 20; the last of these in the QCUE fixture is step 14, 21 * 14 + 20 = 314. The eight
    // questions of 2026-12-28 follow, 1 ms each: 314 + 1 + 8 = 323.
    // (step 3, the charging request, is no longer sent; the others kept their times)
    let fixture = parse(QCUE).unwrap();
    let last = fixture
        .lines
        .iter()
        .rev()
        .find(|l| l.dir == Dir::In)
        .unwrap();
    assert_eq!(last.at_ms, 323);
}

/// A session that has not been started: the QCUE seed (nothing read yet) and a link over the QCUE
/// fixture. For tests that call its methods directly.
pub(super) async fn bare_session(hold_max: Duration) -> super::Session {
    let id = BoseModelId::QcUltraEarbuds;
    let model = model(id);
    let device = PairedDevice {
        addr: ADDR,
        name: Some("Pocket Buds".to_owned()),
        modalias: None,
        uuids: vec![BOSE_UUID, SPP_UUID],
        connected: true,
        identity_known: true,
    };
    let transport = RecordedTransport::new(device, parse(QCUE).unwrap());
    let start = Instant::now();
    let clock = Clock::from_source(Arc::new(move || {
        Timestamp::from_millis(i64::try_from(start.elapsed().as_millis()).unwrap())
    }));
    let link = transport
        .open(ADDR, LinkProfile::Rfcomm { service: SPP_UUID })
        .await
        .unwrap();
    let mut seed = DeviceSnapshot::not_connected(
        DeviceId::from_bytes(ID),
        Some("Pocket Buds".to_owned()),
        Some(model.name),
        Some(model.class),
    );
    bose_unreadable(&mut seed, model, &ReadError::NotConnected);
    let (state_tx, _state) = watch::channel(seed);
    let (_commands, rx) = mpsc::channel(COMMAND_CAPACITY);
    super::Session::new(link, model, clock, state_tx, rx, hold_max)
}
