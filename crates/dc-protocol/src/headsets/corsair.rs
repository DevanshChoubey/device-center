//! The status report of the Corsair Void family, and the newer headsets.
//!
//! The newer ones are asked for one number at a time: `02 t 02 n`, where `t` is 8 for the receiver and 9 for the headset behind it. The answer is
//! `01 f 02 s` and the value, the low byte first: `f` is 0 from the receiver and 1 from the headset, `s` is 0, or 5 when there is no such number. It does not
//! name `n`, so a value counts only where it can be nothing else.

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

/// The answer of one of the newer headsets.
fn value(bytes: &[u8]) -> Option<u16> {
    match bytes {
        [1, 1, 2, 0, low, high, ..] => Some(u16::from_le_bytes([*low, *high])),
        _ => None,
    }
}

/// Whether the headset is behind its receiver. That one answers itself, with a 5, when it is not.
#[must_use]
pub fn connected(bytes: &[u8]) -> Option<Option<bool>> {
    if matches!(bytes, [1, 0, 2, 5, ..]) {
        return Some(Some(false));
    }
    value(bytes).map(|_| Some(true))
}

/// The battery of a newer headset, in tenths of a percent. The inner value is `None` when it is not behind its receiver. Below 1 % it can be the answer to
/// something else, so that is not taken.
#[must_use]
pub fn battery(bytes: &[u8]) -> Option<Option<Result<Charge, Invalid>>> {
    if connected(bytes) == Some(Some(false)) {
        return Some(None);
    }
    let tenths = value(bytes).filter(|v| (10..=1000).contains(v))?;
    let level = u8::try_from(tenths.checked_div(10)?).ok()?;
    Some(Some(percent(level)))
}

/// Whether a newer headset is charging: 1 yes, 2 no. The inner value is `None` for 0 and 3, which nobody has explained.
#[must_use]
pub fn charging(bytes: &[u8]) -> Option<Option<bool>> {
    match value(bytes)? {
        1 => Some(Some(true)),
        2 => Some(Some(false)),
        0 | 3 => Some(None),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // derived-upstream: Sapd/HeadsetControl 17fc34f, `corsair_virtuoso_xt.hpp` L37-L43 and `corsair_void_v2w.hpp`; ST1CKEL/HS80_Control 7164ead8,
    // `src/hs80_control/protocol.py` L123-L141.
    #[test]
    fn a_newer_headset_answers_one_number_at_a_time() {
        let level = |tenths: u16| {
            let [low, high] = tenths.to_le_bytes();
            battery(&[1, 1, 2, 0, low, high, 0])
        };
        assert_eq!(level(655), Some(Some(Ok(Charge::Percent(65)))));
        assert_eq!(level(1000), Some(Some(Ok(Charge::Percent(100)))));
        // An answer to something else.
        for other in [0, 1, 2, 9, 1001, 0x0A64] {
            assert_eq!(level(other), None);
        }
        let away = [1, 0, 2, 5, 0, 0];
        assert_eq!(battery(&away), Some(None));
        assert_eq!(connected(&away), Some(Some(false)));
        assert_eq!(connected(&[1, 1, 2, 0, 0x64, 0x0A]), Some(Some(true)));
        for (raw, is) in [(1, Some(true)), (2, Some(false)), (0, None), (3, None)] {
            assert_eq!(charging(&[1, 1, 2, 0, raw, 0]), Some(is));
        }
        assert_eq!(charging(&[1, 1, 2, 0, 0x8F, 2]), None, "a level");
        // The volume wheel, a refusal, the receiver's own answer, and a short one.
        for other in [
            &[0x0E, 1, 2, 0, 1, 0][..],
            &[1, 1, 2, 9, 1, 0],
            &[1, 0, 2, 0, 1, 0],
            &[1, 1, 2],
        ] {
            assert_eq!((battery(other), charging(other)), (None, None));
        }
    }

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
