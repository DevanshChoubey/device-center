//! What the model table says about a paired device, and the snapshot a device of that kind starts
//! with.

use dc_core::{Brand, DeviceId, LinkState, ReadError, Reading, Timestamp};
use dc_protocol::model::{
    DeviceFacts, Family, MatchResult, ModelEntry, ModelMatch, Uuid128, match_device,
};
use dc_transport::PairedDevice;

use super::SONY_V2_REASON;
use crate::DeviceSnapshot;
use crate::snapshot::listening_modes_of;

/// What the model table says about a paired device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    /// No Sony UUID, or no table entry matches.
    NotRecognised,
    /// A Sony UUID, but the OS has not reported the modalias yet (re-checked on every event).
    NeedsModalias,
    /// A Sony protocol v2 model (not ported).
    SonyV2(&'static ModelEntry),
    /// A Sony protocol v1 model: a session can run.
    SonyV1 {
        model: &'static ModelEntry,
        profile: Uuid128,
    },
}

impl Kind {
    pub(super) fn of(device: &PairedDevice) -> Self {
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
                ..
            }) => Self::SonyV2(model),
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
    /// `"needs modalias"` or `"not recognised"`.
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::NotRecognised => "not recognised",
            Self::NeedsModalias => "needs modalias",
            Self::SonyV2(_) => "sony v2",
            Self::SonyV1 { .. } => "matched",
        }
    }

    /// The matched model's name, if the table has one.
    pub(super) fn model_name(self) -> Option<&'static str> {
        match self {
            Self::NotRecognised | Self::NeedsModalias => None,
            Self::SonyV2(model) | Self::SonyV1 { model, .. } => Some(model.name),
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
            Self::SonyV2(model) => {
                let mut s =
                    DeviceSnapshot::not_connected(id, name, Some(model.name), Some(model.class));
                s.link = link;
                s.brand = Some(Brand::Sony);
                s.parts = model.parts;
                s.battery = model
                    .parts
                    .iter()
                    .map(|part| dc_core::PartReading {
                        part: *part,
                        reading: v2_unsupported(),
                    })
                    .collect();
                s.listening = v2_unsupported();
                s.equalizer = v2_unsupported();
                s.firmware = v2_unsupported();
                s.speak_to_chat = v2_unsupported();
                s.speak_to_chat_config = v2_unsupported();
                s.dsee = v2_unsupported();
                s.pause_when_taken_off = v2_unsupported();
                s.auto_power_off = v2_unsupported();
                s.voice_notifications = v2_unsupported();
                s.paired_hosts = v2_unsupported();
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
        }
    }
}

fn v2_unsupported<T>() -> Reading<T> {
    Reading::Unsupported {
        reason: SONY_V2_REASON.to_owned(),
    }
}
