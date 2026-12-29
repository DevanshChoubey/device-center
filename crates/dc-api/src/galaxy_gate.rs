//! What a Galaxy Buds model takes: whether a setting can be changed on it and why not, which noise
//! control modes it takes, and whether it reports charging.
//!
//! One question, one place. The answer is the protocol's own gate: [`Request::frame`] of the model
//! (`dc-protocol`, `galaxy/messages.rs`, `messages/noise.rs`, `messages/send_gate.rs`), asked with the
//! request the setting makes. There is no second table here, so a setting this module offers is a
//! setting the session sends, and one it refuses is one the session would refuse before a byte
//! goes out. The state checks of a write (a reading that is stale, a write that waits) are the
//! session's and are not part of the answer.
//!
//! Front ends may not name `dc_protocol` (rule C1), so the types they need are here.

use dc_protocol::galaxy::messages::{
    Beside, Change, MessageError, Request, TouchAndHold, ambient_has_tone, not_tried,
};
use dc_protocol::galaxy::models::{GALAXY_MODELS, GalaxyModel};

use crate::GALAXY_EQ_OFF;
use crate::galaxy_snapshot::{
    AmbientCustom, ConversationTimeout, CycleSet, GALAXY_CURVE_BANDS, GalaxyCurve, GalaxySetting,
    GalaxySwitch, NoiseControl, NoiseCycle,
};
use crate::oppo::FindAction;
use crate::{DeviceSnapshot, GalaxyEq, TouchAction};

#[cfg(test)]
mod tests;

/// The noise control modes a Galaxy model can be asked for, in the order a front end lists them.
const MODES: [NoiseControl; 4] = [
    NoiseControl::Off,
    NoiseControl::NoiseReduction,
    NoiseControl::Ambient,
    NoiseControl::Adaptive,
];

/// A Galaxy setting as a kind, without a value: the question "can this row be changed at all on
/// this model". One variant per [`GalaxySetting`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GalaxyFeature {
    /// The noise control mode.
    NoiseControl,
    /// The ambient sound level.
    AmbientLevel,
    /// The noise-cancelling level.
    AncLevel,
    /// The modes touch and hold cycles through.
    NoiseCycle,
    /// Voice detection on or off.
    DetectConversations,
    /// How long voice detection waits.
    ConversationTimeout,
    /// The equalizer.
    Eq,
    /// The stereo balance.
    StereoBalance,
    /// The touchpad lock.
    TouchLock,
    /// What touch and hold does.
    TouchAndHold,
    /// Sidetone.
    Sidetone,
    /// Noise control with one earbud.
    OneEarbud,
    /// Double tap on the outside edge for volume.
    OutsideDoubleTap,
    /// Custom ambient sound.
    AmbientCustom,
    /// Low latency.
    LowLatency,
    /// A setting of the newer models.
    Switch(GalaxySwitch),
    /// The own equalizer curve.
    Curve,
    /// Find my earbuds, asked as a start (a stop goes to every model).
    Find,
}

impl GalaxyFeature {
    /// The kind of `setting`.
    #[must_use]
    pub fn of(setting: &GalaxySetting) -> Self {
        match setting {
            GalaxySetting::NoiseControl(_) => Self::NoiseControl,
            GalaxySetting::AmbientLevel(_) => Self::AmbientLevel,
            GalaxySetting::AncLevel(_) => Self::AncLevel,
            GalaxySetting::NoiseCycle(_) => Self::NoiseCycle,
            GalaxySetting::DetectConversations(_) => Self::DetectConversations,
            GalaxySetting::ConversationTimeout(_) => Self::ConversationTimeout,
            GalaxySetting::Eq(_) => Self::Eq,
            GalaxySetting::StereoBalance(_) => Self::StereoBalance,
            GalaxySetting::TouchLock(_) => Self::TouchLock,
            GalaxySetting::TouchAndHold { .. } => Self::TouchAndHold,
            GalaxySetting::Sidetone(_) => Self::Sidetone,
            GalaxySetting::OneEarbud(_) => Self::OneEarbud,
            GalaxySetting::OutsideDoubleTap(_) => Self::OutsideDoubleTap,
            GalaxySetting::AmbientCustom(_) => Self::AmbientCustom,
            GalaxySetting::LowLatency(_) => Self::LowLatency,
            GalaxySetting::Switch(switch, _) => Self::Switch(*switch),
            GalaxySetting::Curve(_) => Self::Curve,
            GalaxySetting::Find(_) => Self::Find,
        }
    }

    /// A value of this kind that is in range on every model that has it, so the model's gate
    /// answers for the kind and not for a value. A touch and hold with no side asks for the
    /// model's first listed option on both.
    fn probe(self) -> GalaxySetting {
        let all = CycleSet {
            off: true,
            ambient: true,
            anc: true,
            adaptive: false,
        };
        match self {
            Self::NoiseControl => GalaxySetting::NoiseControl(NoiseControl::Off),
            Self::AmbientLevel => GalaxySetting::AmbientLevel(0),
            Self::AncLevel => GalaxySetting::AncLevel(0),
            Self::NoiseCycle => GalaxySetting::NoiseCycle(NoiseCycle {
                left: all,
                right: all,
            }),
            Self::DetectConversations => GalaxySetting::DetectConversations(false),
            Self::ConversationTimeout => {
                GalaxySetting::ConversationTimeout(ConversationTimeout::Seconds5)
            }
            Self::Eq => GalaxySetting::Eq(GalaxyEq::Off),
            Self::StereoBalance => GalaxySetting::StereoBalance(0),
            Self::TouchLock => GalaxySetting::TouchLock(false),
            Self::TouchAndHold => GalaxySetting::TouchAndHold {
                left: None,
                right: None,
            },
            Self::Sidetone => GalaxySetting::Sidetone(false),
            Self::OneEarbud => GalaxySetting::OneEarbud(false),
            Self::OutsideDoubleTap => GalaxySetting::OutsideDoubleTap(false),
            Self::AmbientCustom => GalaxySetting::AmbientCustom(AmbientCustom {
                enabled: false,
                left: 0,
                right: 0,
                tone: 0,
            }),
            Self::LowLatency => GalaxySetting::LowLatency(false),
            Self::Switch(switch) => GalaxySetting::Switch(switch, false),
            Self::Curve => GalaxySetting::Curve(GalaxyCurve([0; GALAXY_CURVE_BANDS])),
            Self::Find => GalaxySetting::Find(FindAction::Start),
        }
    }
}

/// Why a setting cannot be changed on a model. Each is a different result (rule A1): a feature
/// the model lacks is not one whose wire form is not supported, and neither is a fault of the
/// device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GalaxyRefusal {
    /// The device is not a Galaxy model this build knows, so nothing can be asked of it.
    UnknownModel,
    /// The model does not have the feature.
    NotOnModel {
        /// The model's name.
        model: &'static str,
        /// The feature, as the protocol names it.
        feature: &'static str,
    },
    /// The model may have the feature, but the sources disagree on how to change it, or its wire
    /// form is not supported yet: nothing is sent.
    NotSupportedYet {
        /// The model's name.
        model: &'static str,
    },
    /// Equalizer changes are turned off on this model in this version ([`GALAXY_EQ_OFF`]).
    EqualizerOff,
    /// The sources do not show a safe way to do this on the model: nothing is sent.
    Unproven {
        /// Why, as a sentence fragment.
        reason: &'static str,
    },
    /// The value asked for is not one the model lists (a touch option it has no number for, a
    /// level above its highest).
    NoSuchValue {
        /// What the value is for.
        what: &'static str,
    },
}

impl GalaxyRefusal {
    /// The refusal as a sentence for a line under the setting, with a capital letter and a full
    /// stop. [`GalaxyRefusal::EqualizerOff`] is [`GALAXY_EQ_OFF`] as a sentence.
    #[must_use]
    pub fn reason(&self) -> String {
        match self {
            Self::UnknownModel => {
                "This device is not a Galaxy model Device Center knows, so it cannot change this."
                    .to_owned()
            }
            Self::NotOnModel { model, feature } => {
                format!("{} is not available on {model}.", capital(feature))
            }
            Self::NotSupportedYet { model } => {
                format!("Device Center cannot change this setting on {model} yet.")
            }
            Self::EqualizerOff => format!("{}.", capital(GALAXY_EQ_OFF)),
            Self::Unproven { reason } => format!("{}.", capital(reason)),
            Self::NoSuchValue { what } => format!("This model does not list that {what}."),
        }
    }
}

/// `text` with its first letter in upper case.
fn capital(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// The Galaxy model a snapshot is of, by the name the device manager gave it.
fn model_of(s: &DeviceSnapshot) -> Option<&'static GalaxyModel> {
    let name = s.model?;
    GALAXY_MODELS.iter().find(|m| m.name == name)
}

/// The raw touch option of an action, or, with no action, the first the model lists.
fn touch_raw(
    model: &'static GalaxyModel,
    action: Option<TouchAction>,
) -> Result<u8, GalaxyRefusal> {
    const WHAT: &str = "touch and hold action";
    match action {
        Some(action) => model
            .touch
            .raw(action)
            .ok_or(GalaxyRefusal::NoSuchValue { what: WHAT }),
        None => model
            .touch
            .0
            .first()
            .map(|(raw, _)| *raw)
            .ok_or(GalaxyRefusal::NoSuchValue { what: WHAT }),
    }
}

/// The request a setting makes, as the session builds it (`session/galaxy/write.rs`
/// `request_for`), except that a side of a touch and hold left `None` takes the model's first
/// option instead of the device's last report.
fn request_of(
    model: &'static GalaxyModel,
    setting: GalaxySetting,
) -> Result<Request, GalaxyRefusal> {
    Ok(match setting {
        GalaxySetting::NoiseControl(mode) => Request::SetNoiseControl(mode),
        GalaxySetting::AmbientLevel(level) => Request::SetAmbientLevel(level),
        GalaxySetting::AncLevel(level) => Request::SetAncLevel(level),
        GalaxySetting::NoiseCycle(cycle) => Request::SetNoiseCycle(cycle),
        GalaxySetting::DetectConversations(on) => Request::SetDetectConversations(on),
        GalaxySetting::ConversationTimeout(timeout) => Request::SetConversationTimeout(timeout),
        GalaxySetting::Eq(eq) => Request::SetEq(eq),
        GalaxySetting::StereoBalance(balance) => Request::SetStereoBalance(balance),
        GalaxySetting::TouchLock(on) => Request::SetTouchLock(on),
        GalaxySetting::TouchAndHold { left, right } => Request::SetTouch(TouchAndHold {
            left: touch_raw(model, left)?,
            right: touch_raw(model, right)?,
        }),
        GalaxySetting::Sidetone(on) => Request::SetSidetone(on),
        GalaxySetting::OneEarbud(on) => Request::SetOneEarbud(on),
        GalaxySetting::OutsideDoubleTap(on) => Request::SetOutsideDoubleTap(on),
        GalaxySetting::AmbientCustom(custom) => Request::SetAmbientCustom(custom),
        GalaxySetting::LowLatency(on) => Request::SetLowLatency(on),
        GalaxySetting::Switch(switch, on) => {
            Request::SetBeside(Change::Switch(switch, on), Beside::all_known())
        }
        GalaxySetting::Curve(curve) => Request::SetCurve(curve),
        GalaxySetting::Find(action) => Request::Find(action == FindAction::Start),
    }
    // What the earbuds reported beside it is the session's to ask: here everything counts as reported.
    .beside(model, Beside::all_known()))
}

/// The protocol's refusal as the module's.
fn refusal(error: &MessageError, model: &'static str) -> GalaxyRefusal {
    match error {
        MessageError::NotOnModel { what } => GalaxyRefusal::NotOnModel {
            model,
            feature: what,
        },
        MessageError::Disabled { what: "equalizer" } => GalaxyRefusal::EqualizerOff,
        MessageError::OutOfRange { what, .. } | MessageError::Unknown { what, .. } => {
            GalaxyRefusal::NoSuchValue { what }
        }
        MessageError::Unproven { reason, .. } => GalaxyRefusal::Unproven { reason },
        // Not ported, turned off, or an id the wire guard does not list: nothing is sent. The
        // decoding errors cannot come from a request built here; they are refused the same way.
        MessageError::NotPorted { .. }
        | MessageError::Disabled { .. }
        | MessageError::NotSent { .. }
        | MessageError::NotRead { .. }
        | MessageError::TooShort { .. }
        | MessageError::NotAscii
        | MessageError::Frame(_) => GalaxyRefusal::NotSupportedYet { model },
    }
}

fn check(model: &'static GalaxyModel, setting: GalaxySetting) -> Result<(), GalaxyRefusal> {
    let request = request_of(model, setting)?;
    request
        .frame(model)
        .map(drop)
        .map_err(|error| refusal(&error, model.name))
}

/// Whether `setting` can be changed on the device, by the protocol's gate for its model; the
/// refusal says why not. Only the model and the value are asked: whether the reading is current,
/// or a write waits, is the session's (rule A5).
///
/// A side of a touch and hold left `None` is checked as the model's first listed option.
///
/// # Errors
/// [`GalaxyRefusal`], one per way a setting is refused.
pub fn galaxy_can_set(s: &DeviceSnapshot, setting: &GalaxySetting) -> Result<(), GalaxyRefusal> {
    let model = model_of(s).ok_or(GalaxyRefusal::UnknownModel)?;
    check(model, *setting)
}

/// Whether the device's model can have this kind of setting changed at all, asked with a value in
/// range on every model that has it.
///
/// # Errors
/// [`GalaxyRefusal`], as for [`galaxy_can_set`].
pub fn galaxy_can_set_feature(
    s: &DeviceSnapshot,
    feature: GalaxyFeature,
) -> Result<(), GalaxyRefusal> {
    galaxy_can_set(s, &feature.probe())
}

impl DeviceSnapshot {
    /// Whether this is a Galaxy model whose equalizer can be changed though nobody is known to have tried it on one
    /// (`dc-protocol`, `send_gate::not_tried`). The device page names it with the other settings of that kind
    /// ([`DeviceSnapshot::settings_not_tried`]).
    #[must_use]
    pub fn galaxy_equalizer_not_tried(&self) -> bool {
        model_of(self).is_some_and(|model| not_tried(model.id).contains(&"equalizer"))
    }
}

/// Whether the custom ambient sound of the device's model has a tone. On the Buds3 Pro and Buds4 Pro Samsung's own app has a
/// conversation boost in its place ([`GalaxySwitch::ConversationBoost`]).
#[must_use]
pub fn galaxy_ambient_tone(s: &DeviceSnapshot) -> bool {
    model_of(s).is_none_or(|model| ambient_has_tone(model.id))
}

/// Whether the touch control of the device's model is a pinch of the stem and not a tap.
#[must_use]
pub fn galaxy_pinches(s: &DeviceSnapshot) -> bool {
    model_of(s).is_some_and(|model| model.caps.advanced_touch_is_pinch)
}

/// What to tell and ask the person before `setting` is sent: siren detection turned off, a safety feature (rule A4). `None` for
/// every other change, and where the model does not take this one.
#[must_use]
pub fn galaxy_asks_first(s: &DeviceSnapshot, setting: &GalaxySetting) -> Option<&'static str> {
    (*setting == GalaxySetting::Switch(GalaxySwitch::Siren, false)
        && galaxy_can_set(s, setting).is_ok())
    .then_some(
        "The earbuds will no longer switch to ambient sound when they hear a siren, so you may not hear one.",
    )
}

/// The noise control modes the device's model takes, in the order Off, Noise Cancelling, Ambient
/// Sound, Adaptive: each one the protocol would send. Empty for a model that is not known. Adaptive
/// is listed where the protocol takes it; a front end that has no control for it does not offer it.
#[must_use]
pub fn galaxy_noise_modes(s: &DeviceSnapshot) -> Vec<NoiseControl> {
    let Some(model) = model_of(s) else {
        return Vec::new();
    };
    MODES
        .into_iter()
        .filter(|mode| check(model, GalaxySetting::NoiseControl(*mode)).is_ok())
        .collect()
}

/// Whether the device's model reports charging (`charging_state` of its capability table, from
/// BudsLink's config). `false` for a model that is not known.
#[must_use]
pub fn galaxy_reports_charging(s: &DeviceSnapshot) -> bool {
    model_of(s).is_some_and(|model| model.caps.charging_state)
}
