//! The headset microphone on Windows: Core Audio through `dc-desktop-windows`. A headset's
//! microphone is the capture endpoint in its Bluetooth device's container; call quality is an
//! app recording from it. Keep music quality is [`Keep::NotOnThisSystem`]: Windows has no
//! documented way for an app to choose the microphone other apps use.

use std::collections::BTreeMap;

use dc_core::DeviceId;
use dc_desktop_windows::{AudioError, bluetooth_devices, capture_endpoints, match_headsets};

use super::{
    CONFIRM_EVERY, CONFIRM_TRIES, DeviceIds, Headset, Keep, MicReading, Microphones, Quality,
    confirm, mute_is, parse_address,
};
use crate::DesktopError;

/// The microphones Core Audio lists.
#[derive(Debug)]
pub struct WindowsMicrophones {
    ids: DeviceIds,
}

impl WindowsMicrophones {
    /// Reaches Core Audio on each call (nothing is asked here).
    #[must_use]
    pub fn new(ids: DeviceIds) -> Self {
        Self { ids }
    }

    /// The reading, with each headset's endpoint id.
    fn reading(&self) -> Result<(MicReading, BTreeMap<DeviceId, String>), DesktopError> {
        let endpoints = capture_endpoints().map_err(refused)?;
        let devices = bluetooth_devices().map_err(refused)?;
        let matched = match_headsets(&endpoints, &devices);
        let mut reading = MicReading {
            headsets: BTreeMap::new(),
            keep: Keep::NotOnThisSystem,
            other_mic: matched.other_mic,
        };
        let mut ids = BTreeMap::new();
        for headset in matched.headsets {
            let Some(address) = parse_address(&headset.device.address) else {
                continue;
            };
            let device = self.ids.of(address);
            let quality = if headset.endpoint.in_use {
                Quality::Call
            } else {
                Quality::Music
            };
            reading.headsets.insert(
                device,
                Headset {
                    muted: headset.endpoint.muted,
                    quality,
                },
            );
            ids.insert(device, headset.endpoint.id.clone());
        }
        Ok((reading, ids))
    }
}

fn refused(error: AudioError) -> DesktopError {
    DesktopError::Refused(error.to_string())
}

impl Microphones for WindowsMicrophones {
    fn read(&mut self) -> Result<MicReading, DesktopError> {
        self.reading().map(|(reading, _)| reading)
    }

    fn set_mute(&mut self, device: DeviceId, mute: bool) -> Result<MicReading, DesktopError> {
        let (_, endpoints) = self.reading()?;
        let endpoint = endpoints.get(&device).ok_or_else(|| {
            DesktopError::Refused("the sound system does not list this headset".to_owned())
        })?;
        dc_desktop_windows::set_mute(endpoint, mute).map_err(refused)?;
        confirm(
            CONFIRM_TRIES,
            CONFIRM_EVERY,
            "the mute",
            || self.read(),
            |r| mute_is(r, device, mute),
        )
    }

    fn set_keep(&mut self, _keep: bool) -> Result<MicReading, DesktopError> {
        Err(DesktopError::NotOnThisSystem)
    }
}
