//! The headsets this app knows: USB ids, the one interface it talks to, and what each model has.
//!
//! `docs/headset-id-audit.md` has the sources of every row.

/// How a headset's dongle is talked to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Family {
    /// `SteelSeries` Arctis Nova 7 with the newer firmware, and Gen 2: the battery is a percentage.
    NovaPercent,
    /// `SteelSeries` Arctis Nova 7 with the first firmware, and Arctis 7+: the battery has five steps.
    NovaSteps,
    /// Logitech's HID++ 2.0.
    HidPp,
    /// Corsair Void.
    CorsairVoid,
    /// `HyperX` Cloud II Wireless sold under HP's vendor id.
    CloudTwo,
    /// `HyperX` Cloud III S Wireless.
    CloudThreeS,
}

/// Whether a model has a setting here, and if not, why.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Offer {
    /// It can be read and changed.
    Change,
    /// It cannot be used here; the sentence fragment says why.
    No(&'static str),
}

impl Offer {
    /// Whether the setting can be changed.
    #[must_use]
    pub fn is_change(self) -> bool {
        self == Offer::Change
    }
}

/// How a battery voltage is put in words: below each of these (in mV) by two sources' curves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Curves {
    /// Source A: below this 10 %, 25 % and 60 % are left.
    pub a: [u16; 3],
    /// The same by source B.
    pub b: [u16; 3],
}

/// One headset.
#[derive(Debug, PartialEq, Eq)]
pub struct Model {
    /// USB vendor id.
    pub vendor: u16,
    /// USB product ids of its dongle.
    pub products: &'static [u16],
    /// The maker.
    pub maker: &'static str,
    /// The model name.
    pub name: &'static str,
    /// How it is talked to.
    pub family: Family,
    /// The USB interface that is opened. No other is.
    pub interface: u8,
    /// The usage page and usage a top-level collection of that interface must have.
    pub usage: (u16, u16),
    /// The output report that interface must take.
    pub report: u8,
    /// Hearing your own voice (sidetone).
    pub sidetone: Offer,
    /// Highest sidetone level; the lowest is 0, which is off.
    pub sidetone_max: u8,
    /// Switching off by itself after some minutes.
    pub power_off: Offer,
    /// The timers that may be set, in minutes; 0 is never. Empty when it cannot be changed.
    pub power_off_choices: &'static [u8],
    /// Whether it reports the position of its game and chat dial.
    pub balance: bool,
    /// For a headset that reports its battery as a voltage.
    pub curves: Option<Curves>,
}

const STEELSERIES: u16 = 0x1038;
const LOGITECH: u16 = 0x046D;
const CORSAIR: u16 = 0x1B1C;
const HP: u16 = 0x03F0;

/// `SteelSeries` settings that cannot be read back.
const NO_READ_BACK: &str = "this headset does not say what it is set to, so a change could not be \
                            checked";
/// A Nova 7 with the newer firmware, other than the one the read-back was seen on.
const NOT_SEEN: &str = "reading the setting back has not been seen on this model yet, so a change \
                        could not be checked";
/// Only one independent source for a command.
const ONE_SOURCE: &str = "how to change it on this model is not confirmed yet";
/// No source has a command for it.
const UNKNOWN: &str = "how to change it on this model is not known";
/// The sources contradict each other.
const DISAGREE: &str = "what is known about changing it on this model is contradictory, so Device Center \
                        does not try";

/// 10, 25 and 60 % of the curves, in mV. `docs/headset-id-audit.md`, "Battery words".
const G933_CURVES: Curves = Curves {
    a: [3546, 3592, 3640],
    b: [3570, 3595, 3701],
};
const G733_CURVES: Curves = Curves {
    a: [3500, 3675, 3850],
    b: [3671, 3734, 3859],
};
const G535_CURVES: Curves = Curves {
    a: [3686, 3748, 3889],
    b: [3671, 3734, 3859],
};
const PRO_X_CURVES: Curves = Curves {
    a: [3693, 3760, 3894],
    b: [3671, 3734, 3859],
};

/// The choices of the maker's own app (Linux-Arctis-Manager ce07325,
/// `src/linux_arctis_manager/devices/nova_7_wireless_perc_battery.yaml`, `pm_shutdown`).
const NOVA_MINUTES: &[u8] = &[0, 1, 5, 10, 15, 30, 45, 60, 75, 90];
/// The values a Logitech headset was seen to accept (`HeadsetControl` daba7f2, `logitech_g535.hpp`,
/// `validateInactiveTime`; `g933-utils` cb79d38, `notes/notes.txt`).
const LOGITECH_MINUTES: &[u8] = &[0, 1, 2, 5, 10, 15, 30];
/// `HyperHeadset` 4575766, `old_cloud_2_doc/Headset_protocol.md`, "Set Auto Power Off".
const HYPERX_MINUTES: &[u8] = &[0, 5, 10, 15, 20, 30];

/// The choices, unless the timer cannot be changed.
const fn minutes(offer: Offer, choices: &'static [u8]) -> &'static [u8] {
    match offer {
        Offer::Change => choices,
        Offer::No(_) => &[],
    }
}

const fn logitech(
    products: &'static [u16],
    name: &'static str,
    curves: Curves,
    usage: (u16, u16),
    power_off: Offer,
) -> Model {
    Model {
        vendor: LOGITECH,
        products,
        maker: "Logitech",
        name,
        family: Family::HidPp,
        interface: 3,
        usage,
        report: 0x11,
        sidetone: Offer::Change,
        sidetone_max: 100,
        power_off,
        power_off_choices: minutes(power_off, LOGITECH_MINUTES),
        balance: false,
        curves: Some(curves),
    }
}

const fn steelseries(
    products: &'static [u16],
    name: &'static str,
    family: Family,
    settings: Offer,
) -> Model {
    Model {
        vendor: STEELSERIES,
        products,
        maker: "SteelSeries",
        name,
        family,
        interface: 3,
        usage: (0xFFC0, 1),
        report: 0,
        sidetone: settings,
        sidetone_max: 3,
        power_off: settings,
        power_off_choices: minutes(settings, NOVA_MINUTES),
        balance: true,
        curves: None,
    }
}

/// Logitech's HID++ collection for long reports.
const HIDPP_LONG: (u16, u16) = (0xFF43, 0x0202);

/// Every headset this app opens.
pub static MODELS: &[Model] = &[
    steelseries(
        &[0x227E],
        "Arctis Nova 7 Gen 2",
        Family::NovaPercent,
        Offer::Change,
    ),
    steelseries(
        &[0x22A1, 0x22A5, 0x22A9, 0x22AD, 0x229E],
        "Arctis Nova 7 or 7X (newer firmware)",
        Family::NovaPercent,
        Offer::No(NOT_SEEN),
    ),
    steelseries(
        &[0x2202, 0x2206, 0x223A, 0x227A],
        "Arctis Nova 7 or 7X",
        Family::NovaSteps,
        Offer::No(NO_READ_BACK),
    ),
    steelseries(
        &[0x220E, 0x2236],
        "Arctis 7+",
        Family::NovaSteps,
        Offer::No(NO_READ_BACK),
    ),
    logitech(
        &[0x0AB5, 0x0AFE],
        "G733",
        G733_CURVES,
        HIDPP_LONG,
        Offer::Change,
    ),
    logitech(&[0x0A5B], "G933", G933_CURVES, HIDPP_LONG, Offer::Change),
    logitech(
        &[0x0A87],
        "G935",
        G933_CURVES,
        HIDPP_LONG,
        Offer::No(ONE_SOURCE),
    ),
    logitech(
        &[0x0AC4],
        "G535",
        G535_CURVES,
        (0x000C, 1),
        Offer::No(ONE_SOURCE),
    ),
    logitech(
        &[0x0ABA],
        "PRO X Wireless",
        PRO_X_CURVES,
        HIDPP_LONG,
        Offer::No(DISAGREE),
    ),
    Model {
        vendor: CORSAIR,
        products: &[0x0A51, 0x0A55, 0x0A75],
        maker: "Corsair",
        name: "Void Elite Wireless",
        family: Family::CorsairVoid,
        interface: 3,
        usage: (0xFFC5, 1),
        report: 0xC9,
        sidetone: Offer::No(DISAGREE),
        sidetone_max: 0,
        power_off: Offer::No(UNKNOWN),
        power_off_choices: &[],
        balance: false,
        curves: None,
    },
    Model {
        vendor: HP,
        products: &[0x018B, 0x0696],
        maker: "HyperX",
        name: "Cloud II Wireless",
        family: Family::CloudTwo,
        interface: 0,
        usage: (0xFF90, 0x0303),
        report: 0x06,
        sidetone: Offer::No(ONE_SOURCE),
        sidetone_max: 0,
        power_off: Offer::Change,
        power_off_choices: HYPERX_MINUTES,
        balance: false,
        curves: None,
    },
    Model {
        vendor: HP,
        products: &[0x02CC],
        maker: "HyperX",
        name: "Cloud III S Wireless",
        family: Family::CloudThreeS,
        interface: 3,
        usage: (0x01C0, 1),
        report: 0x0C,
        sidetone: Offer::Change,
        sidetone_max: 1,
        power_off: Offer::No(ONE_SOURCE),
        power_off_choices: &[],
        balance: false,
        curves: None,
    },
];

/// The model of a dongle.
#[must_use]
pub fn find(vendor: u16, product: u16) -> Option<&'static Model> {
    MODELS
        .iter()
        .find(|m| m.vendor == vendor && m.products.contains(&product))
}
