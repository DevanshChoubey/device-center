//! Which capture endpoint is a Bluetooth headset's microphone: pure, tested on every target.

/// A GUID, as its 128-bit number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Guid(pub u128);

/// One active capture endpoint (a microphone Windows lists).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaptureEndpoint {
    /// Its endpoint id, what [`set_mute`](crate::set_mute) takes.
    pub id: String,
    /// The physical device it belongs to, when Windows says.
    pub container: Option<Guid>,
    /// Whether it is muted.
    pub muted: bool,
    /// Whether an app is recording from it now.
    pub in_use: bool,
}

/// One paired Bluetooth device.
#[derive(Clone, PartialEq, Eq)]
pub struct BluetoothDevice {
    /// Its address as Windows writes it (`aa:bb:cc:dd:ee:ff`).
    pub address: String,
    /// The physical device it is.
    pub container: Guid,
}

impl std::fmt::Debug for BluetoothDevice {
    // The address is never printed (rule D7).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BluetoothDevice").finish_non_exhaustive()
    }
}

/// A Bluetooth headset's microphone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeadsetMic<'a> {
    /// The headset.
    pub device: &'a BluetoothDevice,
    /// Its capture endpoint.
    pub endpoint: &'a CaptureEndpoint,
}

/// What [`match_headsets`] found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Matched<'a> {
    /// Each headset with a microphone, once.
    pub headsets: Vec<HeadsetMic<'a>>,
    /// Whether some capture endpoint is not a Bluetooth device's.
    pub other_mic: bool,
}

/// Pairs each Bluetooth device with the capture endpoint in its container. A device with two
/// such endpoints is left out (which one apps hear cannot be told), never guessed.
#[must_use]
pub fn match_headsets<'a>(
    endpoints: &'a [CaptureEndpoint],
    devices: &'a [BluetoothDevice],
) -> Matched<'a> {
    let headsets = devices
        .iter()
        .filter_map(|device| {
            let mut mine = endpoints
                .iter()
                .filter(|e| e.container == Some(device.container));
            match (mine.next(), mine.next()) {
                (Some(endpoint), None) => Some(HeadsetMic { device, endpoint }),
                (Some(_), Some(_)) | (None, _) => None,
            }
        })
        .collect();
    let other_mic = endpoints.iter().any(|e| {
        e.container
            .is_none_or(|c| devices.iter().all(|d| d.container != c))
    });
    Matched {
        headsets,
        other_mic,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn endpoint(id: &str, container: Option<u128>) -> CaptureEndpoint {
        CaptureEndpoint {
            id: id.to_owned(),
            container: container.map(Guid),
            muted: false,
            in_use: false,
        }
    }

    fn device(container: u128) -> BluetoothDevice {
        BluetoothDevice {
            address: "02:00:00:00:00:01".to_owned(),
            container: Guid(container),
        }
    }

    #[test]
    fn a_headset_is_the_endpoint_in_its_container() {
        let endpoints = [endpoint("built-in", Some(1)), endpoint("headset", Some(7))];
        let devices = [device(7)];
        let m = match_headsets(&endpoints, &devices);
        assert_eq!(m.headsets.len(), 1);
        assert_eq!(
            m.headsets.first().map(|h| h.endpoint.id.as_str()),
            Some("headset")
        );
        assert!(m.other_mic);
    }

    #[test]
    fn only_headset_microphones_means_no_other_microphone() {
        let endpoints = [endpoint("headset", Some(7))];
        assert!(!match_headsets(&endpoints, &[device(7)]).other_mic);
        // An endpoint whose container is unknown is another microphone, not a headset's.
        let endpoints = [endpoint("headset", Some(7)), endpoint("usb", None)];
        let devices = [device(7)];
        let m = match_headsets(&endpoints, &devices);
        assert!(m.other_mic);
        assert_eq!(m.headsets.len(), 1);
    }

    #[test]
    fn a_device_with_two_microphones_or_none_is_left_out() {
        let endpoints = [endpoint("a", Some(7)), endpoint("b", Some(7))];
        let devices = [device(7)];
        assert_eq!(match_headsets(&endpoints, &devices).headsets, []);
        assert_eq!(match_headsets(&[], &devices).headsets, []);
    }

    #[test]
    fn a_device_prints_no_address() {
        assert!(!format!("{:?}", device(7)).contains("02:00"));
    }
}
