//! What to do when the system does not let this user open a device.

use dc_protocol::input::{Model, find, sends_keys_too};

use super::{InputSnapshot, InputState};
use crate::{ApiError, Repaint, Ticket};

/// What to do when the system does not let this user open a device.
#[cfg(windows)]
pub const NO_ACCESS: &str = "Windows does not let Device Center ask this device for its battery. \
                             Unplug it or its receiver and plug it in again. If that does not \
                             help, close the maker's own program: it may keep the device for itself";
/// What to do when the system does not let this user open a device.
#[cfg(target_os = "macos")]
pub const NO_ACCESS: &str = "macOS needs the Input Monitoring permission before an app may open this device, even \
                             only to read its battery. The permission would also let an app read what you type. \
                             Device Center never does that, and it does not ask for the permission by itself. \
                             If you want to allow it, open System Settings, Privacy & Security, Input Monitoring, \
                             add Device Center (for dcx: your terminal app), then quit it and open it again";

/// What to do when the system does not let this user open a device.
#[cfg(not(any(windows, target_os = "macos")))]
pub const NO_ACCESS: &str = "Linux does not let Device Center ask this device for its battery. \
                             Unplug it or its receiver and plug it in again. If that does not \
                             help, install the rule file that comes with Device Center, \
                             60-device-center-input.rules. The Flatpak version cannot do this";

/// [`NO_ACCESS`] in a few words, after "battery level".
pub const NO_ACCESS_SHORT: &str = if cfg!(target_os = "macos") {
    "needs permission"
} else {
    "could not be read"
};

/// Makes macOS ask the person for the "Input Monitoring" permission. Answered with whether it is there, once they
/// answered; if they refused it before, macOS asks nothing and the answer is no. macOS may want the program to be
/// opened again before the permission counts.
///
/// Call it only for a click of the person on something that says what the permission allows ([`NO_ACCESS`]). Nothing
/// else in this crate makes macOS ask.
///
/// The answer is [`ApiError::NotSupported`] on every other system.
#[must_use]
pub fn ask_for_access(repaint: Repaint) -> Ticket<bool> {
    let (ticket, done) = Ticket::pending(repaint);
    // Dropping `done` answers too, when the thread cannot start.
    let started = std::thread::Builder::new()
        .name("input-permission".to_owned())
        .spawn(move || {
            done.complete(dc_transport::input::ask_for_access().map_err(|_| {
                ApiError::NotSupported {
                    reason: "only macOS has a permission for mice and keyboards",
                }
            }));
        });
    if let Err(error) = started {
        tracing::warn!(%error, "the permission could not be asked for");
    }
    ticket
}

/// What to say when the system does not let this user open a keyboard that may speak VIA. No rule comes with
/// Device Center for these: "VIA" in `docs/input-id-audit.md`.
pub const VIA_NO_ACCESS: &str = "This keyboard may speak VIA, and Linux does not let Device Center \
                                 ask it. Device Center does not change that by itself: every \
                                 program you run could then change the keys of the keyboard. Its \
                                 documentation says how to allow it";

/// Why a mouse whose settings come with its keys is not asked.
#[cfg(not(target_os = "linux"))]
pub const SENDS_KEYS_TOO: &str = "Device Center does not open this mouse on macOS. There its settings and battery \
                                  come together with the keys that its buttons press, and what is typed is never \
                                  read";
/// Why a mouse whose settings come with its keys is not asked: the program that does it is not there, or not allowed to run.
#[cfg(target_os = "linux")]
pub const SENDS_KEYS_TOO: &str = "Device Center needs its helper program to ask this mouse, and the program is not \
                                  installed or was not allowed to start. The .deb package of Device Center \
                                  installs it, and so do the packages made from that; the Flatpak, the plain \
                                  archive and a build of your own do not. It is needed because the settings of \
                                  this mouse come together with the keys that its buttons press. Such keys can reach \
                                  the helper while it asks the mouse or changes it: it overwrites them, and they never \
                                  reach Device Center";

/// What is said beside the settings of a mouse that is asked through the helper program.
pub const THROUGH_HELPER: &str = "The settings of this mouse come together with the keys that its buttons press, so a \
                                  small helper program asks it. Such keys can reach the helper while it asks the mouse \
                                  or changes it: it overwrites them, and they never reach Device Center.";

/// What to say of a `model` that this user's system does not let us open, or that is left alone.
pub(crate) fn why_no_access(model: &Model) -> &'static str {
    if cfg!(not(windows)) && sends_keys_too(model) {
        SENDS_KEYS_TOO
    } else {
        NO_ACCESS
    }
}

impl InputSnapshot {
    /// Whether its settings come with its keys ([`sends_keys_too`]).
    pub(super) fn is_shared(&self) -> bool {
        let (vendor, product) = self.ids;
        find(vendor, product).is_some_and(sends_keys_too)
    }

    /// [`THROUGH_HELPER`], for a mouse that was asked that way.
    #[must_use]
    pub fn through_helper(&self) -> Option<&'static str> {
        let shared = cfg!(target_os = "linux") && self.is_shared();
        let asked = matches!(self.state, InputState::On | InputState::Off);
        (shared && asked).then_some(THROUGH_HELPER)
    }

    /// Why it is left alone, when that is not for the person to change; `None` for any other.
    #[must_use]
    pub fn left_alone(&self) -> Option<&'static str> {
        let why = self.why_no_access();
        (self.state == InputState::NoAccess && why == SENDS_KEYS_TOO).then_some(why)
    }

    /// [`why_no_access`] for this device.
    pub(super) fn why_no_access(&self) -> &'static str {
        let (vendor, product) = self.ids;
        find(vendor, product).map_or(NO_ACCESS, why_no_access)
    }
}

/// Said of a battery the system reads.
pub const SYSTEM_BATTERY: &str = "the system's own list has this battery";

/// [`NO_ACCESS`], for the settings of a device.
#[cfg(windows)]
pub const NO_ACCESS_SETTINGS: &str = "Windows does not let Device Center open this device. Unplug it \
                                      or its receiver and plug it in again. If that does not help, \
                                      close the maker's own program: it may keep the device for \
                                      itself";
/// [`NO_ACCESS`], for the settings of a device.
#[cfg(target_os = "macos")]
pub const NO_ACCESS_SETTINGS: &str = NO_ACCESS;
/// [`NO_ACCESS`], for the settings of a device.
#[cfg(not(any(windows, target_os = "macos")))]
pub const NO_ACCESS_SETTINGS: &str = "Linux does not let Device Center open this device. Unplug it \
                                      or its receiver and plug it in again. If that does not help, \
                                      install the rule file that comes with Device Center, \
                                      60-device-center-input.rules. The Flatpak version cannot do \
                                      this";
