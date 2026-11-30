//! The Add a device flow's state: scan, pick, confirm, pair. Signatures only; Task 12 owns this
//! file and fills the bodies.
//!
//! [`AddFlow`] never keeps a [`DeviceManager`] (it is not `Clone`): each call that needs one is
//! given `Option<&DeviceManager>`, and with `None` (boot not finished) the flow waits and calls
//! nothing.

use std::fmt;
use std::time::Duration;

use dc_api::DeviceManager;
use dc_core::{DeviceId, Timestamp};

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
pub struct AddFlow {
    /// Whether the page is open (between `enter` and `leave`).
    active: bool,
    /// When a timed state of the flow next needs a frame (a timeout, a delay). Task 12 sets it
    /// from its rules; it is read on the app clock, never a wall clock of its own.
    wake_at: Option<Timestamp>,
}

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
        self.active = true;
    }

    /// The page was left: stop scanning and cancel anything unconfirmed.
    pub fn leave(&mut self) {
        self.active = false;
        self.wake_at = None;
    }

    /// Whether the page is open: `enter` was called and `leave` was not, since.
    #[must_use]
    pub fn is_active(&self) -> bool {
        self.active
    }

    /// Takes in what happened since the last frame, on the app clock (`now`). Never blocks.
    /// Answers when the flow next needs a frame with no event to wake it (a timed state is live),
    /// or `None` if nothing is timed. The app folds it into its repaint schedule.
    pub fn poll(&mut self, now: Timestamp) -> Option<Duration> {
        let at = self.wake_at?;
        let ms = at.as_millis().saturating_sub(now.as_millis()).max(0);
        Some(Duration::from_millis(u64::try_from(ms).unwrap_or(0)))
    }

    /// Arms a timed state that needs a frame at `at`. For tests; Task 12 sets `wake_at` itself.
    #[cfg(test)]
    pub(crate) fn arm_for_test(&mut self, at: Timestamp) {
        self.wake_at = Some(at);
    }

    /// Applies an intent of the page. A page to go to, if the intent asks for one.
    pub fn apply(&mut self, i: AddIntent, m: Option<&DeviceManager>) -> Option<Route> {
        let _ = (i, m);
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn poll_answers_the_time_to_the_next_timed_state() {
        let mut flow = AddFlow::default();
        let now = Timestamp::from_millis(1_000_000);
        assert_eq!(flow.poll(now), None, "nothing is timed yet");
        flow.arm_for_test(Timestamp::from_millis(1_015_000));
        assert_eq!(flow.poll(now), Some(Duration::from_secs(15)));
        let later = Timestamp::from_millis(1_010_000);
        assert_eq!(flow.poll(later), Some(Duration::from_secs(5)));
        // Due or overdue: ask for a frame at once.
        let due = Timestamp::from_millis(1_020_000);
        assert_eq!(flow.poll(due), Some(Duration::ZERO));
    }

    #[test]
    fn leaving_ends_the_timed_state() {
        let mut flow = AddFlow::default();
        flow.enter(None);
        flow.arm_for_test(Timestamp::from_millis(5_000));
        flow.leave();
        assert!(!flow.is_active());
        assert_eq!(flow.poll(Timestamp::from_millis(0)), None);
    }
}
