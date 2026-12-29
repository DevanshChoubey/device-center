//! Whether the screen of the computer is dark because the system turned it off. Nothing is changed.
//!
//! - Linux, X11: DPMS, the extension that turns screens off.
//! - Linux, GNOME on Wayland: `PowerSaveMode` of `org.gnome.Mutter.DisplayConfig`.
//! - macOS: `CGDisplayIsAsleep`.
//! - Windows: `GUID_CONSOLE_DISPLAY_STATE`.
//!
//! Other desktops on Wayland do not say it in a way that is known here. The protocol of the smaller ones (`zwlr_output_power_management`) gives it
//! to one program alone, and would take it from the one that turns the screen off.
//!
//! derived-doc: <https://www.x.org/releases/X11R7.7/doc/xextproto/dpms.html>; mutter 51, `org.gnome.Mutter.DisplayConfig.xml` (0 on, 1 standby, 2
//! suspend, 3 off, -1 unknown); <https://wayland.app/protocols/wlr-output-power-management-unstable-v1>. Read 2026-12-29.

use std::sync::Arc;
use std::time::Duration;

use crate::polled::{Look, Polled, poll};

const EVERY: Duration = Duration::from_secs(2);

/// Looks whether the screen is off until the answer is dropped. `changed` is called after each change.
#[must_use]
pub fn watch(changed: Arc<dyn Fn() + Send + Sync>) -> Polled<bool> {
    poll("dc-screen", EVERY, look, changed)
}

#[cfg(target_os = "macos")]
#[expect(clippy::unnecessary_wraps, reason = "other systems do not say it")]
fn look() -> Option<Look<bool>> {
    Some(Box::new(|| Some(dc_desktop_macos::screen::is_off())))
}

#[cfg(windows)]
fn look() -> Option<Look<bool>> {
    let watch = dc_desktop_windows::screen::Watch::start()?;
    Some(Box::new(move || Some(watch.is_off())))
}

#[cfg(not(any(target_os = "linux", windows, target_os = "macos")))]
fn look() -> Option<Look<bool>> {
    None
}

#[cfg(target_os = "linux")]
fn look() -> Option<Look<bool>> {
    if crate::typing::on_x11() {
        x11::look()
    } else {
        gnome::look()
    }
}

#[cfg(target_os = "linux")]
mod x11 {
    use x11rb::protocol::dpms::{ConnectionExt as _, DPMSMode};

    use super::Look;

    pub(super) fn look() -> Option<Look<bool>> {
        let (connection, _) = x11rb::connect(None).ok()?;
        let can = connection.dpms_capable().ok()?.reply().ok()?;
        if !can.capable {
            return None;
        }
        Some(Box::new(move || {
            let info = connection.dpms_info().ok()?.reply().ok()?;
            // Without the switch the level says nothing.
            Some(info.state && info.power_level != DPMSMode::ON)
        }))
    }
}

#[cfg(target_os = "linux")]
mod gnome {
    use std::time::Duration;

    use zbus::Variant;

    use super::Look;
    use crate::bus::{Connection, Which};

    const NAME: &str = "org.gnome.Mutter.DisplayConfig";
    const PATH: &str = "/org/gnome/Mutter/DisplayConfig";

    fn mode(bus: &Connection) -> Option<i32> {
        let get = ("org.freedesktop.DBus.Properties", "Get");
        let answer = bus.call(NAME, PATH, get, &(NAME, "PowerSaveMode")).ok()?;
        let body = answer.body();
        let value: Variant<'_> = body.deserialize().ok()?;
        i32::try_from(value).ok()
    }

    /// Whether the screens are off; `None` when the desktop does not know it.
    pub(super) const fn is_off(mode: i32) -> Option<bool> {
        match mode {
            0 => Some(false),
            1..=3 => Some(true),
            _ => None,
        }
    }

    pub(super) fn look() -> Option<Look<bool>> {
        let bus = Connection::open(Which::Session, Some(Duration::from_secs(5))).ok()?;
        Some(Box::new(move || is_off(mode(&bus)?)))
    }

    #[cfg(test)]
    mod tests {
        use super::is_off;

        #[test]
        fn only_a_mode_with_a_meaning_is_taken() {
            assert_eq!(is_off(0), Some(false));
            assert_eq!([1, 2, 3].map(is_off), [Some(true); 3]);
            assert_eq!([-1, 4].map(is_off), [None; 2]);
        }
    }
}
