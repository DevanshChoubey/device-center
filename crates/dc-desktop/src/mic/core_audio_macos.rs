//! The headset microphone on macOS: Core Audio through `dc-desktop-macos`. A headset's
//! microphone is the Bluetooth input device whose unique id begins with its address; call
//! quality is an app recording from it.
//!
//! Keep music quality makes another microphone (the built-in one first) the default input, so
//! apps do not take the headset into call quality. macOS has no setting for that, so the app
//! holds it while it runs:
//!
//! - Turning it on remembers the default input it replaced, in a file, so it is still on after the
//!   app or the Mac starts again. A default input that is no Bluetooth headset is left as it is.
//! - A headset that macOS makes the default input when it connects is replaced again. One that is
//!   made the default later, while it was connected all along, was chosen by the person: Keep music
//!   quality is then off, and nothing is put back.
//! - Turning it off puts back the input it replaced, if that one is still there and nobody chose
//!   another meanwhile.
//! - The default input is never changed unless the switch was turned on. `dcx` turns it on and off
//!   but does not hold it ([`MacMicrophones::holds`]).

use std::collections::BTreeMap;
#[cfg(test)]
use std::path::PathBuf;
use std::time::{Duration, Instant};

use dc_core::DeviceId;
use dc_desktop_macos::{AudioError, InputDevice, Transport, other_input};

use super::{
    CONFIRM_EVERY, CONFIRM_TRIES, DeviceIds, Headset, Keep, MicReading, Microphones, Quality,
    confirm, keep_is, mute_is, parse_address,
};
use crate::DesktopError;

mod kept;
use kept::{Input, Kept, Store};

/// A headset that becomes the default input within this time of being listed was made so by macOS,
/// not by the person.
const CONNECTING: Duration = Duration::from_secs(10);

/// The Core Audio calls this uses: `dc-desktop-macos` on a Mac, a fake in tests (so the Keep
/// music quality logic is tested on every target).
pub(crate) trait CoreAudio: Send {
    /// Every device with an input.
    fn input_devices(&self) -> Result<Vec<InputDevice>, AudioError>;
    /// The default input device.
    fn default_input(&self) -> Result<u32, AudioError>;
    /// Makes `id` the default input device.
    fn set_default_input(&self, id: u32) -> Result<(), AudioError>;
    /// Mutes or unmutes the input of `id`.
    fn set_mute(&self, id: u32, mute: bool) -> Result<(), AudioError>;
}

/// This Mac's Core Audio.
#[cfg(target_os = "macos")]
struct System;

#[cfg(target_os = "macos")]
impl CoreAudio for System {
    fn input_devices(&self) -> Result<Vec<InputDevice>, AudioError> {
        dc_desktop_macos::input_devices()
    }
    fn default_input(&self) -> Result<u32, AudioError> {
        dc_desktop_macos::default_input()
    }
    fn set_default_input(&self, id: u32) -> Result<(), AudioError> {
        dc_desktop_macos::set_default_input(id)
    }
    fn set_mute(&self, id: u32, mute: bool) -> Result<(), AudioError> {
        dc_desktop_macos::set_mute(id, mute)
    }
}

/// The microphones Core Audio lists, and Keep music quality.
pub struct MacMicrophones {
    ids: DeviceIds,
    audio: Box<dyn CoreAudio>,
    /// Keep music quality, while it is on.
    store: Store,
    /// Whether a reading holds what was turned on (the app), or only says what is so (`dcx`).
    hold: bool,
    /// Since when each Bluetooth input has been listed, by its Core Audio id (a headset that
    /// connects again has a new one).
    listed: BTreeMap<u32, Instant>,
    connecting: Duration,
}

impl std::fmt::Debug for MacMicrophones {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MacMicrophones").finish_non_exhaustive()
    }
}

impl MacMicrophones {
    /// Reaches Core Audio on each call (nothing is asked here). What was turned on is kept in
    /// the user's data directory.
    #[cfg(target_os = "macos")]
    #[must_use]
    pub fn new(ids: DeviceIds) -> Self {
        let mut mics = Self::with_audio(ids, Box::new(System));
        mics.store = Store::new(kept::file_of_this_user());
        mics
    }

    /// Whether readings hold Keep music quality: put another microphone back in place of a headset
    /// that macOS made the default input. On unless turned off here.
    #[cfg(any(target_os = "macos", test))]
    #[must_use]
    pub fn holds(mut self, hold: bool) -> Self {
        self.hold = hold;
        self
    }

    /// Over these Core Audio calls, keeping nothing on disk.
    pub(crate) fn with_audio(ids: DeviceIds, audio: Box<dyn CoreAudio>) -> Self {
        Self {
            ids,
            audio,
            store: Store::new(None),
            hold: true,
            listed: BTreeMap::new(),
            connecting: CONNECTING,
        }
    }

    /// The same, keeping what was turned on in `file`.
    #[cfg(test)]
    pub(crate) fn kept_in(mut self, file: PathBuf) -> Self {
        self.store = Store::new(Some(file));
        self
    }

    /// The reading, with each headset's Core Audio device id.
    fn reading(&mut self) -> Result<(MicReading, BTreeMap<DeviceId, u32>), DesktopError> {
        let mut devices = self.audio.input_devices().map_err(refused)?;
        self.note_listed(&devices);
        if self.hold && self.store.read().is_some() {
            self.keep_default(&devices)?;
            devices = self.audio.input_devices().map_err(refused)?;
        }
        let default = self.audio.default_input().map_err(refused)?;
        let other_mic = other_input(&devices).is_some();
        let kept = self.store.read().is_some() && !is_headset(&devices, default);
        let mut reading = MicReading {
            headsets: BTreeMap::new(),
            keep: if kept {
                Keep::On
            } else if other_mic || !is_headset(&devices, default) {
                Keep::Off
            } else {
                Keep::NoOtherMic
            },
            other_mic,
        };
        let mut ids = BTreeMap::new();
        for device in devices
            .iter()
            .filter(|d| d.transport == Transport::Bluetooth)
        {
            // A headset whose mute or use cannot be read is left out, never guessed (as Windows
            // leaves out an endpoint whose sessions cannot be read).
            let (Some(address), Some(muted), Some(running)) =
                (parse_address(&device.uid), device.muted, device.running)
            else {
                continue;
            };
            let id = self.ids.of(address);
            let quality = if running {
                Quality::Call
            } else {
                Quality::Music
            };
            reading.headsets.insert(id, Headset { muted, quality });
            ids.insert(id, device.id);
        }
        Ok((reading, ids))
    }

    /// Notes since when each Bluetooth input has been listed.
    fn note_listed(&mut self, devices: &[InputDevice]) {
        let now = Instant::now();
        let before = std::mem::take(&mut self.listed);
        self.listed = devices
            .iter()
            .filter(|d| d.transport == Transport::Bluetooth)
            .map(|d| (d.id, before.get(&d.id).copied().unwrap_or(now)))
            .collect();
    }

    /// While Keep music quality is on: a headset macOS made the default input is replaced, and
    /// one the person chose turns it off.
    fn keep_default(&mut self, devices: &[InputDevice]) -> Result<(), DesktopError> {
        let default = self.audio.default_input().map_err(refused)?;
        let kept = self.store.read();
        let set = kept.as_ref().and_then(|kept| kept.set.clone());
        if !is_headset(devices, default) {
            let now = self.input(devices, default);
            if now.is_some() && now != set {
                // The person chose this one: it is the one to go back to.
                self.store.write(Some(Kept {
                    before: None,
                    set: now,
                }));
            }
            return Ok(());
        }
        let again = devices
            .iter()
            .find(|d| set.is_some() && self.name_of(d) == set)
            .map(|d| d.id);
        let Some(other) = again.or_else(|| other_input(devices)) else {
            // Nothing to put in its place now; it is held again once there is.
            return Ok(());
        };
        let chosen = self
            .listed
            .get(&default)
            .is_some_and(|since| since.elapsed() >= self.connecting);
        if chosen {
            tracing::info!("a headset microphone was chosen: music quality is no longer kept");
            self.store.write(None);
            return Ok(());
        }
        let before = kept.and_then(|kept| kept.before);
        let set = self.input(devices, other);
        self.store.write(Some(Kept { before, set }));
        self.audio.set_default_input(other).map_err(refused)
    }

    /// How the input `id` is found again later.
    fn input(&self, devices: &[InputDevice], id: u32) -> Option<Input> {
        devices
            .iter()
            .find(|d| d.id == id)
            .and_then(|d| self.name_of(d))
    }

    fn name_of(&self, device: &InputDevice) -> Option<Input> {
        if device.transport == Transport::Bluetooth {
            // By its id, never its address (rule D7).
            parse_address(&device.uid).map(|address| Input::Headset(self.ids.of(address)))
        } else {
            Some(Input::Other(device.uid.clone()))
        }
    }

    /// Turns it on: another microphone becomes the default input, unless one is already.
    fn turn_on(&mut self, devices: &[InputDevice]) -> Result<(), DesktopError> {
        let default = self.audio.default_input().map_err(refused)?;
        // Already on: the input to put back stays the one recorded when it was turned on.
        let before = self.store.read();
        if !is_headset(devices, default) {
            if before.is_none() {
                self.store.write(Some(Kept {
                    before: None,
                    set: self.input(devices, default),
                }));
            }
            return Ok(());
        }
        let other = other_input(devices)
            .ok_or_else(|| DesktopError::Refused("this Mac has no other microphone".to_owned()))?;
        let kept = Kept {
            before: before
                .as_ref()
                .and_then(|kept| kept.before.clone())
                .or_else(|| self.input(devices, default)),
            set: self.input(devices, other),
        };
        self.store.write(Some(kept));
        self.audio.set_default_input(other).map_err(|error| {
            self.store.write(before);
            refused(error)
        })
    }

    /// Turns it off: the input it replaced is the default again, if it is still there and the
    /// default is still the one put in its place.
    fn turn_off(&mut self, devices: &[InputDevice]) -> Result<(), DesktopError> {
        let Some(kept) = self.store.read() else {
            return Ok(());
        };
        let default = self.audio.default_input().map_err(refused)?;
        self.store.write(None);
        if kept.set.is_none() || self.input(devices, default) != kept.set {
            return Ok(());
        }
        let before = devices
            .iter()
            .find(|d| kept.before.is_some() && self.name_of(d) == kept.before)
            .map(|d| d.id);
        match before {
            Some(id) => self.audio.set_default_input(id).map_err(refused),
            None => Ok(()),
        }
    }
}

fn is_headset(devices: &[InputDevice], id: u32) -> bool {
    devices
        .iter()
        .any(|d| d.id == id && d.transport == Transport::Bluetooth)
}

fn refused(error: AudioError) -> DesktopError {
    DesktopError::Refused(error.to_string())
}

impl Microphones for MacMicrophones {
    fn read(&mut self) -> Result<MicReading, DesktopError> {
        self.reading().map(|(reading, _)| reading)
    }

    fn set_mute(&mut self, device: DeviceId, mute: bool) -> Result<MicReading, DesktopError> {
        let (_, inputs) = self.reading()?;
        let input = inputs.get(&device).ok_or_else(|| {
            DesktopError::Refused("the sound system does not list this headset".to_owned())
        })?;
        self.audio.set_mute(*input, mute).map_err(refused)?;
        confirm(
            CONFIRM_TRIES,
            CONFIRM_EVERY,
            "the mute",
            || self.read(),
            |r| mute_is(r, device, mute),
        )
    }

    fn set_keep(&mut self, keep: bool) -> Result<MicReading, DesktopError> {
        let devices = self.audio.input_devices().map_err(refused)?;
        if keep {
            self.turn_on(&devices)?;
        } else {
            self.turn_off(&devices)?;
        }
        confirm(
            CONFIRM_TRIES,
            CONFIRM_EVERY,
            "the default input",
            || self.read(),
            |r| keep_is(r, keep),
        )
    }
}

#[cfg(test)]
mod tests;
