//! The Xiaomi and Redmi part of a device snapshot: the readings only these earbuds have, the
//! settings a front end can ask for, and how a Xiaomi device's snapshot is filled when no session
//! reads it.
//!
//! Battery, parts and firmware live in the generic [`DeviceSnapshot`] fields, so there is no
//! second battery anywhere. Every Sony-only field of a Xiaomi device is `Unsupported`, and every
//! Xiaomi-only reading of any other device is absent ([`DeviceSnapshot::xiaomi`] is `None`).

use dc_core::{PartReading, ReadError, Reading, WriteState};
use dc_protocol::xiaomi::models::{Immersive, XIAOMI_MODELS, XiaomiCaps, XiaomiModel};

pub use dc_protocol::xiaomi::models::{
    GestureAction, GestureKind, NcLevel, NoiseMode, SpatialScene, TransparencyLevel, XiaomiEq,
};

use crate::DeviceSnapshot;
use crate::session::galaxy::Visitor;

/// Which earbud a per-side setting is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// The left earbud.
    Left,
    /// The right earbud.
    Right,
}

/// A value for each earbud.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SidePair<T> {
    /// The left earbud's value.
    pub left: T,
    /// The right earbud's value.
    pub right: T,
}

/// The noise-control strength that goes with a mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModeStrength {
    /// The mode has no strength (or the model has none).
    NotApplicable,
    /// A named noise-cancelling level.
    Nc(NcLevel),
    /// A numbered noise-cancelling level.
    NcLevel(u8),
    /// A transparency level.
    Transparency(TransparencyLevel),
}

/// The noise control mode with its strength.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct XiaomiNoise {
    /// The mode.
    pub mode: NoiseMode,
    /// The strength that goes with the mode.
    pub strength: ModeStrength,
}

/// The modes a touch-and-hold cycles through on one earbud (bits 0, 1, 2 of the byte).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct XiaomiNoiseCycle {
    /// Noise control off is in the cycle (bit 0).
    pub off: bool,
    /// Transparency is in the cycle (bit 1).
    pub transparency: bool,
    /// Noise cancelling is in the cycle (bit 2).
    pub noise_cancelling: bool,
}

/// The immersive (spatial) sound state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spatial {
    /// Off.
    Off,
    /// On.
    On,
    /// On, following head movement.
    OnWithHeadTracking,
    /// A state byte this build does not know.
    Unknown(u8),
}

/// What each gesture does on each earbud, in the model's kind order.
pub type GestureTable = Vec<(GestureKind, SidePair<GestureAction>)>;

/// The readings only Xiaomi and Redmi earbuds have. Battery, parts and firmware are in the
/// generic [`DeviceSnapshot`] fields.
///
/// Every reading says why it has no value when it has none (rule A1). A setting that can be
/// changed is a [`WriteState`]: the value shown is the last one the device confirmed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XiaomiReadings {
    /// The noise control mode with its strength.
    pub noise_control: Reading<WriteState<XiaomiNoise>>,
    /// Adaptive noise cancelling on or off.
    pub adaptive_nc: Reading<WriteState<bool>>,
    /// Answer calls automatically on or off.
    pub auto_answer: Reading<WriteState<bool>>,
    /// Connecting to two devices at once on or off.
    pub dual_connection: Reading<WriteState<bool>>,
    /// Adaptive sound on or off.
    pub adaptive_sound: Reading<WriteState<bool>>,
    /// Low latency (game) mode on or off.
    pub low_latency: Reading<WriteState<bool>>,
    /// The equalizer preset.
    pub eq_preset: Reading<WriteState<XiaomiEq>>,
    /// The ten custom EQ band gains, -6 to 6.
    pub custom_eq: Reading<WriteState<[i8; 10]>>,
    /// What each gesture does on each earbud, in the model's kind order.
    pub gestures: Reading<WriteState<GestureTable>>,
    /// The modes touch and hold cycles through, per earbud.
    pub noise_cycle: Reading<WriteState<SidePair<XiaomiNoiseCycle>>>,
    /// Immersive sound.
    pub immersive: Reading<WriteState<Spatial>>,
    /// The immersive sound scene.
    pub spatial_scene: Reading<WriteState<SpatialScene>>,
    /// Whether each earbud is in the ear.
    pub in_ear: Reading<SidePair<bool>>,
}

/// A Xiaomi or Redmi setting a front end can ask the device to change. One variant per writable
/// reading of [`XiaomiReadings`]. None is sensitive (rule A4): every one is a plain write.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum XiaomiSetting {
    /// Set the noise control mode. `strength` `None` keeps the strength the device last
    /// confirmed; the write is refused when none is known.
    NoiseControl {
        /// The mode.
        mode: NoiseMode,
        /// The strength, or `None` to keep it.
        strength: Option<ModeStrength>,
    },
    /// Turn adaptive noise cancelling on or off.
    AdaptiveNc(bool),
    /// Select an equalizer preset.
    EqPreset(XiaomiEq),
    /// Set the ten custom EQ gains.
    CustomEq([i8; 10]),
    /// Set what one gesture does on one earbud.
    Gesture {
        /// The gesture.
        kind: GestureKind,
        /// The earbud.
        side: Side,
        /// What it does.
        action: GestureAction,
    },
    /// Set the modes touch and hold cycles through on one earbud.
    NoiseCycle {
        /// The earbud.
        side: Side,
        /// The cycle.
        cycle: XiaomiNoiseCycle,
    },
    /// Turn automatic call answering on or off.
    AutoAnswer(bool),
    /// Turn dual connection on or off.
    DualConnection(bool),
    /// Turn adaptive sound on or off.
    AdaptiveSound(bool),
    /// Turn low latency mode on or off.
    LowLatency(bool),
    /// Set immersive sound.
    Immersive(Spatial),
    /// Set the immersive sound scene.
    SpatialScene(SpatialScene),
}

/// The reason every Sony-only field of a Xiaomi device carries.
const NOT_SONY: &str = "not available on Xiaomi and Redmi earbuds";

fn not_sony<T>() -> Reading<T> {
    Reading::Unsupported {
        reason: NOT_SONY.to_owned(),
    }
}

/// What a reading says when it has no value.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Fill<'a> {
    /// A read failed or cannot be made right now.
    Error(&'a ReadError),
    /// Nothing can read it (rule A1): the reason.
    Unsupported(&'a str),
}

impl Fill<'_> {
    fn reading<T>(self) -> Reading<T> {
        match self {
            Fill::Error(e) => Reading::Error(e.clone()),
            Fill::Unsupported(reason) => Reading::Unsupported {
                reason: reason.to_owned(),
            },
        }
    }
}

/// The reading for a feature the model has, else `Unsupported` naming the model.
fn gated<T>(has: bool, model: Option<&XiaomiModel>, fill: Fill<'_>) -> Reading<T> {
    match model {
        Some(m) if !has => Reading::Unsupported {
            reason: format!("not available on {}", m.name),
        },
        Some(_) | None => fill.reading(),
    }
}

impl XiaomiReadings {
    /// Every reading is `fill`, except those `model` lacks (all of them with no model).
    fn for_model(model: Option<&XiaomiModel>, fill: Fill<'_>) -> Self {
        let caps = model.map(|m| m.caps);
        let has = |f: fn(&XiaomiCaps) -> bool| caps.as_ref().is_some_and(f);
        let scenes =
            |c: &XiaomiCaps| matches!(c.immersive, Immersive::HeadTracking { scenes: Some(_) });
        Self {
            noise_control: gated(has(|c| !c.noise_modes.is_empty()), model, fill),
            adaptive_nc: gated(has(|c| c.adaptive_nc), model, fill),
            auto_answer: gated(has(|c| c.auto_answer), model, fill),
            dual_connection: gated(has(|c| c.dual_connection), model, fill),
            adaptive_sound: gated(has(|c| c.adaptive_sound), model, fill),
            low_latency: gated(has(|c| c.low_latency), model, fill),
            eq_preset: gated(has(|c| !c.eq.is_empty()), model, fill),
            custom_eq: gated(has(XiaomiCaps::custom_eq), model, fill),
            gestures: gated(has(|c| !c.gestures.is_empty()), model, fill),
            noise_cycle: gated(has(|c| c.noise_cycle), model, fill),
            immersive: gated(
                has(|c| !matches!(c.immersive, Immersive::None)),
                model,
                fill,
            ),
            spatial_scene: gated(has(scenes), model, fill),
            in_ear: gated(has(|c| c.in_ear), model, fill),
        }
    }
}

/// Every Sony-only field of a Xiaomi device is `Unsupported` for good.
fn sony_fields(s: &mut DeviceSnapshot) {
    s.listening = not_sony();
    s.equalizer = not_sony();
    s.speak_to_chat = not_sony();
    s.speak_to_chat_config = not_sony();
    s.dsee = not_sony();
    s.pause_when_taken_off = not_sony();
    s.auto_power_off = not_sony();
    s.voice_notifications = not_sony();
    s.paired_hosts = not_sony();
}

/// The model a snapshot already holds, found again in the table by its name (the model is
/// identity, so it outlives a link).
pub(crate) fn known_model(s: &DeviceSnapshot) -> Option<&'static XiaomiModel> {
    let name = s.model?;
    XIAOMI_MODELS.iter().find(|m| m.name == name)
}

/// Every reading of a Xiaomi device becomes `error`, except those the model lacks, which are
/// `Unsupported`. With no model (not recognised yet) every reading is `error`. Used while no
/// session can run: the control channel is busy, the device went away, or nothing has connected.
pub(crate) fn xiaomi_unreadable(
    s: &mut DeviceSnapshot,
    model: Option<&XiaomiModel>,
    error: &ReadError,
) {
    sony_fields(s);
    if let Some(m) = model {
        s.parts = m.parts;
    }
    s.battery = s
        .parts
        .iter()
        .map(|part| PartReading {
            part: *part,
            reading: Reading::Error(error.clone()),
        })
        .collect();
    s.firmware = Reading::Error(error.clone());
    s.xiaomi = Some(XiaomiReadings::for_model(model, Fill::Error(error)));
}

/// A device that answered but whose model is not in the table: no parts, and every reading
/// except the firmware says why it has no value.
pub(crate) fn xiaomi_unrecognised(s: &mut DeviceSnapshot, reason: &str) {
    sony_fields(s);
    s.parts = &[];
    s.battery = Vec::new();
    s.xiaomi = Some(XiaomiReadings::for_model(None, Fill::Unsupported(reason)));
}

/// Runs `v` over every Xiaomi-specific reading.
pub(crate) fn visit_xiaomi(x: &mut XiaomiReadings, v: &mut impl Visitor) {
    // Every field is named, so a reading added to `XiaomiReadings` cannot be missed.
    let XiaomiReadings {
        noise_control,
        adaptive_nc,
        auto_answer,
        dual_connection,
        adaptive_sound,
        low_latency,
        eq_preset,
        custom_eq,
        gestures,
        noise_cycle,
        immersive,
        spatial_scene,
        in_ear,
    } = x;
    v.write(noise_control);
    v.write(adaptive_nc);
    v.write(auto_answer);
    v.write(dual_connection);
    v.write(adaptive_sound);
    v.write(low_latency);
    v.write(eq_preset);
    v.write(custom_eq);
    v.write(gestures);
    v.write(noise_cycle);
    v.write(immersive);
    v.write(spatial_scene);
    v.reading(in_ear);
}

#[cfg(test)]
mod tests {
    use dc_core::{DeviceClass, DeviceId, Freshness, LinkState, Timestamp};
    use dc_protocol::xiaomi::models::XIAOMI_MODELS;

    use super::*;

    fn model(name: &str) -> &'static XiaomiModel {
        XIAOMI_MODELS.iter().find(|m| m.name == name).unwrap()
    }

    fn snapshot() -> DeviceSnapshot {
        DeviceSnapshot::not_connected(
            DeviceId::from_bytes([1; 16]),
            None,
            Some("Redmi Buds 6 Play"),
            Some(DeviceClass::Earbuds),
        )
    }

    // derived-upstream: deviceConfigs/RedmiBuds6Play.js, c7d169b: the 6 Play has an EQ and no
    // noise control, so the EQ carries the error and noise control says the model lacks it.
    #[test]
    fn unreadable_marks_model_features() {
        let mut s = snapshot();
        xiaomi_unreadable(
            &mut s,
            Some(model("Redmi Buds 6 Play")),
            &ReadError::NotConnected,
        );
        let x = s.xiaomi.unwrap();
        assert_eq!(x.eq_preset, Reading::Error(ReadError::NotConnected));
        assert_eq!(
            x.noise_control,
            Reading::Unsupported {
                reason: "not available on Redmi Buds 6 Play".to_owned()
            }
        );
        assert_eq!(
            s.listening,
            Reading::Unsupported {
                reason: "not available on Xiaomi and Redmi earbuds".to_owned()
            }
        );
        assert_eq!(s.link, LinkState::NotConnected { last_seen: None });
    }

    #[test]
    fn unreadable_without_model_is_all_errors() {
        let mut s = snapshot();
        xiaomi_unreadable(&mut s, None, &ReadError::ControlChannelBusy);
        let x = s.xiaomi.unwrap();
        let busy = ReadError::ControlChannelBusy;
        assert_eq!(x.noise_control, Reading::Error(busy.clone()));
        assert_eq!(x.eq_preset, Reading::Error(busy.clone()));
        assert_eq!(x.custom_eq, Reading::Error(busy.clone()));
        assert_eq!(x.in_ear, Reading::Error(busy.clone()));
        assert_eq!(s.firmware, Reading::Error(busy));
    }

    #[test]
    fn make_stale_visits_xiaomi() {
        let mut s = snapshot();
        xiaomi_unreadable(
            &mut s,
            Some(model("Redmi Buds 6 Pro")),
            &ReadError::NotConnected,
        );
        let x = s.xiaomi.as_mut().unwrap();
        let noise = XiaomiNoise {
            mode: NoiseMode::Off,
            strength: ModeStrength::NotApplicable,
        };
        let live = Freshness::Live {
            received_at: Timestamp::from_millis(1_000),
        };
        x.noise_control = Reading::Value {
            value: WriteState::Confirmed(noise),
            freshness: live,
        };
        x.adaptive_nc = Reading::Value {
            value: WriteState::Pending {
                requested: true,
                last_confirmed: false,
                since: Timestamp::from_millis(2_000),
            },
            freshness: live,
        };
        let at = Timestamp::from_millis(5_000);
        s.make_stale(at);
        let x = s.xiaomi.unwrap();
        assert_eq!(
            x.noise_control,
            Reading::Value {
                value: WriteState::Confirmed(noise),
                freshness: Freshness::Stale { since: at }
            }
        );
        // A pending write ends as not confirmed (rule A5).
        assert!(matches!(
            x.adaptive_nc,
            Reading::Value {
                value: WriteState::NotConfirmed {
                    requested: true,
                    last_confirmed: false
                },
                ..
            }
        ));
    }
}
