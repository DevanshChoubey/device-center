//! Raw frames for debugging and recording (`dc --trace-frames`, `dc record`).
//!
//! When [`ManagerConfig::frames`](crate::ManagerConfig::frames) holds a [`FrameSink`], every chunk
//! of every control-channel link, in both directions, is passed to it as a [`FrameRecord`]. The
//! sink sees the device only by its [`DeviceId`]; the address never leaves `dc-api` (rule D7).
//! Raw frames can carry personal data (a device name, for example), so nothing logs them unless
//! the user asked for it (rule D8).
//!
//! [`recording_header`] and [`recording_line`] write the fixture text format that
//! `dc --replay` reads, with the address and name replaced by fixture values.

use std::collections::BTreeMap;
use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use dc_core::DeviceId;
use dc_transport::{
    BoxFuture, BtAddr, Dir, Fixture, FixtureLine, Link, LinkProfile, PairedDevice, Transport,
    TransportError, TransportEvent, render,
};
use tokio::sync::mpsc;
use tokio::time::Instant;

use crate::device_id::device_id;

/// The address a recording uses instead of the device's (rule E8: locally administered range).
pub const RECORDING_ADDRESS: &str = "02:00:00:00:00:01";
/// The name a recording uses instead of the device's.
pub const RECORDING_NAME: &str = "Studio Cans";
/// The value of the header lines the person recording fills in.
pub const FILL_IN: &str = "(fill in)";

/// Which way a chunk travelled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameDirection {
    /// From the device to this computer.
    FromDevice,
    /// From this computer to the device.
    ToDevice,
}

/// One chunk on a control-channel link.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameRecord {
    /// The device the link belongs to.
    pub device: DeviceId,
    /// Which link to the device this is, counting from 1 for the first one opened by this
    /// manager.
    pub link: u32,
    /// Milliseconds since this link opened.
    pub at_ms: u64,
    /// Which way it travelled.
    pub direction: FrameDirection,
    /// The bytes, as sent or received.
    pub bytes: Vec<u8>,
}

/// Receives every [`FrameRecord`]. It is called on the device API's worker threads and must
/// return quickly (hand the record to another thread rather than write a file in it).
#[derive(Clone)]
pub struct FrameSink(Arc<dyn Fn(&FrameRecord) + Send + Sync>);

impl FrameSink {
    /// A sink that calls `f` with every record.
    pub fn new(f: impl Fn(&FrameRecord) + Send + Sync + 'static) -> Self {
        Self(Arc::new(f))
    }

    fn send(&self, record: &FrameRecord) {
        (self.0)(record);
    }
}

impl fmt::Debug for FrameSink {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("FrameSink")
    }
}

/// Two sinks are equal when they are the same sink (clones of one [`FrameSink::new`]).
impl PartialEq for FrameSink {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for FrameSink {}

/// The header of a recording of a device of `model` (its model table name, if recognised). The
/// address and name are [`RECORDING_ADDRESS`] and [`RECORDING_NAME`]; `firmware`, `os` and
/// `date` say [`FILL_IN`] for the person recording to complete.
pub fn recording_header(model: Option<&str>) -> String {
    let mut header = vec![("provenance".to_owned(), "observed".to_owned())];
    if let Some(model) = model {
        header.push(("model".to_owned(), model.to_owned()));
    }
    header.extend([
        ("address".to_owned(), RECORDING_ADDRESS.to_owned()),
        ("name".to_owned(), RECORDING_NAME.to_owned()),
        ("firmware".to_owned(), FILL_IN.to_owned()),
        ("os".to_owned(), FILL_IN.to_owned()),
        ("date".to_owned(), FILL_IN.to_owned()),
        (
            "note".to_owned(),
            "recorded with dc record; address and name replaced; check every line for personal \
             data before committing"
                .to_owned(),
        ),
    ]);
    render(&Fixture {
        header,
        lines: Vec::new(),
    })
}

/// One fixture line (`<ms> in|out <hex bytes>`, with a newline) for `record`.
pub fn recording_line(record: &FrameRecord) -> String {
    let dir = match record.direction {
        FrameDirection::FromDevice => Dir::In,
        FrameDirection::ToDevice => Dir::Out,
    };
    render(&Fixture {
        header: Vec::new(),
        lines: vec![FixtureLine {
            at_ms: record.at_ms,
            dir,
            bytes: record.bytes.clone(),
        }],
    })
}

/// Capacity of each direction of a tapped link (as the links it wraps, rule D2).
const TAP_CAPACITY: usize = 16;

/// A transport whose links pass every chunk to a [`FrameSink`] on the way through.
pub(crate) struct Tap {
    inner: Arc<dyn Transport>,
    sink: FrameSink,
    id_key: [u8; 32],
    links: Mutex<BTreeMap<DeviceId, u32>>,
}

impl Tap {
    pub(crate) fn new(inner: Arc<dyn Transport>, sink: FrameSink, id_key: [u8; 32]) -> Self {
        Self {
            inner,
            sink,
            id_key,
            links: Mutex::new(BTreeMap::new()),
        }
    }

    fn next_link(&self, device: DeviceId) -> u32 {
        let mut links = self.links.lock().unwrap_or_else(PoisonError::into_inner);
        let n = links.entry(device).or_insert(0);
        *n = n.saturating_add(1);
        *n
    }
}

impl Transport for Tap {
    fn paired_devices(&self) -> BoxFuture<'_, Result<Vec<PairedDevice>, TransportError>> {
        self.inner.paired_devices()
    }

    fn open(
        &self,
        addr: BtAddr,
        profile: LinkProfile,
    ) -> BoxFuture<'_, Result<Link, TransportError>> {
        Box::pin(async move {
            let inner = self.inner.open(addr, profile).await?;
            let device = device_id(&self.id_key, addr);
            let link = self.next_link(device);
            let tap = LinkTap {
                sink: self.sink.clone(),
                device,
                link,
                opened: Instant::now(),
            };
            Ok(tap.wrap(inner))
        })
    }

    fn events(&self) -> mpsc::Receiver<TransportEvent> {
        self.inner.events()
    }
}

#[derive(Clone)]
struct LinkTap {
    sink: FrameSink,
    device: DeviceId,
    link: u32,
    opened: Instant,
}

impl LinkTap {
    fn record(&self, direction: FrameDirection, bytes: &[u8]) {
        let at_ms = u64::try_from(self.opened.elapsed().as_millis()).unwrap_or(u64::MAX);
        self.sink.send(&FrameRecord {
            device: self.device,
            link: self.link,
            at_ms,
            direction,
            bytes: bytes.to_vec(),
        });
    }

    /// Two forwarding tasks. Either side closing closes the other, so the link still closes as
    /// soon as the session drops it (rule D4) or the device drops it.
    fn wrap(self, inner: Link) -> Link {
        let Link {
            rx: mut inner_rx,
            tx: inner_tx,
        } = inner;
        let (in_tx, in_rx) = mpsc::channel::<Vec<u8>>(TAP_CAPACITY);
        let (out_tx, mut out_rx) = mpsc::channel::<Vec<u8>>(TAP_CAPACITY);
        let incoming = self.clone();
        tokio::spawn(async move {
            loop {
                tokio::select! {
                    biased;
                    () = in_tx.closed() => break,
                    chunk = inner_rx.recv() => {
                        let Some(bytes) = chunk else { break };
                        incoming.record(FrameDirection::FromDevice, &bytes);
                        if in_tx.send(bytes).await.is_err() {
                            break;
                        }
                    }
                }
            }
        });
        tokio::spawn(async move {
            while let Some(bytes) = out_rx.recv().await {
                self.record(FrameDirection::ToDevice, &bytes);
                if inner_tx.send(bytes).await.is_err() {
                    break;
                }
            }
        });
        Link {
            rx: in_rx,
            tx: out_tx,
        }
    }
}
