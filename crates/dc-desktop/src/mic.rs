//! The headset microphone on this computer (feature 4; design/mock/index.html `pageMicrophone`,
//! approved 2026-12-05): whether apps hear the headset, whether its link carries music or a call,
//! and "Keep music quality" (apps use another microphone, so the headset never switches to call
//! quality).
//!
//! The sound system confirms every change: a write returns only after the new state reads back
//! (rule A5), and a state that does not read back is an error, never assumed.
//!
//! - Linux: WirePlumber, through `pw-dump` (read) and `wpctl` (write). Mute is the headset's
//!   `bluez_input` source; Keep music quality is WirePlumber's
//!   `bluetooth.autoswitch-to-headset-profile` setting, turned off and saved. Without WirePlumber
//!   0.5 (PulseAudio, or an older session manager) both read [`DesktopError::NoService`]. Turning
//!   it on also puts a headset that is in call quality back on its music profile.
//! - Windows: Core Audio, through `dc-desktop-windows`. Mute is the headset's capture endpoint;
//!   Keep music quality is [`Keep::NotOnThisSystem`] (no documented way for an app to choose the
//!   microphone other apps use).
//! - macOS: Core Audio, through `dc-desktop-macos`. Mute is the headset's input; Keep music
//!   quality makes another microphone the default input, and turning it off puts back the one it
//!   replaced, if that one is still there. The app holds it while it runs, and it is still on when
//!   the app starts again.
//!
//! Headsets are named by [`DeviceId`], never by address: the backend turns each address it reads
//! into an id with [`DeviceIds`] at once (rule D7), and no address is logged.

use std::collections::BTreeMap;
use std::fmt;
use std::time::Duration;

use dc_core::DeviceId;

use crate::DesktopError;

#[cfg(target_os = "linux")]
pub(crate) mod wireplumber;
#[cfg(target_os = "linux")]
pub use wireplumber::WirePlumber;

#[cfg(windows)]
mod core_audio_windows;
#[cfg(windows)]
pub use core_audio_windows::WindowsMicrophones;

// Compiled for tests on every target: its Keep music quality logic runs over a fake Core Audio.
#[cfg(any(target_os = "macos", test))]
#[cfg_attr(
    not(target_os = "macos"),
    expect(unreachable_pub, reason = "public on macOS, where `mic` re-exports it")
)]
mod core_audio_macos;
#[cfg(target_os = "macos")]
pub use core_audio_macos::MacMicrophones;

/// What a headset's audio link carries now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Quality {
    /// Music quality: no app is using the headset microphone.
    Music,
    /// Call quality: an app is using the headset microphone, so music sounds worse.
    Call,
}

/// One headset's microphone, as the sound system reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Headset {
    /// Whether apps hear silence from it.
    pub muted: bool,
    /// What its link carries now.
    pub quality: Quality,
}

/// Keep music quality: apps use another microphone of this computer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Keep {
    /// On.
    On,
    /// Off: a headset switches to call quality when an app wants its microphone.
    #[default]
    Off,
    /// Off, and it cannot be turned on now: this Mac has no other microphone to make the default
    /// input.
    NoOtherMic,
    /// This system has no way to do it (Windows); mute still works.
    NotOnThisSystem,
}

/// What the sound system reads now.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MicReading {
    /// The Bluetooth headsets with a microphone the sound system lists, by device.
    pub headsets: BTreeMap<DeviceId, Headset>,
    /// Keep music quality.
    pub keep: Keep,
    /// Whether this computer has a microphone that is not a Bluetooth headset's.
    pub other_mic: bool,
}

/// Turns a Bluetooth address into the device's id (rule D7). Built by `dc-api` from its id key:
/// the address is used once and dropped, and this type prints nothing of it.
pub struct DeviceIds(Box<dyn Fn([u8; 6]) -> DeviceId + Send>);

impl DeviceIds {
    /// Wraps the function that derives an id from an address.
    pub fn new(derive: impl Fn([u8; 6]) -> DeviceId + Send + 'static) -> Self {
        Self(Box::new(derive))
    }

    /// The id of the device with this address.
    #[must_use]
    pub fn of(&self, address: [u8; 6]) -> DeviceId {
        (self.0)(address)
    }
}

impl fmt::Debug for DeviceIds {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("DeviceIds")
    }
}

/// One way to read and change the headset microphone. Blocking: the desktop thread calls it.
pub trait Microphones: Send {
    /// What the sound system reads now.
    ///
    /// # Errors
    /// [`DesktopError::NoService`] when the sound system cannot be changed by an app (Linux
    /// without WirePlumber 0.5); [`DesktopError::Refused`] when it did not answer.
    fn read(&mut self) -> Result<MicReading, DesktopError>;

    /// Mutes or unmutes the microphone of `device`, and returns the reading that confirms it.
    ///
    /// # Errors
    /// As [`Microphones::read`]; [`DesktopError::Refused`] also when the headset is not listed
    /// or the change did not read back.
    fn set_mute(&mut self, device: DeviceId, mute: bool) -> Result<MicReading, DesktopError>;

    /// Turns Keep music quality on or off, and returns the reading that confirms it.
    ///
    /// # Errors
    /// As [`Microphones::read`]; [`DesktopError::NotOnThisSystem`] where it cannot be done
    /// ([`Keep::NotOnThisSystem`]); [`DesktopError::Refused`] when the change did not read back
    /// or there is no other microphone to use.
    fn set_keep(&mut self, keep: bool) -> Result<MicReading, DesktopError>;
}

/// This system's microphone backend: WirePlumber on Linux, Core Audio on Windows and macOS.
/// Nothing is asked of the system here. Called by the app's run path.
#[must_use]
pub fn for_this_system(ids: DeviceIds) -> Option<Box<dyn Microphones>> {
    #[cfg(target_os = "linux")]
    {
        Some(Box::new(WirePlumber::new(ids)))
    }
    #[cfg(windows)]
    {
        Some(Box::new(WindowsMicrophones::new(ids)))
    }
    #[cfg(target_os = "macos")]
    {
        Some(Box::new(MacMicrophones::new(ids)))
    }
    #[cfg(not(any(target_os = "linux", windows, target_os = "macos")))]
    {
        drop(ids);
        None
    }
}

/// The backend for one command (`dcx`): the same, but on a Mac its readings only say what is so.
/// The running app is the one that holds Keep music quality there.
#[must_use]
pub fn for_one_command(ids: DeviceIds) -> Option<Box<dyn Microphones>> {
    #[cfg(target_os = "macos")]
    {
        Some(Box::new(MacMicrophones::new(ids).holds(false)))
    }
    #[cfg(not(target_os = "macos"))]
    {
        for_this_system(ids)
    }
}

/// Whether turning Keep music quality on again ends call quality that is there although it is on.
/// On Linux the music profile is put back. On a Mac an app then uses the headset's microphone by its
/// own choice, which only that app can change.
pub const ENDS_CALL_QUALITY: bool = cfg!(target_os = "linux");

/// Whether Keep music quality needs the app to be running (a Mac), or the system keeps it itself.
pub const HELD_BY_THE_APP: bool = cfg!(target_os = "macos");

/// A change is read back this many times, this far apart.
pub(crate) const CONFIRM_TRIES: u32 = 10;
pub(crate) const CONFIRM_EVERY: Duration = Duration::from_millis(100);

/// Reads until `done` holds, at most `tries` times `every` apart. The confirming reading, or
/// [`DesktopError::Refused`] naming `what` when it never read back.
pub(crate) fn confirm<R>(
    tries: u32,
    every: Duration,
    what: &str,
    mut read: impl FnMut() -> Result<R, DesktopError>,
    done: impl Fn(&R) -> bool,
) -> Result<R, DesktopError> {
    for attempt in 0..tries {
        if attempt > 0 {
            std::thread::sleep(every);
        }
        let reading = read()?;
        if done(&reading) {
            return Ok(reading);
        }
    }
    Err(DesktopError::Refused(format!("{what} did not read back")))
}

/// Whether the reading shows `device` muted (or unmuted) as asked.
pub(crate) fn mute_is(reading: &MicReading, device: DeviceId, mute: bool) -> bool {
    reading
        .headsets
        .get(&device)
        .is_some_and(|h| h.muted == mute)
}

/// Whether the reading shows Keep music quality as asked (Windows has none to confirm).
#[cfg(any(target_os = "linux", target_os = "macos", test))]
pub(crate) fn keep_is(reading: &MicReading, keep: bool) -> bool {
    match reading.keep {
        Keep::On => keep,
        Keep::Off | Keep::NoOtherMic => !keep,
        Keep::NotOnThisSystem => false,
    }
}

/// The six bytes of a Bluetooth address written as six hex pairs separated by `:`, `_` or `-`
/// (`AA:BB:CC:DD:EE:FF`), at the start of `text`. `None` for anything else.
pub(crate) fn parse_address(text: &str) -> Option<[u8; 6]> {
    let mut out = [0u8; 6];
    let mut parts = text.get(..17)?.split([':', '_', '-']);
    for byte in &mut out {
        let pair = parts.next()?;
        if pair.len() != 2 || !pair.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        *byte = u8::from_str_radix(pair, 16).ok()?;
    }
    parts.next().is_none().then_some(out)
}

#[cfg(test)]
mod tests;
