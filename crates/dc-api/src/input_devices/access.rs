//! What to do when the system does not let this user open a device.

use dc_protocol::input::{
    Model, carries_a_keyboard, find, interface_not_shown, keys_not_known, rule_comes_along,
    sends_keys_too, through_helper,
};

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

/// What to say when the system does not let this user open a keyboard that can tell every program how deep each key is: the magnetic ones of Wooting, MCHOSE, Razer and `SteelSeries`. No rule comes
/// with Device Center for these: "Magnetic keys of Wooting" in `docs/input-id-audit.md`.
pub const TELLS_NO_ACCESS: &str = if cfg!(target_os = "linux") {
    "Linux does not let Device Center open this keyboard. Device Center does not change that by itself: every program you run could then see how deep each \
     key is pressed, and so what you type. The page of the keyboard in the app has a rule that you can read, copy and install yourself"
} else {
    NO_ACCESS_SETTINGS
};

/// What to say when the system does not let this user open a keyboard of which no source shows what else comes with its settings. No rule comes with
/// Device Center for it.
pub const NOT_SHOWN_NO_ACCESS: &str = if cfg!(target_os = "linux") {
    "Linux does not let Device Center open this keyboard. Device Center does not change that by itself: no source shows yet what else comes over the \
     connection for its settings. The page of the keyboard in the app has a rule that you can read, copy and install yourself, or says why there is none"
} else {
    NO_ACCESS_SETTINGS
};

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

/// [`SENDS_KEYS_TOO`], of a mouse of which it is not known whether its settings come with its keys. Only said on Linux.
pub const MAY_SEND_KEYS_TOO: &str = "Device Center needs its helper program to ask this mouse, and the program is not \
                                      installed or was not allowed to start. The .deb package of Device Center \
                                      installs it, and so do the packages made from that; the Flatpak, the plain \
                                      archive and a build of your own do not. It is needed because no source shows \
                                      whether the keys that the buttons of this mouse press come together with its \
                                      settings. Should they, they never reach Device Center";

/// [`THROUGH_HELPER`], of a mouse of which it is not known whether its settings come with its keys.
pub const THROUGH_HELPER_IN_CASE: &str = "No source shows whether the keys that the buttons of this mouse press come \
                                           together with its settings, so a small helper program asks it. Should they, \
                                           they never reach Device Center.";

/// [`MAY_SEND_KEYS_TOO`], of a receiver that can carry a keyboard beside the mouse.
pub const MAY_CARRY_A_KEYBOARD: &str = "Device Center needs its helper program to ask this receiver, and the program is \
                                         not installed or was not allowed to start. The .deb package of Device Center \
                                         installs it, and so do the packages made from that; the Flatpak, the plain \
                                         archive and a build of your own do not. It is needed because this receiver can \
                                         carry a keyboard beside the mouse, and it is not proven that nothing you type \
                                         comes together with the settings of the mouse. Should it, it never reaches \
                                         Device Center";

/// [`THROUGH_HELPER_IN_CASE`], of a mouse behind such a receiver.
pub const THROUGH_HELPER_BESIDE_A_KEYBOARD: &str = "The receiver of this mouse can carry a keyboard, too, and it is not \
                                                     proven that nothing you type comes together with the settings of \
                                                     the mouse, so a small helper program asks it. Should it, it never \
                                                     reaches Device Center.";

/// Why a mouse is not opened on a system that hands over everything its interface sends, while no source shows what that
/// is ("The interface with the keys" in `docs/input-id-audit.md`).
pub const KEYS_NOT_KNOWN: &str = "Device Center does not open this mouse on this computer yet. No source shows whether \
                                  what its buttons type comes together with its settings, and what is typed is never \
                                  read. A report from \u{201c}Check my device\u{201d} shows what comes there, and can \
                                  change that";

/// What to say of a `model` that this user's system does not let us open, or that is left alone.
pub(crate) fn why_no_access(model: &Model) -> &'static str {
    if dc_protocol::input::corsair::ironclaw::is_wired(model) {
        return if cfg!(windows) {
            NO_ACCESS
        } else {
            KEYS_NOT_KNOWN
        };
    }
    match (sends_keys_too(model), keys_not_known(model)) {
        _ if interface_not_shown(model) => NOT_SHOWN_NO_ACCESS,
        _ if !rule_comes_along(model) => TELLS_NO_ACCESS,
        (false, _) => NO_ACCESS,
        _ if cfg!(windows) => NO_ACCESS,
        (true, false) => SENDS_KEYS_TOO,
        (true, true) if cfg!(target_os = "linux") && carries_a_keyboard(model) => {
            MAY_CARRY_A_KEYBOARD
        }
        (true, true) if cfg!(target_os = "linux") && through_helper(model) => MAY_SEND_KEYS_TOO,
        (true, true) => KEYS_NOT_KNOWN,
    }
}

/// Whether `reason` is one of those for which a device is there and not opened. What they have in common is said in a few
/// words where there is no room for more.
#[must_use]
pub fn says_no_access(reason: &str) -> bool {
    [
        NO_ACCESS,
        SENDS_KEYS_TOO,
        MAY_SEND_KEYS_TOO,
        MAY_CARRY_A_KEYBOARD,
        KEYS_NOT_KNOWN,
    ]
    .contains(&reason)
}

impl InputSnapshot {
    /// Whether its settings come with its keys, as far as is known ([`sends_keys_too`]).
    pub(super) fn is_shared(&self) -> bool {
        let (vendor, product) = self.ids;
        find(vendor, product).is_some_and(sends_keys_too)
    }

    /// [`THROUGH_HELPER`], for a mouse that was asked that way.
    #[must_use]
    pub fn through_helper(&self) -> Option<&'static str> {
        let (vendor, product) = self.ids;
        let model = find(vendor, product).filter(|m| through_helper(m))?;
        let asked = matches!(self.state, InputState::On | InputState::Off);
        let why = if carries_a_keyboard(model) {
            THROUGH_HELPER_BESIDE_A_KEYBOARD
        } else if keys_not_known(model) {
            THROUGH_HELPER_IN_CASE
        } else {
            THROUGH_HELPER
        };
        (cfg!(target_os = "linux") && asked).then_some(why)
    }

    /// Why it is left alone, when that is not for the person to change; `None` for any other.
    #[must_use]
    pub fn left_alone(&self) -> Option<&'static str> {
        let why = self.why_no_access();
        (self.state == InputState::NoAccess && why != NO_ACCESS).then_some(why)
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
