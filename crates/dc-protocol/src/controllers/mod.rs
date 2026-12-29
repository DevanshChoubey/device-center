//! Game controllers: their battery, and nothing else.
//!
//! Most of what a controller sends is what is pressed. [`listen::told`] looks at the battery byte of a report and at
//! what tells the report's form; it never looks at a button or a stick, and gives nothing of them back. Two makers'
//! receivers have a control interface of their own, which carries a question for the battery: [`ask`] is the guard for
//! it, with one question for each and nothing else.
//!
//! Which controllers, and where each fact is from: `docs/controller-id-audit.md`. No code was copied from any of them.

pub mod ask;
pub mod listen;
pub mod models;

use dc_core::Percent;
use dc_core::peripheral::{Charge, Level};

/// What a controller, or the system for it, tells of its battery.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Told {
    /// A level.
    Level {
        /// How full it is, as exactly as it is told.
        charge: Charge,
        /// Whether it is charging, if it is told.
        charging: Option<bool>,
    },
    /// The controller is there and its level is not known.
    NotKnown(Why),
}

/// Why the level of a controller that is there is not known.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Why {
    /// It sends its short reports, which have no battery. It sends the full ones only after a program has asked for
    /// them, which changes how it works, so Device Center does not.
    ShortReports,
    /// It reports a fault of the battery or of charging in place of a level.
    Fault,
    /// It reports something that is no level.
    NoLevel,
    /// Controllers of other makers are known to give a level that never changes.
    NotTrusted,
    /// Other makers' controllers have the same id, and some of them give a level that never changes.
    SharedId,
}

fn percent(value: u8, charging: Option<bool>) -> Told {
    Percent::new(value).map_or(Told::NotKnown(Why::NoLevel), |p| Told::Level {
        charge: Charge::Percent(p),
        charging,
    })
}

const fn word(level: Level, charging: Option<bool>) -> Told {
    Told::Level {
        charge: Charge::Level(level),
        charging,
    }
}

/// A battery level in the four words of Windows' `XInput`, for a controller with the USB ids `(vendor, product)`; `None`
/// when `XInput` has no controller there, knows nothing of it yet, or calls it wired: then the level says nothing, and
/// most of those have no battery at all.
///
/// derived-doc: Microsoft, "`XINPUT_BATTERY_INFORMATION` structure (xinput.h)": type 0 disconnected, 1 wired, 2 alkaline,
/// 3 nickel metal hydride, 255 unknown; level 0 empty, 1 low, 2 medium, 3 full, "only valid for wireless, connected
/// devices, with known battery types". Read as the header of windows-rs 0.62 has them, 2026-12-28.
///
/// derived-upstream: DillanCidral/Joule 0c6d1ffc, `Providers/XInputProvider.cs`: the receiver of an 8BitDo Ultimate 2C
/// always says wired and full. `BigTiger12688/BatteryHub` 7d0be89e, `windows_devices/controllers.rs`: what copies an Xbox
/// 360 controller can give one level for ever. So only Microsoft's own wireless ids count.
#[must_use]
pub fn from_xinput(ids: Option<(u16, u16)>, kind: u8, level: u8) -> Option<Told> {
    const MICROSOFT: u16 = 0x045E;
    /// The Xbox 360 controller with a cable, which has no battery and which others copy.
    const WIRED_360: u16 = 0x028E;
    match kind {
        2 | 3 => {
            let trusted = ids.is_some_and(|(v, p)| v == MICROSOFT && p != WIRED_360);
            if !trusted {
                return Some(Told::NotKnown(Why::NotTrusted));
            }
            let level = match level {
                0 => Level::Critical,
                1 => Level::Low,
                2 => Level::Normal,
                3 => Level::Full,
                _ => return Some(Told::NotKnown(Why::NoLevel)),
            };
            Some(word(level, None))
        }
        _ => None,
    }
}

/// A battery level that the system itself keeps for a Bluetooth device, 0 to 100. 0 is not taken: a device that was
/// never read has it too.
#[must_use]
pub fn from_system(value: u8) -> Told {
    if value == 0 {
        Told::NotKnown(Why::NoLevel)
    } else {
        percent(value, None)
    }
}

/// What macOS tells: `thousandths` of a full battery, and its state (-1 unknown, 0 discharging, 1 charging, 2 full).
///
/// derived-doc: Apple, `GCDeviceBattery` and `GCDeviceBatteryState`: "the battery level, from 0.0 to 1.0"; as the
/// bindings objc2-game-controller 0.3.2 have them, read 2026-12-28. The level "defaults to 0", so 0 is
/// not taken for one, and none is with an unknown state.
#[must_use]
pub fn from_mac(thousandths: u16, state: isize) -> Told {
    let charging = match state {
        0 | 2 => Some(false),
        1 => Some(true),
        _ => return Told::NotKnown(Why::NoLevel),
    };
    match u8::try_from(thousandths.saturating_add(5) / 10) {
        Ok(p) if p > 0 => percent(p, charging),
        Ok(_) | Err(_) => Told::NotKnown(Why::NoLevel),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(value: u8) -> Charge {
        Charge::Percent(Percent::new(value).unwrap())
    }

    // derived-doc: the four levels of `XINPUT_BATTERY_INFORMATION`. "Medium" is not a percentage and does not become one.
    #[test]
    fn xinput_gives_a_word_and_only_for_microsofts_own_wireless_controllers() {
        let adapter = Some((0x045E, 0x0B12));
        for (raw, level) in [
            (0, Level::Critical),
            (1, Level::Low),
            (2, Level::Normal),
            (3, Level::Full),
        ] {
            for kind in [2, 3] {
                assert_eq!(from_xinput(adapter, kind, raw), Some(word(level, None)));
            }
        }
        assert_eq!(
            from_xinput(adapter, 2, 4),
            Some(Told::NotKnown(Why::NoLevel))
        );
    }

    // derived-upstream: Joule 0c6d1ffc: the 8BitDo Ultimate 2C (2DC8:310A) says wired and full by its receiver.
    #[test]
    fn xinput_wired_full_is_never_a_level() {
        for ids in [Some((0x2DC8, 0x310A)), Some((0x045E, 0x02FF)), None] {
            assert_eq!(from_xinput(ids, 1, 3), None);
        }
    }

    #[test]
    fn xinput_levels_of_other_makers_copies_and_unknown_ids_are_not_shown() {
        for ids in [
            Some((0x2DC8, 0x310B)),
            Some((0x3537, 0x1004)),
            Some((0x045E, 0x028E)),
            None,
        ] {
            assert_eq!(
                from_xinput(ids, 3, 2),
                Some(Told::NotKnown(Why::NotTrusted))
            );
        }
    }

    #[test]
    fn xinput_says_nothing_of_an_empty_slot_or_an_unknown_battery() {
        for kind in [0, 4, 255] {
            assert_eq!(from_xinput(Some((0x045E, 0x0B12)), kind, 3), None);
        }
    }

    #[test]
    fn a_system_level_is_a_percentage_from_1_to_100() {
        let level = |v| Told::Level {
            charge: p(v),
            charging: None,
        };
        assert_eq!(from_system(1), level(1));
        assert_eq!(from_system(100), level(100));
        for wrong in [0, 101, 255] {
            assert_eq!(from_system(wrong), Told::NotKnown(Why::NoLevel));
        }
    }

    #[test]
    fn a_mac_level_needs_a_known_state() {
        let told = |charge, charging| Told::Level {
            charge,
            charging: Some(charging),
        };
        assert_eq!(from_mac(550, 0), told(p(55), false));
        assert_eq!(from_mac(546, 1), told(p(55), true));
        assert_eq!(from_mac(1000, 2), told(p(100), false));
        assert_eq!(from_mac(0, 0), Told::NotKnown(Why::NoLevel));
        assert_eq!(from_mac(700, -1), Told::NotKnown(Why::NoLevel));
        assert_eq!(from_mac(1100, 1), Told::NotKnown(Why::NoLevel));
        assert_eq!(from_mac(u16::MAX, 1), Told::NotKnown(Why::NoLevel));
    }
}
