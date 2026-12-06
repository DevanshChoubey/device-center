//! The default output (where Windows plays sound) and which paired Bluetooth device it is: the
//! device in the same container. The call is in `src/sys/output.rs`; the matching is pure and
//! tested on every target.

use crate::{BluetoothDevice, Guid};

/// Windows' default output for sound.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DefaultOutput {
    /// There is none.
    NoDefault,
    /// This endpoint, in this container when Windows says.
    Endpoint {
        /// The physical device it belongs to.
        container: Option<Guid>,
    },
}

/// The paired Bluetooth device the default output belongs to, if it is one.
#[must_use]
pub fn bluetooth_of(
    output: DefaultOutput,
    devices: &[BluetoothDevice],
) -> Option<&BluetoothDevice> {
    match output {
        DefaultOutput::NoDefault | DefaultOutput::Endpoint { container: None } => None,
        DefaultOutput::Endpoint {
            container: Some(container),
        } => devices.iter().find(|d| d.container == container),
    }
}

#[cfg(windows)]
pub use crate::sys::output::default_output;

#[cfg(test)]
mod tests {
    use super::*;

    fn device(address: &str, container: u128) -> BluetoothDevice {
        BluetoothDevice {
            address: address.to_owned(),
            container: Guid(container),
        }
    }

    #[test]
    fn the_output_is_the_bluetooth_device_in_its_container() {
        let devices = [
            device("02:00:00:00:00:01", 1),
            device("02:00:00:00:00:02", 2),
        ];
        let found = bluetooth_of(
            DefaultOutput::Endpoint {
                container: Some(Guid(2)),
            },
            &devices,
        );
        assert_eq!(found.map(|d| d.address.as_str()), Some("02:00:00:00:00:02"));
        for none in [
            DefaultOutput::NoDefault,
            DefaultOutput::Endpoint { container: None },
            DefaultOutput::Endpoint {
                container: Some(Guid(9)),
            },
        ] {
            assert_eq!(bluetooth_of(none, &devices), None);
        }
    }
}
