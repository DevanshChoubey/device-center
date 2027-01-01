//! The colour of the screen and how loud the computer plays, for lights that follow them.
//!
//! Only while the person has it switched on: dropping what [`screen_colour`] or [`Sound::start`] returns ends it. Both
//! are read on a thread of their own, as an average: no picture and no sound is kept, written or logged, and nothing
//! leaves the computer.
//!
//! - The screen: Linux on X11 (`GetImage` of a few lines of the root window) and Windows (`StretchBlt` of the main
//!   screen to one dot). Not on Wayland, where a program is given no screen without asking each time, and not on macOS.
//! - The sound: Linux, through the monitor of the default output with `parec` (PulseAudio and PipeWire). Not on Windows
//!   or macOS.
//!
//! derived-doc: <https://www.x.org/releases/X11R7.7/doc/xproto/x11protocol.html#requests:GetImage>;
//! <https://man.archlinux.org/man/parec.1>; <https://learn.microsoft.com/en-us/windows/win32/api/wingdi/nf-wingdi-stretchblt>.
//! Read 2027-01-01.

use std::sync::Arc;
use std::time::Duration;

use crate::polled::{Look, Polled, poll_again};

#[cfg(target_os = "linux")]
mod sound;
#[cfg(target_os = "linux")]
mod x11;

/// How often the screen is looked at: slow, so that it costs little.
pub const SCREEN_EVERY: Duration = Duration::from_millis(500);
/// How long before a screen that could not be read is tried again.
const AGAIN: Duration = Duration::from_secs(3);

/// Why there is no such source here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoSource {
    /// This system or desktop does not give it.
    NotHere,
    /// A program that is needed is not installed (`parec` or `pactl`).
    NoProgram,
    /// The app is in a Flatpak sandbox, where the sound is not available to it.
    Sandbox,
}

/// Why no level is heard now although the sound is followed. It is tried again by itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Quiet {
    /// Nothing was heard yet.
    NotYet,
    /// There is no monitor of an output to listen to, or the stream would be on something else, such as a microphone.
    NoMonitor,
    /// `parec` ended or could not connect.
    NotRunning,
}

/// Whether the screen's colour can be read on this computer. It asks the system nothing.
///
/// # Errors
/// [`NoSource`].
pub fn can_read_screen() -> Result<(), NoSource> {
    #[cfg(target_os = "linux")]
    let can = crate::typing::on_x11();
    #[cfg(windows)]
    let can = true;
    #[cfg(not(any(target_os = "linux", windows)))]
    let can = false;
    if can { Ok(()) } else { Err(NoSource::NotHere) }
}

/// Looks at the screen's average colour, red, green and blue, until the answer is dropped. One look that fails says
/// [`crate::polled::Said::NotHere`], and it is tried again.
#[must_use]
pub fn screen_colour(changed: Arc<dyn Fn() + Send + Sync>) -> Polled<[u8; 3]> {
    poll_again("dc-screen-colour", SCREEN_EVERY, AGAIN, look, changed)
}

#[cfg(target_os = "linux")]
fn look() -> Option<Look<[u8; 3]>> {
    if crate::typing::on_x11() {
        x11::look()
    } else {
        None
    }
}

#[cfg(windows)]
#[expect(clippy::unnecessary_wraps, reason = "other systems do not say it")]
fn look() -> Option<Look<[u8; 3]>> {
    Some(Box::new(dc_desktop_windows::ambient::screen_colour))
}

#[cfg(not(any(target_os = "linux", windows)))]
fn look() -> Option<Look<[u8; 3]>> {
    None
}

/// How loud the computer plays, while this is held.
pub struct Sound {
    #[cfg(target_os = "linux")]
    inner: sound::Recording,
}

impl std::fmt::Debug for Sound {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Sound").finish_non_exhaustive()
    }
}

impl Sound {
    /// Begins to listen to what the computer plays; `changed` is called when the level moves.
    ///
    /// # Errors
    /// [`NoSource`].
    #[cfg_attr(
        not(target_os = "linux"),
        expect(
            clippy::needless_pass_by_value,
            reason = "only Linux listens, and keeps it"
        )
    )]
    pub fn start(changed: Arc<dyn Fn() + Send + Sync>) -> Result<Self, NoSource> {
        #[cfg(target_os = "linux")]
        if crate::sandbox::in_flatpak(std::path::Path::new(crate::sandbox::FLATPAK_INFO)) {
            return Err(NoSource::Sandbox);
        }
        #[cfg(target_os = "linux")]
        return sound::Recording::start(changed).map(|inner| Self { inner });
        #[cfg(not(target_os = "linux"))]
        {
            let _ = changed;
            Err(NoSource::NotHere)
        }
    }

    /// How loud it is now, from 0 to 100.
    ///
    /// # Errors
    /// [`Quiet`]: why nothing is heard now.
    pub fn level(&self) -> Result<u8, Quiet> {
        #[cfg(target_os = "linux")]
        return self.inner.heard();
        #[cfg(not(target_os = "linux"))]
        Err(Quiet::NotRunning)
    }
}
