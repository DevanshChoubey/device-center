//! What the model table says about a paired device, and the snapshot a device of that kind starts
//! with.

use dc_core::{Brand, DeviceClass, DeviceId, LinkState, ReadError, Reading, Timestamp};
use dc_protocol::galaxy::models::{GalaxyMatch, GalaxyModel};
use dc_protocol::model::{
    DeviceFacts, Family, MatchResult, ModelEntry, ModelMatch, Uuid128, match_device,
};
use dc_transport::PairedDevice;

use super::supervisor::SessionKind;
use crate::DeviceSnapshot;
use crate::frames::galaxy_of;
use crate::galaxy_snapshot::{galaxy_unreadable, has_session};
use crate::snapshot::{SettingsSupport, listening_modes_of};

/// What the model table says about a paired device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    /// No Sony UUID, or no table entry matches.
    NotRecognised,
    /// The OS has not read this device's identity facts yet (`identity_known` is false), so no
    /// verdict about its model is possible; re-checked on every listing (rule A1).
    NotIdentifiedYet,
    /// A Sony UUID, but the OS has not reported the modalias yet (re-checked on every event).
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
        let facts = DeviceFacts {
            name: device.name.as_deref(),
            modalias: device.modalias.as_deref(),
            uuids: &device.uuids,
        };
        match match_device(&facts) {
            MatchResult::NotSupported => Self::NotRecognised,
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

    /// What the listing's debug line says about the match: `"matched"` (Sony v1), `"sony v2"`,
    /// `"galaxy"`, `"needs modalias"`, `"not identified yet"` or `"not recognised"`.
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::NotRecognised => "not recognised",
            Self::NotIdentifiedYet => "not identified yet",
            Self::NeedsModalias => "needs modalias",
            Self::SonyV2 { .. } => "sony v2",
            Self::SonyV1 { .. } => "matched",
            Self::Galaxy(..) => "galaxy",
        }
    }

    /// The matched model's name, if the table has one.
    pub(super) fn model_name(self) -> Option<&'static str> {
        match self {
            Self::NotRecognised | Self::NotIdentifiedYet | Self::NeedsModalias => None,
            Self::SonyV2 { model, .. } | Self::SonyV1 { model, .. } => Some(model.name),
            Self::Galaxy(model, _) => Some(model.name),
        }
    }

    /// The session a supervisor runs for a device of this kind, or `None` when no session can
    /// run (not recognised, or a Galaxy layout that is not ported).
    pub(super) fn session(self) -> Option<SessionKind> {
        match self {
            Self::NotRecognised | Self::NotIdentifiedYet | Self::NeedsModalias => None,
            Self::SonyV1 { model, profile } => Some(SessionKind::SonyV1 { model, profile }),
            Self::SonyV2 { model, profile } => Some(SessionKind::SonyV2 { model, profile }),
            Self::Galaxy(model, profile) => {
                has_session(model).then_some(SessionKind::Galaxy { model, profile })
            }
        }
    }

    /// Every reading of a device of this kind becomes unreadable because it is not connected,
    /// except what the model lacks or cannot be recognised for (those say why, as at listing).
    pub(super) fn unreadable(self, s: &mut DeviceSnapshot) {
        match self {
            Self::NotRecognised | Self::NotIdentifiedYet | Self::NeedsModalias => {}
            Self::SonyV1 { model, .. } | Self::SonyV2 { model, .. } => {
                crate::session::sony_v1::unreadable(s, model, &ReadError::NotConnected);
            }
            Self::Galaxy(model, _) => galaxy_unreadable(s, model, &ReadError::NotConnected),
        }
    }

    /// The snapshot of a device of this kind that has no session: model readings, and the link
    /// as the OS reports it (`connected_since` is when it was first seen connected).
    pub(super) fn snapshot(
        self,
        id: DeviceId,
        name: Option<String>,
        connected_since: Option<Timestamp>,
    ) -> DeviceSnapshot {
        let link = connected_since.map_or(LinkState::NotConnected { last_seen: None }, |since| {
            LinkState::Connected { since }
        });
        match self {
            Self::NotIdentifiedYet => {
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
                s
            }
            Self::NotRecognised | Self::NeedsModalias => {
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
        }
    }
}
