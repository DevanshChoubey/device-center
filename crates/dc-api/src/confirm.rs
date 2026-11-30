//! The confirmation token for sensitive actions (rule A4).

use dc_core::DeviceId;

use crate::DeviceSnapshot;

/// The effect a Forget dialog names, and the only one [`DeviceManager::forget`](crate::DeviceManager::forget)
/// accepts a [`Confirmation`] for.
// derived-doc: design/mock/index.html:830 (the Forget dialog's Effect fact), commit 2428585.
pub const FORGET_EFFECT: &str = "Unpaired from this computer only";

/// Proof that the user was shown a confirmation naming one device, its model and the effect of
/// the action, and agreed.
///
/// A front end makes one with [`Confirmation::shown`] from the device's current snapshot at the
/// moment it shows the dialog (or the command line shows its prompt), keeps it with the open
/// dialog and passes it only if the user confirms; it cannot be built any other way, cloned or
/// reused. A sensitive call such as [`DeviceManager::forget`](crate::DeviceManager::forget)
/// takes it by value, so one confirmation covers one call, and it refuses a token that names
/// another device or another effect.
#[derive(Debug, PartialEq, Eq)]
pub struct Confirmation {
    device: DeviceId,
    model: Option<&'static str>,
    effect: &'static str,
}

impl Confirmation {
    /// Records that a dialog naming `device`, its model and `effect` (the sentence it showed,
    /// such as [`FORGET_EFFECT`]) is being shown. Make it when the dialog opens, from the
    /// snapshot it names, and never ahead of time or to reuse.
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
