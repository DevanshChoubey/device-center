//! Whether a Google Fast Pair device takes a setting, for a front end to ask before it draws a
//! control (rule C5).
//!
//! No model table exists here: the device itself lists the noise control modes it offers and the ones
//! it accepts at this moment. The session refuses a change with the same errors (`session::gfps`).

use dc_core::Reading;
use dc_protocol::gfps::recognise::MODEL_LABEL;

use crate::{AncState, ApiError, DeviceSnapshot, GfpsSetting};

/// The feature in [`ApiError::StateUnknown`] (it sits inside a sentence).
pub(crate) const NOISE_CONTROL: &str = "noise control";

/// Why a mode the device offers cannot be set at this moment.
pub(crate) const NOT_NOW: &str =
    "the device does not allow this change right now; it may have to be worn";

/// What `target` is called when the device does not list it.
pub(crate) fn feature_of(target: AncState) -> &'static str {
    match target {
        AncState::Off => "noise control off",
        AncState::Transparency => "transparency mode",
        AncState::Adaptive => "adaptive noise control",
        AncState::NoiseCancelling => "noise cancelling",
        AncState::Unknown(_) => "this noise control state",
    }
}

/// Whether the device's last noise control report lists `setting` as one it accepts now; the error is
/// the one the session refuses with. Whether the report is current, or a write waits, is the session's
/// (rule A5).
///
/// # Errors
/// [`ApiError::StateUnknown`] when the device reported no noise control, [`ApiError::InvalidValue`]
/// for a mode with no name, [`ApiError::FeatureNotOnModel`] for a mode the device does not offer, and
/// [`ApiError::Refused`] for one it offers and does not accept at this moment.
pub fn gfps_can_set(s: &DeviceSnapshot, setting: GfpsSetting) -> Result<(), ApiError> {
    let GfpsSetting::NoiseControl(target) = setting;
    let lists = s
        .gfps
        .as_ref()
        .map(|g| (&g.noise_modes, &g.noise_modes_now));
    let Some((Reading::Value { value: offered, .. }, Reading::Value { value: now, .. })) = lists
    else {
        return Err(ApiError::StateUnknown {
            feature: NOISE_CONTROL,
        });
    };
    if matches!(target, AncState::Unknown(_)) {
        Err(ApiError::InvalidValue {
            what: "noise control state",
        })
    } else if !offered.contains(&target) {
        Err(ApiError::FeatureNotOnModel {
            feature: feature_of(target),
            model: MODEL_LABEL,
        })
    } else if !now.contains(&target) {
        Err(ApiError::Refused { reason: NOT_NOW })
    } else {
        Ok(())
    }
}
