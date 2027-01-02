//! Test support for front ends (cargo feature `testing`, off by default): replayed transports and
//! a manager on the caller's runtime. `dcx --replay <fixture>` uses [`recorded`].
//!
//! A fixture's header describes the paired device it replays:
//! - `address` (required): `AA:BB:CC:DD:EE:FF`; fixtures use `02:00:00:00:00:0x`.
//! - `name` (optional): the advertised name.
//! - `model` (optional): a model table name such as `WH-1000XM4`. The device is then presented
//!   as advertising the Sony protocol v1 UUID, with the modalias `bluetooth:<the model's modalias
//!   prefix>` so that it matches that model. A Galaxy Buds model name such as `Galaxy Buds Pro`
//!   presents the device with the Galaxy MEP and SPP UUIDs and the model's first colour-id UUID,
//!   and no modalias. A Nothing or CMF model name such as `Nothing Ear` presents the device with
//!   the Nothing vendor UUID alone (the device then reports its own model id; `name` is only what
//!   the name says). A Bose model name such as
//!   `QuietComfort 35 II` presents the device with the Bose and SPP UUIDs and the modalias
//!   `bluetooth:v009Ep<product id>d0000`. An AirPods or Beats model name such as `AirPods Pro`
//!   presents the device with the Apple accessory UUID and the modalias
//!   `bluetooth:v004Cp<product id>d0000`; its link is an L2CAP one. A Xiaomi or Redmi model name such as `Redmi Buds 6 Play`,
//!   or `Xiaomi or Redmi earbuds`, presents the device with the Xiaomi service UUID alone (the
//!   earbuds then report their own ids). `Pixel Buds`
//!   presents the device with the Maestro service UUID only, and no modalias. `Edifier earbuds`
//!   presents the device with Edifier's serial service UUID alone; its link is a GATT one on the
//!   earbuds' second LE address. An Edifier model name such as `W820NB` presents it the same way,
//!   and the device's name then names the model.
//!   A JBL model name such as `JBL Live 770NC` presents the device with
//!   that name (unless `name` gives another) and no service; its link is a GATT one as well.
//!   A Huawei or Honor model name such as `HUAWEI FreeBuds 5` presents
//!   the device with the SPP UUID alone; the `name` must be that name too, since it decides the
//!   model. A Jabra model name such as `Jabra Elite 8 Active` presents the device the same way.
//!   Without `model` it advertises no Sony UUID and is listed as not
//!   recognised.
//! - `protocol` (optional): `v2` advertises the Sony protocol v2 UUID instead of the v1 one;
//!   `gfps` advertises the Google Fast Pair message stream UUID and no model (a `model` header
//!   is then refused). Absent means v1; any other value is refused.
//! - `modalias` (optional): overrides the modalias built from `model`.
//! - `replay` (optional): `busy` makes every `open` fail as if another app held the control
//!   channel, as [`ReplayOptions::busy`] does (so `dcx --replay` can replay it from a file).
//! - `disconnect-at-ms` (optional): each link drops that many milliseconds after it opened and the
//!   device stays connected, so the link shows `Reconnecting`; as [`ReplayOptions::disconnect_at_ms`].
//! - `gone-at-ms` (optional): the device goes away that many milliseconds after its link first
//!   opened, so the link stays `Lost`; as [`ReplayOptions::gone_at_ms`].
//!
//! A header and the matching [`ReplayOptions`] field set the same thing; when both are present the
//! fixture's header wins and the option is ignored, so a recorded session replays the same way
//! whatever the caller passes (`replay`: a header of `busy` makes every open busy; with no header
//! the option decides).
//!
//! The device is reported connected; every `open` replays the fixture from its start (see
//! `dc_transport::RecordedTransport`).

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use dc_core::Clock;
use dc_protocol::airpods::models::{AIRPODS_MODELS, AIRPODS_UUID};
use dc_protocol::bose::models::BOSE_MODELS;
use dc_protocol::cambridge::models::{MODEL as CAMBRIDGE_MODEL, QUALCOMM_UUIDS};
use dc_protocol::edifier::catalog::MODELS as EDIFIER_MODELS;
use dc_protocol::edifier::models::EDIFIER_UUID;
use dc_protocol::galaxy::models::match_galaxy;
use dc_protocol::huawei::models::model_by_name as model_by_huawei_name;
use dc_protocol::jbl::models::JBL_MODELS;
use dc_protocol::model::{BOSE_UUID, DeviceFacts, GFPS_UUID, OPPO_UUID, SONY_V1_UUID};
use dc_protocol::nothing::models::{EXTRA_MODELS, NOTHING_MODELS, NOTHING_UUID};
use dc_protocol::oppo::models::{FAMILY_LABEL, SPEAKERS, all_models};
use dc_protocol::sennheiser::models::{SENNHEISER_MODELS, SENNHEISER_UUID};
use dc_protocol::sony::models::SONY_MODELS;
use dc_protocol::soundcore::models::SOUNDCORE_MODELS;
use dc_protocol::vivo::models::{VIVO_MODELS, VIVO_UUID};
use dc_protocol::xiaomi::frame::decode_frame;
use dc_protocol::xiaomi::messages::{OP_CHALLENGE, PHONE_REQUEST};
use dc_protocol::xiaomi::models::{XIAOMI_MODELS, XIAOMI_UUID};
use dc_transport::{
    BoxFuture, Dir, Link, LinkProfile, RecordedTransport, Transport, TransportError,
    TransportEvent, parse,
};
use tokio::runtime::Handle;
use tokio::sync::mpsc;
use tokio::task::AbortHandle;

use crate::frames::{FrameSink, PROTOCOL_GFPS, PROTOCOL_HEADER, PROTOCOL_V2, Tap};
use crate::xiaomi::FAMILY_LABEL as XIAOMI_FAMILY;
use crate::{DeviceManager, ManagerConfig, Repaint};

/// An opaque transport for [`DeviceManager::start`] and [`start_on`].
pub type ReplayTransport = Arc<dyn Transport>;

/// How a replayed device behaves beyond its fixture.
///
/// Each field has a fixture header of the same meaning (`replay: busy`, `disconnect-at-ms`,
/// `gone-at-ms`; see the module documentation). A header in the fixture takes precedence over the
/// field: when the fixture sets it, the field is ignored. The field applies only to a fixture
/// that does not say.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ReplayOptions {
    /// Every `open` fails as if another app held the control channel.
    pub busy: bool,
    /// Each link drops this many milliseconds after it opened (the device stays connected).
    pub disconnect_at_ms: Option<u64>,
    /// The device goes away this many milliseconds after its link first opened (as
    /// `RecordedTransport::set_connected(false)`), so the link stays `Lost`.
    pub gone_at_ms: Option<u64>,
}

/// Why a fixture cannot be replayed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ReplayError {
    /// The fixture text does not parse.
    #[error("the fixture does not parse: {0}")]
    Fixture(String),
    /// A required header is missing.
    #[error("the fixture has no `# {0}:` header")]
    MissingHeader(&'static str),
    /// The `address` header is not an address.
    #[error("the fixture's address header is not of the form 02:00:00:00:00:01")]
    BadAddress,
    /// The `model` header names no model in the table.
    #[error("the fixture's model `{0}` is not in the model table")]
    UnknownModel(String),
    /// Two fixtures replay the same address.
    #[error("two fixtures use the same address")]
    DuplicateAddress,
    /// The `replay` header is not `busy`.
    #[error("the fixture's replay header `{0}` is not `busy`")]
    BadReplayOption(String),
    /// A timing header (`disconnect-at-ms`, `gone-at-ms`) is not a whole number of milliseconds.
    #[error("the fixture's `{header}` header `{value}` is not a whole number of milliseconds")]
    BadHeaderNumber {
        /// The header's name.
        header: &'static str,
        /// What it said.
        value: String,
    },
}

/// A Nothing or CMF device that was never read, of the model with the id it reports (`0xB171`):
/// the features and choices of that model, and no value. `None` for an id no model has. For tests
/// of a front end over every model.
#[must_use]
pub fn nothing_snapshot(name: &str, model_id: u16) -> Option<crate::DeviceSnapshot> {
    let model = dc_protocol::nothing::models::model_by_id(model_id)?;
    let mut s = crate::DeviceSnapshot::not_connected(
        dc_core::DeviceId::from_bytes([7; 16]),
        Some(name.to_owned()),
        None,
        None,
    );
    s.brand = Some(dc_core::Brand::Nothing);
    s.settings = crate::SettingsSupport::CliOnly;
    crate::nothing::apply(&mut s, Some(model), &dc_core::ReadError::NotConnected);
    crate::nothing::set_identity(&mut s, model);
    Some(s)
}

/// A transport replaying one fixture as one paired device.
///
/// # Errors
/// [`ReplayError`] when the fixture does not parse or its header does not describe a device.
pub fn recorded(
    fixture_text: &str,
    options: ReplayOptions,
) -> Result<ReplayTransport, ReplayError> {
    Ok(Arc::new(replayed_device(fixture_text, options)?))
}

/// What a test sees of, and does to, the forgets of a transport made by [`recorded_probed`], and
/// how the OS answers its connects and disconnects ([`ForgetProbe::answer_links`]).
#[derive(Debug, Clone, Default)]
pub struct ForgetProbe {
    calls: Arc<AtomicUsize>,
    refuse: Arc<AtomicBool>,
    keep_listed: Arc<AtomicBool>,
    links: Arc<std::sync::Mutex<LinkAnswer>>,
    /// The Bluetooth service does not run.
    gone: Arc<AtomicBool>,
    device: Arc<OnceLock<RecordedTransport>>,
}

/// How a probed transport's OS answers a connect or a disconnect.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum LinkAnswer {
    /// As the recorded device does: the device connects or disconnects, and the OS reports it.
    #[default]
    Os,
    /// The call never answers (a request that is still waiting).
    Hang,
    /// The call fails as if the device did not answer.
    Fail,
    /// The call fails because the Bluetooth adapter is off.
    BluetoothOff,
    /// The call fails because there is no Bluetooth adapter.
    NoAdapter,
    /// The call fails because this system cannot connect devices.
    NotHere,
    /// The call fails as Windows refuses a device that is not an audio device.
    AudioOnly,
    /// The call fails because the system does not let the app use Bluetooth.
    NotAllowed,
}

impl ForgetProbe {
    /// How many times the manager asked the transport to forget a device (a call the OS then
    /// refused counts too: it was sent).
    #[must_use]
    pub fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }

    /// Makes every later forget fail as if the OS refused it, unpairing nothing.
    pub fn refuse(&self, on: bool) {
        self.refuse.store(on, Ordering::SeqCst);
    }

    /// Makes every later forget answer Ok while the device stays in the paired-device listing:
    /// the frame between the OS's answer and the listing that no longer has the device, kept
    /// open for as long as a test wants to look at it.
    pub fn keep_listed(&self, on: bool) {
        self.keep_listed.store(on, Ordering::SeqCst);
    }

    /// Makes the OS answer every later connect and disconnect this way.
    pub fn answer_links(&self, answer: LinkAnswer) {
        *self
            .links
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = answer;
    }

    /// The Bluetooth service of the computer stops, or runs again, and the manager hears of it.
    pub fn service_runs(&self, runs: bool) {
        self.gone.store(!runs, Ordering::SeqCst);
        if let Some(device) = self.device.get() {
            device.adapter_changed();
        }
    }

    fn link_answer(&self) -> LinkAnswer {
        *self
            .links
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

impl Replayed {
    fn service_gone(&self) -> bool {
        let probe = self.probe.as_ref();
        probe.is_some_and(|p| p.gone.load(Ordering::SeqCst))
    }

    /// A connect (`connect`) or disconnect as the probe says the OS answers it.
    fn change_link(
        &self,
        addr: BtAddr,
        connect: bool,
    ) -> BoxFuture<'_, Result<(), TransportError>> {
        if self.service_gone() {
            return Box::pin(async { Err(TransportError::ServiceGone) });
        }
        let answer = self
            .probe
            .as_ref()
            .map_or(LinkAnswer::Os, ForgetProbe::link_answer);
        let failure = match answer {
            LinkAnswer::Os if connect => return self.inner.connect(addr),
            LinkAnswer::Os => return self.inner.disconnect(addr),
            LinkAnswer::Hang => return Box::pin(std::future::pending()),
            LinkAnswer::Fail => TransportError::Timeout,
            LinkAnswer::BluetoothOff => TransportError::AdapterOff,
            LinkAnswer::NoAdapter => TransportError::AdapterMissing,
            LinkAnswer::NotHere => TransportError::NotOnThisPlatform,
            LinkAnswer::AudioOnly => TransportError::Unsupported {
                reason: crate::AUDIO_ONLY,
            },
            LinkAnswer::NotAllowed => TransportError::PermissionDenied,
        };
        Box::pin(async move { Err(failure) })
    }
}

/// As [`recorded`], with `probe` (a clone of the caller's) on the transport's forgets.
///
/// # Errors
/// As [`recorded`].
pub fn recorded_probed(
    fixture_text: &str,
    options: ReplayOptions,
    probe: &ForgetProbe,
) -> Result<ReplayTransport, ReplayError> {
    let mut device = replayed_device(fixture_text, options)?;
    let _set_once = probe.device.set(device.inner.clone());
    device.probe = Some(probe.clone());
    Ok(Arc::new(device))
}

/// A transport with one paired device per fixture.
///
/// # Errors
/// As [`recorded`], and [`ReplayError::DuplicateAddress`].
pub fn recorded_many(devices: &[(&str, ReplayOptions)]) -> Result<ReplayTransport, ReplayError> {
    let mut replayed: Vec<Replayed> = Vec::new();
    for (text, options) in devices {
        let device = replayed_device(text, *options)?;
        let addr = first_addr(&device);
        if replayed.iter().any(|d| first_addr(d) == addr) {
            return Err(ReplayError::DuplicateAddress);
        }
        replayed.push(device);
    }
    Ok(Arc::new(Many { devices: replayed }))
}

/// Starts a manager on `runtime` instead of its own (for tests on a paused tokio clock). Its
/// tasks run on `runtime`; otherwise it behaves as [`DeviceManager::start`].
pub fn start_on(
    runtime: &Handle,
    transport: Arc<dyn Transport>,
    clock: Clock,
    repaint: Repaint,
    config: ManagerConfig,
) -> DeviceManager {
    DeviceManager::start_on(runtime, transport, clock, repaint, config)
}

/// `transport` with the frame tap of `sink` on its links, as a manager built with
/// [`ManagerConfig::frames`] wraps it, so a test can open a link and read what the sink records.
/// The tap learns which paired devices are Galaxy Buds from `paired_devices`, so call that first.
pub fn tapped(transport: ReplayTransport, sink: FrameSink, id_key: [u8; 32]) -> ReplayTransport {
    Arc::new(Tap::new(transport, sink, id_key))
}

fn replayed_device(text: &str, options: ReplayOptions) -> Result<Replayed, ReplayError> {
    let fixture = parse(text).map_err(|e| ReplayError::Fixture(e.to_string()))?;
    let addr = fixture
        .header_value("address")
        .ok_or(ReplayError::MissingHeader("address"))?;
    let addr = BtAddr::parse(addr).ok_or(ReplayError::BadAddress)?;
    let name = fixture
        .header_value("name")
        .or_else(|| {
            // JBL models are recognised by their name.
            let model = fixture.header_value("model")?;
            JBL_MODELS.iter().map(|m| m.name).find(|n| *n == model)
        })
        .map(str::to_owned);
    let service = match fixture.header_value(PROTOCOL_HEADER) {
        None => SONY_V1_UUID,
        Some(PROTOCOL_V2) => SONY_V2_UUID,
        Some(PROTOCOL_GFPS) => GFPS_UUID,
        Some(_) => {
            return Err(ReplayError::Fixture(
                "protocol must be v2 when present".to_owned(),
            ));
        }
    };
    let (uuids, mut modalias) = match fixture.header_value("model") {
        // A Fast Pair device has no model of ours: it advertises the message stream UUID only.
        None if service == GFPS_UUID => (vec![GFPS_UUID], None),
        Some(_) if service == GFPS_UUID => {
            return Err(ReplayError::Fixture(
                "protocol gfps takes no model header".to_owned(),
            ));
        }
        Some(model) => services_of(model, service)?,
        None => (Vec::new(), None),
    };
    if let Some(m) = fixture.header_value("modalias") {
        modalias = Some(m.to_owned());
    }
    let device = PairedDevice {
        addr,
        name,
        modalias,
        uuids,
        connected: true,
        identity_known: true,
    };
    let busy = match fixture.header_value("replay") {
        None => options.busy,
        Some("busy") => true,
        Some(other) => return Err(ReplayError::BadReplayOption(other.to_owned())),
    };
    let disconnect_at_ms =
        header_millis(&fixture, "disconnect-at-ms")?.or(options.disconnect_at_ms);
    let gone_at_ms = header_millis(&fixture, "gone-at-ms")?.or(options.gone_at_ms);
    let mut transport = RecordedTransport::new(device, fixture);
    if busy {
        transport = transport.busy();
    }
    if let Some(ms) = disconnect_at_ms {
        transport = transport.disconnect_at(ms);
    }
    Ok(Replayed {
        inner: transport,
        gone_at_ms,
        armed: AtomicBool::new(false),
        timer: OnceLock::new(),
        probe: None,
    })
}

/// The services and modalias a fixture's model is recognised by; `service` is the one of a Sony.
fn services_of(
    model: &str,
    service: Uuid128,
) -> Result<(Vec<Uuid128>, Option<String>), ReplayError> {
    if let Some(uuids) = uuids_alone(model) {
        Ok((uuids, None))
    } else if model == PIXEL_MODEL {
        Ok((vec![GOOGLE_MAESTRO_UUID], None))
    } else if NOTHING_MODELS
        .iter()
        .chain(&EXTRA_MODELS)
        .any(|m| m.name == model)
    {
        Ok((vec![NOTHING_UUID], None))
    } else if let Some(m) = SOUNDCORE_MODELS.iter().find(|m| m.name == model) {
        Ok((vec![SPP_UUID, m.vendor_uuid()], None))
    } else if let Some((uuids, modalias)) = by_product_id(model) {
        Ok((uuids, Some(modalias)))
    } else {
        let entry = SONY_MODELS
            .iter()
            .find(|m| m.name == model)
            .ok_or_else(|| ReplayError::UnknownModel(model.to_owned()))?;
        // A model without a known product id is recognised by the device's name, so its fixture
        // names the device after it. The table still asks for a modalias: product 0000 is no
        // model's.
        let prefix = entry.modalias_prefix.unwrap_or("v054Cp0000");
        Ok((vec![service], Some(format!("bluetooth:{prefix}"))))
    }
}

/// The services and modalias of a model recognised by the product id in its modalias.
fn by_product_id(model: &str) -> Option<(Vec<Uuid128>, String)> {
    if let Some(m) = AIRPODS_MODELS.iter().find(|m| m.name == model) {
        return Some((
            vec![AIRPODS_UUID],
            format!("bluetooth:v004Cp{:04X}d0000", m.product_id),
        ));
    }
    BOSE_MODELS.iter().find(|m| m.name == model).map(|m| {
        (
            vec![BOSE_UUID, SPP_UUID],
            format!("bluetooth:v009Ep{:04x}d0000", m.product_id),
        )
    })
}

/// The services of a model that is recognised without a modalias or a product id.
fn uuids_alone(model: &str) -> Option<Vec<Uuid128>> {
    let cambridge =
        || (model == CAMBRIDGE_MODEL).then(|| [&[SPP_UUID][..], &QUALCOMM_UUIDS].concat());
    galaxy_uuids(model)
        .or_else(|| oppo_uuids(model))
        .or_else(cambridge)
        .or_else(|| xiaomi_uuids(model))
        .or_else(|| sennheiser_uuids(model))
        .or_else(|| vivo_uuids(model))
        .or_else(|| JBL_MODELS.iter().any(|m| m.name == model).then(Vec::new))
        .or_else(|| model_by_huawei_name(model).map(|_| vec![SPP_UUID]))
        // The name decides for a Jabra device: a fixture's `name` header has to be the model's.
        .or_else(|| {
            crate::jabra::model_by_name(model).map(|m| {
                let own = m.is_gaia().then_some(dc_protocol::jabra::gaia::GAIA_UUID);
                own.into_iter().chain([SPP_UUID]).collect()
            })
        })
        .or_else(|| edifier_uuids(model))
        .or_else(|| {
            // One name for two families: the later Pixel Buds are known by their service and are no model of the shared module.
            if model == PIXEL_MODEL {
                return Some(vec![GOOGLE_MAESTRO_UUID]);
            }
            crate::earbuds::model_by_name(model).map(|m| {
                match dc_protocol::earbuds::models::reach_of(m) {
                    dc_protocol::earbuds::models::Reach::Serial(service) => vec![service],
                    dc_protocol::earbuds::models::Reach::LowEnergy(_) => Vec::new(),
                }
            })
        })
}

/// Edifier devices are recognised by their serial service; the name then gives the model.
fn edifier_uuids(model: &str) -> Option<Vec<Uuid128>> {
    let known = EDIFIER_MODELS.iter().any(|m| m.name == model);
    (model == crate::edifier::FAMILY_LABEL || known).then(|| vec![EDIFIER_UUID])
}

/// Sennheiser devices are recognised by their service alone; the model is read from the model id
/// the fixture replays. The older ones are recognised by their name, so a fixture's `name` header has to be the model's.
fn sennheiser_uuids(model: &str) -> Option<Vec<Uuid128>> {
    if (SENNHEISER_MODELS.iter()).any(|m| m.name == model && m.is_nautilus()) {
        return Some(vec![dc_protocol::sennheiser::nautilus::NAUTILUS_UUID]);
    }
    if dc_protocol::sennheiser::older::model(model).is_some() {
        return Some(vec![dc_protocol::sennheiser::older::OLDER_UUID]);
    }
    let known = SENNHEISER_MODELS.iter().any(|m| m.name == model);
    (model == crate::sennheiser::FAMILY_LABEL || known).then(|| vec![SENNHEISER_UUID])
}

/// vivo and iQOO earbuds are recognised by their service and name, so a fixture's `name` header must
/// be the model name.
fn vivo_uuids(model: &str) -> Option<Vec<Uuid128>> {
    VIVO_MODELS
        .iter()
        .any(|m| m.name == model)
        .then(|| vec![VIVO_UUID])
}

/// Xiaomi and Redmi earbuds are recognised by their service alone; the model is read from the ids
/// the fixture replays.
fn xiaomi_uuids(model: &str) -> Option<Vec<Uuid128>> {
    (model == XIAOMI_FAMILY || XIAOMI_MODELS.iter().any(|m| m.name == model))
        .then(|| vec![XIAOMI_UUID])
}

/// The handshake challenge a Xiaomi fixture's first `out` line sends, if it has one: a manager
/// replaying the fixture must send the same one ([`ManagerConfig::xiaomi_challenge`]), or its
/// first write does not match and the replay closes the link.
#[must_use]
pub fn replay_challenge(fixture_text: &str) -> Option<[u8; 16]> {
    let fixture = parse(fixture_text).ok()?;
    let line = fixture.lines.iter().find(|l| l.dir == Dir::Out)?;
    let frame = decode_frame(&line.bytes).ok()?;
    if frame.kind != PHONE_REQUEST || frame.opcode != OP_CHALLENGE {
        return None;
    }
    // `01`, then the challenge.
    match frame.payload.as_slice() {
        [0x01, challenge @ ..] => challenge.try_into().ok(),
        _ => None,
    }
}

/// An OPPO-family device is recognised by its service alone; the model is read from the product id
/// the fixture replays.
fn oppo_uuids(model: &str) -> Option<Vec<Uuid128>> {
    (model == FAMILY_LABEL
        || all_models().any(|m| m.label() == model)
        || SPEAKERS.iter().any(|s| s.label == model))
    .then(|| vec![OPPO_UUID])
}

fn header_millis(
    fixture: &dc_transport::Fixture,
    header: &'static str,
) -> Result<Option<u64>, ReplayError> {
    fixture
        .header_value(header)
        .map(|value| {
            value
                .trim()
                .parse()
                .map_err(|_| ReplayError::BadHeaderNumber {
                    header,
                    value: value.to_owned(),
                })
        })
        .transpose()
}

/// One replayed device. When `gone_at_ms` is set, the first `open` starts a timer after which the
/// device goes away. The timer belongs to the device: dropping it (which the manager does when it
/// has shut down and nothing else holds the transport) ends the timer.
struct Replayed {
    inner: RecordedTransport,
    gone_at_ms: Option<u64>,
    armed: AtomicBool,
    /// Ends the timer; set once, when it starts.
    timer: OnceLock<AbortHandle>,
    /// What a test watches of the forgets.
    probe: Option<ForgetProbe>,
}

impl Drop for Replayed {
    fn drop(&mut self) {
        if let Some(timer) = self.timer.get() {
            timer.abort();
        }
    }
}

impl Transport for Replayed {
    fn paired_devices(&self) -> BoxFuture<'_, Result<Vec<PairedDevice>, TransportError>> {
        if self.service_gone() {
            return Box::pin(async { Err(TransportError::ServiceGone) });
        }
        self.inner.paired_devices()
    }

    fn open(
        &self,
        addr: BtAddr,
        profile: LinkProfile,
    ) -> BoxFuture<'_, Result<Link, TransportError>> {
        Box::pin(async move {
            let link = self.inner.open(addr, profile).await;
            if link.is_ok()
                && let Some(ms) = self.gone_at_ms
                && !self.armed.swap(true, Ordering::SeqCst)
            {
                let device = self.inner.clone();
                // `open` runs on the manager's runtime.
                let timer = tokio::spawn(async move {
                    tokio::time::sleep(Duration::from_millis(ms)).await;
                    device.set_connected(false);
                });
                // Set once, behind `armed`; ended by `Drop`, so the timer does not outlive the
                // manager.
                let _ = self.timer.set(timer.abort_handle());
            }
            link
        })
    }

    fn forget(&self, addr: BtAddr) -> BoxFuture<'_, Result<(), TransportError>> {
        if let Some(probe) = &self.probe {
            probe.calls.fetch_add(1, Ordering::SeqCst);
            if probe.refuse.load(Ordering::SeqCst) {
                return Box::pin(async { Err(TransportError::AdapterOff) });
            }
            if probe.keep_listed.load(Ordering::SeqCst) {
                return Box::pin(async { Ok(()) });
            }
        }
        self.inner.forget(addr)
    }

    fn connect(&self, addr: BtAddr) -> BoxFuture<'_, Result<(), TransportError>> {
        self.change_link(addr, true)
    }

    fn disconnect(&self, addr: BtAddr) -> BoxFuture<'_, Result<(), TransportError>> {
        self.change_link(addr, false)
    }

    fn events(&self) -> mpsc::Receiver<TransportEvent> {
        self.inner.events()
    }
}

/// The header `model` value that presents the device as Pixel Buds.
const PIXEL_MODEL: &str = dc_protocol::pixel::models::PIXEL_BUDS.name;

/// The UUIDs a Galaxy Buds model advertises: MEP, SPP and the first colour id the detector
/// resolves to that model (found by asking the detector itself, so there is no second table).
fn galaxy_uuids(model: &str) -> Option<Vec<Uuid128>> {
    let prefix = "d908aab5-7a90-4cbe-8641-86a553db";
    (0..=u16::MAX)
        .find_map(|id| {
            let uuids = vec![
                GALAXY_MEP_UUID,
                SPP_UUID,
                Uuid128::parse(&format!("{prefix}{id:04x}"))?,
            ];
            let facts = DeviceFacts {
                name: None,
                modalias: None,
                uuids: &uuids,
            };
            match_galaxy(&facts)
                .is_some_and(|m| m.model.name == model)
                .then_some(uuids)
        })
        // The T1 has no colour id we know: its name decides, so a fixture's `name` header has to be the model's.
        .or_else(|| {
            let uuids = vec![GALAXY_MEP_UUID, SPP_UUID];
            let facts = DeviceFacts {
                name: Some(model),
                modalias: None,
                uuids: &uuids,
            };
            match_galaxy(&facts)
                .is_some_and(|m| m.model.name == model)
                .then_some(uuids)
        })
}

fn first_addr(device: &Replayed) -> Option<BtAddr> {
    // `paired_devices` of a recorded transport is ready at once and lists exactly its device.
    let listed = futures_ready(device.paired_devices());
    listed.and_then(|l| l.into_iter().next()).map(|d| d.addr)
}

/// Polls a future once; `None` if it is not ready (never the case for a recorded listing).
fn futures_ready(
    mut future: BoxFuture<'_, Result<Vec<PairedDevice>, TransportError>>,
) -> Option<Vec<PairedDevice>> {
    let waker = std::task::Waker::noop();
    let mut cx = std::task::Context::from_waker(waker);
    match future.as_mut().poll(&mut cx) {
        std::task::Poll::Ready(result) => result.ok(),
        std::task::Poll::Pending => None,
    }
}

/// Several replayed devices behind one transport.
struct Many {
    devices: Vec<Replayed>,
}

impl Transport for Many {
    fn paired_devices(&self) -> BoxFuture<'_, Result<Vec<PairedDevice>, TransportError>> {
        Box::pin(async move {
            let mut all = Vec::new();
            for device in &self.devices {
                all.extend(device.paired_devices().await?);
            }
            Ok(all)
        })
    }

    fn open(
        &self,
        addr: BtAddr,
        profile: LinkProfile,
    ) -> BoxFuture<'_, Result<Link, TransportError>> {
        Box::pin(async move {
            for device in &self.devices {
                if device
                    .paired_devices()
                    .await?
                    .iter()
                    .any(|d| d.addr == addr)
                {
                    return device.open(addr, profile).await;
                }
            }
            Err(TransportError::NotPaired)
        })
    }

    fn forget(&self, addr: BtAddr) -> BoxFuture<'_, Result<(), TransportError>> {
        Box::pin(async move {
            for device in &self.devices {
                if device
                    .paired_devices()
                    .await?
                    .iter()
                    .any(|d| d.addr == addr)
                {
                    return device.forget(addr).await;
                }
            }
            Err(TransportError::NotPaired)
        })
    }

    fn connect(&self, addr: BtAddr) -> BoxFuture<'_, Result<(), TransportError>> {
        Box::pin(async move {
            for device in &self.devices {
                // A device with another address answers `NotPaired`.
                match device.connect(addr).await {
                    Err(TransportError::NotPaired) => {}
                    result => return result,
                }
            }
            Err(TransportError::NotPaired)
        })
    }

    fn disconnect(&self, addr: BtAddr) -> BoxFuture<'_, Result<(), TransportError>> {
        Box::pin(async move {
            for device in &self.devices {
                match device.disconnect(addr).await {
                    Err(TransportError::NotPaired) => {}
                    result => return result,
                }
            }
            Err(TransportError::NotPaired)
        })
    }

    /// Merges every device's events. Needs a tokio runtime to forward them; outside one the
    /// stream is empty.
    fn events(&self) -> mpsc::Receiver<TransportEvent> {
        let (tx, rx) = mpsc::channel(16);
        if let Ok(runtime) = Handle::try_current() {
            for device in &self.devices {
                let mut inner = device.events();
                let tx = tx.clone();
                runtime.spawn(async move {
                    while let Some(event) = inner.recv().await {
                        if tx.send(event).await.is_err() {
                            break;
                        }
                    }
                });
            }
        }
        rx
    }
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::unwrap_used,
        reason = "tests unwrap results the fixtures guarantee"
    )]

    use dc_protocol::model::{SONY_V2_UUID, Uuid128};

    use super::*;

    fn advertised(text: &str) -> Vec<Uuid128> {
        let device = replayed_device(text, ReplayOptions::default()).unwrap();
        futures_ready(device.paired_devices())
            .unwrap()
            .remove(0)
            .uuids
    }

    // derived-upstream: boseBudsConfig.js BoseBudsModelList (`QC35SE.js` id 4020, the QuietComfort
    // 35 II), c7d169b; the modalias form is `v009Ep<id>d` (boseBudsDevice.js).
    #[test]
    fn replay_model_header_resolves_bose() {
        let text = "# model: QuietComfort 35 II\n# address: 02:00:00:00:00:01\n";
        let device = replayed_device(text, ReplayOptions::default()).unwrap();
        let listed = futures_ready(device.paired_devices()).unwrap().remove(0);
        assert_eq!(listed.uuids, vec![dc_protocol::model::BOSE_UUID, SPP_UUID]);
        assert_eq!(
            listed.modalias.as_deref(),
            Some("bluetooth:v009Ep4020d0000")
        );
    }

    // The `model` header of a Nothing or CMF model presents the vendor UUID (plan task 6).
    #[test]
    fn replay_header_presents_nothing_uuid() {
        let text = "# model: Nothing Ear\n# address: 02:00:00:00:00:21\n";
        assert_eq!(advertised(text), vec![NOTHING_UUID]);
        let cmf = "# model: CMF Buds 2 Plus\n# address: 02:00:00:00:00:21\n";
        assert_eq!(advertised(cmf), vec![NOTHING_UUID]);
    }

    // plan Task 5 (ours): `protocol: gfps` with no model advertises the Fast Pair UUID only
    #[test]
    fn gfps_protocol_header_gives_the_fast_pair_uuid() {
        let text = "# protocol: gfps\n# address: 02:00:00:00:00:01\n";
        assert_eq!(advertised(text), vec![GFPS_UUID]);
        let with_model = "# protocol: gfps\n# model: WH-1000XM4\n# address: 02:00:00:00:00:01\n";
        assert!(replayed_device(with_model, ReplayOptions::default()).is_err());
        let other = "# protocol: v3\n# address: 02:00:00:00:00:01\n";
        assert_eq!(
            replayed_device(other, ReplayOptions::default()).err(),
            Some(ReplayError::Fixture(
                "protocol must be v2 when present".to_owned()
            ))
        );
    }

    #[test]
    fn pixel_fixture_header_presents_maestro() {
        // The Maestro service is what makes a device a Pixel (dc_protocol::pixel, c7d169b).
        let text = "# model: Pixel Buds\n# address: 02:00:00:00:00:01\n";
        assert_eq!(advertised(text), vec![GOOGLE_MAESTRO_UUID]);
    }
    // The family is recognised by its service alone; a fixture names the model it replays.
    #[test]
    fn model_header_realme_buds_air_7_advertises_oppo_uuid() {
        for model in ["Realme Buds Air 7", FAMILY_LABEL] {
            let text = format!("# model: {model}\n# address: 02:00:00:00:00:01\n");
            assert_eq!(advertised(&text), vec![OPPO_UUID], "{model}");
        }
    }

    #[test]
    fn replay_protocol_header_selects_v2() {
        let v2 = "# protocol: v2\n# model: WH-1000XM5\n# address: 02:00:00:00:00:01\n";
        assert_eq!(advertised(v2), vec![SONY_V2_UUID]);
        let v1 = "# model: WH-1000XM4\n# address: 02:00:00:00:00:01\n";
        assert_eq!(advertised(v1), vec![SONY_V1_UUID]);
        let bad = "# protocol: v1\n# model: WH-1000XM5\n# address: 02:00:00:00:00:01\n";
        assert_eq!(
            replayed_device(bad, ReplayOptions::default()).err(),
            Some(ReplayError::Fixture(
                "protocol must be v2 when present".to_owned()
            ))
        );
    }
}

pub use dc_protocol::model::{
    GALAXY_MEP_UUID, GOOGLE_MAESTRO_UUID, SONY_V2_UUID, SPP_UUID, Uuid128,
};
/// A 128-bit service UUID (`PairStep::Uuids`), and the Galaxy and serial-port UUIDs a script lists.
/// A Bluetooth address, as a script names a device, and a device listed as paired from the start
/// (`RadioScript::paired`).
pub use dc_transport::{BtAddr, PairedDevice};

#[cfg(feature = "fake-radio")]
mod radio;
mod soundcore;

#[cfg(feature = "fake-radio")]
pub use radio::{
    AdapterState, Expect, FakeRadio, Nearby, PairError, PairScript, PairStep, RadioScript,
    ScanEvent, radio,
};
pub use soundcore::soundcore_state;

/// What a [`relay`] does to the pairing's events and to the paired-device list.
#[cfg(feature = "fake-radio")]
#[derive(Debug, Default, Clone, Copy)]
pub struct RelayOpts {
    /// Close the events right after `Bonded`, with no `Done`: the backend's channel ends early.
    pub close_after_bonded: bool,
    /// The paired-device list never shows this address, as if the manager could not list it.
    pub hidden: Option<BtAddr>,
}

/// A transport that is `radio` with its pairing events passed through [`RelayOpts`]. A front end's
/// tests use it for a pairing the radio script cannot end by itself (rule C1: no `dc-transport`
/// import). It swaps the session's event receiver, the one public seam a wrapper has.
#[cfg(feature = "fake-radio")]
#[must_use]
pub fn relay(radio: &Arc<FakeRadio>, opts: RelayOpts) -> Arc<dyn Transport> {
    Arc::new(relay_impl::Relay {
        inner: Arc::clone(radio),
        opts,
    })
}

#[cfg(feature = "fake-radio")]
mod relay_impl {
    use std::sync::Arc;

    use dc_transport::{
        BoxFuture, BtAddr, FakeRadio, Link, LinkProfile, PairError, PairEvent, PairSession,
        PairedDevice, ScanSession, Transport, TransportError, TransportEvent,
    };
    use tokio::sync::mpsc;

    use super::RelayOpts;

    /// The wrapper behind [`super::relay`].
    pub(super) struct Relay {
        pub(super) inner: Arc<FakeRadio>,
        pub(super) opts: RelayOpts,
    }

    impl Transport for Relay {
        fn paired_devices(&self) -> BoxFuture<'_, Result<Vec<PairedDevice>, TransportError>> {
            Box::pin(async move {
                let mut list = self.inner.paired_devices().await?;
                list.retain(|d| Some(d.addr) != self.opts.hidden);
                Ok(list)
            })
        }
        fn open(&self, a: BtAddr, p: LinkProfile) -> BoxFuture<'_, Result<Link, TransportError>> {
            self.inner.open(a, p)
        }
        fn forget(&self, a: BtAddr) -> BoxFuture<'_, Result<(), TransportError>> {
            self.inner.forget(a)
        }
        fn events(&self) -> mpsc::Receiver<TransportEvent> {
            self.inner.events()
        }
        fn scan(&self) -> BoxFuture<'_, ScanSession> {
            self.inner.scan()
        }
        fn pair(&self, a: BtAddr) -> BoxFuture<'_, Result<PairSession, PairError>> {
            Box::pin(async move {
                let mut session = self.inner.pair(a).await?;
                let (tx, rx) = mpsc::channel(16);
                let mut source = std::mem::replace(&mut session.events, rx);
                let close = self.opts.close_after_bonded;
                tokio::spawn(async move {
                    while let Some(event) = source.recv().await {
                        let bonded = matches!(event, PairEvent::Bonded);
                        if tx.send(event).await.is_err() || (bonded && close) {
                            return;
                        }
                    }
                });
                Ok(session)
            })
        }
    }
}

/// The environment variable that keeps the system Bluetooth service out of reach of
/// [`DeviceManager::start_system`] in a `testing` build: when it is set, starting fails as if the
/// service could not be reached, and no system Bluetooth call is made. Release builds do not
/// carry the `testing` feature, so they never read it.
pub const NO_SYSTEM_BLUETOOTH_ENV: &str = "DC_TEST_NO_SYSTEM_BLUETOOTH";

/// The error [`DeviceManager::start_system`] gives while [`NO_SYSTEM_BLUETOOTH_ENV`] is set.
pub(crate) fn system_bluetooth_withheld() -> Option<TransportError> {
    std::env::var_os(NO_SYSTEM_BLUETOOTH_ENV).map(|_| {
        TransportError::Os(format!(
            "the system Bluetooth service is out of reach (test seam {NO_SYSTEM_BLUETOOTH_ENV})"
        ))
    })
}

/// A [`BluetoothAddress`](crate::BluetoothAddress) made from its six bytes, for a front end's
/// tests of a page that shows one (the manager is the only other source,
/// [`DeviceManager::address`](crate::DeviceManager::address)). Use fictional addresses (`02:00:00:xx:xx:xx`, rule E8).
#[must_use]
pub fn address(bytes: [u8; 6]) -> crate::BluetoothAddress {
    crate::BluetoothAddress::new(dc_transport::BtAddr(bytes))
}
