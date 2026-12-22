//! Replies of the `SteelSeries` Arctis Nova 7 family and the Arctis 7+.
//!
//! The interface numbers no reports, so a reply starts with the command it answers.

use super::models::Family;
use super::{Balance, BatteryReport, Charge, ChargeWord, Invalid, percent};

/// What a status reply (`B0`) says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Status {
    /// The battery, or that the headset is off.
    pub battery: Result<BatteryReport, Invalid>,
    /// The game and chat dial. `None` when it is not in the reply or the headset is off: the dongle
    /// then still repeats the last position.
    pub balance: Option<Balance>,
}

/// Reads a status reply. `None` when `bytes` is another report.
#[must_use]
pub fn status(family: Family, bytes: &[u8]) -> Option<Status> {
    let [0xB0, connection, level, charging, rest @ ..] = bytes else {
        return None;
    };
    let battery = match connection {
        3 => level_of(family, *level, *charging),
        1 | 2 => Ok(BatteryReport::HeadsetOff),
        // 0 is "never paired" in the maker's words, and an owner's Arctis 7+ was on with it.
        _ => Ok(BatteryReport::NotReported),
    };
    let balance = match (connection, rest) {
        (3, [game @ 0..=100, chat @ 0..=100, ..]) => Some(Balance {
            game: *game,
            chat: *chat,
        }),
        _ => None,
    };
    Some(Status { battery, balance })
}

fn level_of(family: Family, level: u8, charging: u8) -> Result<BatteryReport, Invalid> {
    let charge = if family == Family::NovaSteps {
        Charge::Word(match level {
            0 => ChargeWord::Critical,
            1 => ChargeWord::Low,
            2 => ChargeWord::Medium,
            3 => ChargeWord::High,
            4 => ChargeWord::Full,
            raw => {
                return Err(Invalid {
                    what: "battery level",
                    raw: u16::from(raw),
                });
            }
        })
    } else {
        percent(level)?
    };
    Ok(BatteryReport::Level {
        charge,
        // 1 charging, 2 plugged in and not charging, 3 on battery; 0 is "not known".
        charging: match charging {
            1 => Some(true),
            2 | 3 => Some(false),
            _ => None,
        },
    })
}

/// The sidetone level (0 to 3) in an audio settings reply (`20`). `None` for another report.
#[must_use]
pub fn sidetone(bytes: &[u8]) -> Option<Result<u8, Invalid>> {
    let [0x20, _mic_volume, level, _limiter, ..] = bytes else {
        return None;
    };
    Some(if *level <= 3 {
        Ok(*level)
    } else {
        Err(Invalid {
            what: "sidetone level",
            raw: u16::from(*level),
        })
    })
}

/// The power-off timer in minutes (0 is never) in a power settings reply (`A0`). `None` for another
/// report.
#[must_use]
pub fn power_off(bytes: &[u8]) -> Option<u8> {
    match bytes {
        [0xA0, minutes, _, ..] => Some(*minutes),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ON: Option<bool> = Some(true);
    const NO: Option<bool> = Some(false);

    const fn level(charge: Charge, charging: Option<bool>) -> BatteryReport {
        BatteryReport::Level { charge, charging }
    }

    // observed: SteelSeries Arctis Nova 7 (22A1), firmware not recorded, Linux, 2026-09-06, an owner's
    // hid-recorder capture quoted in elegos/Linux-Arctis-Manager ce07325
    // daemon/device-configs/nova_7_gen2.yaml (`unnumbered_reports`): connected, 100 %, on battery, dial at 99 and 100.
    #[test]
    fn a_real_nova_7_status() {
        let s = status(
            Family::NovaPercent,
            &[0xB0, 0x03, 0x64, 0x03, 0x63, 0x64, 0, 0, 1, 0],
        )
        .unwrap();
        assert_eq!(s.battery, Ok(level(Charge::Percent(100), NO)));
        assert_eq!(
            s.balance,
            Some(Balance {
                game: 99,
                chat: 100
            })
        );
    }

    // derived-upstream: torvalds/linux c912c0c hid-steelseries-arctis.c
    // `steelseries_arctis_nova_7_parse_status` (03 connected, five
    // steps, 01 charging); the connection and charging words, Linux-Arctis-Manager ce07325
    // base_arctis_nova_7.yaml `transforms`
    #[test]
    fn the_first_firmware_reports_steps_never_a_percentage() {
        let read = |bytes: &[u8]| status(Family::NovaSteps, bytes).unwrap().battery;
        for (step, word) in [
            (0, ChargeWord::Critical),
            (1, ChargeWord::Low),
            (2, ChargeWord::Medium),
            (3, ChargeWord::High),
            (4, ChargeWord::Full),
        ] {
            assert_eq!(read(&[0xB0, 3, step, 3]), Ok(level(Charge::Word(word), NO)));
            assert_eq!(read(&[0xB0, 3, step, 1]), Ok(level(Charge::Word(word), ON)));
        }
        assert_eq!(
            read(&[0xB0, 3, 5, 3]),
            Err(Invalid {
                what: "battery level",
                raw: 5
            })
        );
        assert_eq!(
            read(&[0xB0, 3, 2, 0]),
            Ok(level(Charge::Word(ChargeWord::Medium), None))
        );
    }

    // derived-upstream: as above. The level byte of a headset that is off is an old one.
    #[test]
    fn a_headset_that_is_off_has_no_level_and_no_balance() {
        for (connection, expected) in [
            (0, BatteryReport::NotReported),
            (1, BatteryReport::HeadsetOff),
            (2, BatteryReport::HeadsetOff),
            (9, BatteryReport::NotReported),
        ] {
            let s = status(
                Family::NovaPercent,
                &[0xB0, connection, 87, 3, 100, 100, 0, 0],
            )
            .unwrap();
            assert_eq!((s.battery, s.balance), (Ok(expected), None));
        }
    }

    // derived-upstream: HeadsetControl daba7f2 steelseries_arctis_nova_7.hpp:207-223 (level in byte 2 of
    // the answer to 20); Linux-Arctis-Manager ce07325 base_arctis_nova_7_gen2.yaml:88-107.
    #[test]
    fn settings_replies() {
        assert_eq!(sidetone(&[0x20, 7, 2, 0, 0]), Some(Ok(2)));
        assert_eq!(
            sidetone(&[0x20, 7, 4, 0]),
            Some(Err(Invalid {
                what: "sidetone level",
                raw: 4
            }))
        );
        // Linux-Arctis-Manager ce07325 nova_7_gen2.yaml: other reports arrive on the same interface.
        assert_eq!(sidetone(&[0xB0, 3, 2, 3]), None);
        assert_eq!(sidetone(&[0x20, 7, 2]), None);
        // observed on a sibling (Arctis Nova 5): Arctis-Sound-Manager 4da851b
        // tests/test_settings_readback.py:191, 30 minutes.
        assert_eq!(power_off(&[0xA0, 0x1E, 0x0A, 0, 0]), Some(30));
        assert_eq!(power_off(&[0xA0, 0x1E]), None);
        assert_eq!(power_off(&[0x20, 0x1E, 0]), None);
    }

    #[test]
    fn short_or_other_reports_are_not_a_status() {
        for bytes in [&[][..], &[0xB0], &[0xB0, 3, 50], &[0xB7, 50, 0, 0]] {
            assert_eq!(status(Family::NovaPercent, bytes), None);
        }
        let s = status(Family::NovaPercent, &[0xB0, 3, 50, 3, 101, 0]).unwrap();
        assert_eq!(s.balance, None);
    }
}
