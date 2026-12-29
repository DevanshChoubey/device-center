//! Only the individual control on the device page or in dcx may request a button change.
//! A snapshot identifies the exact table the user saw, including the parts we cannot edit.

use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use dc_core::{DeviceId, Freshness, ReadError, Reading, Timestamp, WriteState};
use dc_protocol::headsets::guard::game_buds::Buttons;
use dc_protocol::headsets::models::{Extra, Family, Model};
use dc_transport::hid::Dongle;

use super::{HeadsetSetting, HeadsetSnapshot, HeadsetState, NO_EXTRA, only_shown};
use crate::ApiError;
use crate::input_devices::whole;

/// Shown alongside individual button changes in both front ends.
pub const GAME_BUDS_BUTTON_NOTE: &str = "Each change applies to both 2.4 GHz and Bluetooth. Call controls, holds and triple presses stay the same. Device Center has not tested button changes on this model.";

pub(super) const CONNECT: &str = "Connect both earbuds and check again in about a minute.";
pub(super) const REFRESH: &str = "Check again in about a minute to read the buttons.";
const UNKNOWN: &str = "This button’s current action cannot be restored here.";
pub(super) const NO_LOCK: &str =
    "Device Center needs its shared data folder to change GameBuds buttons.";

pub(super) type Shown = Arc<Buttons>;

impl HeadsetSnapshot {
    /// Why this button cannot be changed now, if anything. An action we cannot restore stays locked.
    #[must_use]
    pub fn button_lock(&self, what: Extra) -> Option<&'static str> {
        self.shown_buttons(what).err()
    }

    /// Whether a requested action can safely be selected from this snapshot.
    #[must_use]
    pub fn button_takes(&self, what: Extra, value: u8) -> bool {
        self.shown_buttons(what)
            .is_ok_and(|table| table.value(what) == Some(value) || table.takes(what, value))
    }

    pub(super) fn shown_buttons(&self, what: Extra) -> Result<&Shown, &'static str> {
        if !what.game_buds_button() {
            return Err(NO_EXTRA);
        }
        let row = self
            .extras
            .iter()
            .find(|e| e.offer.what == what)
            .ok_or(NO_EXTRA)?;
        if self.state != HeadsetState::On {
            return Err(CONNECT);
        }
        if self.waits() {
            return Err("Wait for the headset to confirm the current change.");
        }
        if let Some(reason) = row.only_shown {
            return Err(reason);
        }
        let shown = row.buttons.as_ref().ok_or(REFRESH)?;
        if let Reading::Value {
            value: WriteState::Confirmed(value),
            freshness: Freshness::Snapshot { .. },
        } = row.reading
            && shown.value(what) == Some(value)
            && row.offer.takes(value)
        {
            return Ok(shown);
        }
        Err(REFRESH)
    }

    pub(super) fn read_buttons(&mut self, dongle: &Dongle, report: Option<&[u8]>, now: Timestamp) {
        let buttons = report
            .filter(|_| supports_buttons(dongle))
            .and_then(|r| Buttons::read(dongle.model, r));
        self.show_buttons(dongle.model, buttons, now);
    }

    pub(super) fn show_buttons(&mut self, model: &Model, buttons: Option<Buttons>, now: Timestamp) {
        let table = buttons.map(Arc::new);
        for row in self
            .extras
            .iter_mut()
            .filter(|e| e.offer.what.game_buds_button())
        {
            let what = row.offer.what;
            row.buttons.clone_from(&table);
            if let Some(value) = table.as_ref().and_then(|b| b.value(what)) {
                row.only_shown = only_shown(model, what);
                row.reading = Reading::Value {
                    value: WriteState::Confirmed(value),
                    freshness: Freshness::Snapshot { read_at: now },
                };
            } else {
                row.only_shown = Some(if table.is_some() { UNKNOWN } else { CONNECT });
                row.reading = Reading::Error(ReadError::NotReported);
            }
        }
    }

    pub(super) fn lock_buttons(&mut self, reason: &'static str) {
        for row in self
            .extras
            .iter_mut()
            .filter(|e| e.offer.what.game_buds_button())
        {
            row.only_shown = Some(reason);
            row.buttons = None;
        }
    }

    pub(super) fn check_buttons(
        &self,
        setting: HeadsetSetting,
        shown: Option<&Shown>,
    ) -> Result<(), ApiError> {
        if let HeadsetSetting::Extra(what, _) = setting
            && what.game_buds_button()
        {
            let current = self
                .shown_buttons(what)
                .map_err(|reason| ApiError::Refused { reason })?;
            // A new read, a reconnect or even a completed no-op invalidates a queued second edit.
            if !shown.is_some_and(|table| Arc::ptr_eq(table, current)) {
                return Err(ApiError::Refused { reason: REFRESH });
            }
        }
        Ok(())
    }
}

// GG 123 uses a 64-byte output report on the listed GameBuds interface.
fn supports_buttons(dongle: &Dongle) -> bool {
    dongle.model.family == Family::GameBuds
        && dongle.model.products.contains(&dongle.product)
        && dongle.model.interface == Some(dongle.interface)
        && dongle.report_len == 64
}

/// Serialize reads and writes that could supply each other with unnumbered B0 replies.
pub(super) enum Access {
    Shared(PathBuf),
    ReadOnly,
    #[cfg(any(test, feature = "testing"))]
    Recorded,
}

impl Access {
    pub(super) fn new(dir: Option<&Path>) -> Self {
        dir.map_or(Self::ReadOnly, |p| Self::Shared(p.join("gamebuds")))
    }

    pub(super) fn lock(
        &self,
        dongle: &Dongle,
        id: DeviceId,
        button: bool,
    ) -> Result<Option<File>, ApiError> {
        if button && !supports_buttons(dongle) {
            return Err(ApiError::Refused { reason: NO_EXTRA });
        }
        if dongle.model.family != Family::GameBuds {
            return Ok(None);
        }
        match self {
            Self::Shared(dir) => whole::lock(dir, &format!("{id}.lock"))
                .map_err(|_| ApiError::Refused { reason: NO_LOCK })?
                .map(Some)
                .ok_or(ApiError::ControlChannelBusy),
            Self::ReadOnly if button => Err(ApiError::Refused { reason: NO_LOCK }),
            Self::ReadOnly => Ok(None),
            #[cfg(any(test, feature = "testing"))]
            Self::Recorded => Ok(None),
        }
    }
}
