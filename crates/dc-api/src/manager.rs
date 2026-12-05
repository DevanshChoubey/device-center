//! The device manager: lists paired devices, matches them to models, runs one session per
//! connected device, reconnects, and answers front ends without ever blocking them (rule D1).
//!
//! Threads and tasks:
//! - [`DeviceManager::start`] builds a multi-thread tokio runtime (2 workers) and a `dc-api`
//!   thread that drives the manager task on it. When the manager task ends (after
//!   [`DeviceManager::shutdown`] or a drop) that thread drops the runtime, outside any async
//!   context.
//! - The manager task lists paired devices at start and again on every [`TransportEvent`]
//!   (events only say "look again"; the listing is the truth). It owns one supervisor task per
//!   connected Sony v1, Sony v2 or Galaxy Buds device whose model has a ported session.
//! - A supervisor opens the control channel, runs the session, and after a drop or a busy
//!   channel reopens it on the backoff schedule, while the OS still reports the device connected.
//! - Front-end calls only take a short `std` mutex, read `watch` values and `try_send` to a
//!   session; they never wait on the device.
//!
//! Link states a Sony v1, Sony v2 or Galaxy device goes through: `NotConnected` → `Connecting` →
//! `Connected` (session running) → on a drop `Lost { at }` (set by the session), immediately
//! replaced by `Reconnecting { lost_at: at }` if the OS still reports the device connected, or left as
//! `Lost` if not. A busy control channel shows `Connected` (audio is connected) with every
//! reading `Error(ControlChannelBusy)`.

use std::collections::BTreeMap;
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use dc_core::{Brand, Clock, DeviceClass, DeviceId, LinkState, ReadError, Reading, Timestamp};
use dc_protocol::airpods::models::{AirpodsMatch, AirpodsModel, match_airpods};
use dc_protocol::bose::models::{BoseMatch, BoseModel};
use dc_protocol::cambridge::models::CambridgeMatch;
use dc_protocol::edifier::models::is_edifier;
use dc_protocol::galaxy::models::{GalaxyMatch, GalaxyModel};
use dc_protocol::gfps::recognise::match_gfps;
use dc_protocol::model::{
    DeviceFacts, Family, MatchResult, ModelEntry, ModelMatch, OPPO_UUID, Uuid128, match_device,
};
use dc_protocol::nothing::models::{NOTHING_UUID, NothingModel, is_nothing, model_by_name};
use dc_protocol::oppo::models::FAMILY_LABEL;
use dc_protocol::pixel::models::{PixelModel, match_pixel};
use dc_protocol::sennheiser::models::is_sennheiser;
use dc_protocol::soundcore::guard::model_off;
use dc_protocol::soundcore::models::{SoundcoreMatch, SoundcoreModel, match_soundcore};
use dc_protocol::xiaomi::models::is_xiaomi;
use dc_transport::{BtAddr, PairedDevice, Transport, TransportError};
use tokio::runtime::Handle;
use tokio::sync::{mpsc, oneshot, watch};
use tokio::task::JoinSet;
use tracing::{debug, info, info_span, warn};

use crate::airpods::airpods_unreadable;
use crate::bose_snapshot::{bose_unreadable, has_settings};
use crate::cambridge::{MODEL, cambridge_unreadable};
use crate::confirm::{Confirmation, FORGET_EFFECT, PairConfirmation};
use crate::device_id::device_id;
use crate::edifier::edifier_unreadable;
use crate::events::{DeviceEvent, Hub};
use crate::frames::{FrameSink, PROTOCOL_GFPS, PROTOCOL_V2, Tap, bose_of, cambridge_of, galaxy_of};
use crate::galaxy_snapshot::{galaxy_unreadable, has_session};
use crate::gfps_snapshot::{gfps_snapshot, gfps_unreadable};
use crate::nothing::nothing_unreadable;
use crate::oppo::oppo_unreadable;
use crate::pairing::{self, Pairing};
use crate::pixel_snapshot::pixel_unreadable;
use crate::scan::Scan;
use crate::sennheiser::sennheiser_unreadable;
use crate::session::SessionCommand;
use crate::snapshot::{SettingsSupport, listening_modes_of};
use crate::soundcore::soundcore_unreadable;
use crate::ticket::{Completer, Repaint, Ticket};
use crate::xiaomi::xiaomi_unreadable;
use crate::{ApiError, DeviceSnapshot, Setting, WriteOutcome};

mod link_change;
mod start;
mod supervisor;

pub use link_change::LinkChange;
pub use start::SYSTEM_START_TIMEOUT;

/// The default reconnect backoff, in milliseconds; the last delay repeats.
pub const DEFAULT_BACKOFF_MS: [u64; 5] = [1000, 2000, 5000, 10_000, 30_000];

/// The shortest reconnect delay, in milliseconds: a shorter configured delay is raised to this,
/// so a reopen never runs in a busy loop (rule D9).
const MIN_BACKOFF_MS: u64 = 100;

const NOT_RECOGNISED: &str = "this device's model is not recognised";
/// Refusal for a Galaxy Buds model whose protocol layout is not ported.
const GALAXY_NOT_PORTED: &str = "this Galaxy Buds model's protocol is not ported yet";

/// How the manager runs.
#[derive(Clone, PartialEq, Eq)]
pub struct ManagerConfig {
    /// The key device ids are derived with (see [`load_or_create_id_key`]).
    ///
    /// [`load_or_create_id_key`]: crate::load_or_create_id_key
    pub id_key: [u8; 32],
    /// Delays before each reopen attempt, in milliseconds; the last one repeats, and the
    /// schedule starts over after a successful init. Empty means [`DEFAULT_BACKOFF_MS`]. A delay
    /// below 100 ms is raised to 100 ms, so a reopen never runs in a busy loop.
    pub reconnect_backoff_ms: Vec<u64>,
    /// Where every raw chunk of every control-channel link goes, if anywhere (for
    /// `dcx --trace-frames` and `dcx record`; see [`frames`](crate::frames)). `None` by default:
    /// raw frames are never logged unless asked for (rule D8).
    pub frames: Option<FrameSink>,
    /// The challenge a Xiaomi session sends in its handshake. `None` by default: a fresh random
    /// one on every link. Replays fix it, so the recorded answer matches (see
    /// [`testing::replay_challenge`](crate::testing::replay_challenge)).
    pub xiaomi_challenge: Option<[u8; 16]>,
}

impl ManagerConfig {
    /// A configuration with this key and the default backoff.
    pub fn new(id_key: [u8; 32]) -> Self {
        Self {
            id_key,
            reconnect_backoff_ms: DEFAULT_BACKOFF_MS.to_vec(),
            frames: None,
            xiaomi_challenge: None,
        }
    }

    /// The delay before reopen attempt `attempt` (0-based), at least `MIN_BACKOFF_MS`.
    pub(crate) fn backoff_ms(&self, attempt: usize) -> u64 {
        let schedule = if self.reconnect_backoff_ms.is_empty() {
            &DEFAULT_BACKOFF_MS[..]
        } else {
            &self.reconnect_backoff_ms[..]
        };
        schedule
            .get(attempt)
            .or(schedule.last())
            .copied()
            .unwrap_or(1000)
            .max(MIN_BACKOFF_MS)
    }
}

impl fmt::Debug for ManagerConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ManagerConfig")
            .field("id_key", &"<hidden>")
            .field("reconnect_backoff_ms", &self.reconnect_backoff_ms)
            .field("frames", &self.frames)
            .field(
                "xiaomi_challenge",
                &self.xiaomi_challenge.map(|_| "<fixed>"),
            )
            .finish()
    }
}

/// What the model table says about a paired device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    /// No Sony UUID, or no table entry matches.
    NotRecognised,
    /// The UUIDs of a maker we know, but the OS has not reported the modalias (or the name, when that
    /// decides) yet (re-checked on every event).
    NeedsModalias,
    /// A Sony protocol v2 model: a session can run.
    SonyV2 {
        model: &'static ModelEntry,
        profile: Uuid128,
    },
    /// A Sony protocol v1 model: a session can run.
    SonyV1 {
        model: &'static ModelEntry,
        profile: Uuid128,
    },
    /// A Galaxy Buds model, recognised by UUID and name (never by modalias). A session runs only
    /// for a layout that is ported.
    Galaxy(&'static GalaxyModel, Uuid128),
    /// A Pixel Buds device, recognised by the Maestro service UUID alone.
    Pixel(&'static PixelModel),
    /// A Nothing or CMF device, recognised by its vendor UUID (never by name; the name only gives
    /// a model to show until the device reports its own model id). A session always runs.
    Nothing {
        /// The model the device name points at, if any.
        by_name: Option<&'static NothingModel>,
        /// The RFCOMM service the control channel is on.
        profile: Uuid128,
    },
    /// An Anker Soundcore model, recognised by its vendor UUID (never by name).
    Soundcore(&'static SoundcoreModel, Uuid128),
    /// A Bose model, recognised by its two UUIDs and the product id in the modalias.
    Bose(&'static BoseModel),
    /// A device that advertises the Google Fast Pair message stream and that no brand module
    /// claims (the last fallback, `not_recognised_or_gfps`). The UUID is the service the session
    /// opens.
    Gfps(Uuid128),
    /// An OPPO-family device (`OnePlus`, Realme), recognised by its service UUID alone. The model
    /// comes from the product id its session reads.
    Oppo { profile: Uuid128 },
    /// A Melomania A100, recognised by its UUIDs and name.
    Cambridge,
    /// Xiaomi or Redmi earbuds, recognised by their service UUID alone. The model comes from the
    /// vendor and product id their session reads.
    Xiaomi,
    /// A Sennheiser device, recognised by its control service alone and only when no other family
    /// claims the device. The model comes from the model id its session reads.
    Sennheiser,
    /// AirPods or Beats, recognised by the Apple accessory service and the Apple product id in the
    /// modalias.
    Airpods(&'static AirpodsModel),
    /// Edifier earbuds, recognised by Edifier's serial service alone; the families matched before
    /// it in [`Kind::of`] still win. The model is not known.
    Edifier,
}

impl Kind {
    pub(crate) fn of(device: &PairedDevice) -> Self {
        // Galaxy first, with the same facts and the same call as the frame tap, so a device is
        // never opened as Galaxy and recorded with another scrubber. The reverse is not
        // guaranteed: a stale tap entry can leave a non-Galaxy device recorded with a not-masked
        // warning (each unframed run counts as unmasked >= 1).
        if let Some(GalaxyMatch { model, profile }) = galaxy_of(device) {
            return Self::Galaxy(model, profile);
        }
        match bose_of(device) {
            Some(BoseMatch::Model(model)) => return Self::Bose(model),
            Some(BoseMatch::NeedsModalias) => return Self::NeedsModalias,
            None => {}
        }
        // The Apple accessory service with an Apple product id of the table decides before every
        // later family, Fast Pair included: Beats that also list Fast Pair are opened as Beats.
        let facts = DeviceFacts {
            name: device.name.as_deref(),
            modalias: device.modalias.as_deref(),
            uuids: &device.uuids,
        };
        match match_airpods(&facts) {
            Some(AirpodsMatch::Model(model)) => return Self::Airpods(model),
            Some(AirpodsMatch::NeedsModalias) => return Self::NeedsModalias,
            None => {}
        }
        // The Nothing vendor service decides before the Sony table and so before Fast Pair
        // (owner ruling 5).
        if is_nothing(&device.uuids) {
            return Self::Nothing {
                by_name: device.name.as_deref().and_then(model_by_name),
                profile: NOTHING_UUID,
            };
        }
        let facts = DeviceFacts {
            name: device.name.as_deref(),
            modalias: device.modalias.as_deref(),
            uuids: &device.uuids,
        };
        // Pixel before Sony: the Maestro service is the whole of its match.
        if let Some(model) = match_pixel(&facts) {
            return Self::Pixel(model);
        }
        // Soundcore wins over every later family, Sony included, and so over a Fast Pair match.
        if let Some(SoundcoreMatch { model, profile }) = match_soundcore(&facts) {
            return Self::Soundcore(model, profile);
        }
        // The OPPO family wins over every later family (and so over a Fast Pair match).
        if device.uuids.contains(&OPPO_UUID) {
            return Self::Oppo { profile: OPPO_UUID };
        }
        match cambridge_of(device) {
            Some(CambridgeMatch::A100) => return Self::Cambridge,
            Some(CambridgeMatch::NeedsName) => return Self::NeedsModalias,
            None => {}
        }
        // The Xiaomi service wins over the Sony table and so over a Fast Pair match.
        if is_xiaomi(&facts) {
            return Self::Xiaomi;
        }
        // Edifier's serial service is Edifier's alone; it wins over the Sony table and Fast Pair.
        if is_edifier(&facts) {
            return Self::Edifier;
        }
        match match_device(&facts) {
            // Sennheiser comes after every other family, Sony included: a device of another maker
            // that also has its service is never opened as Sennheiser. It still wins over Fast Pair.
            MatchResult::NotSupported if is_sennheiser(&device.uuids) => Self::Sennheiser,
            MatchResult::NotSupported => Self::not_recognised_or_gfps(device),
            MatchResult::NeedsModalias => Self::NeedsModalias,
            MatchResult::Matched(ModelMatch {
                model,
                family: Family::SonyV2,
                profile_uuid,
            }) => Self::SonyV2 {
                model,
                profile: profile_uuid,
            },
            MatchResult::Matched(ModelMatch {
                model,
                family: Family::SonyV1,
                profile_uuid,
            }) => Self::SonyV1 {
                model,
                profile: profile_uuid,
            },
        }
    }

    /// The last fallback: a device no brand module claims is Fast Pair if it advertises the
    /// message stream (and not the Pixel Buds Maestro UUID), else not recognised. A brand
    /// module always wins over Fast Pair, so this is asked only after every brand said no.
    fn not_recognised_or_gfps(device: &PairedDevice) -> Self {
        let facts = DeviceFacts {
            name: device.name.as_deref(),
            modalias: device.modalias.as_deref(),
            uuids: &device.uuids,
        };
        match match_gfps(&facts) {
            Some(service) => Self::Gfps(service),
            None => Self::NotRecognised,
        }
    }

    /// Every reading of a device of this kind becomes unreadable because it is not connected,
    /// except what the model lacks or cannot be recognised for (those say why, as at listing).
    fn unreadable(self, s: &mut DeviceSnapshot) {
        match self {
            Self::NotRecognised | Self::NeedsModalias => {}
            Self::SonyV1 { model, .. } | Self::SonyV2 { model, .. } => {
                crate::session::sony_v1::unreadable(s, model, &ReadError::NotConnected);
            }
            Self::Galaxy(model, _) => galaxy_unreadable(s, model, &ReadError::NotConnected),
            Self::Pixel(model) => pixel_unreadable(s, model, &ReadError::NotConnected),
            Self::Nothing { by_name, .. } => {
                nothing_unreadable(s, by_name, &ReadError::NotConnected);
            }
            Self::Soundcore(model, _) => soundcore_unreadable(s, model, &ReadError::NotConnected),
            Self::Bose(model) => bose_unreadable(s, model, &ReadError::NotConnected),
            Self::Gfps(_) => gfps_unreadable(s, &ReadError::NotConnected),
            Self::Oppo { .. } => oppo_unreadable(s, &ReadError::NotConnected),
            Self::Cambridge => cambridge_unreadable(s, &ReadError::NotConnected),
            Self::Xiaomi => xiaomi_unreadable(s, &ReadError::NotConnected),
            Self::Sennheiser => sennheiser_unreadable(s, &ReadError::NotConnected),
            Self::Airpods(model) => airpods_unreadable(s, model, &ReadError::NotConnected),
            Self::Edifier => edifier_unreadable(s, &ReadError::NotConnected),
        }
    }

    /// The snapshot of a device of this kind that has no session: model readings, and the link
    /// as the OS reports it (`connected_since` is when it was first seen connected).
    fn snapshot(
        self,
        id: DeviceId,
        name: Option<String>,
        connected_since: Option<Timestamp>,
    ) -> DeviceSnapshot {
        let link = connected_since.map_or(LinkState::NotConnected { last_seen: None }, |since| {
            LinkState::Connected { since }
        });
        match self {
            Self::NotRecognised | Self::NeedsModalias => not_recognised_snapshot(id, name, link),
            // The supervisor takes the link from here once the device is connected.
            Self::SonyV1 { model, .. } => {
                let mut s =
                    DeviceSnapshot::not_connected(id, name, Some(model.name), Some(model.class));
                s.brand = Some(Brand::Sony);
                s.parts = model.parts;
                s.listening_modes = listening_modes_of(&model.caps);
                s
            }
            // The brand and parts only: dc-api reads and writes a v2 device (the CLI confirms it),
            // but the approved mock has no v2 screens or mode list, so a front end draws its
            // readings and no control.
            Self::SonyV2 { model, .. } => {
                let mut s =
                    DeviceSnapshot::not_connected(id, name, Some(model.name), Some(model.class));
                s.brand = Some(Brand::Sony);
                s.parts = model.parts;
                s.settings = SettingsSupport::CliOnly;
                s
            }
            Self::Nothing { by_name, .. } => {
                let mut s = DeviceSnapshot::not_connected(
                    id,
                    name,
                    by_name.map(|m| m.name),
                    by_name.map(crate::nothing::class_of),
                );
                s.brand = Some(Brand::Nothing);
                nothing_unreadable(&mut s, by_name, &ReadError::NotConnected);
                s.settings = SettingsSupport::CliOnly;
                s
            }
            Self::Soundcore(model, _) => soundcore_listed(id, name, model, link),
            Self::Bose(model) => bose_listed(id, name, model),
            Self::Oppo { .. } => oppo_listed(id, name),
            Self::Cambridge => cambridge_listed(id, name),
            Self::Xiaomi => xiaomi_listed(id, name),
            Self::Sennheiser => sennheiser_listed(id, name),
            Self::Airpods(model) => airpods_listed(id, name, model),
            Self::Edifier => edifier_listed(id, name),
            Self::Galaxy(model, _) => {
                let mut s = DeviceSnapshot::not_connected(
                    id,
                    name,
                    Some(model.name),
                    Some(DeviceClass::Earbuds),
                );
                s.brand = Some(Brand::Samsung);
                galaxy_unreadable(&mut s, model, &ReadError::NotConnected);
                s.settings = if has_session(model) {
                    SettingsSupport::CliOnly
                } else {
                    SettingsSupport::NotSupported
                };
                // Without a session nothing else follows the link; with one, the supervisor does.
                if !has_session(model) {
                    s.link = link;
                }
                s
            }
            // The brand, model and parts; the supervisor takes the link from here once the device
            // is connected. The CLI reads and writes it; the approved mock has no Pixel screens.
            Self::Pixel(model) => {
                let mut s =
                    DeviceSnapshot::not_connected(id, name, Some(model.name), Some(model.class));
                s.brand = Some(Brand::Google);
                pixel_unreadable(&mut s, model, &ReadError::NotConnected);
                s.settings = SettingsSupport::CliOnly;
                s
            }
            // The supervisor takes the link from here once the device is connected.
            Self::Gfps(_) => gfps_snapshot(id, name),
        }
    }
}

/// The snapshot of an OPPO-family device when it is first listed. The session fills in the model
/// and brand from the product id; until then the family label stands in, with no brand.
fn oppo_listed(id: DeviceId, name: Option<String>) -> DeviceSnapshot {
    let mut s =
        DeviceSnapshot::not_connected(id, name, Some(FAMILY_LABEL), Some(DeviceClass::Earbuds));
    oppo_unreadable(&mut s, &ReadError::NotConnected);
    s.settings = SettingsSupport::CliOnly;
    s
}

/// The snapshot of a Melomania A100 when it is first listed.
fn cambridge_listed(id: DeviceId, name: Option<String>) -> DeviceSnapshot {
    let mut s = DeviceSnapshot::not_connected(id, name, Some(MODEL), Some(DeviceClass::Earbuds));
    s.brand = Some(Brand::CambridgeAudio);
    cambridge_unreadable(&mut s, &ReadError::NotConnected);
    s.settings = SettingsSupport::CliOnly;
    s
}

/// The snapshot of Xiaomi or Redmi earbuds when they are first listed. The session fills in the
/// model from the ids the earbuds report; until then the family label stands in.
fn xiaomi_listed(id: DeviceId, name: Option<String>) -> DeviceSnapshot {
    let mut s = DeviceSnapshot::not_connected(
        id,
        name,
        Some(crate::xiaomi::FAMILY_LABEL),
        Some(DeviceClass::Earbuds),
    );
    s.brand = Some(Brand::Xiaomi);
    xiaomi_unreadable(&mut s, &ReadError::NotConnected);
    s.settings = SettingsSupport::CliOnly;
    s
}

/// The snapshot of a Sennheiser device when it is first listed. The session fills in the model,
/// its class and parts from the model id; until then the family label stands in.
fn sennheiser_listed(id: DeviceId, name: Option<String>) -> DeviceSnapshot {
    let mut s =
        DeviceSnapshot::not_connected(id, name, Some(crate::sennheiser::FAMILY_LABEL), None);
    s.brand = Some(Brand::Sennheiser);
    sennheiser_unreadable(&mut s, &ReadError::NotConnected);
    s.settings = SettingsSupport::ReadingsOnly;
    s
}

/// The snapshot of an AirPods or Beats device when it is first listed.
fn airpods_listed(
    id: DeviceId,
    name: Option<String>,
    model: &'static AirpodsModel,
) -> DeviceSnapshot {
    let mut s = DeviceSnapshot::not_connected(
        id,
        name,
        Some(model.name),
        Some(crate::airpods::class(model)),
    );
    s.brand = Some(Brand::Apple);
    airpods_unreadable(&mut s, model, &ReadError::NotConnected);
    s.settings = crate::airpods::settings_support(model);
    s
}

/// The snapshot of a Bose device when it is first listed: settings in the CLI when the model has
/// any, readings only otherwise.
fn bose_listed(id: DeviceId, name: Option<String>, model: &'static BoseModel) -> DeviceSnapshot {
    let mut s = DeviceSnapshot::not_connected(id, name, Some(model.name), Some(model.class));
    s.brand = Some(Brand::Bose);
    bose_unreadable(&mut s, model, &ReadError::NotConnected);
    s.settings = if has_settings(model) {
        SettingsSupport::CliOnly
    } else {
        SettingsSupport::ReadingsOnly
    };
    s
}

/// The snapshot of Edifier earbuds when they are first listed. The model is not known; the family
/// label stands in.
fn edifier_listed(id: DeviceId, name: Option<String>) -> DeviceSnapshot {
    let mut s = DeviceSnapshot::not_connected(id, name, Some(crate::edifier::FAMILY_LABEL), None);
    s.brand = Some(Brand::Edifier);
    edifier_unreadable(&mut s, &ReadError::NotConnected);
    s.settings = SettingsSupport::CliOnly;
    s
}

/// The snapshot of a Soundcore device when it is first listed.
fn soundcore_listed(
    id: DeviceId,
    name: Option<String>,
    model: &SoundcoreModel,
    link: LinkState,
) -> DeviceSnapshot {
    let mut s =
        DeviceSnapshot::not_connected(id, name, Some(model.name), Some(DeviceClass::Earbuds));
    s.brand = Some(Brand::Soundcore);
    soundcore_unreadable(&mut s, model, &ReadError::NotConnected);
    s.settings = if model_off(model).is_some() {
        // Without a session nothing else follows the link.
        s.link = link;
        SettingsSupport::NotSupported
    } else {
        SettingsSupport::CliOnly
    };
    s
}

/// A transport error for logs: its kind only. `Os` text can carry OS device paths, which hold
/// the address (rule D7), so it is never logged.
pub(crate) fn error_kind(error: &TransportError) -> &'static str {
    match error {
        TransportError::AdapterMissing => "adapter missing",
        TransportError::AdapterOff => "adapter off",
        TransportError::NotPaired => "not paired",
        TransportError::NotConnected => "not connected",
        TransportError::ProfileBusy => "profile busy",
        TransportError::Timeout => "timeout",
        TransportError::NotOnThisPlatform => "not on this platform",
        TransportError::ServiceNotFound => "no such control channel",
        TransportError::Os(_) => "OS Bluetooth stack error",
    }
}

/// Resolves once the manager is shutting down (or its handle is gone).
pub(crate) async fn cancelled(cancel: &mut watch::Receiver<bool>) {
    let _ = cancel.wait_for(|c| *c).await;
}

/// `work`'s output, or `None` if the manager shuts down first (`work` is then dropped).
pub(crate) async fn or_cancelled<T>(
    cancel: &mut watch::Receiver<bool>,
    work: impl Future<Output = T>,
) -> Option<T> {
    tokio::select! {
        biased;
        () = cancelled(cancel) => None,
        out = work => Some(out),
    }
}

/// Who holds a Sony v1, Sony v2 or Galaxy device's control channel right now.
#[derive(Debug)]
pub(crate) enum Control {
    /// No session: not connected, connecting, or waiting to reconnect.
    Idle,
    /// Another program holds the channel.
    Busy,
    /// A session runs; requests go here.
    Session(mpsc::Sender<SessionCommand>),
}

struct Entry {
    addr: BtAddr,
    kind: Kind,
    state: watch::Sender<DeviceSnapshot>,
    control: Control,
    /// Whether the OS reported the device connected at the last listing.
    os_connected: watch::Sender<bool>,
    supervised: bool,
    /// Connecting and disconnecting it on request.
    link: link_change::LinkRequests,
}

/// State shared by the manager task, the supervisors and the front-end handle.
pub(crate) struct Shared {
    devices: Mutex<BTreeMap<DeviceId, Entry>>,
    hub: Arc<Hub>,
    repaint: Repaint,
    runtime: Handle,
    clock: Clock,
    transport: Arc<dyn Transport>,
    config: ManagerConfig,
    cancel: watch::Sender<bool>,
    listed: watch::Sender<Option<Result<(), ApiError>>>,
    /// Set when something the transport's own events may not report has changed the paired
    /// devices (a forget): the manager task lists them again. A permit is kept, so a request made
    /// before the task waits is not lost.
    relist: tokio::sync::Notify,
    /// The live scan and the single pairing slot.
    scans: Mutex<crate::scan::Registry>,
}

impl Shared {
    fn devices(&self) -> MutexGuard<'_, BTreeMap<DeviceId, Entry>> {
        self.devices.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Sets the control state of device `id`, if it is still the entry whose snapshot is
    /// `state` (a device removed and listed again is a new entry its old supervisor never
    /// touches).
    pub(crate) fn set_control(
        &self,
        id: DeviceId,
        state: &watch::Sender<DeviceSnapshot>,
        control: Control,
    ) {
        if let Some(entry) = self.devices().get_mut(&id)
            && entry.state.same_channel(state)
        {
            entry.control = control;
        }
    }

    /// Whether the OS reports `addr` connected right now (asked directly; a failed listing
    /// counts as not connected).
    pub(crate) async fn os_connected(&self, addr: BtAddr) -> bool {
        match self.transport.paired_devices().await {
            Ok(list) => list.iter().any(|d| d.addr == addr && d.connected),
            Err(error) => {
                debug!(error = error_kind(&error), "listing paired devices failed");
                false
            }
        }
    }

    pub(crate) fn scans(&self) -> MutexGuard<'_, crate::scan::Registry> {
        self.scans.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn runtime(&self) -> &Handle {
        &self.runtime
    }

    pub(crate) fn repaint(&self) -> &Repaint {
        &self.repaint
    }

    /// Becomes `true` once the manager is shutting down.
    pub(crate) fn shutdown_signal(&self) -> watch::Receiver<bool> {
        self.cancel.subscribe()
    }

    /// A change stream of the device table, for a task that waits for a device to be listed.
    pub(crate) fn subscribe_hub(&self) -> mpsc::Receiver<DeviceEvent> {
        self.hub.subscribe(&self.runtime)
    }

    /// Asks the supervisor to list the OS's devices again (after a change the transport's own
    /// events may not report, such as a forget).
    pub(crate) fn request_relist(&self) {
        self.relist.notify_one();
    }

    /// A copy of the snapshot of device `id`, if the manager lists it.
    pub(crate) fn snapshot_of(&self, id: DeviceId) -> Option<DeviceSnapshot> {
        self.devices().get(&id).map(|e| e.state.borrow().clone())
    }

    /// Whether the manager lists device `id` now.
    pub(crate) fn is_listed(&self, id: DeviceId) -> bool {
        self.devices().contains_key(&id)
    }

    pub(crate) fn clock(&self) -> &Clock {
        &self.clock
    }

    pub(crate) fn transport(&self) -> &dyn Transport {
        self.transport.as_ref()
    }

    pub(crate) fn config(&self) -> &ManagerConfig {
        &self.config
    }
}

/// The handle front ends use. All methods return at once; answers come as [`Ticket`]s, changes
/// as [`DeviceEvent`]s and a [`Repaint`] call.
pub struct DeviceManager {
    shared: Arc<Shared>,
    shutdown: Option<oneshot::Sender<Completer<()>>>,
}

impl fmt::Debug for DeviceManager {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DeviceManager").finish_non_exhaustive()
    }
}

impl DeviceManager {
    /// Starts the manager on a runtime the caller owns (tests drive it on a paused clock).
    #[cfg(feature = "testing")]
    pub(crate) fn start_on(
        runtime: &Handle,
        transport: Arc<dyn Transport>,
        clock: Clock,
        repaint: Repaint,
        config: ManagerConfig,
    ) -> Self {
        let (manager, task) = Self::build(runtime.clone(), transport, clock, repaint, config);
        runtime.spawn(task);
        manager
    }

    fn build(
        runtime: Handle,
        transport: Arc<dyn Transport>,
        clock: Clock,
        repaint: Repaint,
        config: ManagerConfig,
    ) -> (Self, impl Future<Output = ()> + Send + 'static) {
        let transport = match &config.frames {
            Some(sink) => Arc::new(Tap::new(transport, sink.clone(), config.id_key)),
            None => transport,
        };
        let shared = Arc::new(Shared {
            devices: Mutex::new(BTreeMap::new()),
            hub: Arc::new(Hub::default()),
            repaint,
            runtime,
            clock,
            transport,
            config,
            cancel: watch::Sender::new(false),
            listed: watch::Sender::new(None),
            relist: tokio::sync::Notify::new(),
            scans: Mutex::new(crate::scan::Registry::default()),
        });
        let (shutdown, shutdown_rx) = oneshot::channel();
        let task = run(Arc::clone(&shared), shutdown_rx);
        (
            Self {
                shared,
                shutdown: Some(shutdown),
            },
            task,
        )
    }

    /// Every paired device, sorted by name and then by id (rule A7: devices without a name come
    /// after named ones; names compare by their bytes, not by locale). Never blocks.
    pub fn devices(&self) -> Vec<DeviceSnapshot> {
        let mut list: Vec<DeviceSnapshot> = self
            .shared
            .devices()
            .values()
            .map(|e| e.state.borrow().clone())
            .collect();
        sort(&mut list);
        list
    }

    /// Another handle to the same manager, which does not end it when dropped.
    #[cfg(unix)]
    pub(crate) fn handle(&self) -> Self {
        Self {
            shared: Arc::clone(&self.shared),
            shutdown: None,
        }
    }

    #[cfg(unix)]
    pub(crate) fn runtime(&self) -> &Handle {
        self.shared.runtime()
    }

    #[cfg(unix)]
    pub(crate) fn shutdown_signal(&self) -> watch::Receiver<bool> {
        self.shared.shutdown_signal()
    }

    /// Answered `Ok` once the paired devices have been listed for the first time, or with the
    /// error the first listing failed with (the manager keeps running and lists again on the
    /// next OS event). Lets a command-line tool wait before reading [`DeviceManager::devices`].
    pub fn listed(&self) -> Ticket<()> {
        let current = self.shared.listed.borrow().clone();
        if let Some(result) = current {
            return Ticket::ready(result);
        }
        let (ticket, completer) = Ticket::pending(Arc::clone(&self.shared.repaint));
        let mut rx = self.shared.listed.subscribe();
        self.shared.runtime.spawn(async move {
            let result = match rx.wait_for(Option::is_some).await {
                Ok(value) => value.clone().unwrap_or(Err(ApiError::Shutdown)),
                Err(_) => Err(ApiError::Shutdown),
            };
            completer.complete(result);
        });
        ticket
    }

    /// A bounded stream (256) of change events. When the reader falls behind, changes of one
    /// device merge into one pending event; no session ever waits for a reader. The stream ends
    /// (`recv` yields `None`) once the manager has shut down or its handle was dropped.
    ///
    /// A stream that ends means every device is now not connected: changes after the close are
    /// not delivered, so a front end must show each device as not connected from then on and
    /// never keep drawing its last values as live.
    pub fn subscribe(&self) -> mpsc::Receiver<DeviceEvent> {
        self.shared.hub.subscribe(&self.shared.runtime)
    }

    /// Asks the device to change a setting. The ticket answers once the device confirmed it or
    /// did not ([`WriteOutcome`]); the snapshot shows the write pending meanwhile (rule A5).
    ///
    /// Refusals: [`ApiError::DeviceUnknown`], [`ApiError::NotSupported`] (model not recognised,
    /// or protocol not ported), [`ApiError::ControlChannelBusy`], [`ApiError::NotConnected`]
    /// (also while connecting or reconnecting), [`ApiError::TooManyRequests`], and the
    /// session's own refusals (for example [`ApiError::FeatureNotOnModel`]).
    pub fn set(&self, id: &DeviceId, setting: Setting) -> Ticket<WriteOutcome> {
        let devices = self.shared.devices();
        let sender = match session_of(devices.get(id)) {
            Ok(sender) => sender,
            Err(error) => return Ticket::ready(Err(error)),
        };
        let (tx, rx) = oneshot::channel();
        match sender.try_send(SessionCommand::Set(setting, tx)) {
            Ok(()) => {
                Ticket::from_reply(&self.shared.runtime, rx, Arc::clone(&self.shared.repaint))
            }
            Err(mpsc::error::TrySendError::Full(_)) => {
                Ticket::ready(Err(ApiError::TooManyRequests))
            }
            Err(mpsc::error::TrySendError::Closed(_)) => Ticket::ready(Err(ApiError::NotConnected)),
        }
    }

    /// The fixture `protocol` header value a recording of this device needs: `Some(PROTOCOL_V2)`
    /// for a Sony device on the v2 profile, `None` for every other device (a Sony v1 device
    /// included, since an absent header means v1) and for an unknown one.
    pub fn protocol_header(&self, id: &DeviceId) -> Option<&'static str> {
        match self.shared.devices().get(id).map(|e| e.kind) {
            Some(Kind::SonyV2 { .. }) => Some(PROTOCOL_V2),
            Some(Kind::Gfps(_)) => Some(PROTOCOL_GFPS),
            Some(
                Kind::SonyV1 { .. }
                | Kind::Galaxy(..)
                | Kind::Pixel(_)
                | Kind::Nothing { .. }
                | Kind::Soundcore(..)
                | Kind::Bose(_)
                | Kind::Oppo { .. }
                | Kind::Cambridge
                | Kind::Xiaomi
                | Kind::Sennheiser
                | Kind::Airpods(_)
                | Kind::Edifier
                | Kind::NotRecognised
                | Kind::NeedsModalias,
            )
            | None => None,
        }
    }

    /// Asks the device to report its state again. `Ok` means the session accepted the request;
    /// the new readings (or `NoReply`) then arrive as changes. Refusals as for
    /// [`DeviceManager::set`].
    pub fn refresh(&self, id: &DeviceId) -> Ticket<()> {
        let devices = self.shared.devices();
        let result = session_of(devices.get(id)).and_then(|sender| {
            sender
                .try_send(SessionCommand::Refresh)
                .map_err(|error| match error {
                    mpsc::error::TrySendError::Full(_) => ApiError::TooManyRequests,
                    mpsc::error::TrySendError::Closed(_) => ApiError::NotConnected,
                })
        });
        Ticket::ready(result)
    }

    /// Forgets (unpairs) a device from this computer. A sensitive action (rule A4): it needs a
    /// [`Confirmation`] made by [`Confirmation::shown`] once the user has seen a dialog naming
    /// the device, model and effect. The token is used up by the call.
    ///
    /// The ticket answers `Ok` once the OS has removed the pairing. The manager then lists the
    /// paired devices again (it does not wait for the OS's own change event, which can be lost),
    /// and the device leaves [`DeviceManager::devices`] only when that listing no longer has it;
    /// until then its snapshot is the device's, not a guess. Nothing is
    /// retried: a failure answers with its error and the device stays paired.
    ///
    /// Refusals: [`ApiError::InvalidValue`] (`what: "confirmation"`) if the confirmation names
    /// another device or an effect other than [`FORGET_EFFECT`], [`ApiError::DeviceUnknown`], and [`ApiError::Transport`] if the OS refused.
    /// A mismatched confirmation is refused before the transport is touched.
    pub fn forget(&self, id: &DeviceId, confirmation: Confirmation) -> Ticket<()> {
        // The token is for this effect only: a dialog that named another sentence (a ring, a
        // reset) never confirms an unpair.
        let effect_is_forget = confirmation.effect() == FORGET_EFFECT;
        if confirmation.consume() != *id || !effect_is_forget {
            return Ticket::ready(Err(ApiError::InvalidValue {
                what: "confirmation",
            }));
        }
        let Some(addr) = self.shared.devices().get(id).map(|e| e.addr) else {
            return Ticket::ready(Err(ApiError::DeviceUnknown));
        };
        let (ticket, completer) = Ticket::pending(Arc::clone(&self.shared.repaint));
        let shared = Arc::clone(&self.shared);
        let device = id.short();
        self.shared.runtime.spawn(async move {
            let mut cancel = shared.cancel.subscribe();
            let result = match or_cancelled(&mut cancel, shared.transport.forget(addr)).await {
                Some(Ok(())) => {
                    // The device leaves the list because the manager lists again and the OS no
                    // longer has it, whether or not the OS's own event arrives.
                    shared.relist.notify_one();
                    Ok(())
                }
                Some(Err(TransportError::NotPaired)) => {
                    // The OS does not have the device: it was dropped and its removal event
                    // was lost, or the list is out of date. List again so it leaves.
                    shared.relist.notify_one();
                    Err(ApiError::DeviceUnknown)
                }
                Some(Err(error)) => {
                    debug!(device = %device, error = error_kind(&error), "forget failed");
                    Err(ApiError::Transport(error.to_string()))
                }
                None => Err(ApiError::Shutdown),
            };
            completer.complete(result);
        });
        ticket
    }

    /// Starts scanning for devices to pair. Rows arrive through the [`Scan`]; dropping it stops
    /// discovery. Only the newest scan can be paired from.
    pub fn scan(&self) -> Scan {
        Scan::start(&self.shared)
    }

    /// Starts pairing the device `confirmation` names, a row of the live scan. A sensitive action
    /// (rule A4): it needs a [`PairConfirmation`] made by [`PairConfirmation::shown`] once the
    /// user has seen a dialog naming the device, its likely model and [`PAIR_EFFECT`](crate::PAIR_EFFECT).
    ///
    /// # Errors
    /// [`ApiError::InvalidValue`] (`what: "confirmation"`) for another effect, or when no scan is
    /// live (the confirmation is for a scan that ended); [`ApiError::DeviceUnknown`] when the row
    /// left the scan. A row already paired, or a second pairing while one runs, is not an error:
    /// the [`Pairing`] ends at once with [`crate::PairFailure::AlreadyPaired`] or [`crate::PairFailure::Busy`]
    /// and the transport is not called.
    pub fn pair(&self, confirmation: PairConfirmation) -> Result<Pairing, ApiError> {
        pairing::start(&self.shared, confirmation)
    }

    /// Closes every link and stops the manager, cancelling any listing of paired devices in
    /// flight. The ticket answers once every session has ended (each device then shows
    /// `NotConnected` with its values stale); every event stream then ends.
    pub fn shutdown(mut self) -> Ticket<()> {
        let (ticket, completer) = Ticket::pending(Arc::clone(&self.shared.repaint));
        if let Some(shutdown) = self.shutdown.take() {
            // If the manager task is gone the completer comes back and drops: `Shutdown`.
            let _ = shutdown.send(completer);
        }
        self.shared.cancel.send_replace(true);
        ticket
    }
}

/// Dropping the handle shuts the manager down as [`DeviceManager::shutdown`] does, without a
/// ticket: every link is closed and every event stream ends.
impl Drop for DeviceManager {
    fn drop(&mut self) {
        // `None`: a second handle, or `shutdown` has cancelled already.
        if self.shutdown.is_some() {
            self.shared.cancel.send_replace(true);
        }
    }
}

/// The order front ends list devices in; see [`DeviceManager::devices`].
pub(crate) fn sort(list: &mut [DeviceSnapshot]) {
    list.sort_by(|a, b| (a.name.is_none(), &a.name, a.id).cmp(&(b.name.is_none(), &b.name, b.id)));
}

/// The session a request for this device goes to, or why there is none.
fn session_of(entry: Option<&Entry>) -> Result<&mpsc::Sender<SessionCommand>, ApiError> {
    let entry = entry.ok_or(ApiError::DeviceUnknown)?;
    match entry.kind {
        Kind::NotRecognised | Kind::NeedsModalias => Err(ApiError::NotSupported {
            reason: NOT_RECOGNISED,
        }),
        Kind::Galaxy(model, _) if !has_session(model) => Err(ApiError::NotSupported {
            reason: GALAXY_NOT_PORTED,
        }),
        Kind::Soundcore(model, _) if let Some(reason) = model_off(model) => {
            Err(ApiError::NotSupported { reason })
        }
        Kind::SonyV1 { .. }
        | Kind::SonyV2 { .. }
        | Kind::Galaxy(..)
        | Kind::Nothing { .. }
        | Kind::Soundcore(..)
        | Kind::Bose(_)
        | Kind::Pixel(_)
        | Kind::Oppo { .. }
        | Kind::Cambridge
        | Kind::Xiaomi
        | Kind::Sennheiser
        | Kind::Airpods(_)
        | Kind::Edifier
        | Kind::Gfps(_) => match &entry.control {
            Control::Session(sender) => Ok(sender),
            Control::Busy => Err(ApiError::ControlChannelBusy),
            Control::Idle => Err(ApiError::NotConnected),
        },
    }
}

/// The supervisor tasks; each ends with its device's id and snapshot channel.
type Supervisors = JoinSet<(DeviceId, watch::Sender<DeviceSnapshot>)>;

/// The manager task: list, react to events and supervisor exits, shut down (also when the
/// handle is dropped). Every listing races the shutdown, so a listing that never answers cannot
/// hold it up; once every supervisor has ended, every event stream ends.
async fn run(shared: Arc<Shared>, mut shutdown: oneshot::Receiver<Completer<()>>) {
    let mut cancel = shared.cancel.subscribe();
    let mut events = shared.transport.events();
    let mut events_open = true;
    let mut supervisors = Supervisors::new();
    async {
        let first = or_cancelled(&mut cancel, relist(&shared, &mut supervisors)).await;
        shared
            .listed
            .send_replace(Some(first.unwrap_or(Err(ApiError::Shutdown))));
        loop {
            tokio::select! {
                biased;
                () = cancelled(&mut cancel) => return,
                Some(done) = supervisors.join_next(), if !supervisors.is_empty() => {
                    // Only the entry this supervisor served: a device removed and listed again
                    // is a new entry with its own supervisor.
                    if let Ok((id, state)) = done
                        && let Some(entry) = shared.devices().get_mut(&id)
                        && entry.state.same_channel(&state)
                    {
                        entry.supervised = false;
                        entry.control = Control::Idle;
                    }
                }
                // The OS unpaired a device on our request: list again without waiting for its
                // own event, which a lost one would never deliver.
                () = shared.relist.notified() => {}
                event = events.recv(), if events_open => {
                    let Some(event) = event else {
                        warn!("the Bluetooth event stream ended; devices are listed again only when a supervisor ends");
                        events_open = false;
                        continue;
                    };
                    link_change::note_event(&shared, event);
                }
            }
            // An event, or a supervisor ended (the device may have come back meanwhile).
            if or_cancelled(&mut cancel, relist(&shared, &mut supervisors))
                .await
                .is_none()
            {
                return;
            }
        }
    }
    .await;
    info!("shutting down");
    while supervisors.join_next().await.is_some() {}
    for entry in shared.devices().values_mut() {
        entry.control = Control::Idle;
    }
    shared.hub.close();
    if let Ok(completer) = shutdown.try_recv() {
        completer.complete(Ok(()));
    }
}

/// Lists paired devices and brings the device table in line: adds and removes devices, updates
/// names and model matches, and starts a supervisor for every connected Sony v1, Sony v2 or
/// Galaxy device with a ported session and no supervisor yet.
async fn relist(shared: &Arc<Shared>, supervisors: &mut Supervisors) -> Result<(), ApiError> {
    for entry in shared.devices().values_mut() {
        entry.link.listing_starts();
    }
    let list = match shared.transport.paired_devices().await {
        Ok(list) => list,
        Err(error) => {
            debug!(error = error_kind(&error), "listing paired devices failed");
            if radio_unavailable(&error) {
                adapter_unavailable(shared);
            }
            return Err(ApiError::Transport(error.to_string()));
        }
    };
    let now = shared.clock.now();
    let mut changed = Vec::new();
    let mut start = Vec::new();
    {
        let mut devices = shared.devices();
        let seen: Vec<DeviceId> = list
            .iter()
            .map(|d| device_id(&shared.config.id_key, d.addr))
            .collect();
        devices.retain(|id, entry| {
            let keep = seen.contains(id);
            if !keep {
                entry.os_connected.send_replace(false);
                changed.push(*id);
            }
            keep
        });
        for (device, id) in list.iter().zip(seen) {
            if let Some(ready) = upsert(shared, &mut devices, device, id, now, &mut changed) {
                start.push(ready);
            }
        }
    }
    // Added and removed devices; later snapshot changes come through `forward_changes`.
    if !changed.is_empty() {
        for id in changed {
            shared.hub.changed(id);
        }
        (shared.repaint)();
    }
    for (id, addr, kind, state, os_connected, gate) in start {
        let span = info_span!("device", device = %id.short());
        let last_seen = supervisor::connecting(&state);
        supervisors.spawn(supervisor::run(
            Arc::clone(shared),
            supervisor::Target {
                id,
                addr,
                kind,
                last_seen,
            },
            state,
            os_connected,
            gate,
            span,
        ));
    }
    Ok(())
}

/// Whether a listing error says the radio itself is off or gone, so no device can be connected.
/// Every other error is a failed read, not evidence about the devices (rule A1).
fn radio_unavailable(error: &TransportError) -> bool {
    match error {
        TransportError::AdapterOff | TransportError::AdapterMissing => true,
        TransportError::NotPaired
        | TransportError::NotConnected
        | TransportError::ProfileBusy
        | TransportError::Timeout
        | TransportError::NotOnThisPlatform
        | TransportError::ServiceNotFound
        | TransportError::Os(_) => false,
    }
}

/// The adapter is off or missing: no device without a supervisor can still be connected, so each
/// shows as not connected instead of keeping the link it had. A supervisor owns its device's link
/// and readings and moves them itself (`Lost` with dated values when the link drops), so those
/// entries are left alone; a `Lost` link is already not shown as connected and keeps its dated
/// values.
fn adapter_unavailable(shared: &Arc<Shared>) {
    let now = shared.clock.now();
    for entry in shared.devices().values_mut() {
        if entry.supervised {
            continue;
        }
        entry.os_connected.send_replace(false);
        let kind = entry.kind;
        entry.state.send_if_modified(|s| {
            let last_seen = match s.link {
                LinkState::Connected { .. } | LinkState::Connecting => now,
                LinkState::Reconnecting { lost_at } => lost_at,
                LinkState::Lost { .. } | LinkState::NotConnected { .. } => return false,
            };
            s.link = LinkState::NotConnected {
                last_seen: Some(last_seen),
            };
            kind.unreadable(s);
            true
        });
    }
}

type Start = (
    DeviceId,
    BtAddr,
    supervisor::SessionKind,
    watch::Sender<DeviceSnapshot>,
    watch::Receiver<bool>,
    link_change::Gate,
);

/// The snapshot of a device no brand module and no Fast Pair service claims: only its link.
fn not_recognised_snapshot(id: DeviceId, name: Option<String>, link: LinkState) -> DeviceSnapshot {
    let mut s = DeviceSnapshot::not_connected(id, name, None, None);
    s.link = link;
    s.listening = Reading::Error(ReadError::ModelNotRecognised);
    s.equalizer = Reading::Error(ReadError::ModelNotRecognised);
    s.firmware = Reading::Error(ReadError::ModelNotRecognised);
    s.speak_to_chat = Reading::Error(ReadError::ModelNotRecognised);
    s.speak_to_chat_config = Reading::Error(ReadError::ModelNotRecognised);
    s.dsee = Reading::Error(ReadError::ModelNotRecognised);
    s.pause_when_taken_off = Reading::Error(ReadError::ModelNotRecognised);
    s.auto_power_off = Reading::Error(ReadError::ModelNotRecognised);
    s.voice_notifications = Reading::Error(ReadError::ModelNotRecognised);
    s.paired_hosts = Reading::Error(ReadError::ModelNotRecognised);
    s
}

/// Adds or updates one listed device. Returns what a new supervisor needs, if one should start.
fn upsert(
    shared: &Arc<Shared>,
    devices: &mut BTreeMap<DeviceId, Entry>,
    device: &PairedDevice,
    id: DeviceId,
    now: Timestamp,
    changed: &mut Vec<DeviceId>,
) -> Option<Start> {
    let kind = Kind::of(device);
    let since = device.connected.then_some(now);
    let entry = devices.entry(id).or_insert_with(|| {
        debug!(device = %id.short(), ?kind, "device listed");
        changed.push(id);
        let state = watch::Sender::new(kind.snapshot(id, device.name.clone(), since));
        forward_changes(shared, id, &state);
        Entry {
            addr: device.addr,
            kind,
            state,
            control: Control::Idle,
            os_connected: watch::Sender::new(device.connected),
            supervised: false,
            link: link_change::LinkRequests::new(),
        }
    });
    entry.os_connected.send_replace(device.connected);
    entry.link.listed(device.connected);
    if entry.kind != kind && !entry.supervised {
        debug!(device = %id.short(), ?kind, "model match changed");
        entry.kind = kind;
        entry
            .state
            .send_replace(kind.snapshot(id, device.name.clone(), since));
    }
    let name = device.name.clone();
    entry.state.send_if_modified(|s| {
        let renamed = s.name != name;
        if renamed {
            s.name = name;
        }
        renamed
    });
    match session_kind(entry.kind) {
        Some(kind) => start_when_connected(id, entry, device.connected, kind),
        None => follow_os_link(entry, device.connected, now),
    }
}

/// The session that reads a device of this kind, if one does.
fn session_kind(kind: Kind) -> Option<supervisor::SessionKind> {
    use supervisor::SessionKind;
    Some(match kind {
        Kind::NotRecognised | Kind::NeedsModalias => return None,
        Kind::Galaxy(model, _) if !has_session(model) => return None,
        Kind::Soundcore(model, _) if model_off(model).is_some() => return None,
        Kind::Gfps(profile) => SessionKind::Gfps { profile },
        Kind::Galaxy(model, profile) => SessionKind::Galaxy { model, profile },
        Kind::Bose(model) => SessionKind::Bose { model },
        Kind::Nothing { by_name, profile } => SessionKind::Nothing { by_name, profile },
        Kind::Soundcore(model, profile) => SessionKind::Soundcore { model, profile },
        Kind::Oppo { profile } => SessionKind::Oppo { profile },
        Kind::Cambridge => SessionKind::Cambridge,
        Kind::Xiaomi => SessionKind::Xiaomi,
        Kind::Sennheiser => SessionKind::Sennheiser,
        Kind::Airpods(model) => SessionKind::Airpods { model },
        Kind::Edifier => SessionKind::Edifier,
        Kind::SonyV1 { model, profile } => SessionKind::SonyV1 { model, profile },
        Kind::SonyV2 { model, profile } => SessionKind::SonyV2 { model, profile },
        Kind::Pixel(model) => SessionKind::Pixel { model },
    })
}

/// A device no session reads: only its link is shown, as the system reports it.
fn follow_os_link(entry: &Entry, connected: bool, now: Timestamp) -> Option<Start> {
    entry
        .state
        .send_if_modified(|s| os_link(&mut s.link, connected, now));
    None
}

/// What a new supervisor needs, if the device is connected and has none yet.
fn start_when_connected(
    id: DeviceId,
    entry: &mut Entry,
    connected: bool,
    kind: supervisor::SessionKind,
) -> Option<Start> {
    if !connected || entry.supervised || !entry.link.may_open() {
        return None;
    }
    entry.supervised = true;
    Some((
        id,
        entry.addr,
        kind,
        entry.state.clone(),
        entry.os_connected.subscribe(),
        entry.link.gate(),
    ))
}

/// The link of a device without a session follows what the OS reports. Returns whether it
/// changed.
fn os_link(link: &mut LinkState, connected: bool, now: Timestamp) -> bool {
    let next = match (*link, connected) {
        (LinkState::Connected { .. }, true) | (LinkState::NotConnected { .. }, false) => {
            return false;
        }
        (
            LinkState::Connecting
            | LinkState::Reconnecting { .. }
            | LinkState::Lost { .. }
            | LinkState::NotConnected { .. },
            true,
        ) => LinkState::Connected { since: now },
        (
            LinkState::Connected { .. }
            | LinkState::Connecting
            | LinkState::Reconnecting { .. }
            | LinkState::Lost { .. },
            false,
        ) => LinkState::NotConnected {
            last_seen: Some(now),
        },
    };
    *link = next;
    true
}

/// Reports every change of the device's snapshot to subscribers and the front end, until the
/// device is removed.
fn forward_changes(shared: &Arc<Shared>, id: DeviceId, state: &watch::Sender<DeviceSnapshot>) {
    let mut rx = state.subscribe();
    let hub = Arc::clone(&shared.hub);
    let repaint = Arc::clone(&shared.repaint);
    shared.runtime.spawn(async move {
        while rx.changed().await.is_ok() {
            hub.changed(id);
            repaint();
        }
    });
}

#[cfg(test)]
mod galaxy_tests;
#[cfg(test)]
mod nothing_tests;

#[cfg(test)]
mod gfps_tests;

#[cfg(test)]
mod pixel_tests;

#[cfg(test)]
mod airpods_tests;
#[cfg(test)]
mod cambridge_tests;
#[cfg(test)]
mod edifier_tests;
#[cfg(test)]
mod oppo_tests;
#[cfg(test)]
mod sennheiser_tests;
#[cfg(test)]
mod xiaomi_tests;

#[cfg(test)]
mod tests;

#[cfg(test)]
mod bose_tests;
