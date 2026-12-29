//! The models that are known, and how each is asked.

use super::settings::LATE;
use super::{
    BATTERY, BATTERY_CABLE, BATTERY_PLAIN, BRIGHTNESS, FEATURE, LIMIT, RATE, REPORT, SETTLE,
};
use super::{analog, apex};
use crate::input::{Channel, Family, Kind, Model, Plug};

/// How an answer about the battery reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Layout {
    /// The command, then a level of `(step - 1) * 5` percent for a step of 1 to 21, with bit 7 for charging.
    Steps {
        /// Whether that bit was seen on real devices connected this way.
        charging: bool,
    },
    /// The command, a status, then the percent.
    Status,
    /// The percent, a zero, whether it charges. Nothing says which question it answers.
    Percent,
    /// It has none; one of its keys is asked for ([`super::apex`]), to see that it is there.
    Keys,
    /// It has none; one of its settings is asked for, to see that it is there.
    NoBattery,
    /// It has none, and nothing is asked to see that it is there.
    NotAsked,
}

/// How a model is asked.
#[derive(Debug)]
pub(super) struct Way {
    /// The question.
    pub ask: u8,
    /// Whether the receiver is asked first if it reaches its device.
    pub link: bool,
    /// How the answer reads.
    pub layout: Layout,
    /// For [`Layout::Status`]: the highest status with which a level is one.
    pub highest_status: u8,
}

const fn asked(ask: u8, layout: Layout) -> Way {
    Way {
        ask,
        link: false,
        layout,
        highest_status: 0,
    }
}

/// An index into [`WAYS`], kept as [`Model::variant`].
const RECEIVER: u8 = 0;
const CABLE: u8 = 1;
const PLAIN: u8 = 2;
const GEN2_RECEIVER: u8 = 3;
const GEN2_CABLE: u8 = 4;
const KEYBOARD: u8 = 5;
const BASE: u8 = 6;
const WIRED: u8 = 7;
const ZONES: u8 = 8;
const KEYS: u8 = 9;
const ANALOG: u8 = 10;
/// Nothing is asked: no source has a question that it answers.
const SILENT: u8 = ANALOG;

static WAYS: [Way; 11] = [
    asked(BATTERY, Layout::Steps { charging: false }),
    asked(BATTERY_CABLE, Layout::Steps { charging: true }),
    asked(BATTERY_PLAIN, Layout::Percent),
    // The status is 0 on battery, 1 while it charges, and was seen as 2 when full. Nobody says for sure, so it is
    // not reported.
    Way {
        highest_status: 2,
        ..asked(BATTERY, Layout::Status)
    },
    Way {
        highest_status: 2,
        ..asked(BATTERY_CABLE, Layout::Status)
    },
    // The one project that read a keyboard this way asks for the link first.
    Way {
        link: true,
        ..asked(BATTERY, Layout::Steps { charging: false })
    },
    asked(BATTERY_CABLE, Layout::Status),
    asked(RATE, Layout::NoBattery),
    asked(BRIGHTNESS, Layout::NoBattery),
    asked(apex::GET, Layout::Keys),
    asked(0, Layout::NotAsked),
];

/// How `model` is asked.
pub(super) fn way(model: &Model) -> &'static Way {
    let [first, ..] = &WAYS;
    WAYS.get(usize::from(model.variant)).unwrap_or(first)
}

const fn model(product: u16, name: &'static str, plug: Plug, variant: u8) -> Model {
    Model {
        vendor: 0x1038,
        product,
        maker: "SteelSeries",
        name,
        kind: Kind::Mouse,
        plug,
        family: Family::SteelSeries,
        interface: 3,
        usage: (0xFFC0, 0x0001),
        channel: Channel::Interrupt {
            reports: &[(0, REPORT)],
            limit: LIMIT,
        },
        variant,
        charging: variant == CABLE,
        wait: SETTLE,
    }
}

const fn receiver(product: u16, name: &'static str) -> Model {
    model(product, name, Plug::Receiver, RECEIVER)
}

const fn cable(product: u16, name: &'static str) -> Model {
    model(product, name, Plug::Cable, CABLE)
}

const fn keyboard(product: u16, name: &'static str, plug: Plug, variant: u8) -> Model {
    Model {
        kind: Kind::Keyboard,
        ..model(product, name, plug, variant)
    }
}

/// Its settings are on the first interface, where the mouse itself is, too ([`super::keys_not_known`]).
const fn rival_5(product: u16, name: &'static str) -> Model {
    Model {
        interface: 0,
        ..model(product, name, Plug::Cable, WIRED)
    }
}

/// Its interface: `Ven0m0/steelseriesgg-rs` 15572915, `docs/development/apex-pro-2024-slot-edit.md` L30-L32 (a capture of the maker's app).
const fn analog(product: u16, name: &'static str) -> Model {
    Model {
        interface: 1,
        channel: Channel::Interrupt {
            reports: &[(0, REPORT)],
            limit: analog::LIMIT,
        },
        ..keyboard(product, name, Plug::Cable, ANALOG)
    }
}

/// How one with these keys is opened for a picture on its screen: a feature report without a number, of `length` bytes.
pub(super) const fn pictures(product: u16, name: &'static str, length: usize) -> Model {
    Model {
        channel: Channel::Feature(length),
        ..analog(product, name)
    }
}

/// How an Apex Pro TKL is opened that gives its own screen back: an output report, and its answer.
pub(super) const fn answers(product: u16, name: &'static str) -> Model {
    analog(product, name)
}

/// The devices and receivers that are known.
pub static MODELS: &[Model] = &[
    receiver(0x1838, "Aerox 3 Wireless"),
    cable(0x183A, "Aerox 3 Wireless"),
    receiver(0x1878, "Aerox 3 Wireless CS2 Dragon Lore Edition"),
    cable(0x187A, "Aerox 3 Wireless CS2 Dragon Lore Edition"),
    receiver(0x1852, "Aerox 5 Wireless"),
    cable(0x1854, "Aerox 5 Wireless"),
    receiver(0x185C, "Aerox 5 Wireless Destiny 2 Edition"),
    cable(0x185E, "Aerox 5 Wireless Destiny 2 Edition"),
    receiver(0x1860, "Aerox 5 Wireless Diablo IV Edition"),
    cable(0x1862, "Aerox 5 Wireless Diablo IV Edition"),
    receiver(0x1858, "Aerox 9 Wireless"),
    cable(0x185A, "Aerox 9 Wireless"),
    receiver(0x1874, "Aerox 9 Wireless WoW Edition"),
    cable(0x1876, "Aerox 9 Wireless WoW Edition"),
    receiver(0x1840, "Prime Wireless"),
    cable(0x1842, "Prime Wireless"),
    receiver(0x1848, "Prime Mini Wireless"),
    cable(0x184A, "Prime Mini Wireless"),
    model(
        0x1890,
        "Aerox 3 Wireless Gen 2",
        Plug::Receiver,
        GEN2_RECEIVER,
    ),
    model(0x1892, "Aerox 3 Wireless Gen 2", Plug::Cable, GEN2_CABLE),
    model(0x1830, "Rival 3 Wireless", Plug::Receiver, PLAIN),
    model(0x1872, "Rival 3 Wireless Gen 2", Plug::Receiver, PLAIN),
    model(0x1870, "Rival 3 Gen 2", Plug::Cable, WIRED),
    // The interface: rivalcfg 189ff05f, `rivalcfg/devices/prime_mini.py` L9-L10.
    model(0x184D, "Prime Mini", Plug::Cable, WIRED),
    // The two numbers of one mouse, before and after its firmware 0.37, and its interface: rivalcfg 189ff05f, `rivalcfg/devices/rival3.py` L7-L18.
    model(0x1824, "Rival 3", Plug::Cable, SILENT),
    model(0x184C, "Rival 3", Plug::Cable, SILENT),
    // `aerox3.py` and `aerox5.py` there, L7-L12; the usage: OpenRGB 04aeccb4, `SteelSeriesControllerDetect.cpp` L479, L486, L514, also of the next.
    model(0x1836, "Aerox 3", Plug::Cable, SILENT),
    model(0x1850, "Aerox 5", Plug::Cable, SILENT),
    rival_5(0x183C, "Rival 5"),
    rival_5(0x183E, "Rival 5 Destiny 2 Edition"),
    Model {
        interface: 2,
        ..model(0x1880, "Rival Pro", Plug::Receiver, BASE)
    },
    keyboard(0x1624, "Apex Pro Mini Wireless", Plug::Receiver, KEYBOARD),
    // These three: the maker's description of its wireless keyboards has one command for the battery and one for the link (`Ven0m0/steelseriesgg-rs` 15572915,
    // `docs/development/gg-keyboard-apis.md` L140-L142), and steelmc c3555bcf `devices/families/keyboards.json` the same answer and interface as for 1624 and
    // 1646. An owner of a 1630 changed other settings with it (`DEVICES.md` L119).
    keyboard(0x1626, "Apex Pro Mini Wireless", Plug::Cable, CABLE),
    keyboard(0x1630, "Apex Pro TKL Wireless", Plug::Receiver, KEYBOARD),
    keyboard(0x1632, "Apex Pro TKL Wireless", Plug::Cable, CABLE),
    keyboard(
        0x1644,
        "Apex Pro TKL Wireless Gen 3",
        Plug::Receiver,
        KEYBOARD,
    ),
    Model {
        interface: 1,
        channel: Channel::Both {
            feature: FEATURE,
            output: REPORT,
        },
        wait: LATE,
        ..keyboard(0x1622, "Apex 3 TKL", Plug::Cable, ZONES)
    },
    Model {
        interface: 1,
        channel: Channel::Feature(apex::LENGTH),
        ..keyboard(apex::PRODUCT, "Apex Pro TKL (2023)", Plug::Cable, KEYS)
    },
    // Its interface: steelmc c3555bcf, `devices/udev/70-steelmc-devices.rules` L126-L127.
    Model {
        interface: 1,
        channel: Channel::Feature(apex::LENGTH),
        ..keyboard(apex::GEN_3, "Apex Pro TKL Gen 3", Plug::Cable, KEYS)
    },
    analog(0x1640, "Apex Pro Gen 3"),
    analog(0x1610, "Apex Pro"),
    analog(0x1614, "Apex Pro TKL"),
    keyboard(0x1646, "Apex Pro TKL Wireless Gen 3", Plug::Cable, CABLE),
];
