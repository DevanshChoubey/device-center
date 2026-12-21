//! Galaxy Buds Pro session tests, replayed in lockstep over [`RecordedTransport`].
//!
//! The fixture lines are frames laid out per the upstream parsers (a Buds Pro extended status, a
//! battery and wear push, a firmware push, a noise-control push), whose CRCs were computed by an
//! independent script, plus our two requests. Times are milliseconds since the
//! link opened; the test clock follows tokio's paused clock from the same instant, so fixture
//! times are reading times.
//!
//! Lockstep replay makes every write part of the expectation: an extra, missing or re-sent frame
//! is a mismatch and closes the link.

use std::sync::Arc;
use std::time::Duration;

use dc_core::{
    Battery, Clock, DeviceId, Freshness, Part, PartReading, Percent, ReadError, Reading, Timestamp,
    WriteState,
};
use dc_protocol::galaxy::frame::{Frame, Framing, encode};
use dc_protocol::galaxy::models::{GALAXY_MODELS, GalaxyModel, GalaxyModelId};
use dc_protocol::model::{GALAXY_MEP_UUID, SPP_UUID};
use dc_transport::{
    BtAddr, Dir, LinkProfile, PairedDevice, RecordedTransport, Transport, parse, render,
};
use tokio::sync::{mpsc, oneshot, watch};
use tokio::task::JoinHandle;
use tokio::time::{Instant, sleep_until, timeout};

use super::run_galaxy;
use crate::galaxy_snapshot::galaxy_unreadable;
use crate::session::sony_v1::SessionEnd;
use crate::session::{COMMAND_CAPACITY, SessionCommand};
use crate::{ApiError, DeviceSnapshot, GalaxySetting, Setting, WriteOutcome};

mod acks;
mod case_battery;
mod find;
mod layouts;
mod reads;
mod silence;
mod writes;

pub(super) const INIT: &str = include_str!("../../../../tests/fixtures/buds_pro_init_derived.txt");

const ADDR: BtAddr = BtAddr([2, 0, 0, 0, 0, 1]);
const ID: [u8; 16] = [0xcd; 16];

// derived-upstream: galaxyBudsSocket.js:_parseExtendedStatusUpdate :526-690 (Pro branch) and
// _encode, c7d169b, computed by hand from the algorithm (independent script); values fictional.
// The extended status of the init fixture: revision 9, L72 R65, case 40.
const PRO_STATUS: &str = "fd 28 00 61 09 00 48 41 01 00 12 28 00 03 00 21 02 00 00 00 00 00 00 00 \
        00 56 00 02 01 00 01 01 00 10 00 01 00 01 32 02 00 47 30 dd";
// derived-upstream: galaxyBudsSocket.js:_encode, :140 postConnectInitialization (0x61, empty
// payload), c7d169b; CRC computed by an independent script.
pub(super) const OUT_STATUS: &str = "fd 03 00 61 87 7c dd";
// derived-upstream: galaxyBudsSocket.js:_sendManagerInfo :692-696 ([01 01 22]), c7d169b.
pub(super) const OUT_MANAGER_INFO: &str = "fd 06 00 88 01 01 22 da 58 dd";
// derived-doc: GalaxyBudsClient `DEBUG_GET_ALL_DATA = 38` (0x26, empty payload), commit
// 591e7243a676065677c948d85ba343ebeaeeb2a6, framed as `galaxyBudsSocket.js:_encode`; CRC computed
// by an independent script. Sent once, right after the manager info.
pub(super) const OUT_ALL_DATA: &str = "fd 03 00 26 a4 44 dd";

/// `fixture` with our 0x26 request after its manager info, at the same time. For replaying a
/// capture made before we sent 0x26: the added line is ours (derived), the rest is unchanged.
pub(super) fn with_all_data(fixture: &str) -> String {
    let mut out = String::new();
    for line in fixture.lines() {
        out.push_str(line);
        out.push('\n');
        let mut words = line.splitn(3, ' ');
        if let (Some(at), Some("out"), Some(OUT_MANAGER_INFO)) =
            (words.next(), words.next(), words.next())
        {
            out.push_str(at);
            out.push_str(" out ");
            out.push_str(OUT_ALL_DATA);
            out.push('\n');
        }
    }
    out
}

pub(super) fn pro() -> &'static GalaxyModel {
    GALAXY_MODELS
        .iter()
        .find(|m| m.id == GalaxyModelId::BudsPro)
        .unwrap()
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

pub(super) fn hex_of(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// A fixture frame line body: the standard-framed `id` and `payload`.
pub(super) fn frame_hex(id: u8, payload: &[u8]) -> String {
    let frame = Frame {
        id,
        payload: payload.to_vec(),
    };
    hex_of(&encode(Framing::Standard, &frame).unwrap())
}

/// The payload of [`PRO_STATUS`], to cut and change in tests.
pub(super) fn status_payload() -> Vec<u8> {
    let bytes: Vec<u8> = PRO_STATUS
        .split_whitespace()
        .map(|b| u8::from_str_radix(b, 16).unwrap())
        .collect();
    // SOM, two header bytes, the id, then the payload up to the two CRC bytes and EOM
    bytes
        .get(4..bytes.len().saturating_sub(3))
        .unwrap()
        .to_vec()
}

/// A fixture of the init exchange whose extended status carries `payload`.
pub(super) fn init_with(payload: &[u8], tail: &str) -> String {
    format!(
        "# provenance: derived-upstream\n0 out {OUT_STATUS}\n40 in {}\n41 out {OUT_MANAGER_INFO}\n41 out {OUT_ALL_DATA}\n{tail}",
        frame_hex(0x61, payload)
    )
}

pub(super) struct Harness {
    pub(super) transport: RecordedTransport,
    pub(super) state: watch::Receiver<DeviceSnapshot>,
    pub(super) commands: mpsc::Sender<SessionCommand>,
    start: Instant,
    task: JoinHandle<SessionEnd>,
}

pub(super) async fn start(text: &str, disconnect_ms: Option<u64>) -> Harness {
    start_model(text, pro(), disconnect_ms).await
}

pub(super) async fn start_model(
    text: &str,
    model: &'static GalaxyModel,
    disconnect_ms: Option<u64>,
) -> Harness {
    start_from(text, model, disconnect_ms, None).await
}

/// A later link of the same device: the session starts on the snapshot an earlier link left.
/// Boxed: a snapshot is large, and the future holds one.
pub(super) fn start_after(
    earlier: DeviceSnapshot,
    text: &str,
) -> std::pin::Pin<Box<dyn Future<Output = Harness> + '_>> {
    Box::pin(start_from(text, pro(), None, Some(earlier)))
}

async fn start_from(
    text: &str,
    model: &'static GalaxyModel,
    disconnect_ms: Option<u64>,
    earlier: Option<DeviceSnapshot>,
) -> Harness {
    let device = PairedDevice {
        addr: ADDR,
        name: Some("Pocket Buds".to_owned()),
        modalias: None,
        uuids: vec![GALAXY_MEP_UUID, SPP_UUID],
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
    // seeded as the manager seeds a Galaxy device before its first link
    let seed = earlier.unwrap_or_else(|| {
        let mut seed = DeviceSnapshot::not_connected(
            DeviceId::from_bytes(ID),
            Some("Pocket Buds".to_owned()),
            Some(model.name),
            Some(dc_core::DeviceClass::Earbuds),
        );
        galaxy_unreadable(&mut seed, model, &ReadError::NotConnected);
        seed
    });
    let (state_tx, state) = watch::channel(seed);
    let (commands, rx) = mpsc::channel(COMMAND_CAPACITY);
    let task = tokio::spawn(run_galaxy(link, model, clock, state_tx, rx));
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

    /// Waits until the extended status of the init exchange is applied.
    pub(super) async fn init_done(&mut self) -> DeviceSnapshot {
        self.until("the extended status", |s| {
            s.galaxy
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
fn fixture_renders_canonically() {
    let fixture = parse(INIT).unwrap();
    assert_eq!(render(&fixture), INIT);
    assert_eq!(fixture.header_value("provenance"), Some("derived-upstream"));
    assert_eq!(fixture.header_value("model"), Some("Galaxy Buds Pro"));
}

#[test]
fn fixture_frames_are_the_task_frames() {
    // The fixture's `in` line 40 is the Task 3 extended-status frame, byte for byte.
    let fixture = parse(INIT).unwrap();
    let ins: Vec<_> = fixture
        .lines
        .iter()
        .filter(|l| l.dir == Dir::In)
        .map(|l| hex_of(&l.bytes))
        .collect();
    assert_eq!(ins[0], PRO_STATUS);
    // and its `out` lines are exactly our two init requests: never a 0x29
    let outs: Vec<_> = fixture
        .lines
        .iter()
        .filter(|l| l.dir == Dir::Out)
        .map(|l| hex_of(&l.bytes))
        .collect();
    assert_eq!(outs, [OUT_STATUS, OUT_MANAGER_INFO, OUT_ALL_DATA]);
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

pub(super) fn confirmed<T>(value: T, freshness: Freshness) -> Reading<WriteState<T>> {
    Reading::Value {
        value: WriteState::Confirmed(value),
        freshness,
    }
}
