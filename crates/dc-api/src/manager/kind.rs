//! What the model table says about a paired device, and the snapshot a device of that kind starts
//! with.

use dc_core::{Brand, DeviceClass, DeviceId, LinkState, ReadError, Reading, Timestamp};
use dc_protocol::airpods::models::{AirpodsMatch, AirpodsModel, match_airpods};
use dc_protocol::bose::guard::nothing_sent as bose_nothing_sent;
use dc_protocol::bose::models::{BoseMatch, BoseModel};
use dc_protocol::cambridge::models::{CambridgeMatch, OtherModel, other_melomania};
use dc_protocol::earbuds::models::{Reach, reach};
use dc_protocol::edifier::catalog::{EdifierModel, UNKNOWN, by_name as edifier_by_name};
use dc_protocol::edifier::models::is_edifier;
use dc_protocol::galaxy::buds_on;
use dc_protocol::galaxy::models::{GalaxyMatch, GalaxyModel};
use dc_protocol::gfps::recognise::match_gfps;
use dc_protocol::huawei::models::HuaweiModel;
use dc_protocol::jabra::models::JabraModel;
use dc_protocol::jbl::models::{JblModel, match_jbl};
use dc_protocol::model::{
    DeviceFacts, Family, GFPS_UUID, MatchResult, ModelEntry, ModelMatch, OPPO_SHARED_UUID,
    OPPO_UUID, Uuid128, match_device,
};
use dc_protocol::nothing::models::{NOTHING_UUID, NothingModel, is_nothing, model_by_name};
use dc_protocol::oppo::models::{FAMILY_LABEL, on_shared_service};
use dc_protocol::pixel::models::{PixelModel, match_pixel};
use dc_protocol::sennheiser::models::{SennheiserModel, is_sennheiser};
use dc_protocol::sennheiser::{nautilus, older};
use dc_protocol::soundcore::guard::nothing_sent;
use dc_protocol::soundcore::models::{SoundcoreMatch, SoundcoreModel, match_soundcore};
use dc_protocol::soundcore::models::{asked_before_fast_pair, rows_a_state_may_name};
use dc_protocol::vivo::models::{Body, VivoMatch, VivoModel, match_vivo};
use dc_protocol::xiaomi::models::is_xiaomi;
use dc_transport::PairedDevice;

use super::supervisor::SessionKind;
use crate::DeviceSnapshot;
use crate::airpods::airpods_unreadable;
use crate::bose_offer::has_settings;
use crate::bose_snapshot::bose_unreadable;
use crate::cambridge::{MODEL, cambridge_unreadable, other_unsupported};
use crate::earbuds;
use crate::edifier::{edifier_model_unreadable, edifier_unreadable};
use crate::frames::{
    bose_of, cambridge_of, earbuds_of, galaxy_of, huawei_of, jabra_of, maybe_soundcore_of,
};
use crate::galaxy_snapshot::galaxy_unreadable;
use crate::gfps_snapshot::{gfps_snapshot, gfps_unreadable};
use crate::huawei::huawei_unreadable;
use crate::jabra::jabra_unreadable;
use crate::jbl::jbl_unreadable;
use crate::nothing::nothing_unreadable;
use crate::oppo::oppo_unreadable;
use crate::pixel_snapshot::pixel_unreadable;
use crate::sennheiser::sennheiser_unreadable;
use crate::snapshot::{SettingsSupport, listening_modes_of};
use crate::soundcore::{settings_support, soundcore_unreadable};
use crate::vivo::{vivo_unreadable, vivo_unsupported};
use crate::xiaomi::xiaomi_unreadable;

/// What the model table says about a paired device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    /// No Sony UUID, or no table entry matches.
    NotRecognised,
    /// The OS has not read this device's identity facts yet (`identity_known` is false), so no
    /// verdict about its model is possible; re-checked on every listing (rule A1).
    NotIdentifiedYet,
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
    /// The Galaxy Buds On: named and sent nothing, as no status layout of it is proven.
    GalaxyBudsOn,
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
    /// A device that no brand module and no Fast Pair service claims, with the exact name of a Soundcore model that is
    /// reached on the serial port. It is not recognised: the session asks for the state once, and only a state that
    /// names this model makes it one.
    MaybeSoundcore(&'static SoundcoreModel, Uuid128, Option<Uuid128>, bool),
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
    /// A newer Melomania with the Connect protocol and its full service fingerprint.
    CambridgeConnect(&'static OtherModel),
    /// Xiaomi or Redmi earbuds, recognised by their service UUID alone. The model comes from the
    /// vendor and product id their session reads.
    Xiaomi,
    /// A Sennheiser device, recognised by its control service alone and only when no other family
    /// claims the device. The model comes from the model id its session reads.
    Sennheiser,
    /// One of the older Sennheiser headphones, recognised by their control service and the whole Bluetooth name.
    SennheiserOlder(&'static SennheiserModel),
    /// AirPods or Beats, recognised by the Apple accessory service and the Apple product id in the
    /// modalias.
    Airpods(&'static AirpodsModel),
    /// Another Melomania, recognised by its name when nothing else claims the device. It has no
    /// session.
    CambridgeOther(&'static OtherModel),
    /// Edifier earbuds, recognised by Edifier's serial service alone; the families matched before
    /// it in [`Kind::of`] still win. The model is not known.
    Edifier,
    /// An Edifier device, recognised like [`Kind::Edifier`], whose Bluetooth name is a model's.
    EdifierModel(&'static EdifierModel),
    /// A vivo or iQOO model of the table, recognised by the control service and its exact name.
    Vivo(&'static VivoModel),
    /// A model of `crate::earbuds`, recognised by its whole name and, where it is reached over the serial port, that
    /// service. With it the Fast Pair service of one that is reached over Bluetooth LE, if the device lists it: it is read
    /// when no LE link is opened.
    Earbuds(&'static earbuds::Model, Option<Uuid128>),
    /// Another vivo or iQOO device, sent nothing: the model its name says, if any. Asked for only
    /// after Fast Pair (`not_recognised_or_gfps`).
    VivoListed(Option<&'static VivoModel>),
    /// A JBL model, recognised by its exact Bluetooth name and only when no other family claims
    /// the device. The session goes on only once the device showed that it is this model.
    Jbl {
        model: &'static JblModel,
        /// The paired device's address, which the device must report.
        address: [u8; 6],
        /// The Fast Pair service, if the device lists it: it is read when the control link is not
        /// used.
        fast_pair: Option<Uuid128>,
    },
    /// A Huawei or Honor model, recognised by its whole name and the serial port service, and only
    /// when no other family claims the device. A session runs unless the model is known by name only.
    Huawei(&'static HuaweiModel),
    /// A Jabra device, recognised by its whole Bluetooth name. A session runs only for a model
    /// whose answers are known.
    Jabra(&'static JabraModel, Uuid128),
}

impl Kind {
    pub(crate) fn of(device: &PairedDevice) -> Self {
        if !device.identity_known {
            return Self::NotIdentifiedYet;
        }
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
        if let Some(kind) = Self::apple(device, &facts) {
            return kind;
        }
        // The Nothing vendor service decides before the Sony table and so before Fast Pair
        // (owner ruling 5).
        if is_nothing(&device.uuids) {
            return Self::Nothing {
                by_name: device.name.as_deref().and_then(model_by_name),
                profile: NOTHING_UUID,
            };
        }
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
            Some(CambridgeMatch::Connect(model)) => return Self::CambridgeConnect(model),
            None => {}
        }
        // The Xiaomi service wins over the Sony table and so over a Fast Pair match.
        if is_xiaomi(&facts) {
            return Self::Xiaomi;
        }
        // Edifier's serial service is Edifier's alone; it wins over the Sony table and Fast Pair.
        if is_edifier(&facts) {
            return edifier_by_name(facts.name).map_or(Self::Edifier, Self::EdifierModel);
        }
        if let Some(kind) = Self::vivo(device, &facts) {
            return kind;
        }
        // A Jabra model with a session: its name and the serial port. It wins over Fast Pair,
        // which has less to say; the models known by name only do not.
        // The same for the other earbuds, whose serial port is anyone's too: the name must match whole.
        let jabra = jabra_of(device).map(|model| Self::jabra(model, device));
        if let Some(kind) = jabra.or_else(|| Self::earbuds(device)) {
            return kind;
        }
        match match_device(&facts) {
            // Sennheiser comes after every other family, Sony included: a device of another maker
            // that also has its service is never opened as Sennheiser. It still wins over Fast Pair.
            MatchResult::NotSupported if is_sennheiser(&device.uuids) => Self::Sennheiser,
            MatchResult::NotSupported => Self::on_anyones_service(device)
                .unwrap_or_else(|| Self::not_recognised_or_gfps(device)),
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

    /// A vivo model wins over the Sony table and Fast Pair. Headphones that have Fast Pair keep it:
    /// it reports their battery, and vivo's own service is not known to.
    fn vivo(device: &PairedDevice, facts: &DeviceFacts<'_>) -> Option<Self> {
        match match_vivo(facts)? {
            VivoMatch::Model(model) => (model.body == Body::Earbuds
                || !device.uuids.contains(&GFPS_UUID))
            .then_some(Self::Vivo(model)),
            VivoMatch::NeedsName => Some(Self::NeedsModalias),
            VivoMatch::NothingSent(_) => None,
        }
    }

    /// The models on a service that is anyone's: the serial port, or the one of a Bluetooth chip
    /// that many makers use. Every other brand is asked first. Like them, these win over Fast Pair.
    fn on_anyones_service(device: &PairedDevice) -> Option<Self> {
        older_sennheiser_of(device)
            .map(Self::SennheiserOlder)
            .or_else(|| huawei_of(device).map(Self::Huawei))
            .or_else(|| Self::oppo_on_shared_service(device))
    }

    /// A Jabra model, with the service it is opened on.
    fn jabra(model: &'static JabraModel, device: &PairedDevice) -> Self {
        let service = dc_protocol::jabra::models::service(model, &device.uuids);
        Self::Jabra(model, service.unwrap_or(dc_protocol::model::SPP_UUID))
    }

    /// An OPPO-family model on the shared service of its Bluetooth chip: the service and, letter for
    /// letter, the name of a model listed on it. Asked only after every other brand, and after the
    /// family's own service. The session then asks for the product id and nothing else until the
    /// answer names a model.
    fn oppo_on_shared_service(device: &PairedDevice) -> Option<Self> {
        let named = device.name.as_deref().and_then(on_shared_service).is_some();
        (named && device.uuids.contains(&OPPO_SHARED_UUID)).then_some(Self::Oppo {
            profile: OPPO_SHARED_UUID,
        })
    }

    /// What the listing's debug line says about the match: the family matched, `"needs modalias"`,
    /// `"not identified yet"` or `"not recognised"`.
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::NotRecognised => "not recognised",
            Self::NotIdentifiedYet => "not identified yet",
            Self::NeedsModalias => "needs modalias",
            Self::SonyV2 { .. } => "sony v2",
            Self::SonyV1 { .. } => "matched",
            Self::Galaxy(..) => "galaxy",
            Self::GalaxyBudsOn => "galaxy buds on",
            Self::Pixel(_) => "pixel",
            Self::Nothing { .. } => "nothing",
            Self::Soundcore(..) => "soundcore",
            Self::MaybeSoundcore(..) => "soundcore by name, not checked",
            Self::Bose(_) => "bose",
            Self::Gfps(_) => "fast pair",
            Self::Oppo { .. } => "oppo",
            Self::Cambridge | Self::CambridgeConnect(_) => "cambridge audio",
            Self::Xiaomi => "xiaomi",
            Self::Sennheiser | Self::SennheiserOlder(_) => "sennheiser",
            Self::Airpods(_) => "airpods",
            Self::CambridgeOther(_) => "cambridge audio, not supported yet",
            Self::Edifier | Self::EdifierModel(_) => "edifier",
            Self::Vivo(..) => "vivo",
            Self::Earbuds(..) => "earbuds with a list of settings",
            Self::VivoListed(_) => "vivo, by name only",
            Self::Jbl { .. } => "jbl",
            Self::Huawei(_) => "huawei",
            Self::Jabra(..) => "jabra",
        }
    }

    /// Whether the device is tried by its exact name, so that its model is known only once a
    /// state of its own names it. The other kinds recognised by name have their model from the
    /// start.
    pub(super) fn tried_by_name(self) -> bool {
        matches!(self, Self::MaybeSoundcore(..))
    }

    /// The matched model's name, if the table has one. A family whose session learns the model
    /// from the device has none here.
    pub(super) fn model_name(self) -> Option<&'static str> {
        match self {
            Self::NotRecognised
            | Self::NotIdentifiedYet
            | Self::NeedsModalias
            | Self::MaybeSoundcore(..)
            | Self::Gfps(_)
            | Self::Oppo { .. }
            | Self::Xiaomi
            | Self::Sennheiser
            | Self::Edifier => None,
            Self::SonyV2 { model, .. } | Self::SonyV1 { model, .. } => Some(model.name),
            Self::Galaxy(model, _) => Some(model.name),
            Self::GalaxyBudsOn => Some(buds_on::NAME),
            Self::Pixel(model) => Some(model.name),
            Self::SennheiserOlder(model) => Some(model.name),
            Self::Nothing { by_name, .. } => by_name.map(|m| m.name),
            Self::Soundcore(model, _) => Some(model.name),
            Self::Bose(model) => Some(model.name),
            Self::Cambridge => Some(MODEL),
            Self::Jbl { model, .. } => Some(model.name),
            Self::Airpods(model) => Some(model.name),
            Self::CambridgeOther(model) | Self::CambridgeConnect(model) => Some(model.name),
            Self::EdifierModel(model) => Some(model.name),
            Self::Vivo(model) => Some(model.name),
            Self::Earbuds(model, _) => Some(model.name),
            Self::VivoListed(model) => model.map(|m| m.name),
            Self::Huawei(model) => Some(model.name),
            Self::Jabra(model, _) => Some(model.name),
        }
    }

    /// The session a supervisor runs for a device of this kind, or `None` when no session can
    /// run (not recognised, not identified yet, or a model that is sent nothing).
    pub(crate) fn session(self) -> Option<SessionKind> {
        Some(match self {
            Self::NotRecognised
            | Self::NotIdentifiedYet
            | Self::NeedsModalias
            | Self::VivoListed(_)
            | Self::CambridgeOther(_)
            | Self::GalaxyBudsOn => return None,
            Self::Soundcore(model, _) if nothing_sent(model).is_some() => return None,
            Self::Huawei(model) if model.nothing_sent().is_some() => return None,
            Self::Bose(model) if bose_nothing_sent(model).is_some() => return None,
            Self::Jabra(model, _) if crate::jabra::nothing_sent(model).is_some() => return None,
            Self::Gfps(profile) => SessionKind::Gfps { profile },
            Self::Galaxy(model, profile) => SessionKind::Galaxy { model, profile },
            Self::Bose(model) => SessionKind::Bose { model },
            Self::Nothing { by_name, profile } => SessionKind::Nothing { by_name, profile },
            Self::Soundcore(model, profile) => SessionKind::Soundcore { model, profile },
            Self::MaybeSoundcore(model, profile, fast_pair, serial) => {
                SessionKind::MaybeSoundcore {
                    model,
                    profile,
                    fast_pair,
                    serial,
                }
            }
            Self::Oppo { profile } => SessionKind::Oppo { profile },
            Self::Cambridge | Self::CambridgeConnect(_) => SessionKind::Cambridge,
            Self::Xiaomi => SessionKind::Xiaomi,
            Self::Sennheiser => SessionKind::Sennheiser { older: None },
            Self::SennheiserOlder(model) => SessionKind::Sennheiser { older: Some(model) },
            Self::Airpods(model) => SessionKind::Airpods { model },
            Self::Edifier => SessionKind::Edifier { model: &UNKNOWN },
            Self::EdifierModel(model) => SessionKind::Edifier { model },
            Self::Vivo(model) => SessionKind::Vivo { model },
            Self::Earbuds(model, fast_pair) => SessionKind::Earbuds { model, fast_pair },
            Self::Jbl {
                model,
                address,
                fast_pair,
            } => SessionKind::Jbl {
                model,
                address,
                fast_pair,
            },
            Self::Huawei(model) => SessionKind::Huawei { model },
            Self::Jabra(model, profile) => SessionKind::Jabra { model, profile },
            Self::SonyV1 { model, profile } => SessionKind::SonyV1 { model, profile },
            Self::SonyV2 { model, profile } => SessionKind::SonyV2 { model, profile },
            Self::Pixel(model) => SessionKind::Pixel { model },
        })
    }

    /// AirPods and Beats with Apple's accessory service. Where that service cannot be opened, Beats are talked to over the
    /// serial port.
    fn apple(device: &PairedDevice, facts: &DeviceFacts<'_>) -> Option<Self> {
        if let Some(kind) = Self::beats(device).filter(|_| !APPLES_LINK) {
            return Some(kind);
        }
        Some(match match_airpods(facts)? {
            AirpodsMatch::Model(model) => Self::Airpods(model),
            AirpodsMatch::NeedsModalias => Self::NeedsModalias,
        })
    }

    /// Beats that list the serial port.
    pub(super) fn beats(device: &PairedDevice) -> Option<Self> {
        let model = earbuds_of(device)?;
        (model.maker == earbuds::Maker::Beats).then_some(Self::Earbuds(model, None))
    }

    /// A model of [`crate::earbuds`].
    fn earbuds(device: &PairedDevice) -> Option<Self> {
        let model = earbuds_of(device)?;
        let fast_pair = match reach(model.protocol) {
            Reach::LowEnergy(_) => match_gfps(&DeviceFacts {
                name: device.name.as_deref(),
                modalias: device.modalias.as_deref(),
                uuids: &device.uuids,
            }),
            Reach::Serial(_) => None,
        };
        Some(Self::Earbuds(model, fast_pair))
    }

    /// The last fallbacks. A JBL model of our table is recognised by its name alone, the weakest
    /// evidence, so only here. Any other device no brand module claims is Fast Pair if it advertises the
    /// message stream (and not the Pixel Buds Maestro UUID), else it may be a Soundcore model by its name,
    /// else it is not recognised. A brand
    /// module always wins over Fast Pair, so this is asked only after every brand said no.
    fn not_recognised_or_gfps(device: &PairedDevice) -> Self {
        let facts = DeviceFacts {
            name: device.name.as_deref(),
            modalias: device.modalias.as_deref(),
            uuids: &device.uuids,
        };
        let fast_pair = match_gfps(&facts);
        let soundcore = maybe_soundcore_of(device);
        // An R50i name is asked for its state first; Fast Pair is what is left when that does not name it.
        if let Some(found) = soundcore.filter(|_| asked_before_fast_pair(facts.name)) {
            let serial = device.uuids.contains(&dc_protocol::model::SPP_UUID);
            return Self::MaybeSoundcore(found.model, found.profile, fast_pair, serial);
        }
        if let Some(model) = match_jbl(&facts) {
            return Self::Jbl {
                model,
                address: device.addr.0,
                fast_pair,
            };
        }
        match fast_pair {
            Some(service) => Self::Gfps(service),
            None if buds_on::is_buds_on(&facts) => Self::GalaxyBudsOn,
            None => match match_vivo(&facts) {
                Some(VivoMatch::NothingSent(model)) => Self::VivoListed(model),
                Some(VivoMatch::Model(_) | VivoMatch::NeedsName) => Self::NotRecognised,
                // By name alone, so last: a Melomania or a Jabra model that is only known by name
                // keeps the Fast Pair readings it may have.
                None => {
                    if let Some(model) = other_melomania(facts.name) {
                        return Self::CambridgeOther(model);
                    }
                    if let Some(model) = facts.name.and_then(crate::jabra::model_by_name) {
                        return Self::jabra(model, device);
                    }
                    soundcore.map_or(Self::NotRecognised, |found| {
                        // these names are tried on the serial port alone
                        Self::MaybeSoundcore(found.model, found.profile, None, true)
                    })
                }
            },
        }
    }

    /// Every reading of a device of this kind becomes unreadable because it is not connected,
    /// except what the model lacks or cannot be recognised for (those say why, as at listing).
    pub(super) fn unreadable(self, s: &mut DeviceSnapshot) {
        match self {
            Self::NotRecognised
            | Self::NotIdentifiedYet
            | Self::NeedsModalias
            | Self::GalaxyBudsOn
            | Self::VivoListed(_) => {}
            Self::SonyV1 { model, .. } | Self::SonyV2 { model, .. } => {
                crate::session::sony_v1::unreadable(s, model, &ReadError::NotConnected);
            }
            Self::Galaxy(model, _) => galaxy_unreadable(s, model, &ReadError::NotConnected),
            Self::Pixel(model) => pixel_unreadable(s, model, &ReadError::NotConnected),
            Self::Nothing { by_name, .. } => {
                nothing_unreadable(s, by_name, &ReadError::NotConnected);
            }
            Self::Soundcore(model, _) => soundcore_unreadable(s, model, &ReadError::NotConnected),
            Self::MaybeSoundcore(model, ..) => {
                // without a state that named the model there is nothing of it to mark, and it may be read over Fast Pair
                if s.soundcore.is_some() {
                    soundcore_unreadable(s, row_in_use(model, s), &ReadError::NotConnected);
                } else if s.gfps.is_some() {
                    gfps_unreadable(s, &ReadError::NotConnected);
                }
            }
            Self::Bose(model) => bose_unreadable(s, model, &ReadError::NotConnected),
            Self::Gfps(_) => gfps_unreadable(s, &ReadError::NotConnected),
            Self::Oppo { .. } => oppo_unreadable(s, &ReadError::NotConnected),
            Self::Cambridge | Self::CambridgeConnect(_) => {
                cambridge_unreadable(s, &ReadError::NotConnected);
            }
            Self::Xiaomi => xiaomi_unreadable(s, &ReadError::NotConnected),
            Self::Sennheiser | Self::SennheiserOlder(_) => {
                sennheiser_unreadable(s, &ReadError::NotConnected);
            }
            Self::Airpods(model) => airpods_unreadable(s, model, &ReadError::NotConnected),
            Self::CambridgeOther(model) => other_unsupported(s, model),
            Self::Edifier => edifier_unreadable(s, &ReadError::NotConnected),
            Self::EdifierModel(model) => {
                edifier_model_unreadable(s, model, &ReadError::NotConnected);
            }
            Self::Vivo(model) => {
                vivo_unreadable(s, model, &ReadError::NotConnected);
            }
            Self::Earbuds(model, _) => {
                earbuds::earbuds_unreadable(s, model, &ReadError::NotConnected);
            }
            Self::Jbl { model, .. } => jbl_unreadable(s, model, &ReadError::NotConnected),
            Self::Huawei(model) => huawei_unreadable(s, model, &ReadError::NotConnected),
            Self::Jabra(model, _) => jabra_unreadable(s, model, &ReadError::NotConnected),
        }
    }

    /// The snapshot of a device of this kind that has no session: model readings, and the link
    /// as the OS reports it (`connected_since` is when it was first seen connected).
    pub(crate) fn snapshot(
        self,
        id: DeviceId,
        name: Option<String>,
        connected_since: Option<Timestamp>,
    ) -> DeviceSnapshot {
        let link = connected_since.map_or(LinkState::NotConnected { last_seen: None }, |since| {
            LinkState::Connected { since }
        });
        match self {
            Self::NotIdentifiedYet => not_identified_snapshot(id, name, link),
            Self::NotRecognised | Self::NeedsModalias => not_recognised_snapshot(id, name, link),
            Self::GalaxyBudsOn => buds_on_listed(id, name, link),
            // The supervisor takes the link from here once the device is connected.
            Self::SonyV1 { model, .. } => {
                let mut s = sony_listed(id, name, model);
                s.listening_modes = listening_modes_of(&model.caps);
                if model.caps.read_only {
                    s.settings = SettingsSupport::ReadingsOnly;
                }
                s
            }
            // The brand and parts only: the listening modes come from the device's own function
            // list, which the session reads (`sony_v1::reads`).
            Self::SonyV2 { model, .. } => {
                let mut s = sony_listed(id, name, model);
                s.settings = if model.caps.read_only {
                    SettingsSupport::ReadingsOnly
                } else {
                    SettingsSupport::CliOnly
                };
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
            // The supervisor takes the link from here once the device is connected.
            Self::MaybeSoundcore(..) => {
                not_identified_snapshot(id, name, LinkState::NotConnected { last_seen: None })
            }
            Self::Bose(model) => bose_listed(id, name, model, link),
            Self::Oppo { .. } => oppo_listed(id, name),
            Self::Cambridge => cambridge_listed(id, name, MODEL, false),
            Self::CambridgeConnect(model) => {
                cambridge_listed(id, name, model.name, model.headphones)
            }
            Self::Xiaomi => xiaomi_listed(id, name),
            Self::Sennheiser => sennheiser_listed(id, name, None),
            Self::SennheiserOlder(model) => sennheiser_listed(id, name, Some(model)),
            Self::Airpods(model) => airpods_listed(id, name, model),
            Self::CambridgeOther(model) => cambridge_other_listed(id, name, model, link),
            Self::Edifier => edifier_listed(id, name, &UNKNOWN),
            Self::EdifierModel(model) => edifier_listed(id, name, model),
            Self::Vivo(model) => {
                let mut s = vivo_named(id, name, Some(model));
                vivo_unreadable(&mut s, model, &ReadError::NotConnected);
                s
            }
            Self::Earbuds(model, _) => earbuds_listed(id, name, model),
            Self::VivoListed(model) => {
                let mut s = vivo_named(id, name, model);
                vivo_unsupported(&mut s, model, crate::vivo::nothing_sent(model));
                // Without a session nothing else follows the link.
                s.link = link;
                s
            }
            Self::Jbl { model, .. } => jbl_listed(id, name, model),
            Self::Huawei(model) => huawei_listed(id, name, model, link),
            Self::Jabra(model, _) => jabra_listed(id, name, model, link),
            Self::Galaxy(model, _) => galaxy_listed(id, name, model),
            // The brand, model and parts; the supervisor takes the link from here once the device
            // is connected. The CLI and the app read and write it (G134).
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

/// The snapshot of a supported Melomania when it is first listed.
fn cambridge_listed(
    id: DeviceId,
    name: Option<String>,
    model: &'static str,
    headphones: bool,
) -> DeviceSnapshot {
    let class = if headphones {
        DeviceClass::Headphones
    } else {
        DeviceClass::Earbuds
    };
    let mut s = DeviceSnapshot::not_connected(id, name, Some(model), Some(class));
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

/// Whether this system can open the L2CAP link of Apple's accessory service.
const APPLES_LINK: bool = cfg!(target_os = "linux");

/// One of the Sennheiser headphones known by a service of their own and the whole name: the older ones, or the Momentum 3 and PXC 550s.
fn older_sennheiser_of(device: &PairedDevice) -> Option<&'static SennheiserModel> {
    let name = device.name.as_deref()?;
    let older = older::is_older(&device.uuids)
        .then(|| older::model(name))
        .flatten();
    let nautilus = nautilus::is_nautilus(&device.uuids).then(|| nautilus::model(name));
    older.or(nautilus.flatten())
}

/// The snapshot of a Sennheiser device when it is first listed. The session fills in the model,
/// its class and parts from the model id; until then the family label stands in. The name of the older ones says it at once.
fn sennheiser_listed(
    id: DeviceId,
    name: Option<String>,
    older: Option<&'static SennheiserModel>,
) -> DeviceSnapshot {
    let label = older.map_or(crate::sennheiser::FAMILY_LABEL, |m| m.name);
    let class = crate::sennheiser::class(older);
    let mut s = DeviceSnapshot::not_connected(id, name, Some(label), class);
    s.brand = Some(Brand::Sennheiser);
    sennheiser_unreadable(&mut s, &ReadError::NotConnected);
    s.settings = crate::sennheiser::settings_support(older);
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
/// any, readings only otherwise, and not supported when nothing is sent to it.
fn bose_listed(
    id: DeviceId,
    name: Option<String>,
    model: &'static BoseModel,
    link: LinkState,
) -> DeviceSnapshot {
    let mut s = DeviceSnapshot::not_connected(id, name, Some(model.name), Some(model.class));
    s.brand = Some(Brand::Bose);
    bose_unreadable(&mut s, model, &ReadError::NotConnected);
    s.settings = if bose_nothing_sent(model).is_some() {
        // Without a session nothing else follows the link.
        s.link = link;
        SettingsSupport::NotSupported
    } else if has_settings(model) {
        SettingsSupport::CliOnly
    } else {
        SettingsSupport::ReadingsOnly
    };
    s
}

/// Earbuds of the shared family before they have answered.
fn earbuds_listed(id: DeviceId, name: Option<String>, model: &earbuds::Model) -> DeviceSnapshot {
    let class = Some(earbuds::class(model));
    let mut s = DeviceSnapshot::not_connected(id, name, Some(model.name), class);
    s.brand = Some(earbuds::brand(model));
    earbuds::earbuds_unreadable(&mut s, model, &ReadError::NotConnected);
    s
}

/// The snapshot of a Jabra device when it is first listed.
fn jabra_listed(
    id: DeviceId,
    name: Option<String>,
    model: &'static JabraModel,
    link: LinkState,
) -> DeviceSnapshot {
    let mut s = DeviceSnapshot::not_connected(id, name, Some(model.name), None);
    s.brand = Some(Brand::Jabra);
    jabra_unreadable(&mut s, model, &ReadError::NotConnected);
    if crate::jabra::nothing_sent(model).is_some() {
        // Without a session nothing else follows the link.
        s.link = link;
    }
    s
}

/// The snapshot of an Edifier device when it is first listed. A device whose model is not known has
/// the family label.
fn edifier_listed(
    id: DeviceId,
    name: Option<String>,
    model: &'static EdifierModel,
) -> DeviceSnapshot {
    let mut s = DeviceSnapshot::not_connected(id, name, Some(model.name), model.class);
    s.brand = Some(Brand::Edifier);
    edifier_model_unreadable(&mut s, model, &ReadError::NotConnected);
    s.settings = if model.protocol.has_settings() {
        SettingsSupport::CliOnly
    } else {
        SettingsSupport::ReadingsOnly
    };
    s
}

/// The snapshot of a Melomania that is recognised and has no session: only its link.
fn cambridge_other_listed(
    id: DeviceId,
    name: Option<String>,
    model: &'static OtherModel,
    link: LinkState,
) -> DeviceSnapshot {
    let class = if model.headphones {
        DeviceClass::Headphones
    } else {
        DeviceClass::Earbuds
    };
    let mut s = DeviceSnapshot::not_connected(id, name, Some(model.name), Some(class));
    s.brand = Some(Brand::CambridgeAudio);
    other_unsupported(&mut s, model);
    s.link = link;
    s.settings = SettingsSupport::NotSupported;
    s
}

/// The snapshot of a Galaxy Buds device when it is first listed. Every Galaxy model has a session:
/// the CLI reads and writes it, and the supervisor follows the link.
fn galaxy_listed(
    id: DeviceId,
    name: Option<String>,
    model: &'static GalaxyModel,
) -> DeviceSnapshot {
    let mut s =
        DeviceSnapshot::not_connected(id, name, Some(model.name), Some(DeviceClass::Earbuds));
    s.brand = Some(Brand::Samsung);
    galaxy_unreadable(&mut s, model, &ReadError::NotConnected);
    s.settings = SettingsSupport::CliOnly;
    s
}

/// The snapshot of a JBL device when it is first listed.
fn jbl_listed(id: DeviceId, name: Option<String>, model: &'static JblModel) -> DeviceSnapshot {
    let mut s = DeviceSnapshot::not_connected(id, name, Some(model.name), Some(model.class));
    s.brand = Some(Brand::Jbl);
    jbl_unreadable(&mut s, model, &ReadError::NotConnected);
    s
}

/// The snapshot of a Huawei or Honor device when it is first listed.
fn huawei_listed(
    id: DeviceId,
    name: Option<String>,
    model: &'static HuaweiModel,
    link: LinkState,
) -> DeviceSnapshot {
    let class = crate::huawei::class(model);
    let mut s = DeviceSnapshot::not_connected(id, name, Some(model.name), Some(class));
    s.brand = Some(crate::huawei::brand(model));
    huawei_unreadable(&mut s, model, &ReadError::NotConnected);
    s.settings = if model.nothing_sent().is_some() {
        // Without a session nothing else follows the link.
        s.link = link;
        SettingsSupport::NotSupported
    } else if model.has_settings() {
        SettingsSupport::CliOnly
    } else {
        SettingsSupport::ReadingsOnly
    };
    s
}

/// The snapshot of a Soundcore device when it is first listed.
fn soundcore_listed(
    id: DeviceId,
    name: Option<String>,
    model: &SoundcoreModel,
    link: LinkState,
) -> DeviceSnapshot {
    let mut s = DeviceSnapshot::not_connected(
        id,
        name,
        Some(model.name),
        Some(crate::soundcore::class(model)),
    );
    s.brand = Some(Brand::Soundcore);
    soundcore_unreadable(&mut s, model, &ReadError::NotConnected);
    s.settings = if nothing_sent(model).is_some() {
        // Without a session nothing else follows the link.
        s.link = link;
        SettingsSupport::NotSupported
    } else {
        settings_support(model)
    };
    s
}

/// Why nothing of a Galaxy Buds On is read or changed.
pub(super) const BUDS_ON_UNPROVEN: &str =
    "the Galaxy Buds On is recognised, but how it reports its state is not confirmed yet";

/// The snapshot of a Galaxy Buds On: its name and link, and a reason in place of every reading.
fn buds_on_listed(id: DeviceId, name: Option<String>, link: LinkState) -> DeviceSnapshot {
    fn why<T>() -> Reading<T> {
        Reading::Unsupported {
            reason: BUDS_ON_UNPROVEN.to_owned(),
        }
    }
    DeviceSnapshot {
        brand: Some(Brand::Samsung),
        link,
        listening: why(),
        equalizer: why(),
        firmware: why(),
        speak_to_chat: why(),
        speak_to_chat_config: why(),
        dsee: why(),
        pause_when_taken_off: why(),
        auto_power_off: why(),
        voice_notifications: why(),
        paired_hosts: why(),
        touch_functions: why(),
        nc_cycle: why(),
        settings: SettingsSupport::NotSupported,
        ..DeviceSnapshot::not_connected(id, name, Some(buds_on::NAME), Some(DeviceClass::Earbuds))
    }
}

/// A vivo or iQOO device with its model, class and brand, or the family label for a name that is no
/// model's.
fn vivo_named(id: DeviceId, name: Option<String>, model: Option<&VivoModel>) -> DeviceSnapshot {
    let label = model.map_or(crate::vivo::FAMILY_LABEL, |m| m.name);
    let mut s = DeviceSnapshot::not_connected(id, name, Some(label), crate::vivo::class(model));
    s.brand = Some(crate::vivo::brand_of(model));
    s
}

/// The row of a device tried by its name: the one its state named, else the one its name points at.
pub(crate) fn row_in_use(
    model: &'static SoundcoreModel,
    s: &DeviceSnapshot,
) -> &'static SoundcoreModel {
    rows_a_state_may_name(model)
        .into_iter()
        .find(|row| s.model == Some(row.name))
        .unwrap_or(model)
}

/// The snapshot of a device no brand module and no Fast Pair service claims: only its link.
pub(super) fn not_recognised_snapshot(
    id: DeviceId,
    name: Option<String>,
    link: LinkState,
) -> DeviceSnapshot {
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
    s.touch_functions = Reading::Error(ReadError::ModelNotRecognised);
    s.nc_cycle = Reading::Error(ReadError::ModelNotRecognised);
    s
}

/// The snapshot of a device whose identity facts the OS has not read yet: only its link, and
/// every reading not read yet (rule A1: not "not recognised", which would be a verdict).
pub(super) fn not_identified_snapshot(
    id: DeviceId,
    name: Option<String>,
    link: LinkState,
) -> DeviceSnapshot {
    let mut s = DeviceSnapshot::not_connected(id, name, None, None);
    s.identified = false;
    s.link = link;
    s.listening = Reading::Error(ReadError::NotReadYet);
    s.equalizer = Reading::Error(ReadError::NotReadYet);
    s.firmware = Reading::Error(ReadError::NotReadYet);
    s.speak_to_chat = Reading::Error(ReadError::NotReadYet);
    s.speak_to_chat_config = Reading::Error(ReadError::NotReadYet);
    s.dsee = Reading::Error(ReadError::NotReadYet);
    s.pause_when_taken_off = Reading::Error(ReadError::NotReadYet);
    s.auto_power_off = Reading::Error(ReadError::NotReadYet);
    s.voice_notifications = Reading::Error(ReadError::NotReadYet);
    s.paired_hosts = Reading::Error(ReadError::NotReadYet);
    s.touch_functions = Reading::Error(ReadError::NotReadYet);
    s.nc_cycle = Reading::Error(ReadError::NotReadYet);
    s
}

/// A Sony device that has no link: its name, brand and parts.
fn sony_listed(id: DeviceId, name: Option<String>, model: &'static ModelEntry) -> DeviceSnapshot {
    let mut s = DeviceSnapshot::not_connected(id, name, Some(model.name), Some(model.class));
    s.brand = Some(Brand::Sony);
    s.parts = model.parts;
    s
}
