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
        Family::NovaSteps | Family::ArctisPro => Charge::Word(match percent {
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
        // The driver for a PRO X 2 has it as discharging in one of the two states that mean charging
        // (torvalds/linux 204d9a6, `hid-logitech-headset.c` L36), so its dongle is asked.
        // It makes a percentage out of the voltage of an Arctis 9, and has no step of a Nova Pro.
        Family::NovaFive
        | Family::Centurion
        | Family::CenturionLater
        | Family::ArctisNine
        | Family::NovaPro
        // No driver is known for these.
        | Family::NovaElite
        | Family::GameBuds
        | Family::AudezeMaxwell
        | Family::Inzone
        | Family::InzoneBuds
        | Family::Razer
        | Family::RazerListening
        | Family::RazerFeature
        | Family::AstroThree
        | Family::AstroFour
        | Family::AstroFive
        | Family::RazerRemote
        | Family::RazerTells => return None,
        Family::NovaPercent
        | Family::CorsairVoid
        | Family::CorsairNew
        | Family::ArctisOne
        | Family::ArctisSeven
        | Family::CloudTwo
        | Family::CloudThreeS
        | Family::CloudThree
        | Family::CloudAlpha => Charge::Percent(percent),
    };
    // These never say it: the driver has "Discharging" while they charge, too.
    let says = !matches!(
        family,
        Family::ArctisOne | Family::ArctisSeven | Family::ArctisPro
    );
    Some(BatteryReport::Level {
        charge,
        charging: says.then_some(charging),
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

    // derived-upstream: torvalds/linux c912c0c hid-steelseries-arctis.c, `steelseries_arctis_pro_wireless_parse_status`
    // (0 to 4 as 0 to 100) and 204d9a6 hid-logitech-headset.c.
    #[test]
    fn an_arctis_pro_has_steps_and_a_pro_x_2_is_asked_itself() {
        assert_eq!(
            read(Family::ArctisPro, "Discharging", "25"),
            Some(BatteryReport::Level {
                charge: Charge::Word(ChargeWord::Low),
                charging: None
            })
        );
        assert_eq!(read(Family::ArctisPro, "Discharging", "26"), None);
        assert_eq!(read(Family::Centurion, "Discharging", "80"), None);
    }

    // derived-upstream: as above, `steelseries_arctis_1_parse_status`, `steelseries_arctis_7_2018_parse_status`:
    // neither sets `battery_charging`.
    #[test]
    fn an_older_arctis_does_not_say_whether_it_charges() {
        for family in [Family::ArctisOne, Family::ArctisSeven] {
            assert_eq!(
                read(family, "Discharging", "64"),
                Some(BatteryReport::Level {
                    charge: Charge::Percent(64),
                    charging: None
                })
            );
            assert_eq!(read(family, "Unknown", "100"), None);
        }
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
