//! What Linux's own drivers report about a headset's battery (`/sys/class/power_supply`).
//!
//! When a driver has a level, the headset is not asked for it a second time. The files are not taken
//! at face value, because the drivers put placeholders in them:
//!
//! - `hid-steelseries-arctis` says 100 before its first reading and while the headset is off; only
//!   `status` then says "Unknown".
//! - It also turns the five steps of a Nova 7 into 0, 25, 50, 75 and 100, and `hid-logitech-hidpp`
//!   works out its percentage from the voltage. Neither is a percentage the headset gave, so both
//!   become words again here.
//! - For an Arctis Nova 5X it takes the byte that the maker's description and `HeadsetControl` call unused
//!   (`steelseries_arctis_nova_parse_status`), so its level for one is not used.
//! - `hid-corsair-void` passes on a level that is about 54 too high while charging.
//!
//! Read in torvalds/linux c912c0c (7.4 development), `drivers/hid`.

use super::models::Family;
use super::{BatteryReport, Charge, ChargeWord};

/// The files of one power supply, as text without the line end. `None`: missing or not readable.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PowerSupply<'a> {
    /// `status`.
    pub status: Option<&'a str>,
    /// `capacity`.
    pub capacity: Option<&'a str>,
    /// `online`.
    pub online: Option<&'a str>,
    /// `present`.
    pub present: Option<&'a str>,
}

/// The level a driver has for a headset of `family`. `None` when it has none we can rely on; the
/// dongle is then asked.
#[must_use]
pub fn battery(family: Family, supply: PowerSupply<'_>) -> Option<BatteryReport> {
    if supply.online == Some("0") || supply.present == Some("0") {
        return None;
    }
    let charging = match supply.status? {
        "Charging" => true,
        "Discharging" | "Full" | "Not charging" => false,
        _ => return None,
    };
    let percent: u8 = supply.capacity?.parse().ok().filter(|p| *p <= 100)?;
    let charge = match family {
        Family::NovaSteps => Charge::Word(match percent {
            0 => ChargeWord::Critical,
            25 => ChargeWord::Low,
            50 => ChargeWord::Medium,
            75 => ChargeWord::High,
            100 => ChargeWord::Full,
            _ => return None,
        }),
        Family::HidPp | Family::CorsairVoid if charging => Charge::NotKnownWhileCharging,
        Family::HidPp => Charge::Word(match percent {
            0..=9 => ChargeWord::Critical,
            10..=24 => ChargeWord::Low,
            25..=59 => ChargeWord::Medium,
            _ => ChargeWord::High,
        }),
        Family::NovaFive => return None,
        Family::NovaPercent
        | Family::CorsairVoid
        | Family::CloudTwo
        | Family::CloudThreeS
        | Family::CloudThree
        | Family::CloudAlpha => Charge::Percent(percent),
    };
    Some(BatteryReport::Level {
        charge,
        charging: Some(charging),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(family: Family, status: &str, capacity: &str) -> Option<BatteryReport> {
        battery(
            family,
            PowerSupply {
                status: Some(status),
                capacity: Some(capacity),
                ..PowerSupply::default()
            },
        )
    }

    const fn level(charge: Charge, charging: bool) -> BatteryReport {
        BatteryReport::Level {
            charge,
            charging: Some(charging),
        }
    }

    // derived-doc: torvalds/linux c912c0c hid-steelseries-arctis.c L232-L256 and L761-L763 against
    // Sapd/HeadsetControl 580e62d steelseries_arctis_nova_5.hpp L194-L225.
    #[test]
    fn the_level_of_a_nova_5_is_asked_of_its_dongle() {
        assert_eq!(read(Family::NovaFive, "Discharging", "9"), None);
    }

    // derived-upstream: torvalds/linux c912c0c hid-steelseries-arctis.c, `steelseries_battery_register`
    // (capacity 100 "while waiting for the first info") and `steelseries_battery_get_property`.
    #[test]
    fn the_placeholder_of_a_headset_that_is_off_is_not_100_percent() {
        assert_eq!(read(Family::NovaPercent, "Unknown", "100"), None);
        assert_eq!(
            read(Family::NovaPercent, "Discharging", "100"),
            Some(level(Charge::Percent(100), false))
        );
    }

    // derived-upstream: as above, `steelseries_map_capacity(data[2], 0, 4)`.
    #[test]
    fn steps_are_words_again() {
        assert_eq!(
            read(Family::NovaSteps, "Discharging", "75"),
            Some(level(Charge::Word(ChargeWord::High), false))
        );
        assert_eq!(
            read(Family::NovaSteps, "Charging", "0"),
            Some(level(Charge::Word(ChargeWord::Critical), true))
        );
        assert_eq!(read(Family::NovaSteps, "Discharging", "60"), None);
    }

    // derived-upstream: as above, hid-logitech-hidpp.c `hidpp20_map_adc_measurement_1f20_capacity` and
    // hid-corsair-void.c:20-22 ("~54 higher than reality when charging").
    #[test]
    fn levels_worked_out_or_wrong_while_charging_are_not_passed_on() {
        assert_eq!(
            read(Family::HidPp, "Discharging", "43"),
            Some(level(Charge::Word(ChargeWord::Medium), false))
        );
        assert_eq!(
            read(Family::HidPp, "Charging", "90"),
            Some(level(Charge::NotKnownWhileCharging, true))
        );
        assert_eq!(
            read(Family::CorsairVoid, "Charging", "100"),
            Some(level(Charge::NotKnownWhileCharging, true))
        );
        assert_eq!(
            read(Family::CorsairVoid, "Discharging", "62"),
            Some(level(Charge::Percent(62), false))
        );
    }

    #[test]
    fn missing_wrong_and_absent_batteries_have_no_level() {
        for (status, capacity) in [("Discharging", "101"), ("Discharging", ""), ("", "50")] {
            assert_eq!(read(Family::CorsairVoid, status, capacity), None);
        }
        assert_eq!(battery(Family::CorsairVoid, PowerSupply::default()), None);
        let good = PowerSupply {
            status: Some("Discharging"),
            capacity: Some("50"),
            online: Some("1"),
            present: Some("1"),
        };
        assert!(battery(Family::CorsairVoid, good).is_some());
        for off in [
            PowerSupply {
                online: Some("0"),
                ..good
            },
            PowerSupply {
                present: Some("0"),
                ..good
            },
        ] {
            assert_eq!(battery(Family::CorsairVoid, off), None);
        }
    }
}
