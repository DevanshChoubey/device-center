//! The confirmation token for sensitive actions (rule A4).

use dc_core::DeviceId;

use crate::DeviceSnapshot;

/// Proof that the user was shown a confirmation naming one device, its model and the effect of
/// the action, and agreed.
///
/// A front end makes one with [`Confirmation::shown`] only after the user confirms in the
/// dialog (or at the command line); it cannot be built any other way, cloned or reused. A sensitive
/// call such as [`DeviceManager::forget`](crate::DeviceManager::forget) takes it by value, so one
/// confirmation covers one call, and it refuses a token that names another device.
#[derive(Debug, PartialEq, Eq)]
pub struct Confirmation {
    device: DeviceId,
    model: Option<&'static str>,
    effect: &'static str,
}

impl Confirmation {
    /// Records that the user confirmed `effect` (the sentence the dialog showed, such as
    /// "Unpaired from this computer only") for `device`. Call it when the user confirms, not
    /// before the dialog is shown.
    #[must_use]
    pub fn shown(device: &DeviceSnapshot, effect: &'static str) -> Self {
        Self {
            device: device.id,
            model: device.model,
            effect,
        }
    }

    /// Uses the token up and returns the device it names.
    pub(crate) fn consume(self) -> DeviceId {
        self.device
    }

    /// The device the user confirmed the action for.
    #[must_use]
    pub fn device(&self) -> DeviceId {
        self.device
    }

    /// The model the dialog named, if the device's model is recognised.
    #[must_use]
    pub fn model(&self) -> Option<&'static str> {
        self.model
    }

    /// The effect the dialog named.
    #[must_use]
    pub fn effect(&self) -> &'static str {
        self.effect
    }
}
