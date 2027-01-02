//! One Sony device's control channel: open, run the session, reopen on the backoff schedule
//! while the OS reports the device connected, stop on shutdown.
//!
//! Open errors (exhaustive, rule A3):
//! - `ProfileBusy`: another program holds the channel. `link = Connected` (audio is up), every
//!   reading `Error(ControlChannelBusy)`, writes refused with `ControlChannelBusy`; retried on
//!   the backoff. `HeldBySystem`: the same, naming the computer's own Bluetooth service.
//! - `NotConnected`, `NotPaired`, `AdapterMissing`, `ServiceGone`, `AdapterOff`: the device cannot be reached
//!   right now. If the OS no longer lists it connected the supervisor ends (the manager starts a
//!   new one when it is connected again); if the OS still lists it connected (the listing and
//!   the open are separate reads and can disagree), it is a failed attempt like `Timeout`.
//! - `Unsupported`, `PermissionDenied`: the OS refuses the open and retrying will not change
//!   that. The supervisor ends with [`Exit::Refused`]; `link = Connected` (the OS lists the device
//!   connected), every reading `Unsupported` with the reason, writes refused with
//!   `NotSupported`. The manager does not start another supervisor until the device reconnects
//!   or the Bluetooth listing recovers from an error (see `Entry::refused`).
//! - `Timeout`: this attempt failed; retried on the backoff, link unchanged. A device that
//!   was never reached (`Connecting`) and still times out at the end of the first round of
//!   attempts is `Connected` with every reading `Error(NoReply)`, while the retries go on.
//! - `ConnectionRefused`: as `Timeout`, with every reading `Error(ConnectionRefused)`.
//! - `Os(_)`, `NotOnThisPlatform`: as `Timeout`, with every reading `Unsupported` and
//!   [`CHANNEL_NOT_OPENED`]: the device may well have answered.
//! - `ServiceNotFound` on a GATT link: the device offers no control channel. `link = Connected`,
//!   the readings say why ([`SessionKind::no_channel`]), and nothing is opened again until the OS
//!   reports the device disconnected (the supervisor then ends; the manager starts a new one when
//!   it connects again). On another link it is a failed attempt like `Os(_)`.
//!
//! Which GATT opens may run LE discovery is in `discovery`. A JBL link that worked and dropped is
//! retried until its discovery was made; only then is Fast Pair used, or the device given up.
//!
//! Every failed attempt waits for the next backoff delay, so no error can make the supervisor
//! (or the manager restarting it) reopen in a tight loop.
//!
//! While a disconnect asked for here waits for its answer, nothing is opened (see `link_change`).
//!
//! A device removed from the listing ends its supervisor at the next step (a listing, an open
//! answering, a backoff); if it is listed again meanwhile, the new entry has its own supervisor
//! and the old one never opens it or touches its control state. Every listing a supervisor makes
//! races the shutdown.

use std::sync::Arc;
use std::time::Duration;

use dc_core::{Clock, DeviceId, LinkState, ReadError, Reading, Timestamp};
use dc_protocol::airpods::models::{AAP_PSM, AirpodsModel};
use dc_protocol::bose::models::BoseModel;
use dc_protocol::edifier::catalog::EdifierModel;
use dc_protocol::galaxy::models::GalaxyModel;
use dc_protocol::jabra::models::JabraModel;
use dc_protocol::jbl::models::{JblModel, NOTIFY as JBL_NOTIFY, WRITE as JBL_WRITE};
use dc_protocol::model::{GOOGLE_MAESTRO_UUID, ModelEntry, SPP_UUID, Uuid128};
use dc_protocol::nothing::models::NothingModel;
use dc_protocol::pixel::models::PixelModel;
use dc_protocol::sennheiser::models::{SENNHEISER_UUID, SennheiserModel};
use dc_protocol::sennheiser::nautilus::NAUTILUS_UUID;
use dc_protocol::sennheiser::older::OLDER_UUID;
use dc_protocol::soundcore::models::SoundcoreModel;
use dc_protocol::vivo::models::{VIVO_UUID, VivoModel};
use dc_protocol::xiaomi::models::XIAOMI_UUID;
use dc_transport::{BtAddr, LinkProfile, TransportError};
use tokio::sync::{mpsc, watch};
use tracing::{Instrument as _, Span, debug, info};

use super::EVENTS_CLOSED_HINT;
use super::discovery::Discovery;
use super::kind::{not_identified_snapshot, not_recognised_snapshot, row_in_use};
use super::link_change::Gate;
use super::refusal::Refusal;
use super::steady::ShortSessions;
use super::{Control, Shared, cancelled, error_kind, or_cancelled, refusal};
use crate::DeviceSnapshot;
use crate::airpods::airpods_unreadable;
use crate::bose_snapshot::bose_unreadable;
use crate::cambridge::cambridge_unreadable;
use crate::check::journal::Ended;
use crate::earbuds::{earbuds_profile, earbuds_unreadable, on_low_energy, settings_unsupported};
use crate::edifier::{edifier_model_unreadable, edifier_profile, edifier_unsupported};
use crate::galaxy_snapshot::{galaxy_refused, galaxy_refused_events_closed, galaxy_unreadable};
use crate::gfps_snapshot::{gfps_snapshot, gfps_unreadable};
use crate::huawei::{HuaweiModel, huawei_unreadable};
use crate::jabra::jabra_unreadable;
use crate::jbl::{
    NO_LINK, NOT_OPENED, jbl_unreadable, jbl_unsupported, link_tried_again, read_over_fast_pair,
};
use crate::nothing::nothing_unreadable;
use crate::oppo::oppo_unreadable;
use crate::pixel_snapshot::pixel_unreadable;
use crate::refused::errors_to_refusal;
use crate::sennheiser::sennheiser_unreadable;
use crate::session::airpods::{Reopen, run_airpods};
use crate::session::bose::run_bose;
use crate::session::cambridge::run_cambridge;
use crate::session::earbuds::run_earbuds;
use crate::session::edifier::run_edifier_model;
use crate::session::galaxy::run_galaxy;
use crate::session::gfps::run_gfps;
use crate::session::huawei::run_huawei;
use crate::session::jabra::run_jabra;
use crate::session::jbl::run_jbl;
use crate::session::nothing::run_nothing;
use crate::session::oppo::run_oppo;
use crate::session::pixel::run_pixel;
use crate::session::sennheiser::run_sennheiser;
use crate::session::sony_v1::{self, SessionEnd, run_sony_v1, run_sony_v2};
use crate::session::soundcore::{run_maybe_soundcore, run_soundcore};
use crate::session::vivo::run_vivo;
use crate::session::xiaomi::run_xiaomi;
use crate::session::{COMMAND_CAPACITY, SessionCommand};
use crate::soundcore::soundcore_unreadable;
use crate::vivo::vivo_unreadable;
use crate::xiaomi::xiaomi_unreadable;

/// Which protocol family drives a device's session, with what that family needs to open and run
/// it. A new family adds one variant and one arm in each method below.
#[derive(Debug, Clone, Copy)]
pub(crate) enum SessionKind {
    /// A Sony protocol v1 model, reached over RFCOMM.
    SonyV1 {
        /// The model's table entry.
        model: &'static ModelEntry,
        /// The RFCOMM service the control channel is on.
        profile: Uuid128,
    },
    /// A Sony protocol v2 model, reached over RFCOMM.
    SonyV2 {
        /// The model's table entry.
        model: &'static ModelEntry,
        /// The RFCOMM service the control channel is on.
        profile: Uuid128,
    },
    /// A Galaxy Buds model, reached over RFCOMM.
    Galaxy {
        /// The model's table entry.
        model: &'static GalaxyModel,
        /// The RFCOMM service the control channel is on.
        profile: Uuid128,
    },
    /// A Pixel Buds device, reached over RFCOMM on the Maestro service.
    Pixel {
        /// The model's table entry.
        model: &'static PixelModel,
    },
    /// A Google Fast Pair device, reached over the Fast Pair RFCOMM service.
    Gfps {
        /// The RFCOMM service the message stream is on.
        profile: Uuid128,
    },
    /// A Bose model, reached over RFCOMM on the service its table row names (SPP on all but one).
    Bose {
        /// The model's table entry.
        model: &'static BoseModel,
    },
    /// A Nothing or CMF device, reached over RFCOMM on the vendor service. The session learns the
    /// model from the device; `by_name` is the guess its name gives.
    Nothing {
        /// The model the device name points at, if any.
        by_name: Option<&'static NothingModel>,
        /// The RFCOMM service the control channel is on.
        profile: Uuid128,
    },
    /// An Anker Soundcore model, reached over RFCOMM on its vendor service.
    Soundcore {
        /// The model's table entry.
        model: &'static SoundcoreModel,
        /// The RFCOMM service the control channel is on.
        profile: Uuid128,
    },
    /// A device that may be a Soundcore model by its name, reached over RFCOMM on the serial port or on a vendor service
    /// that no model is known by. The session checks it with one state request.
    MaybeSoundcore {
        /// The model it may be.
        model: &'static SoundcoreModel,
        /// The service that is tried; the serial port is tried after it.
        profile: Uuid128,
        /// The Fast Pair service of one that is asked before Fast Pair, and read over it when no state names it.
        fast_pair: Option<Uuid128>,
        /// Whether the device lists the serial port, which is then tried after a vendor service.
        serial: bool,
    },
    /// An OPPO-family device (`OnePlus`, Realme), reached over RFCOMM on the family service. The
    /// model is not known until the session reads the product id.
    Oppo {
        /// The RFCOMM service the control channel is on.
        profile: Uuid128,
    },
    /// A Melomania A100, reached over RFCOMM on the SPP service.
    Cambridge,
    /// Xiaomi or Redmi earbuds, reached over RFCOMM on the Xiaomi service. The model is not known
    /// until the session reads the ids.
    Xiaomi,
    /// A Sennheiser device, reached over RFCOMM on its control service, never on a channel number.
    /// The model is not known until the session reads the model id.
    Sennheiser {
        /// The model of the headphones that never say it, which have a service and commands of their own.
        older: Option<&'static SennheiserModel>,
    },
    /// AirPods or Beats, reached over L2CAP on the accessory protocol's PSM.
    Airpods {
        /// The model, from the modalias.
        model: &'static AirpodsModel,
    },
    /// An Edifier device, reached over GATT on its second, LE address or over Edifier's serial
    /// service.
    Edifier {
        /// The model's table entry, or `UNKNOWN`.
        model: &'static EdifierModel,
    },
    /// A model of `crate::earbuds`, reached over RFCOMM or, some makers', over GATT on a second, LE address.
    Earbuds {
        /// The model's table entry.
        model: &'static crate::earbuds::Model,
        /// The Fast Pair service of one on LE, if the device lists it, for when no LE link is opened.
        fast_pair: Option<Uuid128>,
    },
    /// A vivo model, reached over RFCOMM on vivo's control service.
    Vivo {
        /// The model's table entry.
        model: &'static VivoModel,
    },
    /// A JBL model, reached over GATT on its second, LE address. When that link is not there, or
    /// is not shown to be this device's, the supervisor goes on as [`Self::Gfps`].
    Jbl {
        /// The model's table entry.
        model: &'static JblModel,
        /// The paired device's address, which the device must report on the link.
        address: [u8; 6],
        /// The Fast Pair RFCOMM service, if the device lists it.
        fast_pair: Option<Uuid128>,
    },
    /// A Huawei or Honor model, reached over RFCOMM on the SPP service.
    Huawei {
        /// The model's table entry, from the name.
        model: &'static HuaweiModel,
    },
    /// A Jabra device, reached over RFCOMM.
    Jabra {
        /// The model, from the Bluetooth name. The session checks its product id, or asks which features it has.
        model: &'static JabraModel,
        /// The service: the serial port, or that of Qualcomm's frames.
        profile: Uuid128,
    },
}

/// Why an Edifier device shows nothing while its control channel cannot be found.
pub(crate) const NO_EDIFIER_CHANNEL: &str =
    "no Edifier control channel found; reconnect the device to try again";

/// Why earbuds on Bluetooth LE show nothing, or only their batteries, when no advert names them.
pub(crate) const NO_EARBUDS_CHANNEL: &str = "no control channel was found over Bluetooth LE; close the maker's app on your phone,      then reconnect the device to try again";

/// Why they do when the address was found and could not be opened.
const EARBUDS_NOT_OPENED: &str =
    "the control channel over Bluetooth LE could not be opened; reconnect the device to try again";

/// Why a device shows nothing while the opens of its control channel fail in the system.
pub(super) const CHANNEL_NOT_OPENED: &str = "the device's control channel could not be opened";

mod apple;

/// What the manager hands some sessions.
struct Given {
    /// The fixed Xiaomi handshake challenge of a replay, if any.
    challenge: Option<[u8; 16]>,
    /// Where a curve is kept before it is changed.
    curves: crate::saved_curves::Curves,
}

impl SessionKind {
    /// How to open this device's control channel.
    pub(super) fn profile(&self) -> LinkProfile {
        match self {
            Self::SonyV1 { profile, .. }
            | Self::SonyV2 { profile, .. }
            | Self::Galaxy { profile, .. }
            | Self::Nothing { profile, .. }
            | Self::Soundcore { profile, .. }
            | Self::MaybeSoundcore { profile, .. }
            | Self::Oppo { profile }
            | Self::Jabra { profile, .. }
            | Self::Gfps { profile } => LinkProfile::Rfcomm { service: *profile },
            Self::Xiaomi => LinkProfile::Rfcomm {
                service: XIAOMI_UUID,
            },
            Self::Sennheiser { older } => LinkProfile::Rfcomm {
                service: match older {
                    Some(model) if model.is_nautilus() => NAUTILUS_UUID,
                    Some(_) => OLDER_UUID,
                    None => SENNHEISER_UUID,
                },
            },
            Self::Bose { model } => LinkProfile::Rfcomm {
                service: model.service(),
            },
            Self::Cambridge | Self::Huawei { .. } => LinkProfile::Rfcomm { service: SPP_UUID },
            Self::Earbuds { model, .. } => earbuds_profile(model),
            Self::Vivo { .. } => LinkProfile::Rfcomm { service: VIVO_UUID },
            Self::Airpods { .. } => LinkProfile::L2cap { psm: AAP_PSM },
            Self::Edifier { model } => edifier_profile(model),
            Self::Jbl { model, .. } => LinkProfile::GattNamed {
                suffix: model.peer_suffix(),
                notify: JBL_NOTIFY,
                write: JBL_WRITE,
                discover: true,
            },
            Self::Pixel { .. } => LinkProfile::Rfcomm {
                service: GOOGLE_MAESTRO_UUID,
            },
        }
    }

    /// Runs the session over `link` until it ends.
    async fn run(
        &self,
        link: dc_transport::Link,
        reopen: Reopen,
        given: Given,
        clock: Clock,
        state: watch::Sender<DeviceSnapshot>,
        commands: mpsc::Receiver<SessionCommand>,
    ) -> SessionEnd {
        match self {
            Self::SonyV1 { model, .. } => run_sony_v1(link, model, clock, state, commands).await,
            Self::SonyV2 { model, .. } => run_sony_v2(link, model, clock, state, commands).await,
            Self::Galaxy { model, .. } => run_galaxy(link, model, clock, state, commands).await,
            Self::Pixel { model } => run_pixel(link, model, clock, state, commands).await,
            Self::Nothing { by_name, .. } => {
                run_nothing(link, *by_name, clock, state, commands, given.curves).await
            }
            Self::Soundcore { model, .. } => {
                run_soundcore(link, model, clock, state, commands).await
            }
            Self::MaybeSoundcore { model, .. } => {
                let model = row_in_use(model, &state.borrow());
                if self.unchecked(&state.borrow()) {
                    // still being set up: a front end waits for the model and shows nothing of it
                    state.send_modify(|s| {
                        *s = not_identified_snapshot(s.id, s.name.take(), LinkState::Connecting);
                    });
                }
                run_maybe_soundcore(link, model, clock, state, commands).await
            }
            Self::Bose { model } => run_bose(link, model, clock, state, commands).await,
            Self::Gfps { .. } => run_gfps(link, clock, state, commands).await,
            Self::Oppo { profile } => {
                run_oppo(link, *profile, clock, state, commands, given.curves).await
            }
            Self::Cambridge => run_cambridge(link, clock, state, commands).await,
            Self::Xiaomi => run_xiaomi(link, clock, given.challenge, state, commands).await,
            Self::Sennheiser { older } => {
                run_sennheiser(link, clock, *older, state, commands).await
            }
            Self::Airpods { model } => {
                run_airpods(link, reopen, clock, model, state, commands).await
            }
            Self::Edifier { model } => {
                run_edifier_model(link, model, clock, state, commands, given.curves).await
            }
            Self::Earbuds { model, .. } => {
                run_earbuds(link, model, clock, state, commands, given.curves).await
            }
            Self::Vivo { model } => run_vivo(link, model, clock, state, commands).await,
            Self::Jbl { model, address, .. } => {
                run_jbl(link, model, *address, clock, state, commands).await
            }
            Self::Huawei { model } => {
                run_huawei(link, clock, model, state, commands, given.curves).await
            }
            Self::Jabra { model, .. } => run_jabra(link, clock, model, state, commands).await,
        }
    }

    /// Every reading becomes `Unsupported` with `reason` and the retry hint (see
    /// [`sony_v1::refused`]), except what the model lacks, which keeps its own reason.
    pub(super) fn refused(&self, s: &mut DeviceSnapshot, refusal: Refusal) {
        self.not_opened(s, &refusal.text());
    }

    /// Every reading becomes `Unsupported` with `text`, except what the model lacks.
    fn not_opened(&self, s: &mut DeviceSnapshot, text: &str) {
        match self {
            Self::SonyV1 { model, .. } | Self::SonyV2 { model, .. } => {
                sony_v1::refused(s, model, text);
            }
            Self::Galaxy { model, .. } => galaxy_refused(s, model, text),
            Self::Pixel { .. }
            | Self::Nothing { .. }
            | Self::Soundcore { .. }
            | Self::MaybeSoundcore { .. }
            | Self::Bose { .. }
            | Self::Gfps { .. }
            | Self::Oppo { .. }
            | Self::Cambridge
            | Self::Xiaomi
            | Self::Sennheiser { .. }
            | Self::Airpods { .. }
            | Self::Edifier { .. }
            | Self::Vivo { .. }
            | Self::Earbuds { .. }
            | Self::Huawei { .. }
            | Self::Jbl { .. }
            | Self::Jabra { .. } => {
                self.unreadable(s, &ReadError::NotConnected);
                errors_to_refusal(s, text);
            }
        }
    }

    /// Like [`Self::refused`], with the text for a closed Bluetooth event stream (see
    /// [`sony_v1::refused_events_closed`]).
    pub(super) fn refused_events_closed(&self, s: &mut DeviceSnapshot, reason: &str) {
        match self {
            Self::SonyV1 { model, .. } | Self::SonyV2 { model, .. } => {
                sony_v1::refused_events_closed(s, model, reason);
            }
            Self::Galaxy { model, .. } => galaxy_refused_events_closed(s, model, reason),
            Self::Pixel { .. }
            | Self::Nothing { .. }
            | Self::Soundcore { .. }
            | Self::MaybeSoundcore { .. }
            | Self::Bose { .. }
            | Self::Gfps { .. }
            | Self::Oppo { .. }
            | Self::Cambridge
            | Self::Xiaomi
            | Self::Sennheiser { .. }
            | Self::Airpods { .. }
            | Self::Edifier { .. }
            | Self::Vivo { .. }
            | Self::Earbuds { .. }
            | Self::Huawei { .. }
            | Self::Jbl { .. }
            | Self::Jabra { .. } => {
                self.unreadable(s, &ReadError::NotConnected);
                errors_to_refusal(s, &format!("{reason} {EVENTS_CLOSED_HINT}"));
            }
        }
    }

    /// Every reading becomes `error`, except features the model lacks (see
    /// [`sony_v1::unreadable`]).
    pub(super) fn unreadable(&self, s: &mut DeviceSnapshot, error: &ReadError) {
        match self {
            Self::SonyV1 { model, .. } | Self::SonyV2 { model, .. } => {
                sony_v1::unreadable(s, model, error);
            }
            Self::Galaxy { model, .. } => galaxy_unreadable(s, model, error),
            Self::Pixel { model } => pixel_unreadable(s, model, error),
            Self::Nothing { by_name, .. } => nothing_unreadable(s, *by_name, error),
            Self::Soundcore { model, .. } => soundcore_unreadable(s, model, error),
            Self::MaybeSoundcore { model, .. } => {
                if !self.unchecked(s) {
                    soundcore_unreadable(s, row_in_use(model, s), error);
                }
            }
            Self::Bose { model } => bose_unreadable(s, model, error),
            Self::Gfps { .. } => gfps_unreadable(s, error),
            Self::Oppo { .. } => oppo_unreadable(s, error),
            Self::Cambridge => cambridge_unreadable(s, error),
            Self::Xiaomi => xiaomi_unreadable(s, error),
            Self::Sennheiser { .. } => sennheiser_unreadable(s, error),
            Self::Airpods { model } => airpods_unreadable(s, model, error),
            Self::Edifier { model } => edifier_model_unreadable(s, model, error),
            Self::Vivo { model } => vivo_unreadable(s, model, error),
            Self::Earbuds { model, .. } => earbuds_unreadable(s, model, error),
            Self::Jbl { model, .. } => jbl_unreadable(s, model, error),
            Self::Huawei { model } => huawei_unreadable(s, model, error),
            Self::Jabra { model, .. } => jabra_unreadable(s, model, error),
        }
    }

    /// Whether the device was tried by its name and no state has named the model.
    pub(super) fn unchecked(&self, s: &DeviceSnapshot) -> bool {
        matches!(self, Self::MaybeSoundcore { .. }) && s.soundcore.is_none()
    }

    /// The readings of a device that offers no control channel of this kind. Only a GATT link
    /// answers `ServiceNotFound`, and a device tried by its name can turn out to be another one; the
    /// other kinds never get here, and would show `NoReply`.
    fn no_channel(&self, s: &mut DeviceSnapshot) {
        match self {
            Self::Edifier { model } => edifier_unsupported(s, model, NO_EDIFIER_CHANNEL),
            Self::MaybeSoundcore { .. } => {
                let why = why_not_read(s);
                *s = not_recognised_snapshot(s.id, s.name.take(), s.link);
                if let Some(reason) = why {
                    s.listening = Reading::Unsupported {
                        reason: reason.clone(),
                    };
                    s.equalizer = Reading::Unsupported {
                        reason: reason.clone(),
                    };
                    s.firmware = Reading::Unsupported { reason };
                }
            }
            Self::Earbuds { model, .. } if on_low_energy(model) => {
                self.unreadable(s, &ReadError::NotConnected);
                errors_to_refusal(s, NO_EARBUDS_CHANNEL);
            }
            Self::Jbl { model, .. } => {
                let why = s.jbl.as_mut().and_then(|j| j.link_refused.take());
                jbl_unsupported(s, model, why.as_deref().unwrap_or(NO_LINK));
            }
            Self::SonyV1 { .. }
            | Self::SonyV2 { .. }
            | Self::Galaxy { .. }
            | Self::Pixel { .. }
            | Self::Nothing { .. }
            | Self::Soundcore { .. }
            | Self::Bose { .. }
            | Self::Gfps { .. }
            | Self::Oppo { .. }
            | Self::Cambridge
            | Self::Xiaomi
            | Self::Sennheiser { .. }
            | Self::Airpods { .. }
            | Self::Vivo { .. }
            | Self::Earbuds { .. }
            | Self::Huawei { .. }
            | Self::Jabra { .. } => self.unreadable(s, &ReadError::NoReply),
        }
    }
}

/// What the check of a device tried by its name said of a state it could not use.
fn why_not_read(s: &DeviceSnapshot) -> Option<String> {
    match &s.firmware {
        Reading::Unsupported { reason } => Some(reason.clone()),
        Reading::Value { .. } | Reading::Error(_) => None,
    }
}

/// The device a supervisor looks after.
pub(super) struct Target {
    pub(super) id: DeviceId,
    pub(super) addr: BtAddr,
    pub(super) kind: SessionKind,
    /// When the device was last connected before this supervisor started, if known (from
    /// [`connecting`]).
    pub(super) last_seen: Option<Timestamp>,
}

/// Marks the link `Connecting` as a supervisor is about to start, so a front end reading the
/// devices right after a listing never sees a connected device as not connected. Returns when
/// the device was last connected, if known.
pub(super) fn connecting(state: &watch::Sender<DeviceSnapshot>) -> Option<Timestamp> {
    let mut last_seen = None;
    state.send_if_modified(|s| match s.link {
        LinkState::NotConnected { last_seen: seen } => {
            last_seen = seen;
            s.link = LinkState::Connecting;
            true
        }
        LinkState::Lost { at } => {
            last_seen = Some(at);
            s.link = LinkState::Connecting;
            true
        }
        LinkState::Connecting | LinkState::Connected { .. } | LinkState::Reconnecting { .. } => {
            false
        }
    });
    last_seen
}

/// Why the supervisor stops.
#[derive(Debug, Clone, Copy)]
enum Exit {
    /// The manager is shutting down.
    Shutdown,
    /// The OS no longer reports the device connected, or it cannot be reached.
    Gone,
    /// The OS refused the open; no supervisor runs until the refusal is cleared.
    Refused(Refusal),
}

/// Runs until shutdown, until the device is gone, or until the OS refuses the open; returns the
/// device's id, its snapshot channel (which tells the manager which entry this supervisor
/// served) and the refusal, if any.
pub(super) async fn run(
    shared: Arc<Shared>,
    target: Target,
    state: watch::Sender<DeviceSnapshot>,
    os_connected: watch::Receiver<bool>,
    gate: Gate,
    span: Span,
) -> (DeviceId, watch::Sender<DeviceSnapshot>, Option<Refusal>) {
    let id = target.id;
    let mut supervisor = Supervisor {
        cancel: shared.cancel.subscribe(),
        state,
        os_connected,
        gate,
        attempt: 0,
        short: ShortSessions::default(),
        discovery: Discovery::default(),
        parked: false,
        busy_since: None,
        unreached_since: None,
        last_seen: target.last_seen,
        own: apple::Own::of(&shared, &target),
        shared,
        target,
    };
    if let SessionKind::Jbl { model, .. } = supervisor.target.kind {
        supervisor.state.send_modify(|s| link_tried_again(s, model));
    }
    // What an earlier connection read over Fast Pair no longer counts.
    if let SessionKind::Earbuds { model, .. } = supervisor.target.kind
        && supervisor.state.borrow().gfps.is_some()
    {
        let why = ReadError::NotReadYet;
        supervisor
            .state
            .send_modify(|s| earbuds_unreadable(s, model, &why));
    }
    async move {
        let exit = supervisor.serve().await;
        supervisor.finish(exit);
        info!(?exit, "supervisor ended");
        let refused = match exit {
            Exit::Refused(refusal) => Some(refusal),
            Exit::Shutdown | Exit::Gone => None,
        };
        (id, supervisor.state, refused)
    }
    .instrument(span)
    .await
}

struct Supervisor {
    shared: Arc<Shared>,
    target: Target,
    state: watch::Sender<DeviceSnapshot>,
    os_connected: watch::Receiver<bool>,
    gate: Gate,
    cancel: watch::Receiver<bool>,
    /// Index into the backoff schedule of the next delay.
    attempt: usize,
    /// Decides whether a session that worked starts the schedule over.
    short: ShortSessions,
    /// Decides which GATT opens may run LE discovery.
    discovery: Discovery,
    /// Whether the device was found to offer no control channel.
    parked: bool,
    /// When the control channel was first found busy, while it stays busy.
    busy_since: Option<Timestamp>,
    /// When the device was first shown as not reached, for any reason, while it stays so.
    unreached_since: Option<Timestamp>,
    /// When the device was last connected before this supervisor started, if known.
    last_seen: Option<Timestamp>,
    /// Set for a link that is opened only when the person chose it (`apple.rs`).
    own: Option<apple::Own>,
}

impl Supervisor {
    fn now(&self) -> Timestamp {
        self.shared.clock().now()
    }

    /// Whether the device has left the listing (its entry, and the sender of `os_connected`,
    /// are gone).
    fn removed(&self) -> bool {
        self.os_connected.has_changed().is_err()
    }

    /// Sets this device's control state, unless the device left the listing.
    fn set_control(&self, control: Control) {
        self.shared
            .set_control(self.target.id, &self.state, control);
    }

    /// Whether the OS lists the device connected right now and it is still this supervisor's;
    /// `Err` on shutdown.
    async fn listed_connected(&mut self) -> Result<bool, Exit> {
        let addr = self.target.addr;
        match or_cancelled(&mut self.cancel, self.shared.os_connected(addr)).await {
            Some(connected) => Ok(connected && !self.removed()),
            None => Err(Exit::Shutdown),
        }
    }

    /// Waits while a disconnect asked for here is being answered; `Err` if it went through.
    async fn may_open(&mut self) -> Result<(), Exit> {
        match or_cancelled(&mut self.cancel, self.gate.may_open()).await {
            Some(true) => Ok(()),
            Some(false) => Err(Exit::Gone),
            None => Err(Exit::Shutdown),
        }
    }

    async fn serve(&mut self) -> Exit {
        loop {
            if let Err(exit) = self.wait_until_wanted().await {
                return exit;
            }
            if let Err(exit) = self.attempt_once().await {
                return exit;
            }
            if self.given_up() {
                continue;
            }
            if let Err(exit) = self.back_off().await {
                return exit;
            }
        }
    }

    /// One open, and the session if it opened. `Err` ends the supervisor.
    async fn attempt_once(&mut self) -> Result<(), Exit> {
        if self.removed() {
            return Err(Exit::Gone);
        }
        self.may_open().await?;
        let (profile, discovering) = self.next_open();
        let opening = self.gate.opening().await;
        let mut wish = self.wish();
        let opened = tokio::select! {
            biased;
            () = cancelled(&mut self.cancel) => return Err(Exit::Shutdown),
            () = apple::turned_off(&mut wish) => return Ok(()),
            () = self.gate.closed() => {
                debug!("a disconnect was asked for while opening");
                return Ok(());
            }
            opened = self.shared.transport().open(self.target.addr, profile) => opened,
        };
        drop(opening);
        if discovering {
            self.discovery.ended();
        }
        if self.removed() {
            debug!("device left the listing while opening");
            return Err(Exit::Gone);
        }
        self.open_ended(opened).await
    }

    /// How the next open is made, and whether it may run LE discovery.
    fn next_open(&mut self) -> (LinkProfile, bool) {
        let mut discovering = false;
        let mut profile = self.target.kind.profile();
        if let LinkProfile::Gatt { discover, .. } | LinkProfile::GattNamed { discover, .. } =
            &mut profile
        {
            discovering = self.discovery.open();
            *discover = discovering;
        }
        (profile, discovering)
    }

    /// The session if the open succeeded, else what its error means for this device.
    async fn open_ended(
        &mut self,
        opened: Result<dc_transport::Link, TransportError>,
    ) -> Result<(), Exit> {
        match opened {
            Ok(link) => self.opened(link).await,
            Err(error) if self.discovery.to_come() && jbl_not_opened(&error).is_some() => {
                debug!(
                    error = error_kind(&error),
                    "the lost control link did not come back yet; it is looked for again"
                );
                Ok(())
            }
            Err(error) if self.jbl_goes_on_over_fast_pair(jbl_not_opened(&error)) => Ok(()),
            Err(error) if self.earbuds_go_on_over_fast_pair(&error) => Ok(()),
            Err(_) if self.asks_elsewhere() => Ok(()),
            Err(error) => {
                self.own_open_failed(&error);
                self.open_failed(error).await
            }
        }
    }

    /// A JBL control link that is not used, for `reason`: when the device lists Fast Pair, the
    /// supervisor reads it over that until it disconnects, and this is `true`. `None` and every
    /// other device: `false`, and nothing changes.
    fn jbl_goes_on_over_fast_pair(&mut self, reason: Option<&str>) -> bool {
        let (
            Some(reason),
            SessionKind::Jbl {
                fast_pair: Some(profile),
                ..
            },
        ) = (reason, self.target.kind)
        else {
            return false;
        };
        info!(reason, "JBL control link not used; going on over Fast Pair");
        self.target.kind = SessionKind::Gfps { profile };
        self.attempt = 0;
        self.busy_since = None;
        self.state.send_modify(|s| {
            s.link = LinkState::Connecting;
            read_over_fast_pair(s, reason);
        });
        true
    }

    /// The same for earbuds on Bluetooth LE: no LE link was opened, and Fast Pair has their batteries.
    fn earbuds_go_on_over_fast_pair(&mut self, error: &TransportError) -> bool {
        let SessionKind::Earbuds {
            model,
            fast_pair: Some(profile),
        } = self.target.kind
        else {
            return false;
        };
        let Some(reason) = earbuds_not_opened(error) else {
            return false;
        };
        info!(reason, "no Bluetooth LE link; going on over Fast Pair");
        self.target.kind = SessionKind::Gfps { profile };
        self.attempt = 0;
        self.busy_since = None;
        self.state.send_modify(|s| {
            s.link = LinkState::Connecting;
            gfps_unreadable(s, &ReadError::NotReadYet);
            settings_unsupported(s, model, reason);
        });
        true
    }

    /// What is tried after a service that did not name the model: the serial port after a vendor service, where the device
    /// lists it, and then Fast Pair, where it has that. `false` when nothing is left, or the device was not tried by its
    /// name. Each step is taken once on a connection.
    fn asks_elsewhere(&mut self) -> bool {
        if !self.unchecked() {
            return false;
        }
        let SessionKind::MaybeSoundcore {
            model,
            profile,
            fast_pair,
            serial,
        } = self.target.kind
        else {
            return false;
        };
        if profile != SPP_UUID && serial {
            info!("the service did not name the model; asking on the serial port");
            self.target.kind = SessionKind::MaybeSoundcore {
                model,
                profile: SPP_UUID,
                fast_pair,
                serial,
            };
        } else if let Some(profile) = fast_pair {
            info!("no state named the model; going on over Fast Pair");
            self.target.kind = SessionKind::Gfps { profile };
            self.state.send_modify(|s| {
                let why = why_not_read(s);
                *s = gfps_snapshot(s.id, s.name.take());
                s.link = LinkState::Connecting;
                if let Some(reason) = why {
                    s.equalizer = Reading::Unsupported { reason };
                }
            });
        } else {
            return false;
        }
        self.attempt = 0;
        self.busy_since = None;
        true
    }

    /// Why the JBL link that just ended is not used, if its session found that.
    fn jbl_refused(&self) -> Option<String> {
        self.state.borrow().jbl.as_ref()?.link_refused.clone()
    }

    /// The control channel opened: run the session, then handle the drop.
    async fn opened(&mut self, link: dc_transport::Link) -> Result<(), Exit> {
        self.busy_since = None;
        self.answered();
        let opened = tokio::time::Instant::now();
        let end = self.session(link).await?;
        if self.turned_off() {
            return Ok(());
        }
        self.own_link_closed();
        let named = crate::check::is_named(&self.state.borrow());
        let ready = end.initialised;
        let journal = &self.shared.journal;
        journal.session_ended(self.target.id, Ended { ready, named });
        if end.initialised && matches!(self.target.kind, SessionKind::Jbl { .. }) {
            self.discovery.link_lost();
        }
        // each service is asked once: another try would send again to a device that did not name the model
        if self.unchecked() {
            if self.asks_elsewhere() {
                return Ok(());
            }
            return self.no_channel().await;
        }
        if end.initialised && self.short.starts_over(opened.elapsed()) {
            self.attempt = 0;
        } else if matches!(self.target.kind, SessionKind::Jbl { .. }) {
            let reason = self.jbl_refused();
            if self.jbl_goes_on_over_fast_pair(reason.as_deref()) {
                return Ok(());
            }
            // Whose link it is does not change by opening it again; a drop may have been chance.
            if reason.is_some_and(|r| r != NOT_OPENED) {
                return self.no_channel().await;
            }
        }
        self.lost().await
    }

    /// An open failed: busy shows as such, a refusal or an unreachable device ends the
    /// supervisor, anything else is retried on the backoff.
    async fn open_failed(&mut self, error: TransportError) -> Result<(), Exit> {
        match error {
            TransportError::ProfileBusy => {
                self.busy(Control::Busy, &ReadError::ControlChannelBusy);
                Ok(())
            }
            TransportError::HeldBySystem => {
                self.busy(Control::HeldBySystem, &ReadError::HeldBySystem);
                Ok(())
            }
            TransportError::ConnectionRefused => {
                debug!("the device refused the open; retrying on the backoff");
                self.unreached(Control::RefusedByDevice, |kind, s| {
                    kind.unreadable(s, &ReadError::ConnectionRefused);
                });
                Ok(())
            }
            TransportError::Timeout => {
                debug!("open timed out; retrying on the backoff");
                self.keep_trying().await?;
                self.unreached(Control::NoAnswer, |kind, s| {
                    kind.unreadable(s, &ReadError::NoReply);
                });
                Ok(())
            }
            TransportError::Unsupported { .. } | TransportError::PermissionDenied => {
                refused_open(&error)
            }
            TransportError::NotConnected
            | TransportError::NotPaired
            | TransportError::AdapterMissing
            | TransportError::ServiceGone
            | TransportError::AdapterOff => self.unreachable(&error).await,
            TransportError::ServiceNotFound => self.not_found(&error).await,
            TransportError::NotOnThisPlatform | TransportError::Os(_) => {
                self.failed_attempt(&error).await
            }
        }
    }

    /// The open failed in the OS: retried on the backoff.
    async fn failed_attempt(&mut self, error: &TransportError) -> Result<(), Exit> {
        debug!(
            error = error_kind(error),
            "open failed; retrying on the backoff"
        );
        self.keep_trying().await?;
        self.unreached(Control::NotOpened, |kind, s| {
            kind.not_opened(s, CHANNEL_NOT_OPENED);
        });
        Ok(())
    }

    /// Opens another link of this device's kind, for the session that needs one
    /// ([`crate::session::airpods`]).
    fn reopen(&self) -> Reopen {
        let transport = self.shared.transport_handle();
        let (addr, profile) = (self.target.addr, self.target.kind.profile());
        let wish = self.wish();
        Box::new(move || {
            let transport = Arc::clone(&transport);
            let wanted = wish.as_ref().is_none_or(|w| w.borrow().on);
            Box::pin(async move {
                if wanted {
                    transport.open(addr, profile).await
                } else {
                    Err(TransportError::NotConnected)
                }
            })
        })
    }

    /// Runs the session until the link drops (`Ok`) or the manager shuts down (`Err`).
    async fn session(&mut self, link: dc_transport::Link) -> Result<SessionEnd, Exit> {
        let (commands, rx) = mpsc::channel(COMMAND_CAPACITY);
        self.set_control(Control::Session(commands.clone()));
        let session = self.target.kind.run(
            link,
            self.reopen(),
            Given {
                challenge: self.shared.config().xiaomi_challenge,
                curves: self.shared.curves.clone(),
            },
            self.shared.clock().clone(),
            self.state.clone(),
            rx,
        );
        tokio::pin!(session);
        let mut wish = self.wish();
        let result = tokio::select! {
            biased;
            () = cancelled(&mut self.cancel) => Err(()),
            () = apple::turned_off(&mut wish) => {
                // As on shutdown below: the queue may be full, and the session drains it.
                tokio::select! {
                    biased;
                    end = &mut session => Ok(end),
                    _ = commands.send(SessionCommand::Close) => Ok((&mut session).await),
                }
            }
            end = &mut session => Ok(end),
        };
        self.set_control(Control::Idle);
        if let Ok(end) = result {
            return Ok(end);
        }
        // Shutdown. Close the link: the session marks every value stale and the link not
        // connected, and drops the link so another app can connect (rule D4). The session keeps
        // running while the Close waits for room, so a full command queue drains instead of
        // blocking the shutdown.
        tokio::select! {
            biased;
            _ = &mut session => return Err(Exit::Shutdown),
            _ = commands.send(SessionCommand::Close) => {}
        }
        drop(commands);
        session.await;
        Err(Exit::Shutdown)
    }

    /// The link dropped (the session set `Lost { at }`): reconnect if the OS still reports the
    /// device connected.
    async fn lost(&mut self) -> Result<(), Exit> {
        self.may_open().await?;
        if !self.listed_connected().await? {
            return Err(Exit::Gone);
        }
        let now = self.now();
        self.state.send_modify(|s| {
            let lost_at = match s.link {
                LinkState::Lost { at } => at,
                LinkState::NotConnected { .. }
                | LinkState::Connecting
                | LinkState::Connected { .. }
                | LinkState::Reconnecting { .. } => now,
            };
            s.link = LinkState::Reconnecting { lost_at };
        });
        Ok(())
    }

    /// The device could not be reached: retried on the backoff while the OS still lists it
    /// connected (the listing and the open can disagree), the end of the supervisor otherwise.
    async fn unreachable(&mut self, error: &TransportError) -> Result<(), Exit> {
        if self.listed_connected().await? {
            debug!(
                error = error_kind(error),
                "open failed though the device is listed connected; retrying on the backoff"
            );
            Ok(())
        } else {
            debug!(error = error_kind(error), "device cannot be reached");
            Err(Exit::Gone)
        }
    }

    /// The open found no such channel: on a GATT link the device has none (see
    /// [`Self::no_channel`]); on another link it is a failed attempt.
    async fn not_found(&mut self, error: &TransportError) -> Result<(), Exit> {
        match self.target.kind.profile() {
            LinkProfile::Gatt { .. } | LinkProfile::GattNamed { .. } => {
                self.answered();
                self.no_channel().await
            }
            LinkProfile::Rfcomm { .. } | LinkProfile::L2cap { .. } => {
                self.failed_attempt(error).await
            }
        }
    }

    fn unchecked(&self) -> bool {
        self.target.kind.unchecked(&self.state.borrow())
    }

    /// A failed open is tried again on the backoff. A device tried by its name is given up at the third one, so it
    /// does not stay unidentified for as long as it is connected.
    async fn keep_trying(&mut self) -> Result<(), Exit> {
        if self.attempt >= 2 && self.unchecked() {
            self.no_channel().await
        } else {
            Ok(())
        }
    }

    /// The device offers no control channel: say so, and open nothing until the OS reports it
    /// disconnected. Always `Err`: the supervisor ends then, or on shutdown.
    async fn no_channel(&mut self) -> Result<(), Exit> {
        info!("no control channel found; waiting for the device to connect again");
        let why = "the device has no channel this app can use, or did not say that it is one of \
                   those it may be; the app tries again when it next connects";
        self.shared.journal.stopped(self.target.id, why);
        self.parked = true;
        let now = self.now();
        let kind = self.target.kind;
        self.state.send_modify(|s| {
            if !matches!(s.link, LinkState::Connected { .. }) {
                s.link = LinkState::Connected { since: now };
            }
            kind.no_channel(s);
        });
        if !self.listed_connected().await? {
            return Err(Exit::Gone);
        }
        tokio::select! {
            biased;
            () = cancelled(&mut self.cancel) => Err(Exit::Shutdown),
            () = gone(&mut self.os_connected) => Err(Exit::Gone),
        }
    }

    /// The channel is busy: the device is connected but cannot be read.
    fn busy(&mut self, control: Control, error: &ReadError) {
        self.unreached_since = None;
        let now = self.now();
        let since = *self.busy_since.get_or_insert(now);
        debug!("control channel busy; retrying on the backoff");
        self.set_control(control);
        let kind = self.target.kind;
        self.state.send_if_modified(|s| {
            let before = s.clone();
            s.link = LinkState::Connected { since };
            kind.unreadable(s, error);
            *s != before
        });
    }

    /// The device did not answer the open or refused it, or the open failed in the system. From
    /// the end of the first round of attempts on, `why` puts the reason on the readings, unless the
    /// link already says it was lost.
    fn unreached(&mut self, control: Control, why: impl Fn(SessionKind, &mut DeviceSnapshot)) {
        if self.unreached_since.is_none()
            && self.attempt.saturating_add(1) < self.shared.config().round()
        {
            return;
        }
        let since = self.unreached_since.unwrap_or_else(|| self.now());
        let kind = self.target.kind;
        let mut shown = false;
        self.state.send_if_modified(|s| {
            shown = s.link == LinkState::Connecting
                || self.busy_since.is_some()
                || self.unreached_since.is_some();
            let before = s.clone();
            if shown {
                s.link = LinkState::Connected { since };
                why(kind, s);
            }
            *s != before
        });
        if shown {
            self.busy_since = None;
            self.unreached_since = Some(since);
            self.set_control(control);
        }
    }

    /// The device was reached, or has no such channel: back to `Connecting`, with nothing read.
    fn answered(&mut self) {
        if self.unreached_since.take().is_none() {
            return;
        }
        self.set_control(Control::Idle);
        let kind = self.target.kind;
        self.state.send_modify(|s| {
            s.link = LinkState::Connecting;
            kind.unreadable(s, &ReadError::NotConnected);
        });
    }

    /// Waits for the next delay of the schedule; ends early on shutdown or when the OS reports
    /// the device gone.
    async fn back_off(&mut self) -> Result<(), Exit> {
        let delay = self.shared.config().backoff_ms(self.attempt);
        self.attempt = self.attempt.saturating_add(1);
        let wait = Duration::from_millis(delay);
        self.shared.journal.next_try(self.target.id, wait);
        let mut checks = self.shared.check_now.subscribe();
        let mut wish = self.wish();
        tokio::select! {
            biased;
            () = cancelled(&mut self.cancel) => return Err(Exit::Shutdown),
            () = gone(&mut self.os_connected) => return Err(Exit::Gone),
            () = apple::turned_off(&mut wish) => return Ok(()),
            // The person asked for a check: the same attempt, made now.
            () = asked_for(&mut checks, self.target.id) => {}
            () = tokio::time::sleep(wait) => {}
        }
        if self.listed_connected().await? {
            Ok(())
        } else {
            Err(Exit::Gone)
        }
    }

    /// The final snapshot once no session will run.
    fn finish(&mut self, exit: Exit) {
        let why = match exit {
            Exit::Shutdown => "the app is closing",
            Exit::Gone => "the system says that the device is no longer connected",
            Exit::Refused(_) => {
                "the system refused the connection, and asking again would not help"
            }
        };
        self.shared.journal.stopped(self.target.id, why);
        self.set_control(match exit {
            Exit::Refused(refusal) => Control::Refused(refusal),
            Exit::Gone | Exit::Shutdown => Control::Idle,
        });
        let now = self.now();
        let kind = self.target.kind;
        let busy = self.busy_since.is_some() || self.unreached_since.is_some() || self.parked;
        let last_seen = self.last_seen;
        let asked = self.gate.disconnect_asked();
        self.state.send_if_modified(|s| {
            let before = s.clone();
            s.link = match (s.link, exit) {
                // The session already said how it ended.
                (
                    link @ (LinkState::Lost { .. } | LinkState::NotConnected { .. }),
                    Exit::Gone | Exit::Shutdown,
                ) => link,
                (LinkState::Reconnecting { lost_at }, Exit::Gone) => {
                    LinkState::Lost { at: lost_at }
                }
                (LinkState::Reconnecting { lost_at }, Exit::Shutdown) => LinkState::NotConnected {
                    last_seen: Some(lost_at),
                },
                (LinkState::Connected { .. }, Exit::Gone | Exit::Shutdown) => {
                    LinkState::NotConnected {
                        last_seen: Some(now),
                    }
                }
                (LinkState::Connecting, Exit::Gone | Exit::Shutdown) => {
                    LinkState::NotConnected { last_seen }
                }
                (LinkState::Connected { since }, Exit::Refused(_)) => {
                    LinkState::Connected { since }
                }
                // An open is only tried while the OS lists the device connected, and the OS
                // refused it rather than failing to reach it.
                (
                    LinkState::Connecting
                    | LinkState::Reconnecting { .. }
                    | LinkState::Lost { .. }
                    | LinkState::NotConnected { .. },
                    Exit::Refused(_),
                ) => LinkState::Connected { since: now },
            };
            // A device disconnected on request was not lost.
            if asked && let LinkState::Lost { at } = s.link {
                s.link = LinkState::NotConnected {
                    last_seen: Some(at),
                };
            }
            if let Exit::Refused(refusal) = exit {
                kind.refused(s, refusal);
            } else if busy {
                kind.unreadable(s, &ReadError::NotConnected);
            }
            *s != before
        });
    }
}

/// What ends or delays the supervisor when the OS refuses the open. `refusal` is `Some` for
/// exactly `Unsupported` and `PermissionDenied`; its `None` arm only keeps the match total
/// without a wildcard, and backs off rather than ending, so a drift between the two can never
/// become a tight respawn loop.
fn refused_open(error: &TransportError) -> Result<(), Exit> {
    match refusal(error) {
        Some(refusal) => {
            debug!(
                error = error_kind(error),
                "the OS refused the open; not retried until the device reconnects"
            );
            Err(Exit::Refused(refusal))
        }
        None => Ok(()),
    }
}

/// Why a JBL control link that could not be opened is not used, when Fast Pair can take its place:
/// the system cannot open such a link, none was found, or this one failed. The other errors say
/// nothing about the control link: Fast Pair would meet them as well.
fn jbl_not_opened(error: &TransportError) -> Option<&'static str> {
    match error {
        TransportError::Unsupported { reason } => Some(reason),
        TransportError::ServiceNotFound => Some(NO_LINK),
        TransportError::Timeout | TransportError::ConnectionRefused | TransportError::Os(_) => {
            Some(NOT_OPENED)
        }
        TransportError::PermissionDenied
        | TransportError::ProfileBusy
        | TransportError::HeldBySystem
        | TransportError::NotConnected
        | TransportError::NotPaired
        | TransportError::AdapterMissing
        | TransportError::ServiceGone
        | TransportError::AdapterOff
        | TransportError::NotOnThisPlatform => None,
    }
}

/// The same for earbuds on Bluetooth LE.
fn earbuds_not_opened(error: &TransportError) -> Option<&'static str> {
    jbl_not_opened(error).map(|reason| match reason {
        NO_LINK => NO_EARBUDS_CHANNEL,
        NOT_OPENED => EARBUDS_NOT_OPENED,
        reason => reason,
    })
}

/// Resolves once a check runs for `device`.
async fn asked_for(checks: &mut watch::Receiver<Option<DeviceId>>, device: DeviceId) {
    // Without the sender the manager is gone, and the caller learns of that by itself.
    while checks.changed().await.is_ok() {
        if *checks.borrow_and_update() == Some(device) {
            return;
        }
    }
    std::future::pending::<()>().await;
}

/// Resolves once the OS no longer reports the device connected (or the device was removed).
async fn gone(os_connected: &mut watch::Receiver<bool>) {
    let _ = os_connected.wait_for(|c| !*c).await;
}

#[cfg(test)]
mod nothing_tests {
    use super::*;
    use dc_protocol::nothing::models::NOTHING_UUID;

    // derived-upstream: nothingBudsDevice.js:16-21 (the control channel is the vendor RFCOMM
    // service), c7d169b.
    #[test]
    fn nothing_profile_is_vendor_rfcomm() {
        let kind = SessionKind::Nothing {
            by_name: None,
            profile: NOTHING_UUID,
        };
        assert_eq!(
            kind.profile(),
            LinkProfile::Rfcomm {
                service: NOTHING_UUID
            }
        );
    }
}
