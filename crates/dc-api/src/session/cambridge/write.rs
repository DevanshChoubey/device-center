// Derived from BudsLink cambridgeBuds/cambridgeBudsSocket.js (setters :267-322), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Writes in the Cambridge session: check the setting against the model and what the device last
//! reported, then send the SET once and the matching GET after it, and count the write only when
//! that GET's reply is the requested value (plan calls 1, 2 and 8).
//!
//! Upstream sends a SET and never reads it back. A write here is one or two steps; each step is a
//! SET, the GET that reads it back, and what that reply must hold. An equalizer write on a
//! built-in slot first selects the user slot and only goes on to the bands when the device says
//! it did (plan call 2). Nothing is ever re-sent.

use dc_core::{Freshness, Reading, Timestamp, WriteState};
use dc_protocol::cambridge::messages::{Message, Request, Toggle};
use dc_protocol::cambridge::models::CambridgeModel;
use dc_protocol::cambridge::touch::apply;
use dc_protocol::cambridge::values::{
    EqGains, EqSlot, Gesture, NoiseControl, PowerOffMinutes, Side, TouchAction, VoicePrompt,
};

use super::values::Local;
use crate::ApiError;
use crate::cambridge_snapshot::{CambridgeEq, CambridgeReadings, CambridgeSetting};

const NOISE_CONTROL: &str = "noise control";
const EQUALIZER: &str = "equalizer";
const DYNAMIC_EQ: &str = "dynamic EQ";
const GAMING_MODE: &str = "gaming mode";
const WEAR_DETECTION: &str = "wear detection";
const MONO: &str = "mono audio";
const SLEEP_MODE: &str = "sleep mode";
const VOICE_PROMPT: &str = "voice prompt";
const AUTO_POWER_OFF: &str = "auto power off";
const TOUCH: &str = "touch controls";

/// One gain, in raw 1/60 dB, per tenth of a dB of range: 6 raw per 0.1 dB.
const RAW_PER_TENTH: i16 = 6;

/// What a step's confirming GET must report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Expect {
    NoiseControl(NoiseControl),
    VoicePrompt(VoicePrompt),
    AutoPowerOff(PowerOffMinutes),
    Toggle(Toggle, bool),
    EqSlot(EqSlot),
    EqBands(EqGains),
    Touch { gesture: Gesture, entries: Vec<u16> },
}

impl Expect {
    /// Whether `message` (the reply to this step's GET) is the requested value; `None` when it is
    /// not a usable report of this setting.
    pub(super) fn verdict(&self, message: &Message) -> Option<bool> {
        match (self, message) {
            (Self::NoiseControl(want), Message::NoiseControl { mode, .. }) => Some(mode == want),
            (Self::VoicePrompt(want), Message::VoicePrompt { value, .. }) => Some(value == want),
            (Self::AutoPowerOff(want), Message::AutoPowerOff { minutes, .. }) => {
                Some(minutes == want)
            }
            (
                Self::Toggle(want, on),
                Message::Toggle {
                    toggle,
                    value: Ok(value),
                    ..
                },
            ) if toggle == want => Some(value == on),
            (Self::EqSlot(want), Message::EqSlot(slot)) => Some(slot == want),
            (Self::EqBands(want), Message::EqBands(gains)) => Some(gains == want),
            (
                Self::Touch { gesture, entries },
                Message::Gesture {
                    gesture: g,
                    entries: e,
                },
            ) if g == gesture => Some(e == entries),
            (
                Self::NoiseControl(_)
                | Self::VoicePrompt(_)
                | Self::AutoPowerOff(_)
                | Self::Toggle(..)
                | Self::EqSlot(_)
                | Self::EqBands(_)
                | Self::Touch { .. },
                Message::AppVersion(_)
                | Message::Battery(_)
                | Message::StatusBattery { .. }
                | Message::EqSlot(_)
                | Message::EqBands(_)
                | Message::EqBandsChanged
                | Message::Gesture { .. }
                | Message::GestureChanged(_)
                | Message::NoiseControl { .. }
                | Message::VoicePrompt { .. }
                | Message::AutoPowerOff { .. }
                | Message::Toggle { .. }
                | Message::Ldac(_)
                | Message::Unknown { .. },
            ) => None,
        }
    }
}

/// One SET, the GET that reads it back, and what the reply must hold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Step {
    pub(super) set: Request,
    pub(super) get: Request,
    pub(super) expect: Expect,
}

/// The reading a write is pending on, with the value requested.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Target {
    NoiseControl(NoiseControl),
    Eq(CambridgeEq),
    Toggle(Toggle, bool),
    VoicePrompt(VoicePrompt),
    AutoPowerOff(PowerOffMinutes),
    Touch(Side, Gesture, TouchAction),
}

/// A checked write: what to mark pending and the steps that carry it out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct WritePlan {
    pub(super) target: Target,
    pub(super) steps: Vec<Step>,
}

/// A reading a write can be built on: a value the device reported on this link, with no write
/// pending on it.
fn current<'a, T>(
    reading: &'a Reading<WriteState<T>>,
    feature: &'static str,
) -> Result<&'a WriteState<T>, ApiError> {
    match reading {
        Reading::Value {
            value: WriteState::Pending { .. },
            ..
        } => Err(ApiError::WritePending),
        Reading::Value {
            value,
            freshness: Freshness::Live { .. } | Freshness::Snapshot { .. },
        } => Ok(value),
        Reading::Value {
            freshness: Freshness::Stale { .. },
            ..
        }
        | Reading::Unsupported { .. }
        | Reading::Error(_) => Err(ApiError::StateUnknown { feature }),
    }
}

fn lacks(model: &CambridgeModel, feature: &'static str) -> ApiError {
    ApiError::FeatureNotOnModel {
        feature,
        model: model.name,
    }
}

/// Checks `setting` against the model and the readings, and builds its steps. Nothing is sent and
/// nothing changes. `local` holds the raw gesture entries a touch write rewrites.
///
/// # Errors
/// [`ApiError::FeatureNotOnModel`], [`ApiError::InvalidValue`] for a value outside the model's
/// lists or ranges (or `Custom`), [`ApiError::StateUnknown`] when what the write builds on was
/// not reported on this link, and [`ApiError::WritePending`] when the setting is already being
/// changed.
#[allow(
    clippy::too_many_lines,
    reason = "one arm per setting, each a few checks"
)]
pub(super) fn plan_for(
    setting: &CambridgeSetting,
    current_readings: &CambridgeReadings,
    model: &CambridgeModel,
    local: &Local,
) -> Result<WritePlan, ApiError> {
    let caps = &model.caps;
    let c = current_readings;
    match *setting {
        CambridgeSetting::NoiseControl(mode) => {
            if caps.noise_modes.is_empty() {
                return Err(lacks(model, NOISE_CONTROL));
            }
            if !caps.noise_modes.contains(&mode) {
                return Err(ApiError::InvalidValue {
                    what: "noise control mode",
                });
            }
            current(&c.noise_control, NOISE_CONTROL)?;
            Ok(WritePlan {
                target: Target::NoiseControl(mode),
                steps: vec![Step {
                    set: Request::SetNoiseControl(mode),
                    get: Request::GetNoiseControl,
                    expect: Expect::NoiseControl(mode),
                }],
            })
        }
        CambridgeSetting::EqPreset(preset) => {
            let spec = caps.eq.as_ref().ok_or_else(|| lacks(model, EQUALIZER))?;
            let gains = spec.gains_of(preset).ok_or(ApiError::InvalidValue {
                what: "equalizer preset",
            })?;
            eq_plan(c, gains)
        }
        CambridgeSetting::EqBands(gains) => {
            let spec = caps.eq.as_ref().ok_or_else(|| lacks(model, EQUALIZER))?;
            let limit = i16::from(spec.range_tenths_db).saturating_mul(RAW_PER_TENTH);
            if gains.0.iter().any(|g| g.saturating_abs() > limit) {
                return Err(ApiError::InvalidValue {
                    what: "equalizer gain",
                });
            }
            eq_plan(c, gains)
        }
        CambridgeSetting::Toggle(toggle, on) => {
            let (has, feature, reading) = match toggle {
                Toggle::DynamicEq => (caps.dynamic_eq, DYNAMIC_EQ, &c.dynamic_eq),
                Toggle::GamingMode => (caps.gaming_mode, GAMING_MODE, &c.gaming_mode),
                Toggle::WearDetection => (caps.wear_detection, WEAR_DETECTION, &c.wear_detection),
                Toggle::Mono => (caps.mono, MONO, &c.mono),
                Toggle::Sleep => (caps.sleep_mode, SLEEP_MODE, &c.sleep_mode),
            };
            if !has {
                return Err(lacks(model, feature));
            }
            current(reading, feature)?;
            Ok(WritePlan {
                target: Target::Toggle(toggle, on),
                steps: vec![Step {
                    set: Request::SetToggle(toggle, on),
                    get: get_of(toggle),
                    expect: Expect::Toggle(toggle, on),
                }],
            })
        }
        CambridgeSetting::VoicePrompt(prompt) => {
            if caps.voice_prompts.is_empty() {
                return Err(lacks(model, VOICE_PROMPT));
            }
            if !caps.voice_prompts.contains(&prompt) {
                return Err(ApiError::InvalidValue {
                    what: "voice prompt",
                });
            }
            current(&c.voice_prompt, VOICE_PROMPT)?;
            Ok(WritePlan {
                target: Target::VoicePrompt(prompt),
                steps: vec![Step {
                    set: Request::SetVoicePrompt(prompt),
                    get: Request::GetVoicePrompt,
                    expect: Expect::VoicePrompt(prompt),
                }],
            })
        }
        CambridgeSetting::AutoPowerOff(minutes) => {
            if caps.auto_power_off.is_empty() {
                return Err(lacks(model, AUTO_POWER_OFF));
            }
            if !caps.auto_power_off.contains(&minutes) {
                return Err(ApiError::InvalidValue {
                    what: "auto power off time",
                });
            }
            current(&c.auto_power_off, AUTO_POWER_OFF)?;
            Ok(WritePlan {
                target: Target::AutoPowerOff(minutes),
                steps: vec![Step {
                    set: Request::SetAutoPowerOff(minutes),
                    get: Request::GetAutoPowerOff,
                    expect: Expect::AutoPowerOff(minutes),
                }],
            })
        }
        CambridgeSetting::Touch {
            side,
            gesture,
            action,
        } => {
            if !caps.touch_controls {
                return Err(lacks(model, TOUCH));
            }
            let reading = c
                .touch
                .iter()
                .find(|t| t.side == side && t.gesture == gesture)
                .map(|t| &t.action);
            let entries = apply(local.entries(gesture).unwrap_or(&[]), side, action).ok_or(
                ApiError::InvalidValue {
                    what: "touch action",
                },
            )?;
            match reading {
                Some(reading) => {
                    current(reading, TOUCH)?;
                }
                None => return Err(ApiError::StateUnknown { feature: TOUCH }),
            }
            // The whole list is rewritten, so the device must have reported the current one.
            if local.entries(gesture).is_none() {
                return Err(ApiError::StateUnknown { feature: TOUCH });
            }
            Ok(WritePlan {
                target: Target::Touch(side, gesture, action),
                steps: vec![Step {
                    set: Request::SetGesture(gesture, entries.clone()),
                    get: Request::GetGesture(gesture),
                    expect: Expect::Touch { gesture, entries },
                }],
            })
        }
    }
}

pub(super) fn get_of(toggle: Toggle) -> Request {
    match toggle {
        Toggle::DynamicEq => Request::GetDynamicEq,
        Toggle::GamingMode => Request::GetGamingMode,
        Toggle::WearDetection => Request::GetWearDetection,
        Toggle::Mono => Request::GetMono,
        Toggle::Sleep => Request::GetSleep,
    }
}

/// The equalizer write: the user bands, after selecting the user slot when another is selected.
fn eq_plan(c: &CambridgeReadings, gains: EqGains) -> Result<WritePlan, ApiError> {
    let state = current(&c.eq, EQUALIZER)?;
    let mut steps = Vec::new();
    match state.shown().slot {
        EqSlot::User => {}
        EqSlot::Builtin(_) => steps.push(Step {
            set: Request::SetEqSlot(EqSlot::User),
            get: Request::GetEqSlot,
            expect: Expect::EqSlot(EqSlot::User),
        }),
    }
    steps.push(Step {
        set: Request::SetEqBands(gains),
        get: Request::GetEqBands,
        expect: Expect::EqBands(gains),
    });
    Ok(WritePlan {
        target: Target::Eq(CambridgeEq {
            slot: EqSlot::User,
            gains,
        }),
        steps,
    })
}

fn pending<T>(
    reading: &mut Reading<WriteState<T>>,
    value: T,
    now: Timestamp,
    feature: &'static str,
) -> Result<(), ApiError> {
    let old = std::mem::replace(reading, Reading::Error(dc_core::ReadError::LinkDropped));
    match old {
        Reading::Value {
            value: state,
            freshness: freshness @ (Freshness::Live { .. } | Freshness::Snapshot { .. }),
        } => match state.request(value, now) {
            Ok(next) => {
                *reading = Reading::Value {
                    value: next,
                    freshness,
                };
                Ok(())
            }
            Err(_) => Err(ApiError::WritePending),
        },
        other @ (Reading::Value { .. } | Reading::Unsupported { .. } | Reading::Error(_)) => {
            *reading = other;
            Err(ApiError::StateUnknown { feature })
        }
    }
}

impl Target {
    /// Marks the reading this write changes pending, in the live snapshot.
    ///
    /// # Errors
    /// [`ApiError::WritePending`] or [`ApiError::StateUnknown`] when the reading cannot take it.
    pub(super) fn mark_pending(
        &self,
        c: &mut CambridgeReadings,
        now: Timestamp,
    ) -> Result<(), ApiError> {
        match self {
            Self::NoiseControl(mode) => pending(&mut c.noise_control, *mode, now, NOISE_CONTROL),
            Self::Eq(eq) => pending(&mut c.eq, *eq, now, EQUALIZER),
            Self::Toggle(toggle, on) => {
                let (reading, feature) = match toggle {
                    Toggle::DynamicEq => (&mut c.dynamic_eq, DYNAMIC_EQ),
                    Toggle::GamingMode => (&mut c.gaming_mode, GAMING_MODE),
                    Toggle::WearDetection => (&mut c.wear_detection, WEAR_DETECTION),
                    Toggle::Mono => (&mut c.mono, MONO),
                    Toggle::Sleep => (&mut c.sleep_mode, SLEEP_MODE),
                };
                pending(reading, *on, now, feature)
            }
            Self::VoicePrompt(prompt) => pending(&mut c.voice_prompt, *prompt, now, VOICE_PROMPT),
            Self::AutoPowerOff(minutes) => {
                pending(&mut c.auto_power_off, *minutes, now, AUTO_POWER_OFF)
            }
            Self::Touch(side, gesture, action) => {
                match c
                    .touch
                    .iter_mut()
                    .find(|t| t.side == *side && t.gesture == *gesture)
                {
                    Some(t) => pending(&mut t.action, *action, now, TOUCH),
                    None => Err(ApiError::StateUnknown { feature: TOUCH }),
                }
            }
        }
    }

    /// Ends the write on this reading as not confirmed (a timeout, a link drop, an unusable
    /// reply).
    pub(super) fn time_out(&self, c: &mut CambridgeReadings) {
        use crate::session::reading::{time_out, update};
        match self {
            Self::NoiseControl(_) => update(&mut c.noise_control, time_out),
            Self::Eq(_) => update(&mut c.eq, time_out),
            Self::Toggle(toggle, _) => match toggle {
                Toggle::DynamicEq => update(&mut c.dynamic_eq, time_out),
                Toggle::GamingMode => update(&mut c.gaming_mode, time_out),
                Toggle::WearDetection => update(&mut c.wear_detection, time_out),
                Toggle::Mono => update(&mut c.mono, time_out),
                Toggle::Sleep => update(&mut c.sleep_mode, time_out),
            },
            Self::VoicePrompt(_) => update(&mut c.voice_prompt, time_out),
            Self::AutoPowerOff(_) => update(&mut c.auto_power_off, time_out),
            Self::Touch(side, gesture, _) => {
                if let Some(t) = c
                    .touch
                    .iter_mut()
                    .find(|t| t.side == *side && t.gesture == *gesture)
                {
                    update(&mut t.action, time_out);
                }
            }
        }
    }
}
