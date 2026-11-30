//! The Add a device flow's state: scan, pick, confirm, pair. Signatures only; Task 12 owns this
//! file and fills the bodies.
//!
//! [`AddFlow`] never keeps a [`DeviceManager`] (it is not `Clone`): each call that needs one is
//! given `Option<&DeviceManager>`, and with `None` (boot not finished) the flow waits and calls
//! nothing.

use std::fmt;

use dc_api::DeviceManager;
use dc_core::DeviceId;

use crate::route::Route;

/// What the Add a device page asks of the flow. App-local, so Task 3 needs no pairing type; Task
/// 12 maps [`AddAnswer`] to `dc_api::Answer`.
#[derive(Clone, PartialEq, Eq)]
pub enum AddIntent {
    /// The user picked this scanned device.
    Pick(DeviceId),
    /// The user confirmed pairing the picked device.
    ConfirmPair,
    /// The user backed out of the confirmation.
    CancelConfirm,
    /// The user cancelled a pairing in progress.
    CancelPairing,
    /// Back to the list of scanned devices.
    BackToList,
    /// Try the failed pairing again.
    TryAgain,
    /// Pair another device after a success.
    AddAnother,
    /// Show every scanned device, not only audio ones.
    ShowAll,
    /// Show only audio devices again.
    AudioOnly,
    /// Open the page of this paired device.
    Open(DeviceId),
    /// The user's answer to a numeric comparison.
    Answer(AddAnswer),
    /// The user typed this code.
    Code(String),
}

impl fmt::Debug for AddIntent {
    /// A typed code is never printed (rule D7).
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Pick(id) => f.debug_tuple("Pick").field(id).finish(),
            Self::ConfirmPair => f.write_str("ConfirmPair"),
            Self::CancelConfirm => f.write_str("CancelConfirm"),
            Self::CancelPairing => f.write_str("CancelPairing"),
            Self::BackToList => f.write_str("BackToList"),
            Self::TryAgain => f.write_str("TryAgain"),
            Self::AddAnother => f.write_str("AddAnother"),
            Self::ShowAll => f.write_str("ShowAll"),
            Self::AudioOnly => f.write_str("AudioOnly"),
            Self::Open(id) => f.debug_tuple("Open").field(id).finish(),
            Self::Answer(a) => f.debug_tuple("Answer").field(a).finish(),
            Self::Code(_) => f.write_str("Code(***)"),
        }
    }
}

/// The user's answer to a numeric comparison.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddAnswer {
    /// The numbers match.
    Yes,
    /// The numbers do not match.
    No,
}

/// The Add a device flow. A stub until Task 12.
#[derive(Debug, Default)]
pub struct AddFlow {}

#[allow(
    clippy::unused_self,
    clippy::needless_pass_by_ref_mut,
    reason = "signatures fixed by Task 3; Task 12 gives the bodies a use for them"
)]
impl AddFlow {
    /// The page was opened: start scanning if a manager is there. With `None` the flow waits for
    /// the manager (the app calls this again when boot finishes).
    pub fn enter(&mut self, m: Option<&DeviceManager>) {
        let _ = m;
    }

    /// The page was left: stop scanning and cancel anything unconfirmed.
    pub fn leave(&mut self) {}

    /// Takes in what happened since the last frame. Never blocks.
    pub fn poll(&mut self) {}

    /// Applies an intent of the page. A page to go to, if the intent asks for one.
    pub fn apply(&mut self, i: AddIntent, m: Option<&DeviceManager>) -> Option<Route> {
        let _ = (i, m);
        None
    }
}
