//! Fast Pair session tests, replayed in lockstep over [`RecordedTransport`].
//!
//! The fixture lines are frames laid out per the upstream parsers (`gfpsSocket.js`
//! `_parseData`), with levels, text and IDs of our own, plus our one request. Times are
//! milliseconds since the link opened; the test clock follows tokio's paused clock from the same
//! instant, so fixture times are reading times.
//!
//! Lockstep replay makes every write part of the expectation: an extra, missing or re-sent
//! frame is a mismatch and closes the link.

use std::sync::Arc;
use std::time::Duration;

use dc_core::{
    Battery, Clock, DeviceId, Freshness, Part, PartReading, Percent, ReadError, Reading, Timestamp,
    WriteState,
};
use dc_protocol::gfps::frame::Frame;
use dc_protocol::model::GFPS_UUID;
use dc_transport::{BtAddr, Dir, LinkProfile, PairedDevice, RecordedTransport, Transport, parse};
use tokio::sync::{mpsc, oneshot, watch};
use tokio::task::JoinHandle;
use tokio::time::{Instant, sleep_until, timeout};

use super::run_gfps;
use crate::gfps_snapshot::gfps_snapshot;
use crate::session::sony_v1::SessionEnd;
use crate::session::{COMMAND_CAPACITY, SessionCommand};
use crate::{AncState, ApiError, DeviceSnapshot, Setting, WriteOutcome};

mod confirm;
mod no_level;
mod gate;
mod ordering;
mod reads;
mod writes;

pub(super) const BUDS: &str = include_str!("../../../../tests/fixtures/gfps_buds_init_derived.txt");
pub(super) const HEADPHONES: &str =
    include_str!("../../../../tests/fixtures/gfps_headphones_init_derived.txt");

const ADDR: BtAddr = BtAddr([2, 0, 0, 0, 0, 1]);
const ID: [u8; 16] = [0xcd; 16];

// derived-upstream: gfpsSocket.js:_initialize :161-165 (the 08 11 GET, empty payload), c7d169b
pub(super) const OUT_GET: &str = "08 11 00 00";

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

/// The bytes of a frame the device sends. The session's own encoder refuses those: they are not
/// messages this app sends.
pub(super) fn raw(frame: &Frame) -> Vec<u8> {
    let len = u16::try_from(frame.payload.len()).unwrap().to_be_bytes();
    let mut bytes = vec![frame.group, frame.code, len[0], len[1]];
    bytes.extend_from_slice(&frame.payload);
    bytes
}

/// A fixture frame line body: the `group`, `code` and `payload` as a message frame.
pub(super) fn frame_hex(group: u8, code: u8, payload: &[u8]) -> String {
    let frame = Frame {
        group,
        code,
        payload: payload.to_vec(),
    };
    hex_of(&raw(&frame))
}

pub(super) struct Harness {
    pub(super) transport: RecordedTransport,
    pub(super) state: watch::Receiver<DeviceSnapshot>,
    pub(super) commands: mpsc::Sender<SessionCommand>,
    start: Instant,
    task: JoinHandle<SessionEnd>,
}

pub(super) async fn start(text: &str, disconnect_ms: Option<u64>) -> Harness {
    let device = PairedDevice {
        addr: ADDR,
        name: Some("Trail Buds".to_owned()),
        modalias: None,
        uuids: vec![GFPS_UUID],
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
        .open(ADDR, LinkProfile::Rfcomm { service: GFPS_UUID })
        .await
        .unwrap();
    // seeded as the manager seeds a Fast Pair device before its first link
    let seed = gfps_snapshot(DeviceId::from_bytes(ID), Some("Trail Buds".to_owned()));
    let (state_tx, state) = watch::channel(seed);
    let (commands, rx) = mpsc::channel(COMMAND_CAPACITY);
    let task = tokio::spawn(run_gfps(link, clock, state_tx, rx));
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

    /// Waits until the noise control state of the init exchange is applied.
    pub(super) async fn init_done(&mut self) -> DeviceSnapshot {
        self.until("the noise control state", |s| {
            s.gfps
                .as_ref()
                .is_some_and(|g| g.noise_control.value().is_some())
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

    pub(super) async fn close(&self) {
        self.commands.send(SessionCommand::Close).await.unwrap();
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
fn fixtures_are_the_task_frames() {
    // derived-upstream: gfpsSocket.js:_parseData :84-150 (frame layout), c7d169b
    for (text, address) in [
        (BUDS, "02:00:00:00:00:01"),
        (HEADPHONES, "02:00:00:00:00:02"),
    ] {
        let fixture = parse(text).unwrap();
        assert_eq!(fixture.header_value("provenance"), Some("derived-upstream"));
        assert_eq!(fixture.header_value("protocol"), Some("gfps"));
        assert_eq!(fixture.header_value("address"), Some(address));
        // the only thing we ever send is the one GET
        let outs: Vec<_> = fixture
            .lines
            .iter()
            .filter(|l| l.dir == Dir::Out)
            .map(|l| hex_of(&l.bytes))
            .collect();
        assert_eq!(outs, [OUT_GET]);
    }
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

pub(super) fn confirmed(state: AncState, freshness: Freshness) -> Reading<WriteState<AncState>> {
    Reading::Value {
        value: WriteState::Confirmed(state),
        freshness,
    }
}

pub(super) fn value<T>(value: T, freshness: Freshness) -> Reading<T> {
    Reading::Value { value, freshness }
}

pub(super) fn error<T>(error: ReadError) -> Reading<T> {
    Reading::Error(error)
}
