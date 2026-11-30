// Ported from BudsLink (https://github.com/maniacx/BudsLink), redmiBudsSocket.js (the setters
// setNoiseControl :684-687, setAdaptiveNC :702-705, setEqPreset :727-730, setCustomEq :762-785,
// setAdaptiveSound :812-815, setDualConn :830-833, setAutoAnswer :848-851, setLowLatency
// :866-869, setImmersiveSound :907-919, setSpatialAudioScene :921-924, setGesture :992-1009,
// setLongPressMode :1025-1034, `_setConfig` :647-652), commit
// c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Writes in the Xiaomi session: refuse, mark pending, send once, confirm by reading back.
//!
//! Upstream sends a SET and trusts it. We do not (rule A5, plan call 1): the SET goes out once;
//! 250 ms later one GET of the same config asks what the earbuds hold now; the write is
//! `Confirmed` when the answer (or a push that arrives first) shows the requested value, and
//! `NotConfirmed` when it shows another value or nothing comes within 3 s of the GET. The SET is
//! never re-sent, and the `F2` response to it settles nothing.
//!
//! One write is in flight at a time: another is refused with [`ApiError::WritePending`].
//!
//! Ordering (the 2026-12-01 rulings): everything the earbuds already sent is read and handled
//! first, then the SET is built, marked pending and sent with nothing in between. A write is
//! refused while a read of the same setting is unanswered, and a reply is matched to the request
//! it answers by the sequence number it echoes: the reply to the read-back of a write that is
//! over never decides a later write.
//!
//! Every refusal happens before a byte is sent, on what the earbuds last reported on this link.

use std::time::Duration;

use dc_core::{Reading, WriteState};
use dc_protocol::xiaomi::messages::{BoolConfig, ConfigSet, ConfigType, Request};
use dc_protocol::xiaomi::models::{
    GestureAction, GestureKind, Immersive, NcStrength, NoiseMode, SpatialScene, XiaomiEq,
    XiaomiModel,
};
use tokio::sync::oneshot;
use tokio::time::Instant;
use tracing::debug;

use super::{Role, Session, Stop, after};
use crate::session::reading::{Slot, Target, usable};
use crate::xiaomi_snapshot::{
    GestureTable, ModeStrength, Side, SidePair, Spatial, XiaomiNoise, XiaomiNoiseCycle,
    XiaomiReadings, XiaomiSetting,
};
use crate::{ApiError, Setting, WriteOutcome};

/// How long after the SET the read-back GET is sent.
pub(super) const GET_DELAY: Duration = Duration::from_millis(250);
/// How long after the GET the device has to show the requested value.
pub(super) const SETTLE_WAIT: Duration = Duration::from_secs(3);

/// The feature named when a Xiaomi session is asked for a Sony setting.
const FEATURE_SONY: &str = "Sony headphone settings";
/// The feature named when a Xiaomi session is asked for a Galaxy setting.
const FEATURE_GALAXY: &str = "Galaxy settings";

/// Feature names in [`ApiError`] (lower case, they sit inside a sentence).
const SETTINGS: &str = "settings";
const NOISE_CONTROL: &str = "noise control";
const NC_STRENGTH: &str = "noise-cancelling strength";
const TRANSPARENCY_STRENGTH: &str = "transparency strength";
const ADAPTIVE_NC: &str = "adaptive noise cancelling";
const AUTO_ANSWER: &str = "auto answer";
const DUAL_CONNECTION: &str = "dual connection";
const ADAPTIVE_SOUND: &str = "adaptive sound";
const LOW_LATENCY: &str = "low latency";
const EQ_PRESET: &str = "equalizer";
const CUSTOM_EQ: &str = "custom equalizer";
const GESTURES: &str = "gestures";
const NOISE_CYCLE: &str = "noise cycle";
const IMMERSIVE: &str = "immersive sound";
const SPATIAL_SCENE: &str = "immersive sound scene";

/// The strength the earbuds last confirmed for each mode on this link (plan call 6): a mode
/// switch that names no strength sends it.
#[derive(Debug, Default, Clone, Copy)]
pub(super) struct Strengths {
    pub(super) nc: Option<ModeStrength>,
    pub(super) transparency: Option<ModeStrength>,
}

/// The value a read-back must show to confirm a write.
#[derive(Debug, Clone, PartialEq)]
enum Want {
    Noise(XiaomiNoise),
    AdaptiveNc(bool),
    AutoAnswer(bool),
    DualConnection(bool),
    AdaptiveSound(bool),
    LowLatency(bool),
    Eq(XiaomiEq),
    CustomEq([i8; 10]),
    Gestures(GestureTable),
    Cycle(SidePair<XiaomiNoiseCycle>),
    Immersive(Spatial),
    Scene(SpatialScene),
}

/// The write in flight.
#[derive(Debug)]
pub(super) struct PendingWrite {
    want: Want,
    /// The config to GET.
    config: ConfigType,
    reply: oneshot::Sender<Result<WriteOutcome, ApiError>>,
    /// The sequence number of the read-back GET, once it went out.
    readback: Option<u8>,
    /// When the GET goes out; `None` once it has.
    pub(super) get_due: Option<Instant>,
    /// When the wait for the answer ends; `None` until the GET has gone out.
    pub(super) settle_due: Option<Instant>,
}

/// The reading `want` is written to.
fn slot<'a>(x: &'a mut XiaomiReadings, want: &Want) -> Box<dyn Slot + 'a> {
    fn target<'a, T: Clone + PartialEq + 'a>(
        reading: &'a mut Reading<WriteState<T>>,
        want: T,
        feature: &'static str,
    ) -> Box<dyn Slot + 'a> {
        Box::new(Target {
            reading,
            want,
            feature,
        })
    }
    match want {
        Want::Noise(v) => target(&mut x.noise_control, *v, NOISE_CONTROL),
        Want::AdaptiveNc(v) => target(&mut x.adaptive_nc, *v, ADAPTIVE_NC),
        Want::AutoAnswer(v) => target(&mut x.auto_answer, *v, AUTO_ANSWER),
        Want::DualConnection(v) => target(&mut x.dual_connection, *v, DUAL_CONNECTION),
        Want::AdaptiveSound(v) => target(&mut x.adaptive_sound, *v, ADAPTIVE_SOUND),
        Want::LowLatency(v) => target(&mut x.low_latency, *v, LOW_LATENCY),
        Want::Eq(v) => target(&mut x.eq_preset, *v, EQ_PRESET),
        Want::CustomEq(v) => target(&mut x.custom_eq, *v, CUSTOM_EQ),
        Want::Gestures(v) => target(&mut x.gestures, v.clone(), GESTURES),
        Want::Cycle(v) => target(&mut x.noise_cycle, *v, NOISE_CYCLE),
        Want::Immersive(v) => target(&mut x.immersive, *v, IMMERSIVE),
        Want::Scene(v) => target(&mut x.spatial_scene, *v, SPATIAL_SCENE),
    }
}

/// The feature a write is to, as [`ApiError`] names it.
fn feature_of(want: &Want) -> &'static str {
    match want {
        Want::Noise(_) => NOISE_CONTROL,
        Want::AdaptiveNc(_) => ADAPTIVE_NC,
        Want::AutoAnswer(_) => AUTO_ANSWER,
        Want::DualConnection(_) => DUAL_CONNECTION,
        Want::AdaptiveSound(_) => ADAPTIVE_SOUND,
        Want::LowLatency(_) => LOW_LATENCY,
        Want::Eq(_) => EQ_PRESET,
        Want::CustomEq(_) => CUSTOM_EQ,
        Want::Gestures(_) => GESTURES,
        Want::Cycle(_) => NOISE_CYCLE,
        Want::Immersive(_) => IMMERSIVE,
        Want::Scene(_) => SPATIAL_SCENE,
    }
}

fn not_on_model(feature: &'static str, model: &XiaomiModel) -> ApiError {
    ApiError::FeatureNotOnModel {
        feature,
        model: model.name,
    }
}

/// A strength where the model has none: only "not applicable" is a value.
fn no_strength(asked: Option<ModeStrength>) -> Result<(u8, ModeStrength), ApiError> {
    match asked {
        None | Some(ModeStrength::NotApplicable) => Ok((0, ModeStrength::NotApplicable)),
        Some(ModeStrength::Nc(_) | ModeStrength::NcLevel(_) | ModeStrength::Transparency(_)) => {
            Err(ApiError::InvalidValue {
                what: "noise control strength",
            })
        }
    }
}

/// The strength byte of a noise-cancelling write.
fn nc_strength(
    caps: &dc_protocol::xiaomi::models::XiaomiCaps,
    asked: Option<ModeStrength>,
    last: Strengths,
) -> Result<(u8, ModeStrength), ApiError> {
    if matches!(caps.nc_strength, NcStrength::None) {
        return no_strength(asked);
    }
    let chosen = asked.or(last.nc).ok_or(ApiError::StateUnknown {
        feature: NC_STRENGTH,
    })?;
    match (caps.nc_strength, chosen) {
        (NcStrength::Named(table), ModeStrength::Nc(level)) => table
            .raw(level)
            .map(|raw| (raw, chosen))
            .ok_or(ApiError::InvalidValue {
                what: "noise-cancelling strength",
            }),
        (NcStrength::Level { max }, ModeStrength::NcLevel(level)) if level <= max => {
            Ok((level, chosen))
        }
        (NcStrength::Level { .. }, ModeStrength::NcLevel(_)) => Err(ApiError::InvalidValue {
            what: "noise-cancelling level",
        }),
        (
            NcStrength::None | NcStrength::Named(_) | NcStrength::Level { .. },
            ModeStrength::NotApplicable
            | ModeStrength::Nc(_)
            | ModeStrength::NcLevel(_)
            | ModeStrength::Transparency(_),
        ) => Err(ApiError::InvalidValue {
            what: "noise-cancelling strength",
        }),
    }
}

/// The strength byte of a transparency write.
fn transparency_strength(
    caps: &dc_protocol::xiaomi::models::XiaomiCaps,
    asked: Option<ModeStrength>,
    last: Strengths,
) -> Result<(u8, ModeStrength), ApiError> {
    if caps.transparency.is_empty() {
        return no_strength(asked);
    }
    let chosen = asked.or(last.transparency).ok_or(ApiError::StateUnknown {
        feature: TRANSPARENCY_STRENGTH,
    })?;
    match chosen {
        ModeStrength::Transparency(level) => caps
            .transparency
            .raw(level)
            .map(|raw| (raw, chosen))
            .ok_or(ApiError::InvalidValue {
                what: "transparency strength",
            }),
        ModeStrength::NotApplicable | ModeStrength::Nc(_) | ModeStrength::NcLevel(_) => {
            Err(ApiError::InvalidValue {
                what: "transparency strength",
            })
        }
    }
}

fn noise_write(
    mode: NoiseMode,
    strength: Option<ModeStrength>,
    model: &XiaomiModel,
    x: &XiaomiReadings,
    last: Strengths,
) -> Result<(Want, ConfigSet), ApiError> {
    let caps = &model.caps;
    if caps.noise_modes.is_empty() {
        return Err(not_on_model(NOISE_CONTROL, model));
    }
    let raw = caps.noise_modes.raw(mode).ok_or(ApiError::InvalidValue {
        what: "noise control mode",
    })?;
    usable(&x.noise_control, NOISE_CONTROL)?;
    let (strength_byte, strength) = match mode {
        NoiseMode::Off | NoiseMode::Unknown(_) => no_strength(strength)?,
        NoiseMode::NoiseCancelling => nc_strength(caps, strength, last)?,
        NoiseMode::Transparency => transparency_strength(caps, strength, last)?,
    };
    Ok((
        Want::Noise(XiaomiNoise { mode, strength }),
        ConfigSet::NoiseControl {
            mode: raw,
            strength: strength_byte,
        },
    ))
}

/// An on/off write: the feature must be on the model and its reading usable.
fn bool_write(
    present: bool,
    which: BoolConfig,
    on: bool,
    reading: &Reading<WriteState<bool>>,
    feature: &'static str,
    model: &XiaomiModel,
) -> Result<ConfigSet, ApiError> {
    if !present {
        return Err(not_on_model(feature, model));
    }
    usable(reading, feature)?;
    Ok(ConfigSet::Bool(which, on))
}

fn gesture_write(
    kind: GestureKind,
    side: Side,
    action: GestureAction,
    model: &XiaomiModel,
    x: &XiaomiReadings,
) -> Result<(Want, ConfigSet), ApiError> {
    let table = model
        .caps
        .gesture(kind)
        .ok_or_else(|| not_on_model(GESTURES, model))?;
    let raw = table.raw(action).ok_or(ApiError::InvalidValue {
        what: "gesture action",
    })?;
    let mut shown = usable(&x.gestures, GESTURES)?.shown().clone();
    let entry = shown
        .iter_mut()
        .find(|(k, _)| *k == kind)
        .ok_or(ApiError::StateUnknown { feature: GESTURES })?;
    let left = matches!(side, Side::Left);
    if left {
        entry.1.left = action;
    } else {
        entry.1.right = action;
    }
    Ok((
        Want::Gestures(shown),
        ConfigSet::Gesture {
            kind,
            left: left.then_some(raw),
            right: (!left).then_some(raw),
        },
    ))
}

/// The touch-and-hold cycle byte: bit 0 off, bit 1 transparency, bit 2 noise cancelling.
fn cycle_bits(cycle: XiaomiNoiseCycle) -> u8 {
    u8::from(cycle.off)
        | (u8::from(cycle.transparency) << 1)
        | (u8::from(cycle.noise_cancelling) << 2)
}

fn cycle_write(
    side: Side,
    cycle: XiaomiNoiseCycle,
    model: &XiaomiModel,
    x: &XiaomiReadings,
) -> Result<(Want, ConfigSet), ApiError> {
    if !model.caps.noise_cycle {
        return Err(not_on_model(NOISE_CYCLE, model));
    }
    if cycle_bits(cycle).count_ones() < 2 {
        return Err(ApiError::InvalidValue {
            what: "noise cycle",
        });
    }
    let mut pair = *usable(&x.noise_cycle, NOISE_CYCLE)?.shown();
    let left = matches!(side, Side::Left);
    if left {
        pair.left = cycle;
    } else {
        pair.right = cycle;
    }
    let bits = cycle_bits(cycle);
    Ok((
        Want::Cycle(pair),
        ConfigSet::NoiseCycle {
            left: left.then_some(bits),
            right: (!left).then_some(bits),
        },
    ))
}

fn immersive_write(
    state: Spatial,
    model: &XiaomiModel,
    x: &XiaomiReadings,
) -> Result<(Want, ConfigSet), ApiError> {
    let invalid = ApiError::InvalidValue {
        what: "immersive sound state",
    };
    let config = match model.caps.immersive {
        Immersive::None => return Err(not_on_model(IMMERSIVE, model)),
        Immersive::Plain => match state {
            Spatial::Off => ConfigSet::PlainImmersive(false),
            Spatial::On => ConfigSet::PlainImmersive(true),
            Spatial::OnWithHeadTracking | Spatial::Unknown(_) => return Err(invalid),
        },
        Immersive::HeadTracking { .. } => match state {
            Spatial::Off => ConfigSet::SpatialState(0x02),
            Spatial::On => ConfigSet::SpatialState(0x03),
            Spatial::OnWithHeadTracking => ConfigSet::SpatialState(0x0B),
            Spatial::Unknown(_) => return Err(invalid),
        },
    };
    usable(&x.immersive, IMMERSIVE)?;
    Ok((Want::Immersive(state), config))
}

fn scene_write(
    scene: SpatialScene,
    model: &XiaomiModel,
    x: &XiaomiReadings,
) -> Result<(Want, ConfigSet), ApiError> {
    let Immersive::HeadTracking {
        scenes: Some(table),
    } = model.caps.immersive
    else {
        return Err(not_on_model(SPATIAL_SCENE, model));
    };
    let raw = table.raw(scene).ok_or(ApiError::InvalidValue {
        what: "immersive sound scene",
    })?;
    usable(&x.spatial_scene, SPATIAL_SCENE)?;
    Ok((Want::Scene(scene), ConfigSet::SpatialScene(raw)))
}

/// Checks `setting` against the model and the readings and builds the write. Nothing is sent
/// and nothing is changed.
///
/// # Errors
/// - [`ApiError::FeatureNotOnModel`] when the model lacks the feature.
/// - [`ApiError::InvalidValue`] for a value the model's table lacks, a level or gain out of
///   range, or a noise cycle with fewer than two modes.
/// - [`ApiError::StateUnknown`] when the reading the write is built on is stale or has no value,
///   or a mode switch needs a strength the earbuds never confirmed.
/// - [`ApiError::WritePending`] when the reading has a write waiting.
fn prepare(
    setting: XiaomiSetting,
    model: &XiaomiModel,
    x: &XiaomiReadings,
    last: Strengths,
) -> Result<(Want, ConfigSet), ApiError> {
    let caps = &model.caps;
    match setting {
        XiaomiSetting::NoiseControl { mode, strength } => {
            noise_write(mode, strength, model, x, last)
        }
        XiaomiSetting::AdaptiveNc(on) => bool_write(
            caps.adaptive_nc,
            BoolConfig::AdaptiveNc,
            on,
            &x.adaptive_nc,
            ADAPTIVE_NC,
            model,
        )
        .map(|c| (Want::AdaptiveNc(on), c)),
        XiaomiSetting::AutoAnswer(on) => bool_write(
            caps.auto_answer,
            BoolConfig::AutoAnswer,
            on,
            &x.auto_answer,
            AUTO_ANSWER,
            model,
        )
        .map(|c| (Want::AutoAnswer(on), c)),
        XiaomiSetting::DualConnection(on) => bool_write(
            caps.dual_connection,
            BoolConfig::DualConnection,
            on,
            &x.dual_connection,
            DUAL_CONNECTION,
            model,
        )
        .map(|c| (Want::DualConnection(on), c)),
        XiaomiSetting::AdaptiveSound(on) => bool_write(
            caps.adaptive_sound,
            BoolConfig::AdaptiveSound,
            on,
            &x.adaptive_sound,
            ADAPTIVE_SOUND,
            model,
        )
        .map(|c| (Want::AdaptiveSound(on), c)),
        XiaomiSetting::LowLatency(on) => bool_write(
            caps.low_latency,
            BoolConfig::LowLatency,
            on,
            &x.low_latency,
            LOW_LATENCY,
            model,
        )
        .map(|c| (Want::LowLatency(on), c)),
        XiaomiSetting::EqPreset(preset) => {
            if caps.eq.is_empty() {
                return Err(not_on_model(EQ_PRESET, model));
            }
            let raw = caps.eq.raw(preset).ok_or(ApiError::InvalidValue {
                what: "equalizer preset",
            })?;
            usable(&x.eq_preset, EQ_PRESET)?;
            Ok((Want::Eq(preset), ConfigSet::EqPreset(raw)))
        }
        XiaomiSetting::CustomEq(gains) => {
            if !caps.custom_eq() {
                return Err(not_on_model(CUSTOM_EQ, model));
            }
            if gains.iter().any(|g| !(-6..=6).contains(g)) {
                return Err(ApiError::InvalidValue {
                    what: "custom equalizer gain",
                });
            }
            usable(&x.custom_eq, CUSTOM_EQ)?;
            Ok((Want::CustomEq(gains), ConfigSet::CustomEq(gains)))
        }
        XiaomiSetting::Gesture { kind, side, action } => {
            gesture_write(kind, side, action, model, x)
        }
        XiaomiSetting::NoiseCycle { side, cycle } => cycle_write(side, cycle, model, x),
        XiaomiSetting::Immersive(state) => immersive_write(state, model, x),
        XiaomiSetting::SpatialScene(scene) => scene_write(scene, model, x),
    }
}

impl Session {
    /// One write: refuse it, or mark it pending and send the SET once. The read-back and the
    /// verdict follow from the timers and the replies ([`Self::read_back`],
    /// [`Self::settle_write`]).
    pub(super) async fn set(
        &mut self,
        setting: Setting,
        reply: oneshot::Sender<Result<WriteOutcome, ApiError>>,
    ) -> Result<(), Stop> {
        // Whatever the earbuds already said comes first: the SET is built from it, and none of
        // it can answer the SET.
        self.drain().await?;
        let (want, config) = match self.begin(setting) {
            Ok(built) => built,
            Err(error) => {
                let _ = reply.send(Err(error));
                return Ok(());
            }
        };
        let pending = PendingWrite {
            want,
            config: config.config(),
            reply,
            readback: None,
            get_due: Some(after(GET_DELAY)),
            settle_due: None,
        };
        self.write = Some(pending);
        self.send(&Request::Set(config)).await
    }

    /// Checks the setting and, if it can be written, marks it pending, in one step.
    fn begin(&self, setting: Setting) -> Result<(Want, ConfigSet), ApiError> {
        let setting = match setting {
            Setting::Xiaomi(setting) => setting,
            // A Xiaomi session has neither Sony nor Galaxy settings.
            Setting::Listening(_)
            | Setting::EqPreset(_)
            | Setting::EqBands(_)
            | Setting::SpeakToChat(_)
            | Setting::SpeakToChatConfig(_)
            | Setting::Dsee(_)
            | Setting::PauseWhenTakenOff(_)
            | Setting::AutoPowerOff(_)
            | Setting::VoiceNotifications(_) => {
                return Err(self.not_here(FEATURE_SONY));
            }
            Setting::Galaxy(_) => return Err(self.not_here(FEATURE_GALAXY)),
        };
        if self.write.is_some() {
            return Err(ApiError::WritePending);
        }
        let model = match self.model {
            Some(model) if !self.failed => model,
            Some(_) | None => return Err(ApiError::StateUnknown { feature: SETTINGS }),
        };
        let now = self.clock.now();
        let last = self.strengths;
        // A read of the same setting that is unanswered: its reply would come after the SET and
        // be taken for the device's word on it.
        let unanswered: Vec<ConfigType> = self
            .requests
            .values()
            .filter(|o| o.role == Role::Read)
            .map(|o| o.awaited.config())
            .collect();
        let mut result = Err(ApiError::StateUnknown { feature: SETTINGS });
        self.state.send_if_modified(|s| {
            let Some(x) = s.xiaomi.as_mut() else {
                return false;
            };
            result = prepare(setting, model, x, last).and_then(|(want, config)| {
                if unanswered.contains(&config.config()) {
                    return Err(ApiError::StateUnknown {
                        feature: feature_of(&want),
                    });
                }
                slot(x, &want).start(now)?;
                Ok((want, config))
            });
            result.is_ok()
        });
        debug!(ok = result.is_ok(), "write requested");
        result
    }

    fn not_here(&self, feature: &'static str) -> ApiError {
        ApiError::FeatureNotOnModel {
            feature,
            model: self.model.map_or("this device", |m| m.name),
        }
    }

    /// The read-back: the GET of the config that was written.
    pub(super) async fn read_back(&mut self) -> Result<(), Stop> {
        let Some(write) = self.write.as_mut() else {
            return Ok(());
        };
        write.get_due = None;
        write.settle_due = Some(after(SETTLE_WAIT));
        let config = write.config;
        let seq = self.seq;
        self.send(&Request::Get(config)).await?;
        if let Some(o) = self.requests.get_mut(&seq) {
            o.role = Role::ReadBack;
        }
        if let Some(write) = self.write.as_mut() {
            write.readback = Some(seq);
        }
        Ok(())
    }

    /// Whether a write of `config` is in flight.
    pub(super) fn is_writing(&self, config: ConfigType) -> bool {
        self.write.as_ref().is_some_and(|w| w.config == config)
    }

    /// Whether the device showed exactly the requested value on the reading of the write in
    /// flight.
    fn is_confirmed(&self) -> bool {
        let Some(write) = &self.write else {
            return false;
        };
        let mut confirmed = false;
        // Read-only: nothing is changed, so nobody is woken.
        self.state.send_if_modified(|s| {
            if let Some(x) = s.xiaomi.as_mut() {
                confirmed = slot(x, &write.want).is_confirmed();
            }
            false
        });
        confirmed
    }

    /// Answers the write in flight when the device showed the requested value, or when the
    /// reply to its read-back came (`readback`), whatever it showed. A push that shows another
    /// value settles nothing: the read-back is still to come (plan call 1).
    pub(super) fn settle_write(&mut self, readback: bool) {
        if self.write.is_some() && (readback || self.is_confirmed()) {
            self.conclude(true);
        }
    }

    /// Answers the write in flight: `reported` says whether the device reported in time.
    pub(super) fn conclude(&mut self, reported: bool) {
        let Some(write) = self.write.take() else {
            return;
        };
        // A read-back still unanswered is over with the write: its reply is late from now on.
        if let Some(seq) = write.readback
            && let Some(o) = self.requests.get_mut(&seq)
            && o.role == Role::ReadBack
        {
            o.role = Role::Abandoned;
        }
        let mut confirmed = false;
        self.state.send_modify(|s| {
            if let Some(x) = s.xiaomi.as_mut() {
                let mut slot = slot(x, &write.want);
                if reported {
                    confirmed = slot.is_confirmed();
                } else {
                    slot.time_out();
                }
            }
        });
        let outcome = if confirmed {
            WriteOutcome::Confirmed
        } else {
            WriteOutcome::NotConfirmed
        };
        debug!(?outcome, "write finished");
        let _ = write.reply.send(Ok(outcome));
    }
}
