//! The battery in a report that a controller sends anyway.
//!
//! The same report has the buttons. Only the bytes named here are looked at: the number, the battery, and for Sony's
//! Bluetooth reports the check sum over all of it. Nothing but a [`Told`] leaves this file.

use super::models::Reports;
use super::{Told, Why, percent};

/// The number of Sony's full report on USB, and of the short one on Bluetooth.
const PLAIN: u8 = 0x01;
const DUALSENSE_BLUETOOTH: u8 = 0x31;
const DUALSHOCK_BLUETOOTH: u8 = 0x11;
const SONY_USB_LENGTH: usize = 64;
/// Windows hands out a report in the length of the longest one, so more may follow.
const SONY_BLUETOOTH_LENGTH: usize = 78;
/// The first byte of the check sum: "input".
const INPUT: u8 = 0xA1;
/// The Ultimate 2 has the battery in reports of this length, since its firmware 1.03. Before, they have 12 bytes.
const EIGHTBITDO_LENGTH: usize = 34;
const EIGHTBITDO_FULL: u8 = 0x04;

/// What the report `bytes`, which starts with its number, tells. `None` when it is not one that says anything of the
/// battery, so that the next is looked at.
#[must_use]
pub fn told(reports: Reports, bluetooth: bool, bytes: &[u8]) -> Option<Told> {
    match reports {
        Reports::DualShock4 | Reports::DualShock4Adapter if !bluetooth => {
            let usb = sony_usb(bytes)?;
            // The adapter sends reports of zeros while its controller is off, and says so in the next byte.
            if reports == Reports::DualShock4Adapter && usb.get(31)? & 0x04 != 0 {
                return None;
            }
            Some(dualshock4(*usb.get(30)?))
        }
        Reports::DualShock4 => match sony_bluetooth(bytes, DUALSHOCK_BLUETOOTH)? {
            Sent::Full(full) => Some(dualshock4(*full.get(32)?)),
            Sent::Short => Some(Told::NotKnown(Why::ShortReports)),
        },
        Reports::DualShock4Adapter => None,
        Reports::DualSense if !bluetooth => Some(dualsense(*sony_usb(bytes)?.get(53)?)),
        Reports::DualSense => match sony_bluetooth(bytes, DUALSENSE_BLUETOOTH)? {
            Sent::Full(full) => Some(dualsense(*full.get(54)?)),
            Sent::Short => Some(Told::NotKnown(Why::ShortReports)),
        },
        Reports::EightBitDo => (bytes.len() >= EIGHTBITDO_LENGTH
            && matches!(bytes.first(), Some(0x01 | 0x03 | 0x04)))
        .then(|| eightbitdo(bytes.get(14).copied())),
        Reports::EightBitDoFull => match bytes.first()? {
            &EIGHTBITDO_FULL => Some(eightbitdo(bytes.get(14).copied())),
            0x01 | 0x03 => Some(Told::NotKnown(Why::ShortReports)),
            _ => None,
        },
    }
}

/// A report of Sony's on Bluetooth.
enum Sent<'a> {
    Full(&'a [u8]),
    Short,
}

fn sony_usb(bytes: &[u8]) -> Option<&[u8]> {
    (bytes.len() == SONY_USB_LENGTH && bytes.first() == Some(&PLAIN)).then_some(bytes)
}

fn sony_bluetooth(bytes: &[u8], full: u8) -> Option<Sent<'_>> {
    let number = *bytes.first()?;
    if number == PLAIN {
        return Some(Sent::Short);
    }
    if number != full {
        return None;
    }
    let (body, rest) = bytes
        .get(..SONY_BLUETOOTH_LENGTH)?
        .split_last_chunk::<4>()?;
    (u32::from_le_bytes(*rest) == check_sum(body)).then_some(Sent::Full(body))
}

/// The CRC-32 of zlib over [`INPUT`] and the report without its last four bytes (`ps_check_crc32`).
fn check_sum(body: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    for byte in std::iter::once(&INPUT).chain(body) {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            let low = crc & 1;
            crc >>= 1;
            if low == 1 {
                crc ^= 0xEDB8_8320;
            }
        }
    }
    !crc
}

/// Steps of ten: 0 is "0 to 9%", and Sony's driver shows the middle of it, as the console does. 10 is full.
const fn step(raw: u8) -> Option<u8> {
    match raw {
        0..=9 => Some(raw.saturating_mul(10).saturating_add(5)),
        10 => Some(100),
        _ => None,
    }
}

fn stepped(raw: u8, charging: bool) -> Told {
    step(raw).map_or(Told::NotKnown(Why::NoLevel), |p| percent(p, Some(charging)))
}

fn dualshock4(status: u8) -> Told {
    let level = status & 0x0F;
    let cable = status & 0x10 != 0;
    match level {
        11 if cable => percent(100, Some(false)),
        14 | 15 if cable => Told::NotKnown(Why::Fault),
        _ => stepped(level, cable),
    }
}

fn dualsense(status: u8) -> Told {
    match status >> 4 {
        0 => stepped(status & 0x0F, false),
        1 => stepped(status & 0x0F, true),
        2 => percent(100, Some(false)),
        0x0A | 0x0B | 0x0F => Told::NotKnown(Why::Fault),
        _ => Told::NotKnown(Why::NoLevel),
    }
}

/// Bit 7 is charging, the rest a percentage; 100 is full. 0 is not taken for a level: a report without one has it too.
fn eightbitdo(raw: Option<u8>) -> Told {
    let level = raw.unwrap_or(0) & 0x7F;
    if level == 0 {
        return Told::NotKnown(Why::NoLevel);
    }
    let charging = raw.is_some_and(|r| r & 0x80 != 0) && level < 100;
    percent(level, Some(charging))
}

#[cfg(test)]
mod tests {
    use super::*;
    use dc_core::Percent;
    use dc_core::peripheral::Charge;
    use proptest::prelude::*;

    fn level(value: u8, charging: bool) -> Option<Told> {
        Percent::new(value).map(|percent| Told::Level {
            charge: Charge::Percent(percent),
            charging: Some(charging),
        })
    }

    /// A made-up report: every byte that is not looked at has a pressed button in it.
    fn report(number: u8, length: usize, at: usize, status: u8) -> Vec<u8> {
        let mut bytes = vec![0xFF; length];
        bytes[0] = number;
        bytes[at] = status;
        bytes
    }

    fn signed(mut bytes: Vec<u8>) -> Vec<u8> {
        let sum = check_sum(&bytes[..74]).to_le_bytes();
        bytes[74..78].copy_from_slice(&sum);
        bytes
    }

    // derived-doc: CRC-32 as zlib has it (Python 3 `zlib.crc32`, 2026-12-28) of the byte A1, and of A1 and "123456789".
    #[test]
    fn the_check_sum_is_the_one_of_zlib() {
        assert_eq!(check_sum(&[]), 0x73D3_7CF3);
        assert_eq!(check_sum(b"123456789"), 0x88ED_2411);
    }

    // derived-upstream: torvalds/linux ec4bfec8, hid-playstation.c L1629-L1660: the low four bits times ten and five,
    // at most 100; the high four: 0 in use, 1 charging, 2 full, A and B out of range, F a fault. The place is
    // `struct dualsense_input_report.status`, byte 52 of what follows the number on USB, and one later on Bluetooth.
    #[test]
    fn a_dualsense_on_usb_and_on_bluetooth() {
        for (status, told_) in [
            (0x00, level(5, false)),
            (0x08, level(85, false)),
            (0x0A, level(100, false)),
            (0x13, level(35, true)),
            (0x29, level(100, false)),
            (0xA0, Some(Told::NotKnown(Why::Fault))),
            (0xBF, Some(Told::NotKnown(Why::Fault))),
            (0xF5, Some(Told::NotKnown(Why::Fault))),
            (0x35, Some(Told::NotKnown(Why::NoLevel))),
            // derived-upstream: SDL d5392244, SDL_hidapi_ps5.c L1478: a copy that does not report its level has 0C.
            (0x0C, Some(Told::NotKnown(Why::NoLevel))),
        ] {
            let usb = report(0x01, 64, 53, status);
            assert_eq!(told(Reports::DualSense, false, &usb), told_, "{status:02X}");
            let radio = signed(report(0x31, 78, 54, status));
            assert_eq!(told(Reports::DualSense, true, &radio), told_);
        }
    }

    // derived-upstream: the same file, L2567-L2606 and `struct dualshock4_input_report_common`: byte 29 of what follows
    // the number on USB, two later on Bluetooth. Bit 4 is the cable; then 11 is full, 14 and 15 are faults.
    #[test]
    fn a_dualshock_4_on_usb_and_on_bluetooth() {
        for (status, told_) in [
            (0x00, level(5, false)),
            (0x08, level(85, false)),
            (0x0A, level(100, false)),
            (0x18, level(85, true)),
            (0x1A, level(100, true)),
            (0x1B, level(100, false)),
            (0x1E, Some(Told::NotKnown(Why::Fault))),
            (0x1F, Some(Told::NotKnown(Why::Fault))),
            (0x0F, Some(Told::NotKnown(Why::NoLevel))),
        ] {
            let usb = report(0x01, 64, 30, status);
            assert_eq!(
                told(Reports::DualShock4, false, &usb),
                told_,
                "{status:02X}"
            );
            // Windows fills up to the longest report of the device.
            let mut radio = signed(report(0x11, 78, 32, status));
            radio.resize(547, 0);
            assert_eq!(told(Reports::DualShock4, true, &radio), told_);
        }
    }

    // derived-upstream: the same file, L2613-L2660: bit 2 of the next byte is set while no controller is there.
    #[test]
    fn an_adapter_without_its_controller_tells_nothing() {
        let mut r = report(0x01, 64, 30, 0x08);
        r[31] = 0x04;
        assert_eq!(told(Reports::DualShock4Adapter, false, &r), None);
        r[31] = 0x00;
        assert_eq!(
            told(Reports::DualShock4Adapter, false, &r),
            level(85, false)
        );
    }

    // derived-upstream: Joule 0c6d1ffc, DualSenseProvider.cs: 15579 short reports in a row, with zeros where the
    // battery would be. Read as a full report they would be 5%.
    #[test]
    fn a_short_report_on_bluetooth_is_not_an_empty_battery() {
        for reports in [Reports::DualSense, Reports::DualShock4] {
            for length in [10, 78, 547] {
                let mut short = vec![0; length];
                short[0] = 0x01;
                assert_eq!(
                    told(reports, true, &short),
                    Some(Told::NotKnown(Why::ShortReports))
                );
            }
        }
    }

    #[test]
    fn a_damaged_bluetooth_report_is_dropped() {
        let good = signed(report(0x31, 78, 54, 0x08));
        assert!(told(Reports::DualSense, true, &good).is_some());
        for at in 1..78 {
            let mut bad = good.clone();
            bad[at] ^= 0x01;
            assert_eq!(told(Reports::DualSense, true, &bad), None, "{at}");
        }
        assert_eq!(told(Reports::DualSense, true, &good[..77]), None);
    }

    // derived-upstream: SDL d5392244, SDL_hidapi_8bitdo.c L195-L204 (34 bytes with the firmware 1.03 of the Ultimate 2,
    // 12 before) and L648-L675 (byte 14: bit 7 and a percentage).
    #[test]
    fn an_8bitdo_with_the_battery_in_its_usual_reports() {
        for (raw, told_) in [
            (0x01, level(1, false)),
            (0x37, level(55, false)),
            (0xB7, level(55, true)),
            (0x64, level(100, false)),
            (0xE4, level(100, false)),
            (0x00, Some(Told::NotKnown(Why::NoLevel))),
            (0x80, Some(Told::NotKnown(Why::NoLevel))),
            (0x65, Some(Told::NotKnown(Why::NoLevel))),
            (0xFF, Some(Told::NotKnown(Why::NoLevel))),
        ] {
            for number in [0x01, 0x03, 0x04] {
                let r = report(number, 34, 14, raw);
                assert_eq!(told(Reports::EightBitDo, false, &r), told_, "{raw:02X}");
            }
        }
        assert_eq!(
            told(Reports::EightBitDo, false, &report(0x01, 33, 14, 55)),
            None
        );
        assert_eq!(
            told(Reports::EightBitDo, false, &report(0x02, 34, 14, 55)),
            None
        );
    }

    // derived-upstream: the same file, L50-L56 and L246-L270: the others send it in report 04, after a program has read
    // the feature report 06, which is not done here.
    #[test]
    fn the_other_8bitdo_only_in_the_reports_a_program_asked_for() {
        let full = report(0x04, 34, 14, 0x37);
        assert_eq!(
            told(Reports::EightBitDoFull, false, &full),
            level(55, false)
        );
        for number in [0x01, 0x03] {
            assert_eq!(
                told(Reports::EightBitDoFull, true, &report(number, 34, 14, 0x37)),
                Some(Told::NotKnown(Why::ShortReports))
            );
        }
    }

    proptest! {
        // Rule B2, and that what is pressed changes nothing: two USB reports that differ only elsewhere say the same.
        #[test]
        fn only_the_battery_byte_counts(a in proptest::collection::vec(any::<u8>(), 64), status in any::<u8>()) {
            let mut one = a;
            one[0] = 0x01;
            one[53] = status;
            let plain = report(0x01, 64, 53, status);
            prop_assert_eq!(told(Reports::DualSense, false, &one), told(Reports::DualSense, false, &plain));
        }

        #[test]
        fn no_report_panics(bytes in proptest::collection::vec(any::<u8>(), 0..600), bluetooth in any::<bool>()) {
            for reports in [Reports::DualShock4, Reports::DualShock4Adapter, Reports::DualSense, Reports::EightBitDo, Reports::EightBitDoFull] {
                let _ = told(reports, bluetooth, &bytes);
            }
        }
    }
}
