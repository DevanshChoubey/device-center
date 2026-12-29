//! Replies of the `HyperX` headsets under HP's vendor id: Cloud II, Cloud III S, Cloud III and Cloud Alpha
//! Wireless.

use super::{Charge, Invalid, percent};

/// A setting that is off (0) or on (1).
fn on_off(raw: u8) -> Result<u8, Invalid> {
    if raw <= 1 {
        Ok(raw)
    } else {
        Err(Invalid {
            what: "sidetone",
            raw: u16::from(raw),
        })
    }
}

/// The Cloud II Wireless: `06 FF BB`, the command, then its value.
pub mod cloud_two {
    use super::{Charge, Invalid, on_off, percent};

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

    /// The sidetone: 0 off, 1 on.
    #[must_use]
    pub fn sidetone(bytes: &[u8]) -> Option<Result<u8, Invalid>> {
        value(0x06, bytes)?.first().map(|v| on_off(*v))
    }
}

/// The Cloud III S Wireless: `0C 02 03 01 00`, the command, then its value.
pub mod cloud_three {
    use super::{Charge, Invalid, on_off, percent};

    fn value(command: u8, bytes: &[u8]) -> Option<u8> {
        match bytes {
            [0x0C, 0x02, 0x03, 0x01, _, c, value, ..] if *c == command => Some(*value),
            _ => None,
        }
    }

    /// The sidetone (0 off, 1 on) it answers when it is asked.
    #[must_use]
    pub fn sidetone(bytes: &[u8]) -> Option<Result<u8, Invalid>> {
        value(0x16, bytes).map(on_off)
    }

    /// The power-off timer in minutes; 0 is never. It says seconds, and [`Invalid`] is a time that is no whole
    /// number of minutes or longer than any that is offered: one version of the maker's app wrote almost nine
    /// hours for "never".
    #[must_use]
    pub fn power_off(bytes: &[u8]) -> Option<Result<u8, Invalid>> {
        let [0x0C, 0x02, 0x03, 0x01, _, 0x4B, high, low, ..] = bytes else {
            return None;
        };
        let seconds = u16::from_be_bytes([*high, *low]);
        let whole = seconds.checked_rem(60) == Some(0);
        let minutes = seconds.checked_div(60).and_then(|m| u8::try_from(m).ok());
        Some(minutes.filter(|_| whole).ok_or(Invalid {
            what: "power-off time in seconds",
            raw: seconds,
        }))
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

/// The Cloud III Wireless: `66`, the command, then its value.
pub mod cloud_three_wireless {
    use super::{Charge, Invalid, on_off, percent};

    fn value(command: u8, bytes: &[u8]) -> Option<&[u8]> {
        match bytes {
            [0x66, c, rest @ ..] if *c == command => Some(rest),
            _ => None,
        }
    }

    /// Whether the headset is connected to the dongle. The dongle answers every other question for one that
    /// is off too, with zeros. The inner value is `None` for a state we do not know.
    #[must_use]
    pub fn connected(bytes: &[u8]) -> Option<Option<bool>> {
        value(0x82, bytes)?.first().map(|v| match v {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        })
    }

    /// The battery level. The inner value is `None` when voltage and level are 0: the headset is off.
    #[must_use]
    pub fn battery(bytes: &[u8]) -> Option<Option<Result<Charge, Invalid>>> {
        match value(0x89, bytes)? {
            [0, 0, 0, ..] => Some(None),
            [_, _, level, ..] => Some(Some(percent(*level))),
            _ => None,
        }
    }

    /// Whether it is charging: 0 no, 1 yes, 2 full. The inner value is `None` for any other.
    #[must_use]
    pub fn charging(bytes: &[u8]) -> Option<Option<bool>> {
        value(0x8A, bytes)?.first().map(|v| match v {
            0 | 2 => Some(false),
            1 => Some(true),
            _ => None,
        })
    }

    /// The sidetone: 0 off, 1 on.
    #[must_use]
    pub fn sidetone(bytes: &[u8]) -> Option<Result<u8, Invalid>> {
        value(0x84, bytes)?.first().map(|v| on_off(*v))
    }

    /// The sidetone the headset itself says it took. The dongle repeats a change at once; this comes later.
    #[must_use]
    pub fn sidetone_changed(bytes: &[u8]) -> Option<Result<u8, Invalid>> {
        value(0x09, bytes)?.first().map(|v| on_off(*v))
    }

    /// The power-off timer in minutes; 0 is never.
    #[must_use]
    pub fn power_off(bytes: &[u8]) -> Option<u8> {
        value(0x85, bytes)?.first().copied()
    }

    /// The power-off timer the headset itself says it took, as [`sidetone_changed`].
    #[must_use]
    pub fn power_off_changed(bytes: &[u8]) -> Option<u8> {
        value(0x02, bytes)?.first().copied()
    }
}

/// The Cloud Alpha Wireless: `21 BB`, the command, then its value.
pub mod cloud_alpha {
    use super::{Charge, Invalid, percent};

    fn value(command: u8, bytes: &[u8]) -> Option<u8> {
        match bytes {
            [0x21, 0xBB, c, value, ..] if *c == command => Some(*value),
            _ => None,
        }
    }

    /// Whether the headset is connected to the dongle: 2 is on, 1 off. The inner value is `None` for any
    /// other.
    #[must_use]
    pub fn connected(bytes: &[u8]) -> Option<Option<bool>> {
        value(0x03, bytes).map(|v| match v {
            1 => Some(false),
            2 => Some(true),
            _ => None,
        })
    }

    /// The battery level.
    #[must_use]
    pub fn battery(bytes: &[u8]) -> Option<Result<Charge, Invalid>> {
        value(0x0B, bytes).map(percent)
    }

    /// Whether it is charging. The inner value is `None` for a state we do not know.
    #[must_use]
    pub fn charging(bytes: &[u8]) -> Option<Option<bool>> {
        value(0x0C, bytes).map(|v| match v {
            0 | 2 => Some(false),
            1 => Some(true),
            _ => None,
        })
    }

    /// The power-off timer in minutes; 0 is never.
    #[must_use]
    pub fn power_off(bytes: &[u8]) -> Option<u8> {
        value(0x07, bytes)
    }

    /// Whether the voice prompts are on. The inner error is a value that is neither.
    #[must_use]
    pub fn voice_prompts(bytes: &[u8]) -> Option<Result<u8, Invalid>> {
        value(0x09, bytes).map(|v| {
            (v <= 1).then_some(v).ok_or(Invalid {
                what: "voice prompts",
                raw: u16::from(v),
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // derived-doc: LennardKittner/HyperHeadset 4575766 cloud_ii_wireless_dts.rs L128-L142 and
    // lbkeppler/lowerx a427271 README.md L78 (`06` asks, the value follows).
    #[test]
    fn cloud_two_sidetone() {
        let r = |v| [0x06, 0xFF, 0xBB, 0x06, v, 0];
        assert_eq!(cloud_two::sidetone(&r(1)), Some(Ok(1)));
        assert_eq!(cloud_two::sidetone(&r(0)), Some(Ok(0)));
        assert!(cloud_two::sidetone(&r(9)).unwrap().is_err());
        assert_eq!(cloud_two::sidetone(&[0x06, 0xFF, 0xBB, 0x21, 1]), None);
    }

    // derived-doc: Tomlacko/cloud3s-web-control 033125c docs/PROTOCOL.md L82-L102 (`4B`: seconds, high byte
    // first; 7AC0 is an old "never") and GabrielRoncari/Hyperx-LINUX a4800a8 docs/devices/cloud3s.md L39-L42
    // (a real one: 45 minutes read back).
    #[test]
    fn cloud_three_s_settings_it_is_asked_for() {
        let r = |c, high, low| [0x0C, 0x02, 0x03, 0x01, 0, c, high, low];
        assert_eq!(cloud_three::sidetone(&r(0x16, 1, 0)), Some(Ok(1)));
        assert!(cloud_three::sidetone(&r(0x16, 7, 0)).unwrap().is_err());
        assert_eq!(cloud_three::sidetone(&r(0x14, 1, 0)), None);
        let timer = |high, low| cloud_three::power_off(&r(0x4B, high, low)).unwrap();
        assert_eq!(timer(0x04, 0xB0), Ok(20));
        assert_eq!(timer(0x0A, 0x8C), Ok(45));
        assert_eq!(timer(0, 0), Ok(0));
        for (high, low) in [(0x7A, 0xC0), (0x02, 0x59)] {
            assert!(timer(high, low).is_err());
        }
        assert_eq!(cloud_three::power_off(&r(0x4A, 4, 0xB0)), None);
    }

    // observed: HyperX Cloud III Wireless (05B7), headset firmware 3.1.0.9, Linux, 2026-11-17 and 26:
    // 0zLloen/headset-firmware-re 2d30dba devices/hyperx-cloud-iii-wireless/usb-and-hid.md L126-L134.
    #[test]
    fn a_real_cloud_three_wireless() {
        use cloud_three_wireless::{
            battery, charging, connected, power_off, power_off_changed, sidetone, sidetone_changed,
        };
        assert_eq!(connected(&[0x66, 0x82, 1, 0]), Some(Some(true)));
        assert_eq!(connected(&[0x66, 0x82, 0, 0]), Some(Some(false)));
        assert_eq!(
            battery(&[0x66, 0x89, 0x10, 0x37, 0x55]),
            Some(Some(Ok(Charge::Percent(85))))
        );
        // Off: never 0 %.
        assert_eq!(battery(&[0x66, 0x89, 0, 0, 0]), Some(None));
        assert_eq!(charging(&[0x66, 0x8A, 1, 0]), Some(Some(true)));
        assert_eq!(charging(&[0x66, 0x8A, 0, 0]), Some(Some(false)));
        assert_eq!(charging(&[0x66, 0x8A, 3, 0]), Some(None));
        assert_eq!(sidetone(&[0x66, 0x84, 1, 0]), Some(Ok(1)));
        assert_eq!(sidetone_changed(&[0x66, 0x09, 1, 1]), Some(Ok(1)));
        assert_eq!(power_off(&[0x66, 0x85, 0x0A, 0]), Some(10));
        assert_eq!(power_off_changed(&[0x66, 0x02, 0x14, 0]), Some(20));
        assert_eq!(power_off(&[0x66, 0x02, 0x14, 0]), None);
    }

    // derived-doc: LennardKittner/HyperHeadset 4575766 cloud_alpha_wireless.rs L185-L215; Sapd/HeadsetControl
    // 580e62d hyperx_cloud_alpha_wireless.hpp L56-L118 (off is 1); FedeltaMedia/hyperx-cloud-alpha-battery
    // 4ceafb2 index.js L65-L69; davidsantanaalves/HyperBatteryMonitor 21083dc CloudAlphaWirelessDevice.cs L47-L55.
    #[test]
    fn cloud_alpha_replies() {
        let r = |c, v| [0x21, 0xBB, c, v, 0];
        assert_eq!(cloud_alpha::connected(&r(3, 2)), Some(Some(true)));
        assert_eq!(cloud_alpha::connected(&r(3, 1)), Some(Some(false)));
        assert_eq!(cloud_alpha::connected(&r(3, 9)), Some(None));
        assert_eq!(
            cloud_alpha::battery(&r(0x0B, 45)),
            Some(Ok(Charge::Percent(45)))
        );
        assert!(cloud_alpha::battery(&r(0x0B, 200)).unwrap().is_err());
        assert_eq!(cloud_alpha::charging(&r(0x0C, 1)), Some(Some(true)));
        assert_eq!(cloud_alpha::power_off(&r(7, 20)), Some(20));
        assert_eq!(cloud_alpha::power_off(&r(0x12, 20)), None);
        // observed: the answer of a real one, firmware 41.8 (omarafifi-1/Ungenuity 6004b73, CloudAlphaWirelessDriverTests.cs L20).
        assert_eq!(cloud_alpha::voice_prompts(&r(9, 1)), Some(Ok(1)));
        assert_eq!(cloud_alpha::voice_prompts(&r(9, 0)), Some(Ok(0)));
        assert!(cloud_alpha::voice_prompts(&r(9, 2)).unwrap().is_err());
        assert_eq!(cloud_alpha::voice_prompts(&r(0x13, 1)), None);
    }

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
