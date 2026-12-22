//! Replies of Logitech headsets (HID++ 2.0, long reports).
//!
//! A reply repeats the feature index, and the function with our software id, of its question. An
//! error has feature index `FF` and then repeats both.

use super::guard::{Feature, SOFTWARE_ID};
use super::models::Curves;
use super::{BatteryReport, Charge, ChargeWord, Invalid};

/// What a report is to a question that was asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reply<'a> {
    /// The answer: its parameters.
    Answer(&'a [u8]),
    /// The headset, or the dongle for one that is off, refused the question.
    Error(u8),
    /// A report about something else.
    Other,
}

/// Matches `bytes` to the question `function` of the feature at `index`.
#[must_use]
pub fn reply(index: u8, function: u8, bytes: &[u8]) -> Reply<'_> {
    let asked = (function << 4) | SOFTWARE_ID;
    match bytes {
        [0x11, 0xFF, 0xFF, i, f, code, ..] if *i == index && *f == asked => Reply::Error(*code),
        [0x11, 0xFF, i, f, parameters @ ..] if *i == index && *f == asked => {
            Reply::Answer(parameters)
        }
        _ => Reply::Other,
    }
}

/// The answer to where a feature is. `None` when the headset does not have it.
#[must_use]
pub fn feature(id: u16, parameters: &[u8]) -> Option<Feature> {
    match parameters {
        [0, ..] => None,
        [index, _kind, version, ..] => Some(Feature {
            id,
            index: *index,
            version: *version,
        }),
        _ => None,
    }
}

/// The lowest version of the battery feature that has the power-off timer.
pub const POWER_OFF_VERSION: u8 = 2;

/// Reads the battery voltage. The headset reports no percentage, so none is given: only a word.
///
/// # Errors
/// [`Invalid`] for a voltage no such battery has.
pub fn battery(parameters: &[u8], curves: &Curves) -> Result<BatteryReport, Invalid> {
    let [high, low, state, ..] = parameters else {
        return Ok(BatteryReport::NotReported);
    };
    let millivolts = u16::from_be_bytes([*high, *low]);
    if millivolts == 0 {
        return Ok(BatteryReport::HeadsetOff);
    }
    if !(2500..=4500).contains(&millivolts) {
        return Err(Invalid {
            what: "battery voltage",
            raw: millivolts,
        });
    }
    let level = |charge, charging| {
        Ok(BatteryReport::Level {
            charge,
            charging: Some(charging),
        })
    };
    match state {
        1 => level(Charge::Word(word(millivolts, curves)), false),
        // Charging raises the voltage, so the curves would say too much.
        3 => level(Charge::NotKnownWhileCharging, true),
        7 => level(Charge::Word(ChargeWord::Full), false),
        _ => Ok(BatteryReport::NotReported),
    }
}

/// The word for a voltage by both curves. Where they differ, the emptier one.
fn word(millivolts: u16, curves: &Curves) -> ChargeWord {
    let by = |[critical, low, medium]: [u16; 3]| match millivolts {
        v if v < critical => ChargeWord::Critical,
        v if v < low => ChargeWord::Low,
        v if v < medium => ChargeWord::Medium,
        _ => ChargeWord::High,
    };
    by(curves.a).min(by(curves.b))
}

#[cfg(test)]
mod tests {
    use super::super::models::{Family, MODELS, find};
    use super::*;

    fn curves(product: u16) -> Curves {
        find(0x046D, product).unwrap().curves.unwrap()
    }

    /// The parameters of `bytes` as the answer to `function` at `index`.
    fn answer(index: u8, function: u8, bytes: &[u8]) -> &[u8] {
        match reply(index, function, bytes) {
            Reply::Answer(p) => p,
            other @ (Reply::Error(_) | Reply::Other) => panic!("{other:?}"),
        }
    }

    // observed: Logitech G933 (0A5B), firmware not recorded, Windows (the maker's app), date not
    // recorded: ashkitten/g933-utils cb79d38 notes/logitechgaming_startup.pcapng.
    #[test]
    fn a_real_g933_answers_where_its_features_are() {
        let found = answer(0, 0, &[0x11, 0xFF, 0, 0x0D, 8, 0, 3, 0, 0]);
        assert_eq!(
            feature(0x1F20, found),
            Some(Feature {
                id: 0x1F20,
                index: 8,
                version: 3
            })
        );
        assert_eq!(feature(0x1F20, &[0, 0, 0]), None);
        assert_eq!(feature(0x1F20, &[8]), None);
    }

    // observed: as above: 3698 mV, unplugged; notes/interrupt_plugged_in.pcapng (0F2A 03) and
    // power_interrupts.pcapng (switched off: all zero).
    #[test]
    fn a_real_g933_battery() {
        let c = curves(0x0A5B);
        let read = |p: &[u8]| battery(p, &c);
        assert_eq!(
            read(answer(8, 0, &[0x11, 0xFF, 8, 0x0D, 0x0E, 0x72, 1, 0])),
            Ok(BatteryReport::Level {
                charge: Charge::Word(ChargeWord::Medium),
                charging: Some(false)
            })
        );
        assert_eq!(
            read(&[0x0F, 0x2A, 3]),
            Ok(BatteryReport::Level {
                charge: Charge::NotKnownWhileCharging,
                charging: Some(true)
            })
        );
        assert_eq!(read(&[0, 0, 0]), Ok(BatteryReport::HeadsetOff));
    }

    // derived-upstream: torvalds/linux c912c0c hid-logitech-hidpp.c
    // `hidpp20_map_adc_measurement_1f20` (01, 03, 07, others
    // unknown).
    #[test]
    fn other_states_are_not_a_level() {
        let c = curves(0x0AB5);
        assert_eq!(
            battery(&[0x10, 0x30, 7], &c),
            Ok(BatteryReport::Level {
                charge: Charge::Word(ChargeWord::Full),
                charging: Some(false)
            })
        );
        assert_eq!(
            battery(&[0x0F, 0, 0x0F], &c),
            Ok(BatteryReport::NotReported)
        );
        assert_eq!(battery(&[0x0F, 0], &c), Ok(BatteryReport::NotReported));
        assert_eq!(
            battery(&[0xFF, 0xFF, 1], &c),
            Err(Invalid {
                what: "battery voltage",
                raw: 0xFFFF
            })
        );
    }

    // derived-upstream: the real headsets of pwr-Solaar/Solaar e7304c4 docs/devices: G733 0AB5 at 4058 mV
    // ("89%"), G733 0AFE at 3867 mV ("60%"), G535 at 3920 mV. The words are ours: at least 60 % is High.
    #[test]
    fn words_of_real_voltages() {
        let of = |product, millivolts: u16| word(millivolts, &curves(product));
        assert_eq!(of(0x0AB5, 4058), ChargeWord::High);
        assert_eq!(of(0x0AFE, 3867), ChargeWord::High);
        assert_eq!(of(0x0AC4, 3920), ChargeWord::High);
        // The two curves of the G733 differ here (20 % and 6 %): the emptier one counts.
        assert_eq!(of(0x0AB5, 3650), ChargeWord::Critical);
        assert_eq!(of(0x0A5B, 3650), ChargeWord::Medium);
    }

    #[test]
    fn every_curve_rises_and_every_hidpp_model_has_one() {
        for m in MODELS {
            assert_eq!(m.curves.is_some(), m.family == Family::HidPp, "{}", m.name);
            for c in m.curves.iter().flat_map(|c| [c.a, c.b]) {
                assert!(c[0] < c[1] && c[1] < c[2]);
            }
        }
    }

    // derived-upstream: HID++ 2.0 errors, pwr-Solaar/Solaar e7304c4 lib/logitech_receiver/base.py
    // (feature index FF, then the index and function asked).
    #[test]
    fn errors_events_and_other_programs_replies_are_told_apart() {
        assert_eq!(
            reply(8, 0, &[0x11, 0xFF, 0xFF, 8, 0x0D, 5, 0]),
            Reply::Error(5)
        );
        // An event (software id 0), and Linux's own question (software id 1).
        assert_eq!(
            reply(8, 0, &[0x11, 0xFF, 8, 0, 0x0F, 0x54, 1]),
            Reply::Other
        );
        assert_eq!(
            reply(8, 0, &[0x11, 0xFF, 8, 1, 0x0F, 0x54, 1]),
            Reply::Other
        );
        assert_eq!(reply(8, 0, &[0x11, 0xFF, 7, 0x0D, 0, 0, 0]), Reply::Other);
        assert_eq!(reply(8, 0, &[]), Reply::Other);
    }
}
