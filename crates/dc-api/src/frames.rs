//! Raw frames for debugging and recording (`dcx --trace-frames`, `dcx record`).
//!
//! When [`ManagerConfig::frames`](crate::ManagerConfig::frames) holds a [`FrameSink`], every chunk
//! of every control-channel link, in both directions, is passed to it as a [`FrameRecord`]. The
//! sink sees the device only by its [`DeviceId`]; the address never leaves `dc-api` (rule D7).
//! Raw frames can carry personal data (a device name, for example), so nothing logs them unless
//! the user asked for it (rule D8).
//!
//! [`recording_header`] and [`recording_line`] write the fixture text format that
//! `dcx --replay` reads, with the header's address and name replaced by fixture values. A sink
//! made with [`FrameSink::masked`] gets the chunks with Bluetooth addresses and device names
//! masked inside Sony frames (`dc_protocol::sony::scrub`), and serial numbers, addresses and unknown
//! payloads inside Galaxy frames (`dc_protocol::galaxy::scrub`) and Nothing frames
//! (`dc_protocol::nothing::scrub`), and addresses, identifiers and unknown payloads inside Fast Pair
//! frames (`dc_protocol::gfps::scrub`), and serial strings and unknown fields inside Pixel Buds frames
//! (`dc_protocol::pixel::scrub`); what could not be confirmed fully
//! masked (an address or name passed through, or a Sony paired-host list blanked because it could
//! not be walked to its end) is counted in [`FrameRecord::unmasked`], and
//! [`with_unmasked_warning`] says so in the file.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use dc_core::DeviceId;
use dc_core::steps::{LinkEnd, RadioHealth};
use dc_protocol::airpods::models::AIRPODS_UUID;
use dc_protocol::airpods::scrub::{AirpodsScrubber, mask_sound};
use dc_protocol::bose::models::{BoseMatch, match_bose};
use dc_protocol::bose::scrub::BoseScrubber;
use dc_protocol::cambridge::models::{CambridgeMatch, match_cambridge};
use dc_protocol::cambridge::scrub::CambridgeScrubber;
use dc_protocol::earbuds::Protocol as EarbudsProtocol;
use dc_protocol::earbuds::models::{Model as EarbudsModel, detect as detect_earbuds, serves};
use dc_protocol::earbuds::scrub::EarbudsScrubber;
use dc_protocol::edifier::models::EDIFIER_UUID;
use dc_protocol::edifier::scrub::EdifierScrubber;
use dc_protocol::galaxy::frame::Framing;
use dc_protocol::galaxy::models::{GalaxyMatch, match_galaxy};
use dc_protocol::galaxy::scrub::GalaxyScrubber;
use dc_protocol::gfps::scrub::GfpsScrubber;
use dc_protocol::huawei::models::{HuaweiModel, match_huawei};
use dc_protocol::huawei::scrub::HuaweiScrubber;
use dc_protocol::jabra::models::{JabraModel, match_readable};
use dc_protocol::jabra::scrub::JabraScrubber;
use dc_protocol::jbl::scrub::JblScrubber;
use dc_protocol::model::{
    BOSE_UUID, DeviceFacts, GALAXY_MEP_UUID, GFPS_UUID, GOOGLE_MAESTRO_UUID, OPPO_SHARED_UUID,
    OPPO_UUID, SONY_V1_UUID, SONY_V2_UUID, SPP_UUID,
};
use dc_protocol::nothing::models::NOTHING_UUID;
use dc_protocol::nothing::scrub::NothingScrubber;
use dc_protocol::oppo::scrub::OppoScrubber;
use dc_protocol::pixel::scrub::PixelScrubber;
use dc_protocol::sennheiser::models::SENNHEISER_UUID;
use dc_protocol::sennheiser::nautilus::NAUTILUS_UUID;
use dc_protocol::sennheiser::older::OLDER_UUID;
use dc_protocol::sennheiser::scrub::SennheiserScrubber;
use dc_protocol::sony::scrub::{ScrubRules, Scrubbed, Scrubber};
use dc_protocol::soundcore::models::{
    SoundcoreMatch, SoundcoreModel, asked_before_fast_pair, is_vendor_uuid, maybe_soundcore,
    model_of_vendor_uuid,
};
use dc_protocol::soundcore::scrub::SoundcoreScrubber;
use dc_protocol::vivo::models::VIVO_UUID;
use dc_protocol::vivo::scrub::VivoScrubber;
use dc_protocol::xiaomi::models::XIAOMI_UUID;
use dc_protocol::xiaomi::scrub::XiaomiScrubber;
use dc_transport::{
    BoxFuture, BtAddr, Dir, Fixture, FixtureLine, Link, LinkProfile, Listing, PairedDevice,
    Transport, TransportError, TransportEvent, render,
};
use tokio::sync::mpsc;
use tokio::time::Instant;

use crate::check::journal::{Journal, Masker, Pen, Reader};
use crate::check::personal::Personal;
use crate::check::wire::{Family, plain};
use crate::device_id::device_id;

/// The fixture header that names the Sony protocol a replayed device speaks.
pub const PROTOCOL_HEADER: &str = "protocol";
/// The only value of [`PROTOCOL_HEADER`]: the device advertises the Sony v2 service. An absent
/// header means v1.
pub const PROTOCOL_V2: &str = "v2";

/// The value of [`PROTOCOL_HEADER`] for a device that speaks the Google Fast Pair message stream.
pub const PROTOCOL_GFPS: &str = "gfps";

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
    /// Addresses and names masked in these bytes (for an unmasked sink, only a packet with the
    /// microphone's sound counts).
    pub masked: u32,
    /// Items in these bytes the scrubber could not confirm it masked fully: an address or name
    /// outside a decodable frame, or a paired-host list it could not walk to its end (always 0
    /// for an unmasked sink).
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
    /// A sink that calls `f` with every chunk as it is (for tracing), except that an AirPods packet
    /// that holds or may hold the microphone's sound keeps only its type, subtype and length.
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
    /// A replayed fixture (`dcx --replay`): the exchange is our own session's output played
    /// against a fixture, not a capture from a device, so it is `provenance: pending`, with a
    /// `recorded-from` line saying why.
    Replay,
}

/// The header of a recording of a device of `model` (its model table name, if recognised),
/// recorded `from` a device or a replay. The address and name are [`RECORDING_ADDRESS`] and
/// [`RECORDING_NAME`]; `firmware`, `os` and `date` say [`FILL_IN`] for the person recording to
/// complete.
pub fn recording_header(model: Option<&str>, from: RecordedFrom) -> String {
    recording_header_with(model, from, None)
}

/// [`recording_header`] with a `protocol` line after the `model` line when `protocol` is given
/// (for example [`PROTOCOL_V2`], so the recording replays on the Sony v2 service).
pub fn recording_header_with(
    model: Option<&str>,
    from: RecordedFrom,
    protocol: Option<&str>,
) -> String {
    let mut header = match from {
        RecordedFrom::Device => vec![("provenance".to_owned(), "observed".to_owned())],
        RecordedFrom::Replay => vec![
            ("provenance".to_owned(), "pending".to_owned()),
            (
                "recorded-from".to_owned(),
                "replay (dcx --replay): our own session played against a fixture, not captured \
                 from a device; give it real provenance before using it as an expected value"
                    .to_owned(),
            ),
        ],
    };
    if let Some(model) = model {
        header.push(("model".to_owned(), model.to_owned()));
    }
    if let Some(protocol) = protocol {
        header.push((PROTOCOL_HEADER.to_owned(), protocol.to_owned()));
    }
    header.extend([
        ("address".to_owned(), RECORDING_ADDRESS.to_owned()),
        ("name".to_owned(), RECORDING_NAME.to_owned()),
        ("firmware".to_owned(), FILL_IN.to_owned()),
        ("os".to_owned(), FILL_IN.to_owned()),
        ("date".to_owned(), FILL_IN.to_owned()),
        (
            "note".to_owned(),
            "recorded with dcx record; header address and name replaced; Bluetooth addresses and \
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
/// addresses or names could not be confirmed fully masked, placed after the existing header
/// lines (header lines must come before data). `unmasked` 0 returns the text unchanged.
pub fn with_unmasked_warning(recording: &str, unmasked: u32) -> String {
    if unmasked == 0 {
        return recording.to_owned();
    }
    let warning = format!(
        "# warning: {unmasked} Bluetooth address(es) or device name(s) could not be confirmed \
         fully masked; check this file by hand before sharing\n"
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

/// A transport whose links pass every chunk to a [`FrameSink`], if there is one, on the way through,
/// and whose [`Journal`] keeps what "Check my device" reports.
pub(crate) struct Tap {
    inner: Arc<dyn Transport>,
    sink: Option<FrameSink>,
    journal: Arc<Journal>,
    id_key: [u8; 32],
    links: Mutex<BTreeMap<DeviceId, u32>>,
    /// Names of every paired device listed so far, for masking.
    names: Arc<Mutex<Vec<Vec<u8>>>>,
    /// The framing of every paired device that matches a Galaxy model, by address. The family
    /// decides the scrubber, not the UUID: Galaxy Buds connect on the generic SPP UUID.
    /// Devices no longer listed stay. A stale entry means a non-Galaxy device that later appears
    /// at that address is recorded with a not-masked warning (each unframed run counts as
    /// unmasked >= 1).
    galaxy: Arc<Mutex<HashMap<BtAddr, Framing>>>,
    /// The address of every paired device that matches a Bose model, never removed (same
    /// reasoning as the Galaxy map): Bose connects on the generic SPP UUID too.
    bose: Arc<Mutex<HashSet<BtAddr>>>,
    /// The same for every paired Melomania A100, which also connects on the SPP UUID.
    cambridge: Arc<Mutex<HashSet<BtAddr>>>,
    /// The same for every paired Jabra device a session may talk to, also on the SPP UUID.
    jabra: Arc<Mutex<HashSet<BtAddr>>>,
    earbuds: Arc<Mutex<HashMap<BtAddr, EarbudsProtocol>>>,
    /// The same for every paired device that is tried as a Soundcore model by its name, on the SPP UUID.
    soundcore: Arc<Mutex<HashMap<BtAddr, (&'static SoundcoreModel, bool)>>>,
    /// The same for every paired Huawei and Honor device, which also connect on the SPP UUID.
    huawei: Arc<Mutex<HashSet<BtAddr>>>,
}

impl Tap {
    /// A tap for `sink` alone.
    #[cfg(any(test, feature = "testing"))]
    pub(crate) fn new(inner: Arc<dyn Transport>, sink: FrameSink, id_key: [u8; 32]) -> Self {
        Self::with(inner, Some(sink), Arc::default(), id_key)
    }

    pub(crate) fn with(
        inner: Arc<dyn Transport>,
        sink: Option<FrameSink>,
        journal: Arc<Journal>,
        id_key: [u8; 32],
    ) -> Self {
        Self {
            inner,
            sink,
            journal,
            id_key,
            links: Mutex::new(BTreeMap::new()),
            names: Arc::new(Mutex::new(Vec::new())),
            galaxy: Arc::new(Mutex::new(HashMap::new())),
            bose: Arc::new(Mutex::new(HashSet::new())),
            cambridge: Arc::new(Mutex::new(HashSet::new())),
            jabra: Arc::new(Mutex::new(HashSet::new())),
            earbuds: Arc::new(Mutex::new(HashMap::new())),
            soundcore: Arc::new(Mutex::new(HashMap::new())),
            huawei: Arc::new(Mutex::new(HashSet::new())),
        }
    }

    /// Whether a link to `addr` would be recorded with the Bose scrubber.
    #[cfg(test)]
    pub(crate) fn chooses_bose(&self, addr: BtAddr) -> bool {
        self.bose
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .contains(&addr)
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

/// What a paired device says about being a Melomania A100; the manager and the tap both ask here.
pub(crate) fn cambridge_of(device: &PairedDevice) -> Option<CambridgeMatch> {
    match_cambridge(&DeviceFacts {
        name: device.name.as_deref(),
        modalias: device.modalias.as_deref(),
        uuids: &device.uuids,
    })
}

/// The Jabra model a session may talk to, if a paired device is one; the manager and the tap both
/// ask here.
pub(crate) fn jabra_of(device: &PairedDevice) -> Option<&'static JabraModel> {
    match_readable(&DeviceFacts {
        name: device.name.as_deref(),
        modalias: device.modalias.as_deref(),
        uuids: &device.uuids,
    })
}

/// The Soundcore model a paired device may be by its name, and the service to ask it on; the manager and the tap both ask here. A device with the
/// service of another brand is that brand's, also when no model of that brand is recognised.
pub(crate) fn maybe_soundcore_of(device: &PairedDevice) -> Option<SoundcoreMatch> {
    let others = [
        GALAXY_MEP_UUID,
        BOSE_UUID,
        AIRPODS_UUID,
        SONY_V1_UUID,
        SONY_V2_UUID,
        VIVO_UUID,
    ];
    if device.uuids.iter().any(|u| others.contains(u)) {
        return None;
    }
    maybe_soundcore(&DeviceFacts {
        name: device.name.as_deref(),
        modalias: device.modalias.as_deref(),
        uuids: &device.uuids,
    })
}

/// The model of `crate::earbuds` a paired device matches; the manager and the tap both ask here.
pub(crate) fn earbuds_of(device: &PairedDevice) -> Option<&'static EarbudsModel> {
    detect_earbuds(&DeviceFacts {
        name: device.name.as_deref(),
        modalias: device.modalias.as_deref(),
        uuids: &device.uuids,
    })
}

/// The Huawei or Honor model a paired device matches; the manager and the tap both ask here.
pub(crate) fn huawei_of(device: &PairedDevice) -> Option<&'static HuaweiModel> {
    match_huawei(&DeviceFacts {
        name: device.name.as_deref(),
        modalias: device.modalias.as_deref(),
        uuids: &device.uuids,
    })
}

/// The Galaxy model a paired device matches, if any. The one place the facts of a device are
/// turned into the "is this a Galaxy device" decision: the device manager (which opens the
/// link) and the frame tap (which picks the recording scrubber) both call it, so a device that
/// is opened as Galaxy is not recorded with another scrubber. The reverse is not guaranteed: a
/// stale tap entry can outlive a listing that stops matching (see `Tap::galaxy`).
/// The Bose decision for a paired device (Task 7 uses it for the tap too): the one place the
/// facts become the Bose match.
pub(crate) fn bose_of(device: &PairedDevice) -> Option<BoseMatch> {
    match_bose(&DeviceFacts {
        name: device.name.as_deref(),
        modalias: device.modalias.as_deref(),
        uuids: &device.uuids,
    })
}

pub(crate) fn galaxy_of(device: &PairedDevice) -> Option<GalaxyMatch> {
    match_galaxy(&DeviceFacts {
        name: device.name.as_deref(),
        modalias: device.modalias.as_deref(),
        uuids: &device.uuids,
    })
}

/// What `map` says of the device at `addr`.
fn known<T: Copy>(map: &Mutex<HashMap<BtAddr, T>>, addr: BtAddr) -> Option<T> {
    let map = map.lock().unwrap_or_else(PoisonError::into_inner);
    map.get(&addr).copied()
}

/// Whether `addr` is one of the devices of a family.
fn listed(family: &Mutex<HashSet<BtAddr>>, addr: BtAddr) -> bool {
    family
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .contains(&addr)
}

impl Tap {
    /// The names that must not be kept: every paired device's, and this computer's own.
    fn personal(&self) -> Personal {
        let names = self.names.lock().unwrap_or_else(PoisonError::into_inner);
        Personal::new(
            names
                .iter()
                .map(|n| String::from_utf8_lossy(n).into_owned()),
        )
    }

    /// What is masked on every link to `addr`.
    fn rules(&self, addr: BtAddr) -> ScrubRules {
        let names = self.names.lock().unwrap_or_else(PoisonError::into_inner);
        ScrubRules {
            address: addr.0,
            names: names.clone(),
        }
    }

    /// What masks the frames of a link to `addr` over `profile`.
    fn scrubber(&self, addr: BtAddr, profile: LinkProfile) -> TapScrubber {
        let rules = self.rules(addr);
        let galaxy = self.galaxy_framing(addr);
        let is_bose = listed(&self.bose, addr);
        let is_cambridge = listed(&self.cambridge, addr);
        let is_jabra = listed(&self.jabra, addr);
        let soundcore = known(&self.soundcore, addr);
        let earbuds = known(&self.earbuds, addr);
        let is_huawei = listed(&self.huawei, addr);
        let service = match profile {
            LinkProfile::Rfcomm { service } => service,
            // Only AirPods and Beats are reached over L2CAP.
            LinkProfile::L2cap { .. } => {
                return TapScrubber::Airpods(AirpodsScrubber::new());
            }
            // Earbuds of the list, else Edifier's; JBL devices have a GATT link of their own kind.
            LinkProfile::Gatt { .. } => {
                return match earbuds {
                    Some(protocol) => {
                        TapScrubber::Earbuds(EarbudsScrubber::new(protocol), protocol)
                    }
                    None => TapScrubber::Edifier(EdifierScrubber::new()),
                };
            }
            LinkProfile::GattNamed { .. } => {
                return TapScrubber::Jbl(JblScrubber::new(addr.0));
            }
        };
        // The service UUID identifies a Nothing or Soundcore link (the vendor UUID is the
        // family's or the model's own), so it decides before the Galaxy and Sony checks.
        match galaxy {
            _ if service == NOTHING_UUID => TapScrubber::Nothing(NothingScrubber::new(rules)),
            // a device tried by an R50i name: a status of an unknown length is kept for a report
            _ if let Some((model, true)) = soundcore
                && (service == SPP_UUID || is_vendor_uuid(&service)) =>
            {
                TapScrubber::Soundcore(SoundcoreScrubber::keeping_unknown_state(rules, model))
            }
            _ if is_vendor_uuid(&service) => {
                TapScrubber::Soundcore(match model_of_vendor_uuid(&service) {
                    Some(model) => SoundcoreScrubber::for_model(rules, model),
                    None => SoundcoreScrubber::new(rules),
                })
            }
            None if is_bose => TapScrubber::Bose(BoseScrubber::new(rules)),
            Some(framing) => TapScrubber::Galaxy(GalaxyScrubber::new(rules, framing)),
            // The Maestro UUID belongs to the Pixel family alone, so it decides.
            None if service == GOOGLE_MAESTRO_UUID => TapScrubber::Pixel(PixelScrubber::new(rules)),
            None if service == GFPS_UUID => TapScrubber::Gfps(GfpsScrubber::new(rules)),
            // Some Jabra models are opened on the shared service; of the others only the OPPO family.
            None if is_jabra && service == OPPO_SHARED_UUID => {
                TapScrubber::Jabra(JabraScrubber::new())
            }
            None if service == OPPO_UUID || service == OPPO_SHARED_UUID => {
                TapScrubber::Oppo(OppoScrubber::new(rules))
            }
            None if service == XIAOMI_UUID => TapScrubber::Xiaomi(XiaomiScrubber::new()),
            None if [SENNHEISER_UUID, OLDER_UUID, NAUTILUS_UUID].contains(&service) => {
                TapScrubber::Sennheiser(SennheiserScrubber::new())
            }
            // Only Edifier devices are opened on Edifier's serial service.
            None if service == EDIFIER_UUID => TapScrubber::Edifier(EdifierScrubber::serial()),
            None if service == VIVO_UUID => TapScrubber::Vivo(VivoScrubber::new()),
            None if is_cambridge && service == SPP_UUID => {
                TapScrubber::Cambridge(CambridgeScrubber::new())
            }
            None if let Some(protocol) = earbuds
                && serves(protocol, service) =>
            {
                TapScrubber::Earbuds(EarbudsScrubber::new(protocol), protocol)
            }
            None if is_jabra && service == SPP_UUID => TapScrubber::Jabra(JabraScrubber::new()),
            None if service == SPP_UUID && soundcore.is_some() => {
                TapScrubber::Soundcore(match soundcore {
                    Some((model, _)) => SoundcoreScrubber::for_model(rules, model),
                    None => SoundcoreScrubber::new(rules),
                })
            }
            None if is_huawei && service == SPP_UUID => TapScrubber::Huawei(HuaweiScrubber::new()),
            None if service == SONY_V2_UUID => TapScrubber::Sony(Scrubber::v2(rules)),
            None if service == SONY_V1_UUID => TapScrubber::Sony(Scrubber::new(rules)),
            None => TapScrubber::Sony(Scrubber::unframed(rules)),
        }
    }
}

impl Transport for Tap {
    fn paired_devices(&self) -> BoxFuture<'_, Result<Vec<PairedDevice>, TransportError>> {
        Box::pin(async move { self.list().await?.complete() })
    }

    fn list(&self) -> BoxFuture<'_, Result<Listing, TransportError>> {
        let names = Arc::clone(&self.names);
        let galaxy = Arc::clone(&self.galaxy);
        let bose = Arc::clone(&self.bose);
        let cambridge = Arc::clone(&self.cambridge);
        let jabra = Arc::clone(&self.jabra);
        let earbuds = Arc::clone(&self.earbuds);
        let soundcore = Arc::clone(&self.soundcore);
        let huawei = Arc::clone(&self.huawei);
        Box::pin(async move {
            let listing = self.inner.list().await?;
            let devices = &listing.devices;
            let mut known = names.lock().unwrap_or_else(PoisonError::into_inner);
            let unread = listing.unread.iter().filter_map(|d| d.name.as_deref());
            for name in devices
                .iter()
                .filter_map(|d| d.name.as_deref())
                .chain(unread)
            {
                let bytes = name.as_bytes().to_vec();
                if !known.contains(&bytes) {
                    known.push(bytes);
                }
            }
            drop(known);
            let mut matches = galaxy.lock().unwrap_or_else(PoisonError::into_inner);
            for device in devices {
                // A matched address is never removed: the manager keeps a supervised device's
                // kind across listings, so it may still open a Galaxy link after a listing
                // stops matching. A stale entry means a non-Galaxy device that later appears at
                // that address is recorded with a not-masked warning (each unframed run counts as
                // unmasked >= 1) (I1).
                if let Some(m) = galaxy_of(device) {
                    matches.insert(device.addr, Framing::of(&m.model.caps));
                }
            }
            drop(matches);
            let mut bose_addrs = bose.lock().unwrap_or_else(PoisonError::into_inner);
            for device in devices {
                if matches!(bose_of(device), Some(BoseMatch::Model(_))) {
                    bose_addrs.insert(device.addr);
                }
            }
            drop(bose_addrs);
            let melomanias = devices.iter().filter(|d| {
                matches!(
                    cambridge_of(d),
                    Some(CambridgeMatch::A100 | CambridgeMatch::Connect(_))
                )
            });
            cambridge
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .extend(melomanias.map(|d| d.addr));
            jabra.lock().unwrap_or_else(PoisonError::into_inner).extend(
                devices
                    .iter()
                    .filter(|d| jabra_of(d).is_some())
                    .map(|d| d.addr),
            );
            earbuds
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .extend(
                    devices
                        .iter()
                        .filter_map(|d| earbuds_of(d).map(|m| (d.addr, m.protocol))),
                );
            let soundcores = devices.iter().filter_map(|d| {
                let kept = asked_before_fast_pair(d.name.as_deref());
                maybe_soundcore_of(d).map(|found| (d.addr, (found.model, kept)))
            });
            soundcore
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .extend(soundcores);
            let huaweis = devices.iter().filter(|d| huawei_of(d).is_some());
            huawei
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .extend(huaweis.map(|d| d.addr));
            Ok(listing)
        })
    }

    fn open(
        &self,
        addr: BtAddr,
        profile: LinkProfile,
    ) -> BoxFuture<'_, Result<Link, TransportError>> {
        Box::pin(async move {
            let device = device_id(&self.id_key, addr);
            let attempt = Attempt(self.journal.opening(device, profile));
            let scrubber = self.scrubber(addr, profile);
            let family = scrubber.family();
            let opened = self
                .inner
                .open_noted(addr, profile, attempt.0.notes())
                .await;
            attempt.0.opened(family, opened.as_ref().err());
            let inner = opened?;
            let sink = self.sink.clone().map(|sink| SinkTap {
                scrub: match profile {
                    _ if sink.masked => Some(scrubber.clone()),
                    // Only AirPods and Beats are reached over L2CAP.
                    LinkProfile::L2cap { .. } => Some(TapScrubber::AirpodsSound),
                    LinkProfile::Rfcomm { .. }
                    | LinkProfile::Gatt { .. }
                    | LinkProfile::GattNamed { .. } => None,
                },
                sink,
                device,
                link: self.next_link(device),
                opened: Instant::now(),
            });
            let masker = Masks {
                scrubber,
                address: addr.0,
                personal: self.personal(),
            };
            let reader = Reader::new(attempt.0.clone(), family, masker);
            Ok(LinkTap { sink, reader }.wrap(inner))
        })
    }

    fn forget(&self, addr: BtAddr) -> BoxFuture<'_, Result<(), TransportError>> {
        self.inner.forget(addr)
    }

    fn connect(&self, addr: BtAddr) -> BoxFuture<'_, Result<(), TransportError>> {
        self.inner.connect(addr)
    }

    fn disconnect(&self, addr: BtAddr) -> BoxFuture<'_, Result<(), TransportError>> {
        self.inner.disconnect(addr)
    }

    fn events(&self) -> mpsc::Receiver<TransportEvent> {
        self.inner.events()
    }

    fn health(&self) -> BoxFuture<'_, RadioHealth> {
        self.inner.health()
    }

    // Scanning and pairing open no control link, so there is nothing to tap; without these the
    // trait defaults would answer "not on this platform" for every manager built with a sink.
    fn scan(&self) -> BoxFuture<'_, dc_transport::ScanSession> {
        self.inner.scan()
    }

    fn pair(
        &self,
        addr: BtAddr,
    ) -> BoxFuture<'_, Result<dc_transport::PairSession, dc_transport::PairError>> {
        self.inner.pair(addr)
    }
}

/// The scrubber of one direction of one link, by protocol family.
#[derive(Clone)]
enum TapScrubber {
    /// Sony frames, or (unframed) a stream of unknown framing.
    Sony(Scrubber),
    /// Galaxy Buds frames.
    Galaxy(GalaxyScrubber),
    /// Pixel Buds (Maestro) frames.
    Pixel(PixelScrubber),
    /// Nothing and CMF frames.
    Nothing(NothingScrubber),
    /// Soundcore frames, both directions.
    Soundcore(SoundcoreScrubber),
    /// Bose BMAP frames.
    Bose(BoseScrubber),
    /// Google Fast Pair message stream frames.
    Gfps(GfpsScrubber),
    /// OPPO-family earbuds (`OnePlus`, Realme) frames.
    Oppo(OppoScrubber),
    /// Melomania A100 frames.
    Cambridge(CambridgeScrubber),
    /// Xiaomi and Redmi earbuds frames.
    Xiaomi(XiaomiScrubber),
    /// Sennheiser frames.
    Sennheiser(SennheiserScrubber),
    /// AirPods packets, one per chunk.
    Airpods(AirpodsScrubber),
    /// AirPods packets for tracing: only the microphone's sound is masked.
    AirpodsSound,
    /// Edifier, over GATT or serial.
    Edifier(EdifierScrubber),
    /// vivo and iQOO frames.
    Vivo(VivoScrubber),
    /// Frames of the earbuds in `crate::earbuds`.
    Earbuds(EarbudsScrubber, EarbudsProtocol),
    /// JBL, over GATT, one or more whole frames per chunk.
    Jbl(JblScrubber),
    /// Huawei and Honor frames.
    Huawei(HuaweiScrubber),
    /// Jabra frames.
    Jabra(JabraScrubber),
}

impl TapScrubber {
    fn family(&self) -> Family {
        match self {
            TapScrubber::Sony(s) if s.is_framed() => Family::Sony,
            TapScrubber::Sony(_) => Family::Unknown,
            TapScrubber::Galaxy(s) => Family::Galaxy(s.framing()),
            TapScrubber::Pixel(_) => Family::Pixel,
            TapScrubber::Nothing(_) => Family::Nothing,
            TapScrubber::Soundcore(_) => Family::Soundcore,
            TapScrubber::Bose(_) => Family::Bose,
            TapScrubber::Gfps(_) => Family::Gfps,
            TapScrubber::Oppo(_) => Family::Oppo,
            TapScrubber::Cambridge(_) => Family::Cambridge,
            TapScrubber::Xiaomi(_) => Family::Xiaomi,
            TapScrubber::Sennheiser(_) => Family::Sennheiser,
            TapScrubber::Airpods(_) | TapScrubber::AirpodsSound => Family::Airpods,
            TapScrubber::Edifier(_) => Family::Edifier,
            TapScrubber::Vivo(_) => Family::Vivo,
            TapScrubber::Earbuds(_, protocol) => Family::Earbuds(*protocol),
            TapScrubber::Jbl(_) => Family::Jbl,
            TapScrubber::Huawei(_) => Family::Huawei,
            TapScrubber::Jabra(_) => Family::Jabra,
        }
    }

    fn push(&mut self, bytes: &[u8]) -> Scrubbed {
        match self {
            TapScrubber::Sony(s) => s.push(bytes),
            TapScrubber::Galaxy(s) => s.push(bytes),
            TapScrubber::Pixel(s) => s.push(bytes),
            TapScrubber::Nothing(s) => s.push(bytes),
            TapScrubber::Soundcore(s) => s.push(bytes),
            TapScrubber::Bose(s) => s.push(bytes),
            TapScrubber::Gfps(s) => s.push(bytes),
            TapScrubber::Oppo(s) => s.push(bytes),
            TapScrubber::Cambridge(s) => s.push(bytes),
            TapScrubber::Xiaomi(s) => s.push(bytes),
            TapScrubber::Sennheiser(s) => s.push(bytes),
            TapScrubber::Airpods(s) => s.push(bytes),
            TapScrubber::AirpodsSound => mask_sound(bytes),
            TapScrubber::Edifier(s) => s.push(bytes),
            TapScrubber::Vivo(s) => s.push(bytes),
            TapScrubber::Earbuds(s, _) => s.push(bytes),
            TapScrubber::Jbl(s) => s.push(bytes),
            TapScrubber::Huawei(s) => s.push(bytes),
            TapScrubber::Jabra(s) => s.push(bytes),
        }
    }

    fn finish(&mut self) -> Scrubbed {
        match self {
            TapScrubber::Sony(s) => s.finish(),
            TapScrubber::Galaxy(s) => s.finish(),
            TapScrubber::Pixel(s) => s.finish(),
            TapScrubber::Nothing(s) => s.finish(),
            TapScrubber::Soundcore(s) => s.finish(),
            TapScrubber::Bose(s) => s.finish(),
            TapScrubber::Gfps(s) => s.finish(),
            TapScrubber::Oppo(s) => s.finish(),
            TapScrubber::Cambridge(s) => s.finish(),
            TapScrubber::Xiaomi(s) => s.finish(),
            TapScrubber::Sennheiser(s) => s.finish(),
            TapScrubber::Airpods(s) => s.finish(),
            TapScrubber::AirpodsSound => Scrubbed::default(),
            TapScrubber::Edifier(s) => s.finish(),
            TapScrubber::Vivo(s) => s.finish(),
            TapScrubber::Earbuds(s, _) => s.finish(),
            TapScrubber::Jbl(s) => s.finish(),
            TapScrubber::Huawei(s) => s.finish(),
            TapScrubber::Jabra(s) => s.finish(),
        }
    }
}

/// Tells the journal when an open is dropped before it had an answer.
struct Attempt(Pen);

impl Drop for Attempt {
    fn drop(&mut self) {
        self.0.given_up();
    }
}

/// A scrubber, held to what a report may not have.
#[derive(Clone)]
pub(crate) struct Masks {
    scrubber: TapScrubber,
    address: [u8; 6],
    personal: Personal,
}

impl Masker for Masks {
    fn mask(&mut self, bytes: &[u8]) -> Scrubbed {
        self.scrubber.push(bytes)
    }

    fn end(&mut self) -> Scrubbed {
        self.scrubber.finish()
    }

    fn knows(&self, bytes: &[u8]) -> bool {
        let mut reversed = self.address;
        reversed.reverse();
        let holds = |bytes: &[u8]| {
            bytes.windows(6).any(|w| w == self.address || w == reversed)
                || self.personal.in_bytes(bytes)
        };
        holds(bytes) || holds(&plain(bytes))
    }
}

/// One reader for each family, with a journal of its own, for the tests of what a report may hold.
#[cfg(test)]
pub(crate) fn readers(
    rules: &ScrubRules,
    mut pen: impl FnMut() -> Pen,
) -> Vec<(Family, Reader<Masks>)> {
    let rules = || rules.clone();
    let names = rules().names.into_iter();
    let personal = Personal::new(names.map(|n| String::from_utf8(n).unwrap_or_default()));
    let scrubbers = [
        TapScrubber::Sony(Scrubber::new(rules())),
        TapScrubber::Sony(Scrubber::v2(rules())),
        TapScrubber::Sony(Scrubber::unframed(rules())),
        TapScrubber::Galaxy(GalaxyScrubber::new(rules(), Framing::Standard)),
        TapScrubber::Galaxy(GalaxyScrubber::new(rules(), Framing::Legacy)),
        TapScrubber::Pixel(PixelScrubber::new(rules())),
        TapScrubber::Nothing(NothingScrubber::new(rules())),
        TapScrubber::Soundcore(SoundcoreScrubber::new(rules())),
        TapScrubber::Bose(BoseScrubber::new(rules())),
        TapScrubber::Gfps(GfpsScrubber::new(rules())),
        TapScrubber::Oppo(OppoScrubber::new(rules())),
        TapScrubber::Cambridge(CambridgeScrubber::new()),
        TapScrubber::Xiaomi(XiaomiScrubber::new()),
        TapScrubber::Sennheiser(SennheiserScrubber::new()),
        TapScrubber::Airpods(AirpodsScrubber::new()),
        TapScrubber::Edifier(EdifierScrubber::new()),
        TapScrubber::Edifier(EdifierScrubber::serial()),
        TapScrubber::Vivo(VivoScrubber::new()),
        TapScrubber::Jbl(JblScrubber::new(rules().address)),
        TapScrubber::Huawei(HuaweiScrubber::new()),
        TapScrubber::Jabra(JabraScrubber::new()),
    ];
    let earbuds = [
        EarbudsProtocol::Soundpeats,
        EarbudsProtocol::EarfunGaia,
        EarbudsProtocol::Earfun,
        EarbudsProtocol::OneMore,
        EarbudsProtocol::Technics,
        EarbudsProtocol::Moondrop,
        EarbudsProtocol::Motorola,
        EarbudsProtocol::Baseus,
        EarbudsProtocol::BaseusWrapped,
        EarbudsProtocol::Haylou,
        EarbudsProtocol::Shokz,
        EarbudsProtocol::ShokzMeet2,
        EarbudsProtocol::SkullcandyRail,
        EarbudsProtocol::TozoAiroha,
        EarbudsProtocol::Qcy,
        EarbudsProtocol::QcyNew,
        EarbudsProtocol::QcyItems,
        EarbudsProtocol::QcyItemsOld,
        EarbudsProtocol::Tozo,
        EarbudsProtocol::Pixel2020,
        EarbudsProtocol::PixelA,
        EarbudsProtocol::Beats,
        EarbudsProtocol::JblChip,
        EarbudsProtocol::JblAb155,
        EarbudsProtocol::JblAb1562,
        EarbudsProtocol::JblAb158,
    ]
    .map(|p| TapScrubber::Earbuds(EarbudsScrubber::new(p), p));
    let reader = |scrubber: TapScrubber| {
        let family = scrubber.family();
        let masks = Masks {
            scrubber,
            address: rules().address,
            personal: personal.clone(),
        };
        (family, Reader::new(pen(), family, masks))
    };
    scrubbers.into_iter().chain(earbuds).map(reader).collect()
}

/// Watches one link.
#[derive(Clone)]
struct LinkTap {
    sink: Option<SinkTap>,
    reader: Reader<Masks>,
}

/// Passes the chunks of one link to a [`FrameSink`].
#[derive(Clone)]
struct SinkTap {
    sink: FrameSink,
    device: DeviceId,
    link: u32,
    opened: Instant,
    /// One per direction (each forwarding task owns its clone), for a masked sink and for AirPods.
    scrub: Option<TapScrubber>,
}

impl SinkTap {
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
}

impl LinkTap {
    fn record(&mut self, direction: FrameDirection, bytes: &[u8]) {
        if let Some(sink) = &mut self.sink {
            sink.record(direction, bytes);
        }
        self.reader.read(direction, bytes);
    }

    /// The link ended in this direction, closed by `end`.
    fn finish(&mut self, direction: FrameDirection, end: LinkEnd) {
        if let Some(sink) = &mut self.sink {
            sink.finish(direction);
        }
        self.reader.end(direction);
        self.reader.pen().ended(end);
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
            let end = loop {
                tokio::select! {
                    biased;
                    () = in_tx.closed() => break LinkEnd::ByApp,
                    chunk = inner_rx.recv() => {
                        let Some(bytes) = chunk else { break LinkEnd::ByDevice };
                        incoming.record(FrameDirection::FromDevice, &bytes);
                        if in_tx.send(bytes).await.is_err() {
                            break LinkEnd::ByApp;
                        }
                    }
                }
            };
            incoming.finish(FrameDirection::FromDevice, end);
        });
        tokio::spawn(async move {
            let mut end = LinkEnd::ByApp;
            while let Some(bytes) = out_rx.recv().await {
                self.record(FrameDirection::ToDevice, &bytes);
                if inner_tx.send(bytes).await.is_err() {
                    end = LinkEnd::ByDevice;
                    break;
                }
            }
            self.finish(FrameDirection::ToDevice, end);
        });
        Link {
            rx: in_rx,
            tx: out_tx,
        }
    }
}

#[cfg(test)]
mod tests {
    // clippy's test allowances cover `#[test]` functions only; the helpers here are test code too.
    #![allow(
        clippy::unwrap_used,
        clippy::arithmetic_side_effects,
        reason = "test helpers outside #[test] functions"
    )]

    use std::sync::{Arc, Mutex};

    use dc_protocol::model::{SONY_V1_UUID, SONY_V2_UUID, SPP_UUID, Uuid128};
    use dc_transport::{BtAddr, LinkProfile, PairedDevice, RecordedTransport, parse};

    use super::*;

    const OWN: &str = "02:00:00:00:00:01";

    /// A Sony frame by the upstream algorithm (sonySocketBase.js `_encodeSonyMessage`, c7d169b),
    /// transcribed here rather than taken from our encoder.
    fn sony_frame(kind: u8, seq: u8, payload: &[u8]) -> Vec<u8> {
        let mut body = vec![kind, seq];
        body.extend_from_slice(&u32::try_from(payload.len()).unwrap().to_be_bytes());
        body.extend_from_slice(payload);
        let sum = body.iter().fold(0u8, |s, &b| s.wrapping_add(b));
        body.push(sum);
        let mut out = vec![0x3e];
        for b in body {
            if (0x3c..=0x3e).contains(&b) {
                out.extend([0x3d, b & 0xef]);
            } else {
                out.push(b);
            }
        }
        out.push(0x3c);
        out
    }

    /// derived-upstream: sonySocketV2.js `_parseDeviceList` (:1019-1064: `37`, sub-type 00 or 02,
    /// count, then address[17] conn b b b nameLen name, then the playing byte) in
    /// `handleMessageType2` (:1248-1257), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5: one
    /// fictional host.
    fn v2_list(address: &[u8], name: &[u8]) -> Vec<u8> {
        let mut p = vec![0x37, 0x02, 0x01];
        p.extend_from_slice(address);
        p.extend_from_slice(&[0x01, 0x00, 0x00, 0x00]);
        p.push(u8::try_from(name.len()).unwrap());
        p.extend_from_slice(name);
        p.push(0x01);
        p
    }

    fn hex(bytes: &[u8]) -> String {
        bytes
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// Opens a masked tap on `service` over a device that sends `frame`, and returns what the
    /// sink recorded for it.
    async fn recorded_on(service: Uuid128, frame: &[u8]) -> Vec<FrameRecord> {
        let text = format!("# address: {OWN}\n10 in {}\n", hex(frame));
        let device = PairedDevice {
            addr: BtAddr::parse(OWN).unwrap(),
            name: None,
            modalias: None,
            uuids: vec![service],
            connected: true,
            identity_known: true,
        };
        let inner = RecordedTransport::new(device, parse(&text).unwrap());
        let records = Arc::new(Mutex::new(Vec::new()));
        let sink_records = Arc::clone(&records);
        let sink =
            FrameSink::masked(move |r: &FrameRecord| sink_records.lock().unwrap().push(r.clone()));
        let tap = Tap::new(Arc::new(inner), sink, [7; 32]);
        let mut link = tap
            .open(BtAddr::parse(OWN).unwrap(), LinkProfile::Rfcomm { service })
            .await
            .unwrap();
        // The tap records a chunk before it hands it on.
        link.rx.recv().await.unwrap();
        records.lock().unwrap().clone()
    }

    #[tokio::test(start_paused = true)]
    async fn v2_link_uses_the_v2_scrubber() {
        let list = sony_frame(0x0e, 0x00, &v2_list(b"02:00:00:AA:00:01", b"Desk Laptop"));
        let seen = recorded_on(SONY_V2_UUID, &list).await;
        let masked = sony_frame(0x0e, 0x00, &v2_list(b"02:00:00:00:00:02", b"***********"));
        assert_eq!(seen.len(), 1);
        assert_eq!(seen[0].bytes, masked);
        assert_eq!(seen[0].masked, 2);
        assert_eq!(seen[0].unmasked, 0);
    }

    // Contrast: on a v1 link the same bytes are not a host list, so the name is not masked;
    // only the ASCII address is caught by pattern.
    #[tokio::test(start_paused = true)]
    async fn v1_link_does_not_read_the_v2_layout() {
        let list = sony_frame(0x0e, 0x00, &v2_list(b"02:00:00:AA:00:01", b"Desk Laptop"));
        let seen = recorded_on(SONY_V1_UUID, &list).await;
        let want = sony_frame(0x0e, 0x00, &v2_list(b"02:00:00:00:00:02", b"Desk Laptop"));
        assert_eq!(seen[0].bytes, want);
        assert_eq!(seen[0].masked, 1);
    }

    // derived-doc: https://developers.google.com/nearby/fast-pair/specifications/extensions/deviceinformation
    // (`03 02` carries the BLE address), read 2026-11-30: on the Fast Pair service the frame is
    // read as a message stream and its address bytes are zeroed.
    #[tokio::test(start_paused = true)]
    async fn gfps_link_uses_the_gfps_scrubber() {
        let frame = [0x03, 0x02, 0x00, 0x06, 0x02, 0x00, 0x00, 0x00, 0x00, 0x07];
        let seen = recorded_on(GFPS_UUID, &frame).await;
        assert_eq!(seen.len(), 1);
        assert_eq!(seen[0].bytes, [0x03, 0x02, 0x00, 0x06, 0, 0, 0, 0, 0, 0]);
        assert_eq!((seen[0].masked, seen[0].unmasked), (1, 0));
    }

    // our rule D7: the service names the model, so its own row says what is personal. The state is as long as the
    // P40i's (153 bytes), where the hearing test starts at byte 61 (OpenSCQ30
    // a3955/packets/inbound/state_update.rs:83-91, b9d2bab); the Liberty 3 Pro's starts at 55.
    #[tokio::test]
    async fn soundcore_service_names_the_model_to_the_scrubber() {
        use dc_protocol::soundcore::frame::{Direction, Frame, decode_frame, encode};
        use dc_protocol::soundcore::models::vendor_uuid;

        let frame = Frame {
            command: 0x0101,
            body: vec![0x41; 153],
        };
        let sent = encode(Direction::DeviceToHost, &frame).unwrap();
        let got = recorded_on(vendor_uuid([0x39, 0x55]), &sent).await;
        let bytes = &got.first().unwrap().bytes;
        let body = decode_frame(Direction::DeviceToHost, bytes).unwrap().body;
        assert_eq!(body.get(54..60), Some(&[0x41; 6][..]));
        // the curves, the time and the custom curves; what is kept is whether HearID is on, its type and the genre
        assert_eq!(body.get(62..86), Some(&[0; 24][..]));
        assert_eq!(body.get(87..107), Some(&[0; 20][..]));
        assert_eq!([body[61], body[86], body[107]], [0x41; 3]);
    }

    // observed, second hand: the state and the service of an owner's Q30 (captures/a3028_05.24.txt). The service it lists is not the one of its
    // code, and leads to its row all the same: the hearing test and the serial number are masked, and the rest is kept.
    #[tokio::test]
    async fn the_service_a_real_life_q30_lists_names_it_to_the_scrubber() {
        use dc_protocol::soundcore::frame::{Direction, Frame, decode_frame, encode};
        use dc_protocol::soundcore::models::vendor_uuid;

        let text = include_str!("../../dc-protocol/src/soundcore/captures/a3028_05.24.txt");
        let line = text.lines().find_map(|l| l.strip_prefix("< 0101 "));
        let mut body: Vec<u8> = line
            .unwrap()
            .split_whitespace()
            .map(|b| u8::from_str_radix(b, 16).unwrap())
            .collect();
        // a hearing test, which this owner did not have
        body[15..35].fill(0x41);
        let frame = Frame {
            command: 0x0101,
            body: body.clone(),
        };
        let sent = encode(Direction::DeviceToHost, &frame).unwrap();
        let got = recorded_on(vendor_uuid([0x30, 0x2a]), &sent).await;
        let bytes = &got.first().unwrap().bytes;
        let kept = decode_frame(Direction::DeviceToHost, bytes).unwrap().body;
        assert_eq!(kept[15..35], [0; 20]);
        assert_eq!(kept[..12], body[..12]);
        assert_eq!(kept[35..48], body[35..48]);
        assert!((48..60).all(|i| kept[i] != body[i]));
        assert_eq!(kept[60..], body[60..]);
    }

    // derived-upstream: nothingBudsDevice.js:16 (the vendor service), nothingBudsSocket.js:104-121
    // (_encode) and nothingBudsConfig.js:137-178 (CRC), c7d169b; the serial frame is computed by an
    // our rule D7: a device tried by an R50i name keeps a status of an unknown length in the trace, so that a report shows the
    // layout, with the serial number masked. derived: a made-up state of 91 bytes.
    #[tokio::test(start_paused = true)]
    async fn an_unknown_r50i_status_is_traced_without_its_serial() {
        use dc_protocol::soundcore::frame::{Direction, Frame, encode};
        let mut body = vec![1; 91];
        body[16..32].copy_from_slice(b"3969FICTION00001");
        let frame = Frame {
            command: 0x0101,
            body,
        };
        let sent = encode(Direction::DeviceToHost, &frame).unwrap();
        let device = PairedDevice {
            addr: BtAddr::parse(OWN).unwrap(),
            name: Some("soundcore R50i VI".to_owned()),
            modalias: None,
            uuids: vec![SPP_UUID],
            connected: true,
            identity_known: true,
        };
        let text = format!("# address: {OWN}\n10 in {}\n", hex(&sent));
        let inner = RecordedTransport::new(device, parse(&text).unwrap());
        let records = Arc::new(Mutex::new(Vec::<FrameRecord>::new()));
        let kept = Arc::clone(&records);
        let sink = FrameSink::masked(move |r: &FrameRecord| kept.lock().unwrap().push(r.clone()));
        let tap = Tap::new(Arc::new(inner), sink, [7; 32]);
        tap.paired_devices().await.unwrap();
        let profile = LinkProfile::Rfcomm { service: SPP_UUID };
        let mut link = tap
            .open(BtAddr::parse(OWN).unwrap(), profile)
            .await
            .unwrap();
        link.rx.recv().await.unwrap();
        let traced = records.lock().unwrap()[0].bytes.clone();
        let body = &traced[9..traced.len() - 1];
        assert_eq!(&body[..16], &[1; 16]);
        assert_eq!(&body[16..32], b"3969************");
        assert_eq!(&body[32..88], &[1; 56]);
        assert_eq!(&body[88..], &[0; 3]);
    }

    // independent script (fictional serial "SH10ABCDEF").
    #[tokio::test(start_paused = true)]
    async fn nothing_service_picks_nothing_scrubber() {
        let serial = [
            0x55, 0x60, 0x01, 0x06, 0x40, 0x0f, 0x00, 0x30, 0x01, 0x31, 0x2c, 0x34, 0x2c, 0x53,
            0x48, 0x31, 0x30, 0x41, 0x42, 0x43, 0x44, 0x45, 0x46, 0xfc, 0xc7,
        ];
        let masked = [
            0x55, 0x60, 0x01, 0x06, 0x40, 0x0f, 0x00, 0x30, 0x2a, 0x2a, 0x2a, 0x2a, 0x2a, 0x2a,
            0x2a, 0x2a, 0x2a, 0x2a, 0x2a, 0x2a, 0x2a, 0x2a, 0x2a, 0x13, 0x33,
        ];
        let seen = recorded_on(NOTHING_UUID, &serial).await;
        assert_eq!(seen.len(), 1);
        assert_eq!(seen[0].bytes, masked);
        assert_eq!(seen[0].masked, 1);
        assert_eq!(seen[0].unmasked, 0);
    }
    // derived-upstream: opoBudsSocket.js _encode :150-176, c7d169b, computed by hand from the
    // algorithm: an unknown command (0x8999) with payload 07 08 09 is masked to zeros on the OPPO
    // service, where the Sony unframed scrubber would pass it unchanged.
    #[tokio::test(start_paused = true)]
    async fn oppo_service_picks_oppo_scrubber() {
        let frame = [
            0xaa, 0x0a, 0, 0, 0x99, 0x89, 0x04, 0x03, 0, 0x07, 0x08, 0x09,
        ];
        let seen = recorded_on(OPPO_UUID, &frame).await;
        assert_eq!(seen.len(), 1);
        assert_eq!(
            seen[0].bytes,
            [0xaa, 0x0a, 0, 0, 0x99, 0x89, 0x04, 0x03, 0, 0, 0, 0]
        );
        assert_eq!(seen[0].masked, 1);
        assert_eq!(seen[0].unmasked, 0);
        // The chip's shared service is opened as this family only, so its frames are masked alike.
        assert_eq!(recorded_on(OPPO_SHARED_UUID, &frame).await, seen);
    }
}
