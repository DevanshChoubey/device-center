//! Xiaomi and Redmi session tests, replayed in lockstep over [`RecordedTransport`].
//!
//! The fixtures are init exchanges laid out per the upstream parsers: the frames were computed by
//! hand from the framing algorithm with a scratch encoder that is not committed (first proven
//! against the reference frames of `dc-protocol`), and the values, the firmware and both
//! challenges are synthetic inputs. Times are milliseconds since the link opened; the test clock
//! follows tokio's paused clock from the same instant, so fixture times are reading times.
//!
//! Lockstep replay makes every write part of the expectation: an extra, missing or re-sent frame
//! is a mismatch and closes the link.

use std::sync::Arc;
use std::time::Duration;

use dc_core::{
    Battery, Clock, DeviceClass, DeviceId, Freshness, Part, PartReading, Percent, ReadError,
    Reading, Timestamp, WriteState,
};
use dc_protocol::model::XIAOMI_UUID;
use dc_transport::{
    BtAddr, Dir, LinkProfile, PairedDevice, RecordedTransport, Transport, parse, render,
};
use tokio::sync::{mpsc, watch};
use tokio::task::JoinHandle;
use tokio::time::{Instant, sleep_until, timeout};

use super::run_xiaomi;
use crate::DeviceSnapshot;
use crate::session::sony_v1::SessionEnd;
use crate::session::{COMMAND_CAPACITY, SessionCommand};
use crate::xiaomi_snapshot::xiaomi_unreadable;

mod reads;
mod writes;

pub(super) const SIX_PRO: &str =
    include_str!("../../../../tests/fixtures/redmi_buds_6_pro_init_derived.txt");
pub(super) const THREE_PRO: &str =
    include_str!("../../../../tests/fixtures/redmi_buds_3_pro_init_derived.txt");
pub(super) const BUDS_3: &str =
    include_str!("../../../../tests/fixtures/xiaomi_buds_3_init_derived.txt");

const ADDR: BtAddr = BtAddr([2, 0, 0, 0, 0, 1]);
const ID: [u8; 16] = [0xcd; 16];

/// Our challenge in the fixtures: `00 01 .. 0f`.
pub(super) fn challenge() -> [u8; 16] {
    let mut c = [0u8; 16];
    for (i, b) in c.iter_mut().enumerate() {
        *b = u8::try_from(i).unwrap();
    }
    c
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

pub(super) fn battery(percent: u8, charging: bool) -> Battery {
    Battery {
        percent: Percent::new(percent).unwrap(),
        charging: Some(charging),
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

/// [`start`] with the seed snapshot changed first, as a link after an earlier one finds it.
pub(super) async fn start_seeded(
    text: &str,
    disconnect_ms: Option<u64>,
    seeded: impl FnOnce(&mut DeviceSnapshot),
) -> Harness {
    let device = PairedDevice {
        addr: ADDR,
        name: Some("Studio Buds".to_owned()),
        modalias: None,
        uuids: vec![XIAOMI_UUID],
        connected: true,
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
                service: XIAOMI_UUID,
            },
        )
        .await
        .unwrap();
    // seeded as the manager seeds a Xiaomi device before its first link: the model is not known
    let mut seed = DeviceSnapshot::not_connected(
        DeviceId::from_bytes(ID),
        Some("Studio Buds".to_owned()),
        None,
        Some(DeviceClass::Earbuds),
    );
    xiaomi_unreadable(&mut seed, None, &ReadError::NotConnected);
    seeded(&mut seed);
    let (state_tx, state) = watch::channel(seed);
    let (commands, rx) = mpsc::channel(COMMAND_CAPACITY);
    let task = tokio::spawn(run_xiaomi(link, clock, state_tx, rx, challenge()));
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

    /// Waits until the last reply of the six-Pro init (the custom EQ curve) is applied.
    pub(super) async fn init_done(&mut self) -> DeviceSnapshot {
        self.until("the custom EQ", |s| {
            s.xiaomi
                .as_ref()
                .is_some_and(|x| x.custom_eq.value().is_some())
        })
        .await
    }

    pub(super) async fn at(&self, t: u64) {
        sleep_until(self.start.checked_add(Duration::from_millis(t)).unwrap()).await;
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

/// The lines of a fixture text after its header.
pub(super) fn body(text: &str) -> Vec<String> {
    text.lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
        .map(str::to_owned)
        .collect()
}

/// A fixture text from `lines` under the provenance header all of ours carry.
pub(super) fn fixture_of(lines: &[String]) -> String {
    format!("# provenance: derived-upstream\n{}\n", lines.join("\n"))
}

#[test]
fn fixtures_render_canonically() {
    for (text, model) in [
        (SIX_PRO, "Redmi Buds 6 Pro"),
        (THREE_PRO, "Redmi Buds 3 Pro"),
        (BUDS_3, "Buds 3"),
    ] {
        let fixture = parse(text).unwrap();
        assert_eq!(render(&fixture), text);
        assert_eq!(fixture.header_value("provenance"), Some("derived-upstream"));
        assert_eq!(fixture.header_value("brand"), Some("xiaomi"));
        assert_eq!(fixture.header_value("model"), Some(model));
        assert_eq!(fixture.header_value("address"), Some("02:00:00:00:00:01"));
    }
}

// derived-upstream: redmiBudsSocket.js _handleAuthentication :236-282 and _nextSeq :51-55,
// c7d169b: our challenge goes out at seq 0 and our challenge is `00..0f` (the first `out` line);
// the lines we write are the handshake and the init requests, never a serial request (config 27)
// and never a ring request (config 09).
#[test]
fn fixtures_ask_for_no_serial_and_no_ring() {
    for text in [SIX_PRO, THREE_PRO, BUDS_3] {
        let fixture = parse(text).unwrap();
        let outs: Vec<&dc_transport::FixtureLine> =
            fixture.lines.iter().filter(|l| l.dir == Dir::Out).collect();
        let first = outs.first().unwrap();
        assert_eq!(
            first.bytes.get(..7),
            Some(&[0xfe, 0xdc, 0xba, 0xc4, 0x50, 0x00, 0x12][..])
        );
        for line in outs {
            // a GET (c4 f3 ... 00 <type>): the type is neither 27 nor 09
            if line.bytes.get(4) == Some(&0xf3) {
                let ty = line.bytes.get(line.bytes.len().saturating_sub(2)).copied();
                assert!(ty != Some(0x27) && ty != Some(0x09), "{line:?}");
            }
        }
    }
}
