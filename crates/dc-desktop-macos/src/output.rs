//! The default output device (where the Mac plays sound) and the address of a Bluetooth one: a
//! Bluetooth device's unique id begins with its address. The call is in `src/sys/output.rs`;
//! the rest is pure and tested on every target.

use crate::Transport;

/// The default output device.
#[derive(Clone, PartialEq, Eq)]
pub struct OutputDevice {
    /// Its unique id, when it can be read; a Bluetooth device's begins with its address
    /// (`aa-bb-cc-dd-ee-ff:output`).
    pub uid: Option<String>,
    /// How it is connected.
    pub transport: Transport,
}

impl std::fmt::Debug for OutputDevice {
    // The unique id holds a Bluetooth address: never printed (rule D7).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OutputDevice")
            .field("transport", &self.transport)
            .finish_non_exhaustive()
    }
}

impl OutputDevice {
    /// The text the address is read from: the unique id of a Bluetooth device, nothing for
    /// any other.
    #[must_use]
    pub fn bluetooth_uid(&self) -> Option<&str> {
        match self.transport {
            Transport::Bluetooth => self.uid.as_deref(),
            Transport::BuiltIn | Transport::Virtual | Transport::Other => None,
        }
    }
}

#[cfg(target_os = "macos")]
pub use crate::sys::output::default_output;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_bluetooth_device_gives_its_unique_id() {
        let mut device = OutputDevice {
            uid: Some("02-00-00-00-00-01:output".to_owned()),
            transport: Transport::Bluetooth,
        };
        assert_eq!(device.bluetooth_uid(), Some("02-00-00-00-00-01:output"));
        device.transport = Transport::BuiltIn;
        assert_eq!(device.bluetooth_uid(), None);
        assert!(!format!("{device:?}").contains("02-00"));
    }
}
