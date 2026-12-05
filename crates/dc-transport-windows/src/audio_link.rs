//! Connecting and disconnecting through the Bluetooth audio driver: which audio filters belong to
//! a device, and what their answers mean. The Core Audio and kernel-streaming calls are in
//! `sys/ks.rs` (Windows only); this part is pure and tested everywhere.
//!
//! Windows has no public call that connects or disconnects any paired device. Its Bluetooth audio
//! driver takes two one-shot properties on each audio filter of a paired device,
//! `KSPROPERTY_ONESHOT_RECONNECT` and `KSPROPERTY_ONESHOT_DISCONNECT`, and their success means
//! only that "the driver made an attempt" (derived-doc:
//! <https://learn.microsoft.com/en-us/windows-hardware/drivers/audio/ksproperty-oneshot-reconnect>
//! and `.../ksproperty-oneshot-disconnect`, read 2026-12-06). So only a device with an audio
//! endpoint can be connected or disconnected here, and the OS connection event confirms it.

use crate::error::WinError;

/// Why a device that is not an audio device cannot be connected or disconnected on Windows, as a
/// sentence fragment (`TransportError::Unsupported`). Front ends compare against it to show their
/// own copy (design/mock/NOTES.md, gap G119).
pub const AUDIO_ONLY: &str = "Windows lets apps connect only Bluetooth audio devices";

/// `BluetoothMajorClass::AudioVideo`.
///
/// derived-doc: <https://learn.microsoft.com/en-us/uwp/api/windows.devices.bluetooth.bluetoothmajorclass>
/// (read 2026-12-06): Miscellaneous 0, Computer 1, Phone 2, `NetworkAccessPoint` 3, `AudioVideo` 4,
/// Peripheral 5, Imaging 6, Wearable 7, Toy 8, Health 9.
const MAJOR_AUDIO_VIDEO: i32 = 4;

/// One Core Audio endpoint (render or capture, in any state), as the matching needs it: the
/// container of the device it belongs to, and the id of the kernel-streaming filter it is
/// connected to. Either is `None` when Windows did not give it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioEndpoint {
    /// `PKEY_Device_ContainerId`, as `GUID::to_u128`.
    pub container: Option<u128>,
    /// The filter's device id (`IDeviceTopology::GetDeviceId` of the connected part).
    pub filter: Option<String>,
}

/// The filters to send a one-shot property to, for one device.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Plan {
    /// Each filter of the device's endpoints once, sorted (a headset's A2DP and hands-free
    /// endpoints sit on different filters; render and capture of one profile share one).
    pub filters: Vec<String>,
    /// The device's endpoints whose filter could not be read.
    pub unreadable: usize,
}

/// The filters of the endpoints whose container is `container`.
#[must_use]
pub fn plan(container: u128, endpoints: Vec<AudioEndpoint>) -> Plan {
    let mut out = Plan::default();
    for endpoint in endpoints {
        if endpoint.container != Some(container) {
            continue;
        }
        match endpoint.filter {
            Some(filter) => out.filters.push(filter),
            None => out.unreadable = out.unreadable.saturating_add(1),
        }
    }
    out.filters.sort_unstable();
    out.filters.dedup();
    out
}

/// `BluetoothMajorClass::Miscellaneous`, which is also what a class Windows has not read looks
/// like (see [`MAJOR_AUDIO_VIDEO`] for the source).
const MAJOR_MISCELLANEOUS: i32 = 0;

/// Whether a device with this major class may be an audio device. An unread class (`None`) and
/// Miscellaneous (0, which an unknown class reads as) are not taken as "not audio": that would be
/// a guess.
#[must_use]
pub fn may_be_audio(major_class: Option<i32>) -> bool {
    major_class.is_none_or(|major| major == MAJOR_AUDIO_VIDEO || major == MAJOR_MISCELLANEOUS)
}

/// What the answers of the filters (`sent`, one per filter of the [`Plan`]) mean for the request.
///
/// One filter that took the property is enough: the driver made its attempt, and the OS event
/// will say whether it worked. With no filter at all, the device is refused as
/// [`WinError::NotAudio`] only when nothing hints that it is one: no endpoint of it was found,
/// and its class is read and is neither audio nor Miscellaneous. Otherwise Windows has lost track of its audio side
/// ([`WinError::NoAudioEndpoint`]).
///
/// # Errors
/// The first filter's error when every filter refused; `NoAudioEndpoint` or `NotAudio` as above.
pub fn outcome(
    sent: &[Result<(), WinError>],
    unreadable: usize,
    may_be_audio: bool,
) -> Result<(), WinError> {
    if sent.iter().any(Result::is_ok) {
        return Ok(());
    }
    if let Some(Err(first)) = sent.first() {
        return Err(*first);
    }
    if unreadable > 0 || may_be_audio {
        Err(WinError::NoAudioEndpoint)
    } else {
        Err(WinError::NotAudio)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEADSET: u128 = 0x1111_2222_3333_4444_5555_6666_7777_8888;
    const OTHER: u128 = 0x9999_aaaa_bbbb_cccc_dddd_eeee_ffff_0000;

    fn endpoint(container: Option<u128>, filter: Option<&str>) -> AudioEndpoint {
        AudioEndpoint {
            container,
            filter: filter.map(str::to_owned),
        }
    }

    #[test]
    fn plan_keeps_each_filter_of_the_device_once() {
        // Our own test data: the ids are placeholders, not real device paths.
        let endpoints = vec![
            endpoint(Some(HEADSET), Some("hfp")),
            endpoint(Some(HEADSET), Some("a2dp")),
            endpoint(Some(HEADSET), Some("hfp")),
            endpoint(Some(OTHER), Some("speakers")),
            endpoint(None, Some("virtual")),
        ];
        assert_eq!(
            plan(HEADSET, endpoints),
            Plan {
                filters: vec!["a2dp".to_owned(), "hfp".to_owned()],
                unreadable: 0,
            }
        );
    }

    #[test]
    fn plan_counts_the_device_endpoints_whose_filter_is_unread() {
        let endpoints = vec![
            endpoint(Some(HEADSET), None),
            endpoint(Some(OTHER), None),
            endpoint(Some(HEADSET), Some("a2dp")),
        ];
        assert_eq!(
            plan(HEADSET, endpoints),
            Plan {
                filters: vec!["a2dp".to_owned()],
                unreadable: 1,
            }
        );
        assert_eq!(plan(HEADSET, Vec::new()), Plan::default());
    }

    #[test]
    fn only_a_read_class_that_is_not_audio_says_not_audio() {
        // derived-doc: BluetoothMajorClass (see MAJOR_AUDIO_VIDEO): Miscellaneous 0, Phone 2,
        // AudioVideo 4, Peripheral 5, Wearable 7.
        assert!(may_be_audio(Some(4)));
        assert!(may_be_audio(None));
        assert!(may_be_audio(Some(0)), "0 is also an unread class");
        assert!(!may_be_audio(Some(7)));
        assert!(!may_be_audio(Some(5)));
        assert!(!may_be_audio(Some(2)));
    }

    #[test]
    fn one_filter_that_took_the_property_is_an_attempt() {
        let busy = Err(WinError::Hresult(0x8007_0015));
        assert_eq!(outcome(&[busy, Ok(())], 0, true), Ok(()));
        assert_eq!(outcome(&[Ok(())], 3, false), Ok(()));
    }

    #[test]
    fn every_filter_refused_answers_the_first_refusal() {
        let first = WinError::Hresult(0x8007_0015);
        let second = WinError::Timeout;
        assert_eq!(outcome(&[Err(first), Err(second)], 0, true), Err(first));
    }

    #[test]
    fn no_filter_is_not_audio_only_when_nothing_hints_at_audio() {
        assert_eq!(outcome(&[], 0, false), Err(WinError::NotAudio));
        assert_eq!(outcome(&[], 0, true), Err(WinError::NoAudioEndpoint));
        assert_eq!(outcome(&[], 1, false), Err(WinError::NoAudioEndpoint));
    }
}
