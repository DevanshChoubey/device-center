//! The notices behind the bell: which are shown, and whether their popover is open
//! ([`crate::view::notices`] holds the rules).

use super::AppCore;
use crate::view::notices::{Alert, Attention, Cleared, Key, attention};
use crate::view::time::Now;

/// What the bell keeps for this run of the app.
#[derive(Debug, Default)]
pub(super) struct Bell {
    cleared: Cleared,
    open: bool,
}

impl AppCore {
    fn attention(&self) -> Attention {
        let (at, tz) = self.now();
        let now = Now { at, tz };
        attention(&self.devices, &now)
            .with_headsets(self.headsets.list(), |id| self.headsets.ask(id), &now)
            .with_inputs(self.input_devices.each(), &now)
            .with_macros(self.input_devices.each(), self.input_devices.missed_macro())
    }

    /// The notices that are not cleared, in the order they are listed in.
    #[must_use]
    pub fn notices(&self) -> Vec<Alert> {
        self.bell.cleared.rows(&self.attention())
    }

    /// Whether the popover with the notices is open. Never over a dialog.
    #[must_use]
    pub fn notices_open(&self) -> bool {
        self.bell.open && !self.dialog_open()
    }

    /// Opens or closes the popover with the notices.
    pub(crate) fn show_notices(&mut self, open: bool) {
        self.bell.open = open;
    }

    /// Hides the notice of `key`. Nothing is asked of the device, and no page changes.
    pub(crate) fn clear_notice(&mut self, key: &Key) {
        let now = self.attention();
        self.bell.cleared.clear(&now, key);
    }

    /// Hides every notice there is now.
    pub(crate) fn clear_notices(&mut self) {
        let now = self.attention();
        self.bell.cleared.clear_all(&now);
    }

    /// Keeps up with the devices, also while no window is open, so that a condition that ended and began
    /// again is told of again.
    pub(super) fn follow_notices(&mut self) {
        if self.bell.cleared.is_empty() {
            return;
        }
        let now = self.attention();
        self.bell
            .cleared
            .follow(&now, |id| self.input_devices.stand_in(id));
    }
}
