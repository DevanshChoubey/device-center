//! Which mice are known, and what each has.

use std::time::Duration;

use dc_core::input::InputField;

use super::super::fetched::Fetching;
use super::super::{ANY_INTERFACE, Channel, Family, Kind, Model, Plug};
use super::report::{NORDIC, OTHER};

/// Rapoo.
const VENDOR: u16 = 0x24AE;

/// The dialects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Line {
    /// The mice on `nRF54` (`VT_nrf54L` in the web driver, `MouseForNordic54` in A HUB).
    Nordic,
    /// The first 4K and HSDM mice (`MouseForRealtek`), which lose questions. Of the ones with a later command set one is known, a
    /// VT3 Pro, and that one took this set.
    Lossy,
    /// The first VT9 Pro on `nRF52`. Two sources disagree on how it counts resolutions, so only the battery is read.
    Older,
    /// An office mouse: only the battery is read.
    Office,
}

impl Line {
    /// The number of its report, and the length with it.
    pub(super) const fn report(self) -> (u8, usize) {
        match self {
            Self::Nordic => NORDIC,
            Self::Lossy | Self::Older | Self::Office => OTHER,
        }
    }

    pub(super) const fn loses_questions(self) -> bool {
        matches!(self, Self::Lossy)
    }

    const fn how(self) -> Fetching {
        match self {
            Self::Nordic | Self::Older => Fetching::Emptied,
            Self::Lossy => Fetching::AfterBusy,
            Self::Office => Fetching::Once,
        }
    }

    /// How long it needs before the answer is looked for.
    const fn wait(self) -> Duration {
        Duration::from_millis(match self {
            Self::Nordic => 10,
            Self::Lossy => 2,
            Self::Older => 50,
            Self::Office => 100,
        })
    }
}

/// A mouse with its two ids.
#[derive(Debug)]
pub(super) struct Mouse {
    /// The id of its receiver.
    pub(super) receiver: u16,
    /// The id by its cable, which it also says behind a receiver.
    pub(super) cable: u16,
    /// Its name.
    pub(super) name: &'static str,
    pub(super) line: Line,
    /// The highest resolution it takes, 0 where the resolutions are not read.
    pub(super) most_dpi: u16,
    /// The settings that somebody changed on a real one, and read back.
    pub(super) tried: &'static [InputField],
}

impl Mouse {
    /// Whether the height is counted from 0.7 mm: on the two newer sensors. For the PAW3398 the list of the maker's app says from 1.0 mm,
    /// and a VT2 showed another number (`baoru0908/rapoo-vt2-hid-protocol` `132cb3c5`, `docs/protocol.md` 171).
    pub(super) const fn has_known_heights(&self) -> bool {
        self.most_dpi > D26
    }
}

const NOBODY: &[InputField] = &[];
/// `baoru0908/rapoo-vt2-hid-protocol` `132cb3c5`, `docs/device-vt2.md`, and `OpenMouse` `ef29e64d`, `docs/rapoo-vt2.md` 50-55.
const VT2: &[InputField] = &[
    InputField::DpiStages,
    InputField::PollingRate,
    InputField::MotionSync,
    InputField::SleepAfter,
];
/// `hschraep/open-ahub` `5b87d097`, `README.md`, "Verified".
const VT3: &[InputField] = VT2;
/// `matheus-wallace/rapoo-vt7max-linux` `ab911c24`, `docs/PROTOCOL.md` 5-7.
const VT7_MAX: &[InputField] = &[
    InputField::DpiStages,
    InputField::PollingRate,
    InputField::MotionSync,
    InputField::SleepAfter,
    InputField::LiftOff,
];
/// `nico2525nn/rapoo-control` `cc597229`, `README.md`, "Verified".
const VT9_PRO_4K: &[InputField] = VT2;
/// `D3m0nZOnFire/mousectl` `8a8ddd77`, `docs/PROTOCOLS.md` 47: every setting, by the receiver.
const VT3_PRO: &[InputField] = VT2;

const D26: u16 = 26_000;
const D45: u16 = 45_000;
const D60: u16 = 60_000;

/// The list of the mice in Rapoo's web driver.
macro_rules! hub {
    ($line:literal) => {
        concat!(
            "https://github.com/hschraep/open-ahub/blob/5b87d0975706feaccf63984abdac507d9b177ded/device-models.json#",
            $line
        )
    };
}
/// The list of the mice in `RapooDevice.dll`.
macro_rules! ahub {
    ($line:literal) => {
        concat!(
            "https://github.com/nico2525nn/rapoo-control/blob/cc5972290042f0457ec0ddeaa588a6bf9368acb4/uno/RapooControl/Device/Catalog.g.cs#",
            $line
        )
    };
}
/// A VT7 MAX, and Rapoo's desktop library and web driver.
macro_rules! vt7 {
    ($line:literal) => {
        concat!(
            "https://github.com/matheus-wallace/rapoo-vt7max-linux/blob/ab911c2423addb912f9880f14b36a495147e02e1/docs/PROTOCOL.md#",
            $line
        )
    };
}
/// Another VT7 MAX.
macro_rules! rvt {
    ($line:literal) => {
        concat!(
            "https://github.com/matheusgomes062/rvt/blob/e0454e07ef93cd9252156a12663d8c7f72dd438e/docs/PROTOCOL.md#",
            $line
        )
    };
}
/// A VT2.
macro_rules! vt2 {
    ($rest:literal) => {
        concat!(
            "https://github.com/baoru0908/rapoo-vt2-hid-protocol/blob/132cb3c52f3c7a8736b59b6717a1c163a19f7753/",
            $rest
        )
    };
}
macro_rules! openmouse {
    ($rest:literal) => {
        concat!(
            "https://github.com/OpenMouse-Project/mouse-protocol/blob/ef29e64d2cacd845c9a312715c67a10ecea59a43/",
            $rest
        )
    };
}
/// A VT9 Pro on `nRF52`. No licence: facts only.
macro_rules! teardown {
    ($line:literal) => {
        concat!(
            "https://github.com/sahil-tgs/rapoo-vt9-mac/blob/ea0946b97ea08df07957f20f56abd637c132c8a3/teardown/TEARDOWN.md#",
            $line
        )
    };
}
pub(super) use {ahub, openmouse, rvt, vt2, vt7};

const fn model(line: Line, product: u16, plug: Plug, name: &'static str) -> Model {
    Model {
        vendor: VENDOR,
        product,
        maker: "Rapoo",
        name,
        kind: Kind::Mouse,
        plug,
        family: Family::Rapoo,
        // Interface 1 on every one of which somebody wrote it down.
        interface: match line {
            Line::Office => ANY_INTERFACE,
            Line::Nordic | Line::Lossy | Line::Older => 1,
        },
        usage: (0xFF00, 0x0E),
        channel: Channel::Fetched {
            report: (line.report().0, line.report().1.saturating_sub(1)),
            how: line.how(),
        },
        variant: 0,
        charging: !matches!(line, Line::Office),
        wait: line.wait(),
    }
}

/// Both lists of the same mice: the ids that are looked for, and what each has.
macro_rules! mice {
    ($($line:ident $dpi:ident $receiver:literal $cable:literal $name:literal $list:ident!($at:literal), $tried:ident;)+) => {
        /// Every mouse by its receiver and by its cable.
        #[rustfmt::skip]
        pub const MODELS: &[Model] = &[
            $(
                model(Line::$line, $receiver, Plug::Receiver, $name),
                model(Line::$line, $cable, Plug::Cable, $name),
            )+
        ];

        /// The receivers, and what shows that no keyboard can use each: a list of Rapoo's has it as that of a mouse, or somebody has that
        /// mouse. It is the source for the mouse, too.
        pub const RECEIVERS: &[(u16, u16, &str)] = &[$((VENDOR, $receiver, concat!("listed as the receiver of a mouse, or used with one: `", $list!($at), "`")),)+];

        pub(super) const MICE: &[Mouse] = &[
            $(Mouse {
                receiver: $receiver,
                cable: $cable,
                name: $name,
                line: Line::$line,
                most_dpi: $dpi,
                tried: $tried,
            },)+
        ];
    };
}

const NONE: u16 = 0;

#[rustfmt::skip]
mice! {
    Nordic D26 0x1410 0x4610 "VT0" hub!("L620"), NOBODY;
    Nordic D45 0x14A1 0x46A1 "VT0 Air MAX" hub!("L674"), NOBODY;
    Nordic D45 0x1420 0x4620 "VT0 MAX" hub!("L728"), NOBODY;
    Nordic D45 0x144A 0x464A "VT0 MAX MASTER" hub!("L782"), NOBODY;
    Nordic D26 0x1415 0x4615 "VT1" hub!("L836"), NOBODY;
    Nordic D45 0x1444 0x4644 "VT1 MAX" hub!("L898"), NOBODY;
    Nordic D60 0x1B0A 0x4B0A "VT1S MAX V2" hub!("L1014"), NOBODY;
    Nordic D45 0x146A 0x466A "VT1S V2" hub!("L1068"), NOBODY;
    Nordic D26 0x1422 0x4622 "VT2" hub!("L1122"), VT2;
    Nordic D60 0x1B12 0x4B12 "VT2 Air MAX V2" hub!("L1184"), NOBODY;
    Nordic D45 0x1423 0x4623 "VT2 MAX" hub!("L1238"), NOBODY;
    Nordic D60 0x1B17 0x4B17 "VT2 MAX Gen 3" hub!("L1300"), NOBODY;
    Nordic D60 0x1475 0x4675 "VT2 MAX MASTER V2" hub!("L1362"), NOBODY;
    Nordic D60 0x1B09 0x4B09 "VT2 MAX V2" hub!("L1416"), NOBODY;
    Nordic D45 0x1468 0x4668 "VT2 V2" hub!("L1632"), NOBODY;
    Nordic D45 0x14A4 0x46A4 "VT2K MAX" hub!("L1686"), NOBODY;
    Nordic D60 0x1B13 0x4B13 "VT2S Air MAX V2" hub!("L1748"), NOBODY;
    Nordic D60 0x1476 0x4676 "VT2S MAX MASTER V2" hub!("L1802"), NOBODY;
    Nordic D60 0x1B04 0x4B04 "VT2S MAX V2" hub!("L1856"), NOBODY;
    Nordic D45 0x145D 0x465D "VT2S V2" hub!("L1910"), NOBODY;
    Nordic D26 0x1412 0x4612 "VT3" hub!("L1964"), VT3;
    Nordic D60 0x1B0C 0x4B0C "VT3 Air MAX V2" hub!("L2026"), NOBODY;
    Nordic D45 0x1417 0x4617 "VT3 MAX" hub!("L2088"), NOBODY;
    Nordic D60 0x1B18 0x4B18 "VT3 MAX Gen 3" hub!("L2150"), NOBODY;
    Nordic D60 0x146D 0x466D "VT3 MAX MASTER V2" hub!("L2212"), NOBODY;
    Nordic D60 0x1B06 0x4B06 "VT3 MAX V2" hub!("L2274"), NOBODY;
    Nordic D60 0x14A5 0x46A5 "VT3 Pro V2" hub!("L2336"), NOBODY;
    Nordic D45 0x1462 0x4662 "VT3 V2" hub!("L2398"), NOBODY;
    Nordic D26 0x1411 0x4611 "VT3S" hub!("L2460"), NOBODY;
    Nordic D60 0x1B0D 0x4B0D "VT3S Air MAX V2" hub!("L2514"), NOBODY;
    Nordic D45 0x14A2 0x46A2 "VT3S Air MAX" hub!("L2568"), NOBODY;
    Nordic D45 0x1421 0x4621 "VT3S MAX" hub!("L2622"), NOBODY;
    Nordic D45 0x144B 0x464B "VT3S MAX MASTER" hub!("L2676"), NOBODY;
    Nordic D60 0x146E 0x466E "VT3S MAX MASTER V2" hub!("L2730"), NOBODY;
    Nordic D60 0x1B07 0x4B07 "VT3S MAX V2" hub!("L2784"), NOBODY;
    Nordic D60 0x14A6 0x46A6 "VT3S Pro V2" hub!("L2838"), NOBODY;
    Nordic D45 0x1464 0x4664 "VT3S V2" hub!("L2892"), NOBODY;
    Nordic D60 0x1B14 0x4B14 "VT4 Air MAX V2" hub!("L2946"), NOBODY;
    Nordic D60 0x1477 0x4677 "VT4 MAX MASTER V2" hub!("L3000"), NOBODY;
    Nordic D60 0x1B03 0x4B03 "VT4 MAX V2" hub!("L3054"), NOBODY;
    Nordic D45 0x145B 0x465B "VT4 V2" hub!("L3108"), NOBODY;
    Nordic D26 0x1451 0x4651 "VT6" hub!("L3162"), NOBODY;
    Nordic D45 0x1452 0x4652 "VT6 MAX" hub!("L3224"), NOBODY;
    Nordic D26 0x1413 0x4613 "VT7" hub!("L3286"), NOBODY;
    Nordic D60 0x1B0E 0x4B0E "VT7 Air MAX V2" hub!("L3348"), NOBODY;
    Nordic D45 0x1416 0x4616 "VT7 MAX" hub!("L3410"), VT7_MAX;
    Nordic D60 0x1B19 0x4B19 "VT7 MAX Gen 3" hub!("L3472"), NOBODY;
    Nordic D60 0x1470 0x4670 "VT7 MAX MASTER V2" hub!("L3534"), NOBODY;
    Nordic D60 0x1B05 0x4B05 "VT7 MAX V2" hub!("L3596"), NOBODY;
    Nordic D60 0x14A7 0x46A7 "VT7 Pro V2" hub!("L3658"), NOBODY;
    Nordic D45 0x1460 0x4660 "VT7 V2" hub!("L3774"), NOBODY;
    Nordic D60 0x1B0F 0x4B0F "VT7S Air MAX V2" hub!("L3836"), NOBODY;
    Nordic D60 0x1471 0x4671 "VT7S MAX MASTER V2" hub!("L3890"), NOBODY;
    Nordic D60 0x1B02 0x4B02 "VT7S MAX V2" hub!("L3944"), NOBODY;
    Nordic D60 0x14A8 0x46A8 "VT7S Pro V2" hub!("L3998"), NOBODY;
    Nordic D45 0x1459 0x4659 "VT7S V2" hub!("L4052"), NOBODY;
    Nordic D60 0x1B15 0x4B15 "VT8 Air MAX V2" hub!("L4106"), NOBODY;
    Nordic D60 0x1478 0x4678 "VT8 MAX MASTER V2" hub!("L4160"), NOBODY;
    Nordic D60 0x1B0B 0x4B0B "VT8 MAX V2" hub!("L4214"), NOBODY;
    Nordic D45 0x146C 0x466C "VT8 V2" hub!("L4268"), NOBODY;
    Nordic D26 0x1414 0x4614 "VT9" hub!("L4322"), NOBODY;
    Nordic D60 0x1B10 0x4B10 "VT9 Air MAX V2" hub!("L4384"), NOBODY;
    Nordic D45 0x1418 0x4618 "VT9 MAX" hub!("L4446"), NOBODY;
    Nordic D60 0x1473 0x4673 "VT9 MAX MASTER V2" hub!("L4508"), NOBODY;
    Nordic D60 0x1B08 0x4B08 "VT9 MAX V2" hub!("L4570"), NOBODY;
    Nordic D60 0x14A9 0x46A9 "VT9 Pro V2" hub!("L4632"), NOBODY;
    Nordic D45 0x1466 0x4666 "VT9 V2" hub!("L4694"), NOBODY;
    Nordic D60 0x1B11 0x4B11 "VT9S Air MAX V2" hub!("L4756"), NOBODY;
    Nordic D60 0x1474 0x4674 "VT9S MAX MASTER V2" hub!("L4810"), NOBODY;
    Nordic D60 0x1B01 0x4B01 "VT9S MAX V2" hub!("L4864"), NOBODY;
    Nordic D60 0x14AA 0x46AA "VT9S Pro V2" hub!("L4918"), NOBODY;
    Nordic D45 0x1453 0x4653 "VT9S V2" hub!("L4972"), NOBODY;
    Lossy D26 0x1200 0x4400 "VT9 Air HSDM" ahub!("L103"), NOBODY;
    Lossy D26 0x1205 0x4405 "VT9 Pro HSDM" ahub!("L105"), NOBODY;
    Lossy D26 0x1214 0x4414 "VT1 Pro HSDM" ahub!("L107"), NOBODY;
    Lossy D26 0x1215 0x4415 "VT3 Pro HSDM" ahub!("L109"), NOBODY;
    Lossy D26 0x1231 0x4431 "VT3 Pro HSDM" ahub!("L110"), VT3_PRO;
    Lossy D45 0x1233 0x4433 "VT1 Pro MAX HSDM" ahub!("L111"), NOBODY;
    Lossy D45 0x1234 0x4434 "VT1 Air MAX HSDM" ahub!("L113"), NOBODY;
    Lossy D45 0x1244 0x4444 "VT3 Pro MAX HSDM" ahub!("L115"), NOBODY;
    Lossy D26 0x1202 0x4402 "VT0 Pro 4K" ahub!("L116"), NOBODY;
    Lossy D26 0x1203 0x4403 "VT0 Mini 4K" ahub!("L118"), NOBODY;
    Lossy D26 0x1207 0x4407 "V20 Pro 4K" ahub!("L120"), NOBODY;
    Lossy D26 0x1210 0x4410 "V200 Pro 4K" ahub!("L122"), NOBODY;
    Lossy D26 0x1211 0x4411 "VT9 Pro 4K" ahub!("L124"), VT9_PRO_4K;
    Lossy D26 0x1212 0x4412 "VT2 Pro 4K" ahub!("L126"), NOBODY;
    Lossy D26 0x1213 0x4413 "V30 Pro 4K" ahub!("L128"), NOBODY;
    Older NONE 0x185A 0x418A "VT9 Pro" teardown!("L59"), NOBODY;
    Office NONE 0x1870 0x4500 "MT760" openmouse!("docs/rapoo-mt760.md#L9"), NOBODY;
}

/// The mouse with this id, of its receiver or its cable.
pub(super) fn mouse(product: u16) -> Option<&'static Mouse> {
    MICE.iter()
        .find(|m| m.receiver == product || m.cable == product)
}

/// The mouse that says this of itself behind a receiver.
pub(super) fn that_is(cable: u16) -> Option<&'static Mouse> {
    MICE.iter().find(|m| m.cable == cable)
}

/// Whether nobody wrote down that what the buttons type comes with the settings of `model`. For the `nRF54` mice and the first VT9 Pro
/// somebody did (`matheusgomes062/rvt` `e0454e07`, `docs/PROTOCOL.md` 29-41; `teardown/TEARDOWN.md` 44-46).
#[must_use]
pub fn keys_not_known(model: &Model) -> bool {
    match line_of(model) {
        Line::Nordic | Line::Older => false,
        Line::Lossy | Line::Office => true,
    }
}

/// The dialect of `model`.
pub(super) fn line_of(model: &Model) -> Line {
    mouse(model.product).map_or(Line::Office, |m| m.line)
}
