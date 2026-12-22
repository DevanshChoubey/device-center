//! Replies of the `HyperX` Cloud II Wireless (HP's vendor id) and the Cloud III S Wireless.

use super::{Charge, Invalid, percent};

/// The Cloud II Wireless: `06 FF BB`, the command, then its value.
pub mod cloud_two {
    use super::{Charge, Invalid, percent};

    /// The bytes after the command in a reply to `command`. `None` for another report.
    fn value(command: u8, bytes: &[u8]) -> Option<&[u8]> {
        match bytes {
            [0x06, 0xFF, 0xBB, c, rest @ ..] if *c == command => Some(rest),
            _ => None,
        }
    }

    /// The battery level. `None` for another report.
    #[must_use]
    pub fn battery(bytes: &[u8]) -> Option<Result<Charge, Invalid>> {
        value(0x02, bytes)?.get(3).map(|raw| percent(*raw))
    }

    /// Whether it is charging. The inner value is `None` when it reports a charging error or a state
    /// we do not know.
    #[must_use]
    pub fn charging(bytes: &[u8]) -> Option<Option<bool>> {
        value(0x03, bytes)?.first().map(|state| match state {
            1 => Some(true),
            0 | 2 => Some(false),
            _ => None,
        })
    }

    /// The power-off timer in minutes; 0 is never.
    #[must_use]
    pub fn power_off(bytes: &[u8]) -> Option<u8> {
        value(0x07, bytes)?.first().copied()
    }
}

/// The Cloud III S Wireless: `0C 02 03 01 00`, the command, then its value.
pub mod cloud_three {
    use super::{Charge, Invalid, percent};

    fn value(command: u8, bytes: &[u8]) -> Option<u8> {
        match bytes {
            [0x0C, 0x02, 0x03, 0x01, _, c, value, ..] if *c == command => Some(*value),
            _ => None,
        }
    }

    /// Whether the headset is connected to the dongle: 2 is on, 0 off. The inner value is `None` for
    /// any other.
    #[must_use]
    pub fn connected(bytes: &[u8]) -> Option<Option<bool>> {
        value(0x02, bytes).map(|v| match v {
            2 => Some(true),
            0 => Some(false),
            _ => None,
        })
    }

    /// The battery level. The inner value is `None` when the headset is off (`FF`).
    #[must_use]
    pub fn battery(bytes: &[u8]) -> Option<Option<Result<Charge, Invalid>>> {
        value(0x06, bytes).map(|v| (v != 0xFF).then(|| percent(v)))
    }

    /// Whether it is charging. The inner value is `None` for a state we do not know.
    #[must_use]
    pub fn charging(bytes: &[u8]) -> Option<Option<bool>> {
        value(0x48, bytes).map(|v| match v {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        })
    }

    /// The sidetone (0 off, 1 on) in the report the headset sends by itself when it changes.
    #[must_use]
    pub fn sidetone_changed(bytes: &[u8]) -> Option<u8> {
        match bytes {
            [0x0D, _, _, _, 5, on @ (0 | 1), ..] => Some(*on),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // derived-upstream: LennardKittner/HyperHeadset 4575766 src/devices/cloud_ii_wireless_dts.rs
    // `get_event_from_device_response`
    // and old_cloud_2_doc/Headset_protocol.md (level in byte 7; 0 no, 1 charging, 2 full, 3 error);
    // Sapd/HeadsetControl daba7f2 hyperx_cloud_2_wireless.hpp:30-43 has the same places.
    #[test]
    fn cloud_two_replies() {
        let battery = [0x06, 0xFF, 0xBB, 0x02, 0, 0x0F, 0x3C, 71, 0];
        assert_eq!(cloud_two::battery(&battery), Some(Ok(Charge::Percent(71))));
        assert_eq!(cloud_two::charging(&battery), None);
        let mut wrong = battery;
        wrong[7] = 200;
        assert!(cloud_two::battery(&wrong).unwrap().is_err());
        assert_eq!(cloud_two::battery(&battery[..7]), None);
        for (state, expected) in [
            (0, Some(false)),
            (1, Some(true)),
            (2, Some(false)),
            (3, None),
        ] {
            assert_eq!(
                cloud_two::charging(&[0x06, 0xFF, 0xBB, 0x03, state]),
                Some(expected)
            );
        }
        assert_eq!(
            cloud_two::power_off(&[0x06, 0xFF, 0xBB, 0x07, 20]),
            Some(20)
        );
        assert_eq!(cloud_two::power_off(&[0x06, 0xFF, 0xBB, 0x22, 20]), None);
    }

    // derived-upstream: Sapd/HeadsetControl daba7f2 tests/test_hyperx_cloud_3s_wireless.cpp:130 (97 %,
    // 4109 mV, from the contributor's own headset) and hyperx_cloud_3s_wireless.hpp (its header comment);
    // HyperHeadset 4575766 cloud_iii_s_wireless.rs `parse_notification` (05 in byte 4 of report 0D).
    #[test]
    fn cloud_three_replies() {
        let r = |command, value| [0x0C, 0x02, 0x03, 0x01, 0, command, value, 0x10, 0x0D];
        assert_eq!(
            cloud_three::battery(&r(0x06, 0x61)),
            Some(Some(Ok(Charge::Percent(97))))
        );
        assert_eq!(cloud_three::battery(&r(0x06, 0xFF)), Some(None));
        assert_eq!(cloud_three::battery(&r(0x02, 2)), None);
        assert_eq!(cloud_three::connected(&r(0x02, 2)), Some(Some(true)));
        assert_eq!(cloud_three::connected(&r(0x02, 0)), Some(Some(false)));
        assert_eq!(cloud_three::connected(&r(0x02, 7)), Some(None));
        assert_eq!(cloud_three::charging(&r(0x48, 1)), Some(Some(true)));
        assert_eq!(cloud_three::charging(&r(0x48, 9)), Some(None));
        assert_eq!(
            cloud_three::sidetone_changed(&[0x0D, 0, 0, 0, 5, 1]),
            Some(1)
        );
        assert_eq!(cloud_three::sidetone_changed(&[0x0D, 0, 0, 0, 3, 1]), None);
        assert_eq!(cloud_three::sidetone_changed(&[0x0D, 0, 0, 0, 5]), None);
    }
}
