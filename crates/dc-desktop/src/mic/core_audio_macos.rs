//! The headset microphone on macOS: Core Audio through `dc-desktop-macos`. A headset's
//! microphone is the Bluetooth input device whose unique id begins with its address; call
//! quality is an app recording from it.
//!
//! Keep music quality makes another microphone (the built-in one first) the default input, so
//! apps do not take the headset into call quality. Turning it on remembers the default input it
//! replaced; turning it off puts that one back if it is still there. The default input is never
//! changed unless the switch was turned on in this run: while it is on, a headset that macOS
//! makes the default input when it connects is replaced again.

use std::collections::BTreeMap;

use dc_core::DeviceId;
use dc_desktop_macos::{AudioError, InputDevice, Transport, other_input};

use super::{
    CONFIRM_EVERY, CONFIRM_TRIES, DeviceIds, Headset, Keep, MicReading, Microphones, Quality,
    confirm, keep_is, mute_is, parse_address,
};
use crate::DesktopError;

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

/// The microphones Core Audio lists, and Keep music quality as this run set it.
pub struct MacMicrophones {
    ids: DeviceIds,
    audio: Box<dyn CoreAudio>,
    /// While Keep music quality is on: the default input it replaced.
    replaced: Option<u32>,
}

impl std::fmt::Debug for MacMicrophones {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MacMicrophones")
            .field("replaced", &self.replaced)
            .finish_non_exhaustive()
    }
}

impl MacMicrophones {
    /// Reaches Core Audio on each call (nothing is asked here).
    #[cfg(target_os = "macos")]
    #[must_use]
    pub fn new(ids: DeviceIds) -> Self {
        Self::with_audio(ids, Box::new(System))
    }

    /// Over these Core Audio calls.
    pub(crate) fn with_audio(ids: DeviceIds, audio: Box<dyn CoreAudio>) -> Self {
        Self {
            ids,
            audio,
            replaced: None,
        }
    }

    /// The reading, with each headset's Core Audio device id.
    fn reading(&mut self) -> Result<(MicReading, BTreeMap<DeviceId, u32>), DesktopError> {
        let mut devices = self.audio.input_devices().map_err(refused)?;
        if self.replaced.is_some() {
            self.keep_default(&devices)?;
            devices = self.audio.input_devices().map_err(refused)?;
        }
        let default = self.audio.default_input().map_err(refused)?;
        let default_is_headset = devices
            .iter()
            .any(|d| d.id == default && d.transport == Transport::Bluetooth);
        let mut reading = MicReading {
            headsets: BTreeMap::new(),
            keep: if self.replaced.is_some() && !default_is_headset {
                Keep::On
            } else {
                Keep::Off
            },
            other_mic: other_input(&devices).is_some(),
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

    /// While Keep music quality is on: a headset that became the default input is replaced.
    fn keep_default(&self, devices: &[InputDevice]) -> Result<(), DesktopError> {
        let default = self.audio.default_input().map_err(refused)?;
        let headset = devices
            .iter()
            .any(|d| d.id == default && d.transport == Transport::Bluetooth);
        match (headset, other_input(devices)) {
            (true, Some(other)) => self.audio.set_default_input(other).map_err(refused),
            (true, None) | (false, _) => Ok(()),
        }
    }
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
            let other = other_input(&devices).ok_or_else(|| {
                DesktopError::Refused("this Mac has no other microphone".to_owned())
            })?;
            let before = self.audio.default_input().map_err(refused)?;
            self.audio.set_default_input(other).map_err(refused)?;
            // Already on: the input to put back stays the one recorded when it was turned on.
            if self.replaced.is_none() {
                self.replaced = Some(before);
            }
        } else if let Some(before) = self.replaced.take() {
            // Put back the input it replaced, if that one is still there.
            if devices.iter().any(|d| d.id == before) {
                self.audio.set_default_input(before).map_err(refused)?;
            }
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
