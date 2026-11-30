//! Raw frames for debugging and recording (`dc --trace-frames`, `dc record`).
//!
//! When [`ManagerConfig::frames`](crate::ManagerConfig::frames) holds a [`FrameSink`], every chunk
//! of every control-channel link, in both directions, is passed to it as a [`FrameRecord`]. The
//! sink sees the device only by its [`DeviceId`]; the address never leaves `dc-api` (rule D7).
//! Raw frames can carry personal data (a device name, for example), so nothing logs them unless
//! the user asked for it (rule D8).
//!
//! [`recording_header`] and [`recording_line`] write the fixture text format that
//! `dc --replay` reads, with the header's address and name replaced by fixture values. A sink
//! made with [`FrameSink::masked`] gets the chunks with Bluetooth addresses and device names
//! masked inside Sony frames (`dc_protocol::sony::scrub`), and serial numbers, addresses and unknown
//! payloads inside Galaxy frames (`dc_protocol::galaxy::scrub`); what could not be masked is counted
//! in [`FrameRecord::unmasked`], and [`with_unmasked_warning`] says so in the file.

use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use dc_core::DeviceId;
use dc_protocol::galaxy::frame::Framing;
use dc_protocol::galaxy::models::{GalaxyMatch, match_galaxy};
use dc_protocol::galaxy::scrub::GalaxyScrubber;
use dc_protocol::model::{DeviceFacts, SONY_V1_UUID, SONY_V2_UUID};
use dc_protocol::sony::scrub::{ScrubRules, Scrubbed, Scrubber};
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
    /// The bytes, as sent or received (masked, for a [`FrameSink::masked`] sink).
    pub bytes: Vec<u8>,
    /// Addresses and names masked in these bytes (always 0 for an unmasked sink).
    pub masked: u32,
    /// Addresses and names found in these bytes where they could not be masked, left as they
    /// are (always 0 for an unmasked sink).
    pub unmasked: u32,
}

/// Receives every [`FrameRecord`]. It is called on the device API's worker threads and must
/// return quickly (hand the record to another thread rather than write a file in it).
#[derive(Clone)]
pub struct FrameSink {
    f: Arc<dyn Fn(&FrameRecord) + Send + Sync>,
    masked: bool,
}

impl FrameSink {
    /// A sink that calls `f` with every chunk as it is (for tracing).
    pub fn new(f: impl Fn(&FrameRecord) + Send + Sync + 'static) -> Self {
        Self {
            f: Arc::new(f),
            masked: false,
        }
    }

    /// A sink that calls `f` with every chunk masked (for recordings): inside Sony frames and
    /// Galaxy Buds frames, the device's address, every ASCII Bluetooth address, the hosts of a
    /// paired-host list and the names of paired devices are masked in place and the frame
    /// encoded again (Galaxy frames also blank serial numbers and unknown payloads). A frame is
    /// held back until it is complete, so chunks that split a frame arrive joined.
    pub fn masked(f: impl Fn(&FrameRecord) + Send + Sync + 'static) -> Self {
        Self {
            f: Arc::new(f),
            masked: true,
        }
    }

    fn send(&self, record: &FrameRecord) {
        (self.f)(record);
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
        Arc::ptr_eq(&self.f, &other.f)
    }
}

impl Eq for FrameSink {}

/// Where the frames of a recording came from, which decides its provenance (rule A6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordedFrom {
    /// A device over the system's Bluetooth stack: `provenance: observed`.
    Device,
    /// A replayed fixture (`dc --replay`): the exchange is our own session's output played
    /// against a fixture, not a capture from a device, so it is `provenance: pending`, with a
    /// `recorded-from` line saying why.
    Replay,
}

/// The header of a recording of a device of `model` (its model table name, if recognised),
/// recorded `from` a device or a replay. The address and name are [`RECORDING_ADDRESS`] and
/// [`RECORDING_NAME`]; `firmware`, `os` and `date` say [`FILL_IN`] for the person recording to
/// complete.
pub fn recording_header(model: Option<&str>, from: RecordedFrom) -> String {
    let mut header = match from {
        RecordedFrom::Device => vec![("provenance".to_owned(), "observed".to_owned())],
        RecordedFrom::Replay => vec![
            ("provenance".to_owned(), "pending".to_owned()),
            (
                "recorded-from".to_owned(),
                "replay (dc --replay): our own session played against a fixture, not captured \
                 from a device; give it real provenance before using it as an expected value"
                    .to_owned(),
            ),
        ],
    };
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
            "recorded with dc record; header address and name replaced; Bluetooth addresses and \
             paired-device names found inside decoded Sony and Galaxy frames masked in place \
             (02:00:00:00:00:NN, *); other personal data is not masked: check every line before \
             committing"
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

/// `recording` (a fixture text) with a `# warning:` header line saying that `unmasked`
/// addresses or names could not be masked, placed after the existing header lines (header lines
/// must come before data). `unmasked` 0 returns the text unchanged.
pub fn with_unmasked_warning(recording: &str, unmasked: u32) -> String {
    if unmasked == 0 {
        return recording.to_owned();
    }
    let warning = format!(
        "# warning: {unmasked} Bluetooth address(es) or device name(s) found outside a decodable \
         frame could not be masked and are still in this file; find and replace them before \
         sharing\n"
    );
    let header_end = recording
        .split_inclusive('\n')
        .take_while(|l| l.starts_with('#'))
        .map(str::len)
        .fold(0usize, usize::saturating_add);
    let (header, data) = recording.split_at(header_end.min(recording.len()));
    format!("{header}{warning}{data}")
}

/// Capacity of each direction of a tapped link (as the links it wraps, rule D2).
const TAP_CAPACITY: usize = 16;

/// A transport whose links pass every chunk to a [`FrameSink`] on the way through.
pub(crate) struct Tap {
    inner: Arc<dyn Transport>,
    sink: FrameSink,
    id_key: [u8; 32],
    links: Mutex<BTreeMap<DeviceId, u32>>,
    /// Names of every paired device listed so far, for masking.
    names: Arc<Mutex<Vec<Vec<u8>>>>,
    /// The framing of every paired device that matches a Galaxy model, by address. The family
    /// decides the scrubber, not the UUID: Galaxy Buds connect on the generic SPP UUID.
    /// Devices no longer listed stay: a stale entry only picks the stricter scrubber.
    galaxy: Arc<Mutex<HashMap<BtAddr, Framing>>>,
}

impl Tap {
    pub(crate) fn new(inner: Arc<dyn Transport>, sink: FrameSink, id_key: [u8; 32]) -> Self {
        Self {
            inner,
            sink,
            id_key,
            links: Mutex::new(BTreeMap::new()),
            names: Arc::new(Mutex::new(Vec::new())),
            galaxy: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    /// The framing of the Galaxy model `addr` was matched to when it was last listed, if any.
    fn galaxy_framing(&self, addr: BtAddr) -> Option<Framing> {
        self.galaxy
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&addr)
            .copied()
    }

    /// Whether a link to `addr` would be recorded with the Galaxy scrubber.
    #[cfg(test)]
    pub(crate) fn chooses_galaxy(&self, addr: BtAddr) -> bool {
        self.galaxy_framing(addr).is_some()
    }

    fn next_link(&self, device: DeviceId) -> u32 {
        let mut links = self.links.lock().unwrap_or_else(PoisonError::into_inner);
        let n = links.entry(device).or_insert(0);
        *n = n.saturating_add(1);
        *n
    }
}

/// The Galaxy model a paired device matches, if any. The one place the facts of a device are
/// turned into the "is this a Galaxy device" decision: the device manager (which opens the
/// link) and the frame tap (which picks the recording scrubber) both call it, so a device is
/// never opened as Galaxy and recorded as anything else, or the reverse.
pub(crate) fn galaxy_of(device: &PairedDevice) -> Option<GalaxyMatch> {
    match_galaxy(&DeviceFacts {
        name: device.name.as_deref(),
        modalias: device.modalias.as_deref(),
        uuids: &device.uuids,
    })
}

impl Transport for Tap {
    fn paired_devices(&self) -> BoxFuture<'_, Result<Vec<PairedDevice>, TransportError>> {
        let names = Arc::clone(&self.names);
        let galaxy = Arc::clone(&self.galaxy);
        Box::pin(async move {
            let devices = self.inner.paired_devices().await?;
            let mut known = names.lock().unwrap_or_else(PoisonError::into_inner);
            for name in devices.iter().filter_map(|d| d.name.as_deref()) {
                let bytes = name.as_bytes().to_vec();
                if !known.contains(&bytes) {
                    known.push(bytes);
                }
            }
            drop(known);
            let mut matches = galaxy.lock().unwrap_or_else(PoisonError::into_inner);
            for device in &devices {
                // A matched address is never removed: the manager keeps a supervised device's
                // kind across listings, so it may still open a Galaxy link after a listing
                // stops matching; a stale entry only picks the stricter scrubber (I1).
                if let Some(m) = galaxy_of(device) {
                    matches.insert(device.addr, Framing::of(&m.model.caps));
                }
            }
            drop(matches);
            Ok(devices)
        })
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
            let scrub = self.sink.masked.then(|| {
                let rules = ScrubRules {
                    address: addr.0,
                    names: self
                        .names
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .clone(),
                };
                let galaxy = self.galaxy_framing(addr);
                let LinkProfile::Rfcomm { service } = profile;
                match galaxy {
                    Some(framing) => TapScrubber::Galaxy(GalaxyScrubber::new(rules, framing)),
                    None if service == SONY_V1_UUID || service == SONY_V2_UUID => {
                        TapScrubber::Sony(Scrubber::new(rules))
                    }
                    None => TapScrubber::Sony(Scrubber::unframed(rules)),
                }
            });
            let tap = LinkTap {
                sink: self.sink.clone(),
                device,
                link,
                opened: Instant::now(),
                scrub,
            };
            Ok(tap.wrap(inner))
        })
    }

    fn events(&self) -> mpsc::Receiver<TransportEvent> {
        self.inner.events()
    }
}

/// The scrubber of one direction of one link, by protocol family.
#[derive(Clone)]
enum TapScrubber {
    /// Sony frames, or (unframed) a stream of unknown framing.
    Sony(Scrubber),
    /// Galaxy Buds frames.
    Galaxy(GalaxyScrubber),
}

impl TapScrubber {
    fn push(&mut self, bytes: &[u8]) -> Scrubbed {
        match self {
            TapScrubber::Sony(s) => s.push(bytes),
            TapScrubber::Galaxy(s) => s.push(bytes),
        }
    }

    fn finish(&mut self) -> Scrubbed {
        match self {
            TapScrubber::Sony(s) => s.finish(),
            TapScrubber::Galaxy(s) => s.finish(),
        }
    }
}

#[derive(Clone)]
struct LinkTap {
    sink: FrameSink,
    device: DeviceId,
    link: u32,
    opened: Instant,
    /// One per direction (each forwarding task owns its clone), for a masked sink.
    scrub: Option<TapScrubber>,
}

impl LinkTap {
    fn record(&mut self, direction: FrameDirection, bytes: &[u8]) {
        let scrubbed = match &mut self.scrub {
            Some(scrubber) => scrubber.push(bytes),
            None => Scrubbed {
                bytes: bytes.to_vec(),
                masked: 0,
                unmasked: 0,
            },
        };
        self.send(direction, scrubbed);
    }

    /// The link ended: a frame still held back is recorded as it is (and counted).
    fn finish(&mut self, direction: FrameDirection) {
        if let Some(scrubber) = &mut self.scrub {
            let rest = scrubber.finish();
            self.send(direction, rest);
        }
    }

    fn send(&self, direction: FrameDirection, scrubbed: Scrubbed) {
        if scrubbed.bytes.is_empty() {
            return;
        }
        let at_ms = u64::try_from(self.opened.elapsed().as_millis()).unwrap_or(u64::MAX);
        self.sink.send(&FrameRecord {
            device: self.device,
            link: self.link,
            at_ms,
            direction,
            bytes: scrubbed.bytes,
            masked: scrubbed.masked,
            unmasked: scrubbed.unmasked,
        });
    }

    /// Two forwarding tasks. Either side closing closes the other, so the link still closes as
    /// soon as the session drops it (rule D4) or the device drops it.
    fn wrap(mut self, inner: Link) -> Link {
        let Link {
            rx: mut inner_rx,
            tx: inner_tx,
        } = inner;
        let (in_tx, in_rx) = mpsc::channel::<Vec<u8>>(TAP_CAPACITY);
        let (out_tx, mut out_rx) = mpsc::channel::<Vec<u8>>(TAP_CAPACITY);
        let mut incoming = self.clone();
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
            incoming.finish(FrameDirection::FromDevice);
        });
        tokio::spawn(async move {
            while let Some(bytes) = out_rx.recv().await {
                self.record(FrameDirection::ToDevice, &bytes);
                if inner_tx.send(bytes).await.is_err() {
                    break;
                }
            }
            self.finish(FrameDirection::ToDevice);
        });
        Link {
            rx: in_rx,
            tx: out_tx,
        }
    }
}
