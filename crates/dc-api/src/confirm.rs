//! The confirmation token for sensitive actions (rule A4).

use dc_core::DeviceId;

use crate::{DeviceSnapshot, NearbyRow};
use std::fmt;

/// The effect a Forget dialog names, and the only one [`DeviceManager::forget`](crate::DeviceManager::forget)
/// accepts a [`Confirmation`] for.
// derived-doc: design/mock/index.html:830 (the Forget dialog's Effect fact), commit 2428585.
pub const FORGET_EFFECT: &str = "Unpaired from this computer only";

/// The effect a find-my-earbuds confirmation names, and the only one
/// [`DeviceManager::find_earbuds`](crate::DeviceManager::find_earbuds) accepts a [`Confirmation`]
/// for. The OPPO-family dialog shows it (design/mock/index.html `oxFindDialog`, G142); the Galaxy
/// dialog says the same in the words of its mock (G129: "The buds will play a loud sound until you
/// stop it. Take them out of your ears first.").
pub const FIND_EFFECT: &str =
    "Both earbuds play a loud tone until you stop it. Take them out of your ears first.";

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

/// The effect a pairing dialog names, and the only one [`DeviceManager::pair`](crate::DeviceManager::pair)
/// accepts a [`PairConfirmation`] for.
// derived-doc: design/mock/index.html:1200 (the pairing confirmation's Effect fact), commit ad7aa27.
pub const PAIR_EFFECT: &str =
    "Pairs it with this computer, marks it trusted and connects it. You can unpair it later.";

/// Proof that the user was shown a confirmation naming one nearby device, its likely model and
/// the effect of pairing it, and agreed (rule A4). Made by [`PairConfirmation::shown`] from a row
/// of a live scan when the dialog opens, and used up by [`DeviceManager::pair`](crate::DeviceManager::pair).
#[derive(PartialEq, Eq)]
pub struct PairConfirmation {
    device: DeviceId,
    model: Option<&'static str>,
    effect: &'static str,
}

impl PairConfirmation {
    /// Records that a dialog naming the device of `row`, its likely model and `effect` (the
    /// sentence it showed, such as [`PAIR_EFFECT`]) is being shown.
    #[must_use]
    pub fn shown(row: &NearbyRow, effect: &'static str) -> Self {
        Self {
            device: row.id,
            model: row.hint.map(|h| h.model),
            effect,
        }
    }

    /// Uses the token up and returns the device it names (the effect is read before).
    pub(crate) fn consume(self) -> DeviceId {
        self.device
    }

    /// The device the user confirmed pairing for.
    #[must_use]
    pub fn device(&self) -> DeviceId {
        self.device
    }

    /// The likely model the dialog named, if the name pointed at one.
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

impl fmt::Debug for PairConfirmation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Rule D7: the keyed short id; the model text is left out, as a hint can equal the name.
        f.debug_struct("PairConfirmation")
            .field("device", &self.device.short())
            .field("modelled", &self.model.is_some())
            .field("effect", &self.effect)
            .finish()
    }
}
