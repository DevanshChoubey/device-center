//! Answers of the base station of the `SteelSeries` Arctis Nova Pro Wireless: report 6, the command, its values.
//!
//! Official: `SteelSeries`' own `base_arctis_nova_pro_wireless.device`, in elegos/Linux-Arctis-Manager 1ccd4e4,
//! `daemon/device-configs/base_arctis_nova_pro_wireless.yaml`. Sapd/HeadsetControl 580e62d,
//! `steelseries_arctis_nova_pro_wireless.hpp`, has the same bytes for what both have.

use super::{BatteryReport, Charge, ChargeWord, Invalid};

/// The minutes behind the numbers 0 to 6 of its timer; 0 is never.
pub const MINUTES: [u8; 7] = [0, 1, 5, 10, 15, 30, 60];

/// Where the values are in an answer, with the report number and the command counted.
const LEVEL: usize = 6;
const TIMER: usize = 12;
const LINK: usize = 14;
const STATE: usize = 15;
const SIDETONE: usize = 18;

fn invalid(what: &'static str, raw: u8) -> Invalid {
    Invalid {
        what,
        raw: u16::from(raw),
    }
}

/// The battery of the headset, not of the one that charges in the base (`B0`). `None` for another report.
#[must_use]
pub fn battery(bytes: &[u8]) -> Option<Result<BatteryReport, Invalid>> {
    let [0x06, 0xB0, ..] = bytes else {
        return None;
    };
    let (level, state) = (*bytes.get(LEVEL)?, *bytes.get(STATE)?);
    let charging = match state {
        1 => return Some(Ok(BatteryReport::HeadsetOff)),
        2 => true,
        4 | 8 => false,
        _ => return Some(Ok(BatteryReport::NotReported)),
    };
    // Eight equal steps are no percentage.
    let word = match level {
        0 => ChargeWord::Critical,
        1 | 2 => ChargeWord::Low,
        3..=5 => ChargeWord::Medium,
        6 | 7 => ChargeWord::High,
        8 => ChargeWord::Full,
        raw => return Some(Err(invalid("battery level", raw))),
    };
    Some(Ok(BatteryReport::Level {
        charge: Charge::Word(word),
        charging: Some(charging),
    }))
}

/// The minutes until it switches off (`B0`). `None` for another report.
#[must_use]
pub fn power_off(bytes: &[u8]) -> Option<Result<u8, Invalid>> {
    let [0x06 | 0x01, 0xB0, ..] = bytes else {
        return None;
    };
    let number = *bytes.get(TIMER)?;
    let minutes = MINUTES.get(usize::from(number)).copied();
    Some(minutes.ok_or(invalid("power-off timer", number)))
}

/// The number of a time, for the change.
#[must_use]
pub fn number(minutes: u8) -> Option<u8> {
    let at = MINUTES.iter().position(|m| *m == minutes)?;
    u8::try_from(at).ok()
}

/// The sidetone, 0 to 3 (`20`). `None` for another report.
#[must_use]
pub fn sidetone(bytes: &[u8]) -> Option<Result<u8, Invalid>> {
    let [0x06, 0x20, ..] = bytes else {
        return None;
    };
    let level = *bytes.get(SIDETONE)?;
    Some(if level <= 3 {
        Ok(level)
    } else {
        Err(invalid("sidetone level", level))
    })
}

/// The connection of an Arctis Nova Elite or Nova Pro Omni (`B0`), which has its battery at the same places: 8 is connected, 1, 2 and 4 are
/// not (Linux-Arctis-Manager 1ccd4e4, `base_arctis_nova_elite.yaml` L206-L227; a real Omni: `HeadsetControl` 17fc34f,
/// `steelseries_arctis_nova_pro_omni.hpp` L15-L37). `None` for another report.
#[must_use]
pub fn elite_battery(bytes: &[u8]) -> Option<Result<BatteryReport, Invalid>> {
    let [0x01, 0xB0, ..] = bytes else {
        return None;
    };
    let (level, state) = (*bytes.get(LEVEL)?, *bytes.get(STATE)?);
    let charging = match (*bytes.get(LINK)?, state) {
        (1 | 2 | 4, _) => return Some(Ok(BatteryReport::HeadsetOff)),
        (8, 2) => true,
        (8, 4 | 8) => false,
        // 1 is "not connected" in one source and "not known" in the other.
        _ => return Some(Ok(BatteryReport::NotReported)),
    };
    Some(super::percent(level).map(|charge| BatteryReport::Level {
        charge,
        charging: Some(charging),
    }))
}

/// The batteries of the Arctis `GameBuds`, left and right (`B0`): 3 is connected; an earbud in the case, or away, has no level
/// (Linux-Arctis-Manager 1ccd4e4, `base_arctis_gamebuds_dongle.yaml` L164-L201; `HeadsetControl` 17fc34f,
/// `steelseries_arctis_gamebuds.hpp`). Both `HeadsetOff` when neither is connected. `None` for another report.
#[must_use]
pub fn buds(bytes: &[u8]) -> Option<[Result<BatteryReport, Invalid>; 2]> {
    let [0xB0, _, _, left, right, left_level, right_level, ..] = bytes else {
        return None;
    };
    if *left != 3 && *right != 3 {
        return Some([const { Ok(BatteryReport::HeadsetOff) }; 2]);
    }
    let one = |link: u8, level: u8| {
        if link == 3 {
            super::percent(level).map(|charge| BatteryReport::Level {
                charge,
                charging: None,
            })
        } else {
            Ok(BatteryReport::NotReported)
        }
    };
    Some([one(*left, *left_level), one(*right, *right_level)])
}

/// The power-off timer of the `GameBuds`, in minutes. `None` for another report.
#[must_use]
pub fn buds_power_off(bytes: &[u8]) -> Option<u8> {
    let [0xB0, ..] = bytes else {
        return None;
    };
    bytes.get(11).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Made up, in the layout of `wireless_settings` (L235-L255): the level at 6, the timer at 12, the state at 15.
    fn wireless(level: u8, timer: u8, state: u8) -> Vec<u8> {
        let mut bytes = vec![
            6, 0xB0, 0, 0, 1, 2, level, 8, 5, 0, 0, 10, timer, 0, 8, state,
        ];
        bytes.resize(64, 0);
        bytes
    }

    #[test]
    fn the_battery_is_a_word_and_the_state_says_whether_it_is_on() {
        let level = |word, charging| {
            Some(Ok(BatteryReport::Level {
                charge: Charge::Word(word),
                charging: Some(charging),
            }))
        };
        assert_eq!(battery(&wireless(8, 0, 8)), level(ChargeWord::Full, false));
        assert_eq!(battery(&wireless(5, 0, 2)), level(ChargeWord::Medium, true));
        assert_eq!(
            battery(&wireless(0, 0, 4)),
            level(ChargeWord::Critical, false)
        );
        assert_eq!(
            battery(&wireless(7, 0, 1)),
            Some(Ok(BatteryReport::HeadsetOff))
        );
        assert_eq!(
            battery(&wireless(7, 0, 0)),
            Some(Ok(BatteryReport::NotReported))
        );
        assert!(battery(&wireless(9, 0, 8)).unwrap().is_err());
        assert_eq!(battery(&wireless(8, 0, 8)[..15]), None);
        assert_eq!(battery(&[6, 0x20, 0]), None);
    }

    // The layout of `wireless_settings` in `base_arctis_nova_elite.yaml` L206-L227; a real Omni says its level at 6 and its state at 15
    // (HeadsetControl 17fc34f, `steelseries_arctis_nova_pro_omni.hpp` L15-L37). The values are made up.
    #[test]
    fn a_nova_elite_says_a_percentage_and_whether_it_is_connected() {
        let said = |level, link, state| {
            let mut bytes = wireless(level, 3, state);
            bytes[0] = 1;
            bytes[14] = link;
            bytes
        };
        let level = |percent, charging| {
            Some(Ok(BatteryReport::Level {
                charge: Charge::Percent(percent),
                charging: Some(charging),
            }))
        };
        assert_eq!(elite_battery(&said(87, 8, 8)), level(87, false));
        assert_eq!(elite_battery(&said(87, 8, 2)), level(87, true));
        for link in [1, 2, 4] {
            assert_eq!(
                elite_battery(&said(87, link, 8)),
                Some(Ok(BatteryReport::HeadsetOff))
            );
        }
        assert_eq!(
            elite_battery(&said(87, 8, 1)),
            Some(Ok(BatteryReport::NotReported))
        );
        assert!(elite_battery(&said(101, 8, 8)).unwrap().is_err());
        assert_eq!(power_off(&said(87, 8, 8)), Some(Ok(10)));
        assert_eq!(elite_battery(&wireless(8, 0, 8)), None);
    }

    // observed: `GameBuds` X (2317): its answer starts `b0 01 01 03` (Linux-Arctis-Manager 1ccd4e4, `arctis_gamebuds_dongle.yaml` L39-L41).
    // The rest is made up in the layout of `base_arctis_gamebuds_dongle.yaml` L164-L201.
    #[test]
    fn each_of_the_buds_says_its_own_level() {
        let said = |left, right| [0xB0, 1, 1, left, right, 80, 0, 6, 3, 2, 0, 30, 1, 1];
        let level = Ok(BatteryReport::Level {
            charge: Charge::Percent(80),
            charging: None,
        });
        // The one in the case says 0, which is no level.
        assert_eq!(
            buds(&said(3, 2)),
            Some([level, Ok(BatteryReport::NotReported)])
        );
        assert_eq!(buds(&said(2, 2)).unwrap()[0], Ok(BatteryReport::HeadsetOff));
        assert_eq!(buds_power_off(&said(3, 2)), Some(30));
        assert_eq!(buds(&[0xB0, 1, 1, 3]), None);
    }

    #[test]
    fn the_timer_is_a_number_of_a_list() {
        for (n, minutes) in [(0, 0), (1, 1), (2, 5), (3, 10), (4, 15), (5, 30), (6, 60)] {
            assert_eq!(power_off(&wireless(8, n, 8)), Some(Ok(minutes)));
            assert_eq!(number(minutes), Some(n));
        }
        assert!(power_off(&wireless(8, 7, 8)).unwrap().is_err());
        assert_eq!(number(45), None);
    }

    // The layout of `audio_settings` (L189-L219): after ten bands and the microphone.
    #[test]
    fn the_sidetone_comes_after_the_equalizer() {
        let mut bytes = vec![6, 0x20, 0, 30, 2, 0, 4];
        bytes.extend([20; 10]);
        bytes.extend([10, 2, 1, 100, 100]);
        bytes.resize(64, 0);
        assert_eq!(sidetone(&bytes), Some(Ok(2)));
        bytes[18] = 4;
        assert!(sidetone(&bytes).unwrap().is_err());
        assert_eq!(sidetone(&bytes[..18]), None);
        assert_eq!(sidetone(&[6, 0xB0]), None);
    }
}
