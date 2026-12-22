//! The status report of the Corsair Void family.

use super::{BatteryReport, Charge, ChargeWord, Invalid, percent};

/// Reads a status report (`64`). `None` when `bytes` is another report.
#[must_use]
pub fn status(bytes: &[u8]) -> Option<Result<BatteryReport, Invalid>> {
    let [0x64, _buttons, level, connection, state, ..] = bytes else {
        return None;
    };
    // The top bit says that the microphone is up.
    let level = level & 0x7F;
    let at = |charge, charging| {
        Ok(BatteryReport::Level {
            charge,
            charging: Some(charging),
        })
    };
    Some(match (connection, state) {
        (177, 1..=3) => percent(level).and_then(|charge| at(charge, false)),
        (177, 4) => at(Charge::Word(ChargeWord::Full), false),
        // It then reports about 54 too much (hid-corsair-void.c), so no level is shown.
        (177, 5) => at(Charge::NotKnownWhileCharging, true),
        // 38 starting, 49 lost, 51 and 52 not connected.
        (38 | 49 | 51 | 52, _) => Ok(BatteryReport::HeadsetOff),
        _ => Ok(BatteryReport::NotReported),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // derived-upstream: torvalds/linux c912c0c drivers/hid/hid-corsair-void.c:8-47 and
    // `corsair_void_process_receiver`
    #[test]
    fn reads_what_the_kernel_driver_describes() {
        let level = |charge, charging| {
            Some(Ok(BatteryReport::Level {
                charge,
                charging: Some(charging),
            }))
        };
        assert_eq!(
            status(&[100, 0, 80, 177, 1]),
            level(Charge::Percent(80), false)
        );
        // Microphone up.
        assert_eq!(
            status(&[100, 0, 0x80 | 15, 177, 2]),
            level(Charge::Percent(15), false)
        );
        assert_eq!(
            status(&[100, 0, 100, 177, 5]),
            level(Charge::NotKnownWhileCharging, true)
        );
        assert_eq!(
            status(&[100, 0, 100, 177, 4]),
            level(Charge::Word(ChargeWord::Full), false)
        );
        for connection in [38, 49, 51, 52] {
            assert_eq!(
                status(&[100, 0, 0, connection, 0]),
                Some(Ok(BatteryReport::HeadsetOff))
            );
        }
        // Connected, and no battery state yet: 0 is not 0 %.
        assert_eq!(
            status(&[100, 0, 0, 177, 0]),
            Some(Ok(BatteryReport::NotReported))
        );
        assert!(status(&[100, 0, 120, 177, 1]).unwrap().is_err());
        assert_eq!(status(&[0x66, 1, 2, 3, 4]), None);
        assert_eq!(status(&[100, 0, 80, 177]), None);
    }
}
