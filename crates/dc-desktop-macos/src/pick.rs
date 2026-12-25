//! What is known of an input device, and which other microphone Keep music quality uses: pure,
//! tested on every target.

/// How a device is connected, as far as the microphone page cares.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transport {
    /// Bluetooth (Classic or LE).
    Bluetooth,
    /// Built into the Mac.
    BuiltIn,
    /// Made by a program (a virtual or an aggregate device): it may hear nothing.
    Virtual,
    /// Anything else (USB, a monitor, an iPhone).
    Other,
}

/// One audio device with an input.
#[derive(Clone, PartialEq, Eq)]
pub struct InputDevice {
    /// Its Core Audio object id, what the calls take.
    pub id: u32,
    /// Its unique id; a Bluetooth device's begins with its address (`aa-bb-cc-dd-ee-ff:input`).
    pub uid: String,
    /// How it is connected.
    pub transport: Transport,
    /// Whether its input is muted; `None` when it has no mute control.
    pub muted: Option<bool>,
    /// Whether an app records from it now; `None` when that cannot be read (never taken as
    /// "not running").
    pub running: Option<bool>,
}

impl std::fmt::Debug for InputDevice {
    // The unique id holds a Bluetooth address: never printed (rule D7).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("InputDevice")
            .field("id", &self.id)
            .field("transport", &self.transport)
            .field("muted", &self.muted)
            .field("running", &self.running)
            .finish_non_exhaustive()
    }
}

/// A Core Audio four-character code (`b"mute"` is `'mute'`).
#[must_use]
pub const fn fourcc(code: &[u8; 4]) -> u32 {
    u32::from_be_bytes(*code)
}

/// The microphone Keep music quality makes the default input: the built-in one, else any input
/// that is not Bluetooth or a program's. `None` when there is none: a virtual device is never
/// chosen, because apps may hear only silence from it.
#[must_use]
pub fn other_input(devices: &[InputDevice]) -> Option<u32> {
    let pick = |t: Transport| devices.iter().find(|d| d.transport == t).map(|d| d.id);
    pick(Transport::BuiltIn).or_else(|| pick(Transport::Other))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(id: u32, transport: Transport) -> InputDevice {
        InputDevice {
            id,
            uid: format!("device-{id}"),
            transport,
            muted: Some(false),
            running: Some(false),
        }
    }

    // derived-doc: AudioHardwareBase.h, `kAudioDevicePropertyMute = 'mute'` and
    // `kAudioDeviceTransportTypeBluetooth = 'blue'` (0x626C7565),
    // https://developer.apple.com/documentation/coreaudio/kaudiodevicetransporttypebluetooth,
    // read 2026-12-05.
    #[test]
    fn four_character_codes_are_big_endian() {
        assert_eq!(fourcc(b"blue"), 0x626C_7565);
        assert_eq!(fourcc(b"mute"), 0x6D75_7465);
    }

    #[test]
    fn keep_music_quality_prefers_the_built_in_microphone() {
        let devices = [
            device(1, Transport::Bluetooth),
            device(2, Transport::Other),
            device(3, Transport::BuiltIn),
        ];
        assert_eq!(other_input(&devices), Some(3));
        assert_eq!(other_input(&devices[..2]), Some(2));
        assert_eq!(other_input(&devices[..1]), None);
    }

    // Meeting programs leave a virtual input behind: with it as the default input, nobody is heard.
    #[test]
    fn a_virtual_input_is_not_another_microphone() {
        let devices = [
            device(1, Transport::Bluetooth),
            device(2, Transport::Virtual),
        ];
        assert_eq!(other_input(&devices), None);
        let with_usb = [
            devices[0].clone(),
            devices[1].clone(),
            device(3, Transport::Other),
        ];
        assert_eq!(other_input(&with_usb), Some(3));
    }

    #[test]
    fn a_device_prints_no_unique_id() {
        let mut d = device(1, Transport::Bluetooth);
        d.uid = "02-00-00-00-00-01:input".to_owned();
        assert!(!format!("{d:?}").contains("02-00"));
    }
}
