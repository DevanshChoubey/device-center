//! Replies of the `SteelSeries` headsets from before the Nova: Arctis 1 Wireless and Arctis 7. Report 6, the
//! command it answers, then its values. Neither says whether it is charging.

use super::{BatteryReport, Charge, ChargeWord, Invalid, percent};

/// The battery of an Arctis 1 Wireless, or that the headset is off (`12`). `None` for another report.
#[must_use]
pub fn one_status(bytes: &[u8]) -> Option<Result<BatteryReport, Invalid>> {
    let [0x06, 0x12, connection, level, ..] = bytes else {
        return None;
    };
    Some(match connection {
        1 => Ok(BatteryReport::HeadsetOff),
        3 => percent(*level).map(level_of),
        // No source says what another number means.
        _ => Ok(BatteryReport::NotReported),
    })
}

/// Whether an Arctis 7 is connected to its dongle (`14`). The inner `None`: a number that no source explains.
/// `None` for another report.
#[must_use]
pub fn seven_connected(bytes: &[u8]) -> Option<Option<bool>> {
    match bytes {
        [0x06, 0x14, 3, ..] => Some(Some(true)),
        [0x06, 0x14, 1, ..] => Some(Some(false)),
        [0x06, 0x14, _, ..] => Some(None),
        _ => None,
    }
}

/// The battery of an Arctis 7 that is connected (`18`). `None` for another report.
#[must_use]
pub fn seven_battery(bytes: &[u8]) -> Option<BatteryReport> {
    let [0x06, 0x18, level, ..] = bytes else {
        return None;
    };
    // It sometimes says more than 100 (torvalds/linux c912c0c, `hid-steelseries-arctis.c`,
    // `steelseries_arctis_7_2018_parse_status`): full, but no percentage.
    Some(level_of(
        percent(*level).unwrap_or(Charge::Word(ChargeWord::Full)),
    ))
}

const fn level_of(charge: Charge) -> BatteryReport {
    BatteryReport::Level {
        charge,
        charging: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // derived-upstream: HeadsetControl 580e62d steelseries_arctis_1.hpp L59-L74 (level in byte 3, 01 in byte 2
    // is off); Linux-Arctis-Manager 1ccd4e4 base_arctis_1_wireless.yaml L24-L33 (3 connected, 1 not).
    #[test]
    fn an_arctis_1_says_its_connection_and_level_in_one_report() {
        let read = |connection, level| one_status(&[6, 0x12, connection, level, 0, 0, 0, 0]);
        assert_eq!(read(3, 87), Some(Ok(level_of(Charge::Percent(87)))));
        // The level of a headset that is off is an old one.
        assert_eq!(read(1, 87), Some(Ok(BatteryReport::HeadsetOff)));
        assert_eq!(read(2, 87), Some(Ok(BatteryReport::NotReported)));
        assert_eq!(read(0, 87), Some(Ok(BatteryReport::NotReported)));
        assert!(read(3, 101).unwrap().is_err());
        assert_eq!(one_status(&[6, 0x10, 3, 87]), None);
        assert_eq!(one_status(&[6, 0x12, 3]), None);
    }

    // derived-upstream: HeadsetControl 580e62d steelseries_arctis_7.hpp L65-L80 (level in byte 2);
    // Linux-Arctis-Manager 1ccd4e4 base_arctis_7.yaml L60-L76 (3 connected, 1 not).
    #[test]
    fn an_arctis_7_says_them_in_two() {
        assert_eq!(seven_connected(&[6, 0x14, 3]), Some(Some(true)));
        assert_eq!(seven_connected(&[6, 0x14, 1]), Some(Some(false)));
        assert_eq!(seven_connected(&[6, 0x14, 0]), Some(None));
        assert_eq!(seven_connected(&[6, 0x18, 3]), None);
        assert_eq!(
            seven_battery(&[6, 0x18, 64]),
            Some(level_of(Charge::Percent(64)))
        );
        assert_eq!(seven_battery(&[6, 0x14, 64]), None);
    }

    // derived-upstream: torvalds/linux c912c0c hid-steelseries-arctis.c, "sometimes overreports battery".
    #[test]
    fn an_arctis_7_above_100_is_full_and_no_percentage() {
        assert_eq!(
            seven_battery(&[6, 0x18, 104]),
            Some(level_of(Charge::Word(ChargeWord::Full)))
        );
    }
}
