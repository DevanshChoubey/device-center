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
use dc_desktop_macos::{
    AudioError, InputDevice, Transport, default_input, input_devices, other_input,
    set_default_input,
};

use super::{
    CONFIRM_EVERY, CONFIRM_TRIES, DeviceIds, Headset, Keep, MicReading, Microphones, Quality,
    confirm, keep_is, mute_is, parse_address,
};
use crate::DesktopError;

/// The microphones Core Audio lists, and Keep music quality as this run set it.
#[derive(Debug)]
pub struct MacMicrophones {
    ids: DeviceIds,
    /// While Keep music quality is on: the default input it replaced.
    replaced: Option<u32>,
}

impl MacMicrophones {
    /// Reaches Core Audio on each call (nothing is asked here).
    #[must_use]
    pub fn new(ids: DeviceIds) -> Self {
        Self {
            ids,
            replaced: None,
        }
    }

    /// The reading, with each headset's Core Audio device id.
    fn reading(&mut self) -> Result<(MicReading, BTreeMap<DeviceId, u32>), DesktopError> {
        let mut devices = input_devices().map_err(refused)?;
        if self.replaced.is_some() {
            Self::keep_default(&devices)?;
            devices = input_devices().map_err(refused)?;
        }
        let default = default_input().map_err(refused)?;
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
            let (Some(address), Some(muted)) = (parse_address(&device.uid), device.muted) else {
                continue;
            };
            let id = self.ids.of(address);
            let quality = if device.running {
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
    fn keep_default(devices: &[InputDevice]) -> Result<(), DesktopError> {
        let default = default_input().map_err(refused)?;
        let headset = devices
            .iter()
            .any(|d| d.id == default && d.transport == Transport::Bluetooth);
        match (headset, other_input(devices)) {
            (true, Some(other)) => set_default_input(other).map_err(refused),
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
        dc_desktop_macos::set_mute(*input, mute).map_err(refused)?;
        confirm(
            CONFIRM_TRIES,
            CONFIRM_EVERY,
            "the mute",
            || self.read(),
            |r| mute_is(r, device, mute),
        )
    }

    fn set_keep(&mut self, keep: bool) -> Result<MicReading, DesktopError> {
        let devices = input_devices().map_err(refused)?;
        if keep {
            let other = other_input(&devices).ok_or_else(|| {
                DesktopError::Refused("this Mac has no other microphone".to_owned())
            })?;
            let before = default_input().map_err(refused)?;
            set_default_input(other).map_err(refused)?;
            self.replaced = Some(before);
        } else if let Some(before) = self.replaced.take() {
            // Put back the input it replaced, if that one is still there.
            if devices.iter().any(|d| d.id == before) {
                set_default_input(before).map_err(refused)?;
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
