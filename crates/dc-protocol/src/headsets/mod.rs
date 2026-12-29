//! Gaming headsets with a USB dongle: `SteelSeries`, Logitech, Corsair, `HyperX`, Audeze, Sony and Razer.
//!
//! These are not Bluetooth devices. The computer talks to the dongle in HID reports, so this module
//! has its own recognition ([`models`]: USB ids, interface and usage page) and its own guard
//! ([`guard`]: which reports may be sent). The facts and their sources are in
//! `docs/headset-id-audit.md`. No code was copied from any of them.

pub mod arctis;
pub mod arctis_nine;
pub mod astro;
pub mod centurion;
pub mod corsair;
pub mod descriptor;
pub mod extras;
pub mod guard;
pub mod hidpp;
pub mod hyperx;
pub mod inzone;
pub mod kernel;
pub mod maxwell;
pub mod models;
pub mod nova;
pub mod nova_offers;
pub mod nova_pro;
pub mod razer;
pub mod razer_pa;
pub mod told;
pub mod unread;

/// How full a battery is, in the words of a headset that does not report a percentage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChargeWord {
    /// Nearly empty.
    Critical,
    /// Low.
    Low,
    /// About half.
    Medium,
    /// More than half.
    High,
    /// Full.
    Full,
}

/// How full a battery is, as exactly as the headset says it and no more.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Charge {
    /// The headset reported this percentage (0 to 100).
    Percent(u8),
    /// The headset reported a coarse level.
    Word(ChargeWord),
    /// The headset is charging and what it reports then does not say how full it is.
    NotKnownWhileCharging,
}

/// What a battery report says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BatteryReport {
    /// A battery level.
    Level {
        /// How full it is.
        charge: Charge,
        /// Whether it is charging, if the headset says.
        charging: Option<bool>,
    },
    /// The dongle answers that the headset is off or out of reach. Any level in the same report is an
    /// old one and is dropped here.
    HeadsetOff,
    /// The dongle answered with something that says neither.
    NotReported,
}

/// The balance between game sound and chat sound, each 0 to 100. Set with the headset's own dial.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Balance {
    /// Volume of the game channel.
    pub game: u8,
    /// Volume of the chat channel.
    pub chat: u8,
}

/// A report that is recognised and whose value is outside the known range.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the headset reported an invalid {what} (raw value {raw})")]
pub struct Invalid {
    /// What was being read.
    pub what: &'static str,
    /// The raw value.
    pub raw: u16,
}

/// A percentage byte, or [`Invalid`].
/// # Errors
/// [`Invalid`] above 100.
pub fn percent(raw: u8) -> Result<Charge, Invalid> {
    if raw <= 100 {
        Ok(Charge::Percent(raw))
    } else {
        Err(Invalid {
            what: "battery level",
            raw: u16::from(raw),
        })
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::models::{Family, MODELS};
    use super::{arctis, centurion, corsair, hidpp, hyperx, nova};

    proptest! {
        // Rule B2: no report from a device may panic a parser.
        #[test]
        fn no_report_panics_a_parser(
            head in proptest::sample::select(vec![0u8, 0x04, 0x51, 0x06, 0x0C, 0x0D, 0x11, 0x20, 0x21, 0x64, 0x66, 0xA0, 0xB0]),
            rest in proptest::collection::vec(any::<u8>(), 0..70),
        ) {
            let bytes = [&[head][..], &rest].concat();
            for family in [Family::NovaPercent, Family::NovaSteps, Family::NovaFive] {
                let _ = (nova::status(family, &bytes), nova::sidetone(family, 3, &bytes));
            }
            let _ = (arctis::one_status(&bytes), arctis::seven_connected(&bytes), arctis::seven_battery(&bytes));
            let _ = (arctis::pro_connected(&bytes), arctis::pro_battery(&bytes));
            let _ = (centurion::dongle(3, 0, &bytes), centurion::headset(4, 0, &bytes));
            let _ = (centurion::battery(&bytes), centurion::connected(&bytes), centurion::sidetone(&bytes));
            let _ = (nova::power_off(&bytes), corsair::status(&bytes));
            for curves in MODELS.iter().filter_map(|m| m.curves) {
                let _ = hidpp::battery(&bytes, &curves);
            }
            let _ = (hidpp::reply(u8::try_from(rest.len()).unwrap(), 1, &bytes), hidpp::feature(0x1F20, &bytes));
            let _ = (hyperx::cloud_two::battery(&bytes), hyperx::cloud_two::charging(&bytes));
            let _ = (hyperx::cloud_two::power_off(&bytes), hyperx::cloud_three::connected(&bytes));
            let _ = (hyperx::cloud_three::battery(&bytes), hyperx::cloud_three::charging(&bytes));
            let _ = hyperx::cloud_three::sidetone_changed(&bytes);
            let _ = (hyperx::cloud_two::sidetone(&bytes), hyperx::cloud_three::sidetone(&bytes));
            let _ = hyperx::cloud_three::power_off(&bytes);
            let _ = (hyperx::cloud_three_wireless::battery(&bytes), hyperx::cloud_three_wireless::connected(&bytes));
            let _ = (hyperx::cloud_three_wireless::sidetone(&bytes), hyperx::cloud_three_wireless::charging(&bytes));
            let _ = (hyperx::cloud_alpha::battery(&bytes), hyperx::cloud_alpha::connected(&bytes));
        }
    }
}
