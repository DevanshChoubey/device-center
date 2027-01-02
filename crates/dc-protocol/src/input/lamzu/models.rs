//! Which mice are known, and what each has.

use dc_core::input::InputField;

use super::super::{Channel, Family, Kind, Model, Plug};
use super::report::LENGTH;
use std::time::Duration;

/// Lamzu, first the Maya X and then all others. The first also has the one receiver of `WLmouse` that comes with several mice.
const L1: u16 = 0x373E;
const L2: u16 = 0x37B0;
/// `WLmouse`.
const WL: u16 = 0x36A7;
/// Glorious, whose older wireless mice answer the question for the battery in the same way. Their settings can be written and not read, so nothing
/// is changed on them.
const GLORIOUS: u16 = 0x258A;

/// A mouse, by its ids at its cable.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Mouse {
    pub(super) vendor: u16,
    pub(super) product: u16,
    pub(super) name: &'static str,
    /// The highest resolution its maker's app offers.
    pub(super) most_dpi: u16,
    /// Whether the app offers the height of 0.7 mm.
    pub(super) low_height: bool,
    /// The times until it sleeps that the app offers, in seconds.
    pub(super) times: &'static [u16],
    /// The settings that somebody changed on a real one, and read back.
    pub(super) tried: &'static [InputField],
}

impl Mouse {
    /// Whether it is a `WLmouse`: it has six stages where the others have five, a byte more with the height, and can be told never to sleep.
    pub(super) const fn is_wl(&self) -> bool {
        self.vendor == WL
    }

    pub(super) const fn maker(&self) -> &'static str {
        if self.is_wl() { "WLmouse" } else { "Lamzu" }
    }
}

const NOBODY: &[InputField] = &[];
const EVERYTHING: &[InputField] = &[
    InputField::Profile,
    InputField::DpiStages,
    InputField::LiftOff,
    InputField::StraightLines,
    InputField::MotionSync,
    InputField::RippleControl,
    InputField::PollingRate,
    InputField::SleepAfter,
    InputField::Debounce,
];
/// `DenzoNL/lamzuctl` `d16e85ae`, `PROTOCOL.md`, section 15.
const MAYA_X: &[InputField] = &[
    InputField::Profile,
    InputField::DpiStages,
    InputField::PollingRate,
    InputField::SleepAfter,
];
/// `man1akmn/BeastHub` `b366ffbe`, `docs/SUPPORTED_FEATURES.md` 34-37, behind its receiver.
const BEAST_MAX: &[InputField] = &[InputField::DpiStages, InputField::PollingRate];

/// The times of Lamzu's app, for the older and the newer mice, and those that `WLmouse`'s app has.
const SHORT: &[u16] = &[10, 30, 60, 300, 600, 1800];
const LONG: &[u16] = &[60, 300, 600, 900, 1200, 1500];
const MINUTES: &[u16] = &[0, 60, 120, 180, 300, 600, 900, 1200, 1800];

/// The list of the mice in Lamzu's web app.
macro_rules! ctl_list {
    ($line:literal) => {
        concat!(
            "https://github.com/DenzoNL/lamzuctl/blob/d16e85ae5c76af596c123ba99b288505a99a5950/crates/lamzu-core/src/device_db.rs#",
            $line
        )
    };
}
/// The commands of that app, and what a Maya X did.
macro_rules! ctl {
    ($line:literal) => {
        concat!(
            "https://github.com/DenzoNL/lamzuctl/blob/d16e85ae5c76af596c123ba99b288505a99a5950/PROTOCOL.md#",
            $line
        )
    };
}
/// The list of the mice in `WLmouse`'s web app, as it is.
macro_rules! wl_list {
    ($line:literal) => {
        concat!(
            "https://github.com/Creationsss/wl-mouse/blob/946cc06f43859a39ad2c3a40cf3b065638c9c52c/data/env-models.json#",
            $line
        )
    };
}
/// The commands of that app, and what a HUAN did.
macro_rules! hub {
    ($line:literal) => {
        concat!(
            "https://github.com/ARTJ1/WLMouseHub/blob/3166992d317bf0ae7f432a57719c0dbd2de15c24/docs/PROTOCOL.md#",
            $line
        )
    };
}
pub(super) use {ctl, hub};

/// The rates of a link, as [`Model::variant`].
const TO_1000: u8 = 0;
/// From 500.
const TO_8000: u8 = 1;
/// From 125.
const ALL: u8 = 2;
/// Beside it: more than one mouse comes with this receiver, and it says which one it has.
const SHARED: u8 = 4;

const fn model(vendor: u16, product: u16, plug: Plug, name: &'static str, variant: u8) -> Model {
    Model {
        vendor,
        product,
        // The receiver with this id comes with WLmouse's mice.
        maker: if vendor == WL || (vendor == L1 && product == 0x0065) {
            "WLmouse"
        } else if vendor == GLORIOUS {
            "Glorious"
        } else {
            "Lamzu"
        },
        name,
        kind: Kind::Mouse,
        plug,
        family: Family::Lamzu,
        // On a Maya X, an Inca, a Thorn V2, a HUAN and a Beast Max.
        interface: 2,
        usage: (0xFFFF, 0),
        channel: Channel::Feature(LENGTH),
        variant,
        charging: true,
        wait: Duration::from_millis(15),
    }
}

const fn receiver(vendor: u16, product: u16, name: &'static str, variant: u8) -> Model {
    model(vendor, product, Plug::Receiver, name, variant)
}

/// The mice, and with each its cable. The source stands beside it.
macro_rules! mice {
    ($($vendor:ident $product:literal $name:literal $dpi:literal $low:literal $times:ident $rates:ident $tried:ident $source:expr;)+) => {
        /// Every mouse by its cable.
        #[rustfmt::skip]
        const CABLES: [Model; MICE.len()] = [$(model($vendor, $product, Plug::Cable, $name, $rates),)+];

        /// Every mouse.
        #[rustfmt::skip]
        pub(super) const MICE: &[Mouse] = &[
            $(Mouse {
                vendor: $vendor,
                product: $product,
                name: $name,
                most_dpi: $dpi,
                low_height: $low,
                times: $times,
                tried: $tried,
            },)+
        ];

        /// Where the maker's app lists each, in the order of the mice.
        #[rustfmt::skip]
        pub const SOURCES: &[&str] = &[$($source,)+];
    };
}

mice! {
    L1 0x001C "Maya X" 30_000 true SHORT TO_1000 MAYA_X ctl_list!("L318");
    L2 0x001F "Maya X V2" 30_000 true SHORT TO_1000 NOBODY ctl_list!("L322");
    L2 0x0005 "Tachi" 30_000 true SHORT TO_1000 NOBODY ctl_list!("L326");
    L2 0x0009 "Inca" 30_000 true SHORT TO_1000 NOBODY ctl_list!("L329");
    L2 0x0011 "Maya" 30_000 true SHORT TO_1000 NOBODY ctl_list!("L332");
    L2 0x0007 "Paro" 30_000 true SHORT TO_1000 NOBODY ctl_list!("L337");
    L2 0x0017 "Thorn" 30_000 true SHORT TO_1000 NOBODY ctl_list!("L340");
    L2 0x0021 "Thorn V2" 30_000 true SHORT TO_1000 NOBODY ctl_list!("L343");
    L2 0x001C "Tachi Lite" 30_000 true SHORT TO_1000 NOBODY ctl_list!("L345");
    L2 0x0025 "Atlantis OG Champion" 30_000 true SHORT TO_1000 NOBODY ctl_list!("L347");
    L2 0x0028 "Atlantis Mini" 30_000 true SHORT TO_1000 NOBODY ctl_list!("L349");
    L2 0x002C "Maya M (54H20)" 30_000 true SHORT TO_8000 NOBODY ctl_list!("L354");
    L2 0x0030 "Thorn V2 (54H20)" 50_000 true LONG TO_8000 NOBODY ctl_list!("L355");
    L2 0x0040 "Thorn V2 (54H20, revision 2)" 50_000 true LONG TO_8000 EVERYTHING ctl_list!("L356");
    L2 0x0034 "DM198 (54H20)" 30_000 true SHORT TO_8000 NOBODY ctl_list!("L359");
    L2 0x0038 "DM198 OP (54H20)" 30_000 true SHORT TO_8000 NOBODY ctl_list!("L360");
    L2 0x003C "Maya (54H20)" 30_000 true SHORT TO_8000 NOBODY ctl_list!("L361");
    L2 0x0042 "Orcus" 50_000 true LONG TO_8000 NOBODY ctl_list!("L362");
    L2 0x003A "Maya X (54H20)" 30_000 true SHORT TO_8000 NOBODY ctl_list!("L365");
    L2 0x003E "Atlantis Mini (54H20)" 30_000 true SHORT TO_8000 NOBODY ctl_list!("L367");
    L2 0x0044 "Maya X (LM20)" 50_000 true LONG TO_8000 NOBODY ctl_list!("L371");
    L2 0x0052 "Maya M (LM20)" 50_000 true LONG TO_8000 NOBODY ctl_list!("L372");
    L2 0x0050 "Maya (LM20)" 50_000 true LONG TO_8000 NOBODY ctl_list!("L373");
    L2 0x0056 "Orcus V2 (LM20)" 50_000 true LONG TO_8000 NOBODY ctl_list!("L374");
    L2 0x0058 "LX11 (LM20)" 50_000 true LONG TO_8000 NOBODY ctl_list!("L375");
    L2 0x005A "Inca V2 (LM20)" 50_000 true LONG TO_8000 NOBODY ctl_list!("L376");
    L2 0x0046 "Mini (LM20)" 50_000 true LONG TO_8000 NOBODY ctl_list!("L379");
    WL 0xA864 "HUAN" 30_000 true MINUTES ALL EVERYTHING wl_list!("L23");
    WL 0xA859 "HUAN M" 50_000 true MINUTES ALL NOBODY wl_list!("L101");
    WL 0xA867 "Beast Miao" 30_000 true MINUTES TO_1000 NOBODY wl_list!("L179");
    WL 0xA873 "Strider" 30_000 true MINUTES TO_1000 NOBODY wl_list!("L254");
    WL 0xA875 "Ying" 30_000 true MINUTES TO_1000 NOBODY wl_list!("L329");
    WL 0xA879 "Sword X" 30_000 true MINUTES TO_1000 NOBODY wl_list!("L404");
    WL 0xA886 "Beast Mini" 26_000 false MINUTES TO_1000 NOBODY wl_list!("L479");
    WL 0xA869 "Beast Mini Pro" 30_000 true MINUTES TO_1000 NOBODY wl_list!("L554");
    WL 0xA881 "Beast Max" 30_000 true MINUTES TO_1000 BEAST_MAX wl_list!("L629");
    WL 0xA884 "Beast X" 26_000 false MINUTES TO_1000 NOBODY wl_list!("L704");
    WL 0xA871 "Beast X Pro" 30_000 true MINUTES TO_1000 NOBODY wl_list!("L779");
    WL 0xA861 "Beast G" 30_000 true MINUTES ALL NOBODY wl_list!("L854");
    WL 0xA857 "Beast X V2" 50_000 true MINUTES ALL NOBODY wl_list!("L929");
}

/// The receivers. One that comes with one mouse has its name, and is not asked which one it is: it has no other. The same two lists name
/// them, the ones of Lamzu's in lines 318 to 384.
#[rustfmt::skip]
const RECEIVERS: [Model; 37] = [
    receiver(L1, 0x001D, "Maya X", TO_1000),
    receiver(L1, 0x001E, "Maya X", TO_8000),
    receiver(L1, 0x0016, "Maya X V2", TO_8000),
    receiver(L2, 0x000B, "Tachi", TO_1000),
    receiver(L2, 0x000C, "Tachi", TO_8000),
    receiver(L2, 0x000F, "Inca", TO_1000),
    receiver(L2, 0x0010, "Inca", TO_8000),
    receiver(L2, 0x0013, "Maya", TO_1000),
    receiver(L2, 0x0015, "Maya", TO_8000),
    receiver(L2, 0x000D, "Paro", TO_1000),
    receiver(L2, 0x000E, "Paro", TO_8000),
    receiver(L2, 0x0019, "Thorn", TO_1000),
    receiver(L2, 0x001B, "Thorn", TO_8000),
    receiver(L2, 0x0023, "Thorn V2", TO_8000),
    receiver(L2, 0x001E, "Tachi Lite", TO_8000),
    receiver(L2, 0x0027, "Atlantis OG Champion", TO_8000),
    receiver(L2, 0x002A, "Atlantis Mini", TO_8000),
    receiver(L2, 0x002B, "Atlantis Mini", TO_1000),
    receiver(L2, 0x003B, "Maya X (54H20)", TO_8000),
    receiver(L2, 0x003F, "Atlantis Mini (54H20)", TO_8000),
    // Two revisions of the mouse come with it, so it is asked which one it has.
    receiver(L2, 0x0032, "Thorn V2 (54H20)", TO_8000 | SHARED),
    receiver(L2, 0x0054, "Mini (LM20)", TO_8000),
    receiver(L2, 0x002E, "mouse receiver", TO_8000 | SHARED),
    receiver(L2, 0x0036, "mouse receiver", TO_8000 | SHARED),
    receiver(L2, 0x0048, "mouse receiver", TO_8000 | SHARED),
    receiver(WL, 0xA863, "mouse receiver", ALL | SHARED),
    receiver(WL, 0xA866, "Beast Miao", ALL),
    receiver(WL, 0xA872, "Strider", ALL),
    receiver(WL, 0xA874, "Ying", ALL),
    receiver(WL, 0xA878, "Sword X", ALL),
    receiver(WL, 0xA885, "Beast Mini", ALL),
    receiver(WL, 0xA868, "Beast Mini Pro", ALL),
    receiver(WL, 0xA880, "Beast Max", ALL),
    receiver(WL, 0xA883, "Beast X", ALL),
    receiver(WL, 0xA870, "Beast X Pro", ALL),
    receiver(WL, 0xA860, "Beast G", ALL),
    receiver(WL, 0xA856, "Beast X V2", ALL),
];

/// The receivers with 1000 Hz and those of no certain mouse.
#[rustfmt::skip]
const MORE_RECEIVERS: [Model; 4] = [
    receiver(L2, 0x0001, "mouse receiver", TO_8000 | SHARED),
    receiver(L2, 0x0003, "mouse receiver", TO_1000 | SHARED),
    receiver(L1, 0x0065, "mouse receiver", TO_1000 | SHARED),
    receiver(WL, 0xA882, "mouse receiver", TO_1000 | SHARED),
];

/// A Glorious mouse, by its cable and its receiver.
macro_rules! glorious {
    ($($cable:literal $receiver:literal $name:literal $file:literal;)+) => {
        #[rustfmt::skip]
        const GLORIOUS_CABLES: [Model; 11] = [$(model(GLORIOUS, $cable, Plug::Cable, $name, TO_1000),)+];
        #[rustfmt::skip]
        const GLORIOUS_RECEIVERS: [Model; 11] = [$(model(GLORIOUS, $receiver, Plug::Receiver, $name, TO_1000),)+];

        /// What has both ids of each. The same pairs: `OpenMouse-Project/mouse-protocol` `ef29e64d`, `src/drivers/vendors.ts`,
        /// `GLORIOUS_CLASSIC_PRODUCTS`, and `src/glorious-core2/index.ts`, which read them in Glorious CORE.
        #[rustfmt::skip]
        #[cfg(test)]
        pub(super) const GLORIOUS_SOURCES: &[&str] = &[$(concat!(
            "https://github.com/AwesomeTy18/GloriousBatteryMonitor/blob/e508d73f4e2ff870a65eddc2b76746f1a5c35c95/Mice/", $file, ".cs"
        ),)+];
    };
}

glorious! {
    0x2011 0x2022 "Model O Wireless" "ModelOWireless";
    0x2013 0x2024 "Model O- Wireless" "ModelOMinusWireless";
    0x2012 0x2023 "Model D Wireless" "ModelDWireless";
    0x2014 0x2025 "Model D- Wireless" "ModelDMinusWireless";
    0x2015 0x2027 "Model O Pro Wireless" "ModelOProWireless";
    0x2019 0x2033 "Model O 2 Pro" "ModelO2ProWireless";
    0x201A 0x2034 "Model D 2 Pro" "ModelD2ProWireless";
    0x201B 0x2035 "Model O 2 Pro 4K/8K" "ModelO2Pro4k8kWireless";
    0x201C 0x2036 "Model D 2 Pro 4K/8K" "ModelD2Pro4k8kWireless";
    0x2018 0x2031 "Series One Pro" "SeriesOneProWireless";
    0x201D 0x2039 "Series Two Pro" "SeriesTwoProWireless";
}

/// Whether only the battery of `model` is read.
#[cfg(test)]
pub(super) fn has_only_battery(model: &Model) -> bool {
    model.vendor == GLORIOUS
}

/// Every mouse by its cable, and every receiver.
pub fn models() -> impl Iterator<Item = &'static Model> {
    static CABLED: [Model; MICE.len()] = CABLES;
    static AIR: [Model; 37] = RECEIVERS;
    static MORE: [Model; 4] = MORE_RECEIVERS;
    static OTHERS: [Model; 11] = GLORIOUS_CABLES;
    static THEIR_RECEIVERS: [Model; 11] = GLORIOUS_RECEIVERS;
    let glorious = OTHERS.iter().chain(&THEIR_RECEIVERS);
    CABLED.iter().chain(&AIR).chain(&MORE).chain(glorious)
}

/// Whether the receiver `model` comes with more than one mouse.
pub(super) fn is_shared(model: &Model) -> bool {
    model.variant & SHARED != 0
}

/// The rates that the link to `model` has.
pub(super) fn rates(model: &Model) -> std::ops::RangeInclusive<u16> {
    match model.variant & !SHARED {
        TO_1000 => 125..=1000,
        TO_8000 => 500..=8000,
        _ => 125..=8000,
    }
}

/// The mouse with these ids by its cable, as a receiver says them.
pub(super) fn that_is((vendor, product): (u16, u16)) -> Option<&'static Mouse> {
    MICE.iter()
        .find(|m| (m.vendor, m.product) == (vendor, product))
}

/// The mouse of `model`; `None` for a receiver that comes with several.
pub(super) fn mouse(model: &Model) -> Option<&'static Mouse> {
    let same = |m: &&Mouse| m.name == model.name && m.maker() == model.maker;
    MICE.iter().find(same).filter(|_| !is_shared(model))
}
