//! The ASUS mice and receivers, and what each has.
//!
//! derived-upstream. The ids, interfaces and the page of the maker's collection: G-Helper `ddece35f`, `app/Peripherals/Mouse/Models/`,
//! and `OpenRGB` `04aeccb4`, `AsusAuraMouseControllerDetect.cpp` 42-83, which agree on every id that both have. What can be changed on a
//! mouse is in its [`Traits`] only when two separate sources say it for this model, or a recording of a real one shows it; where they
//! disagree it is left out, and `docs/input-id-audit.md`, "ASUS ROG and TUF", says so.
//!
//! By cable and by a receiver of its own the reports of the interface have no number (both G-Helper and libratbag send them so), and an
//! interface without numbers has a single input report: what is typed cannot come along. Interface 2 of the Omni and of the `SpeedNova`
//! receiver has three collections, all of the maker's own (`squire-gear` `CLAUDE.md` 321, `docs/more-devices.md` 259).

use std::time::Duration;

use dc_core::input::{InputField, LightEffect, LightZone};

use super::super::{Channel, Family, Kind, Model, Plug};
use super::{LIMIT, NOVA, OMNI, PLAIN};
use crate::sources;
use crate::wire::Basis;

/// ASUS' vendor id.
const VENDOR: u16 = 0x0B05;
/// The ROG Omni receiver.
pub(super) const OMNI_RECEIVER: u16 = 0x1ACE;
/// The ROG `SpeedNova` 8K receiver, of the Harpe II Ace and the Harpe II Extreme Edition 20.
pub(super) const SPEEDNOVA: u16 = 0x1AD0;

const fn model(product: u16, name: &'static str, plug: Plug, interface: u8) -> Model {
    let reports = match product {
        OMNI_RECEIVER => OMNI,
        SPEEDNOVA => NOVA,
        _ => PLAIN,
    };
    Model {
        vendor: VENDOR,
        product,
        maker: "ASUS",
        name,
        kind: Kind::Mouse,
        plug,
        family: Family::Asus,
        interface,
        usage: (0xFF01, 1),
        channel: Channel::Interrupt {
            reports,
            limit: LIMIT,
        },
        variant: 0,
        charging: true,
        wait: Duration::ZERO,
    }
}

const fn cable(product: u16, name: &'static str, interface: u8) -> Model {
    model(product, name, Plug::Cable, interface)
}

const fn receiver(product: u16, name: &'static str, interface: u8) -> Model {
    model(product, name, Plug::Receiver, interface)
}

/// Every mouse and receiver.
#[rustfmt::skip]
pub const MODELS: &[Model] = &[
    receiver(OMNI_RECEIVER, "ROG Omni receiver", 2),
    receiver(SPEEDNOVA, "ROG SpeedNova 8K receiver", 2),
    cable(0x1C0C, "ROG Keris II Origin", 0),
    cable(0x1D4C, "ROG Keris II Origin (KJP)", 0),
    cable(0x1B16, "ROG Keris II Ace", 0),
    cable(0x1A66, "ROG Keris Wireless AimPoint", 0),
    receiver(0x1A68, "ROG Keris Wireless AimPoint", 0),
    cable(0x195C, "ROG Keris", 0),
    cable(0x195E, "ROG Keris Wireless", 0),
    receiver(0x1960, "ROG Keris Wireless", 0),
    cable(0x1A57, "ROG Keris Wireless EVA Edition", 0),
    receiver(0x1A59, "ROG Keris Wireless EVA Edition", 0),
    cable(0x1C69, "ROG Harpe II Ace", 0),
    cable(0x1B63, "ROG Harpe Ace Mini", 0),
    cable(0x1A92, "ROG Harpe Ace Aim Lab Edition", 0),
    receiver(0x1A94, "ROG Harpe Ace Aim Lab Edition", 0),
    cable(0x1B67, "ROG Harpe Ace Extreme", 0),
    cable(0x1A70, "ROG Gladius III Wireless AimPoint", 0),
    receiver(0x1A72, "ROG Gladius III Wireless AimPoint", 0),
    cable(0x1B0A, "ROG Gladius III Wireless AimPoint EVA-02 Edition", 0),
    receiver(0x1B0C, "ROG Gladius III Wireless AimPoint EVA-02 Edition", 0),
    cable(0x197B, "ROG Gladius III", 0),
    cable(0x197D, "ROG Gladius III Wireless", 0),
    receiver(0x197F, "ROG Gladius III Wireless", 0),
    cable(0x1845, "ROG Gladius II", 2),
    cable(0x1877, "ROG Gladius II Origin", 2),
    cable(0x18CD, "ROG Gladius II Origin PNK LTD", 2),
    cable(0x18DD, "ROG Gladius II Core", 0),
    receiver(0x18A0, "ROG Gladius II Wireless", 2),
    cable(0x1A18, "ROG Chakram X", 0),
    receiver(0x1A1A, "ROG Chakram X", 0),
    cable(0x18E3, "ROG Chakram", 0),
    receiver(0x18E5, "ROG Chakram", 0),
    cable(0x1958, "ROG Chakram Core", 0),
    cable(0x1977, "ROG Spatha X", 0),
    receiver(0x1979, "ROG Spatha X", 0),
    cable(0x1846, "ROG Pugio", 2),
    cable(0x1906, "ROG Pugio II", 0),
    receiver(0x1908, "ROG Pugio II", 0),
    cable(0x1847, "ROG Strix Impact", 2),
    cable(0x18E1, "ROG Strix Impact II", 0),
    cable(0x1956, "ROG Strix Impact II Electro Punk", 0),
    cable(0x1947, "ROG Strix Impact II Wireless", 0),
    receiver(0x1949, "ROG Strix Impact II Wireless", 0),
    cable(0x1A88, "ROG Strix Impact III", 0),
    receiver(0x18B4, "ROG Strix Carry", 1),
    cable(0x1910, "TUF Gaming M3", 1),
    cable(0x1A9B, "TUF Gaming M3 Gen II", 2),
    cable(0x1A03, "TUF Gaming M4 Air", 0),
    receiver(0x19F4, "TUF Gaming M4 Wireless", 0),
    receiver(0x1A8D, "TX Gaming Mouse", 0),
    cable(0x1AF3, "TX Gaming Mouse Mini", 0),
    receiver(0x1AF5, "TX Gaming Mouse Mini", 0),
    cable(0x1C56, "TUF Gaming Mini Wireless Hatsune Miku Edition", 0),
    receiver(0x1C57, "TUF Gaming Mini Wireless Hatsune Miku Edition", 0),
    receiver(0x1A24, "SmartO Mouse MD200", 2),
    receiver(0x1CD3, "ProArt Mouse MD301", 3),
    cable(0x1CD5, "ProArt Mouse MD301", 3),
];

/// The mice behind the Omni receiver by the number it has for them, which is not always one of USB: the number here, the one of the
/// mouse by its cable. G-Helper `ddece35f`, `PeripheralsProvider.cs` 796-806; the first was recorded (`squire-gear`, `protocol.json`
/// 1674), and those of the Harpe Ace Mini and the Keris II Ace were confirmed there and in `HeyOkay/HaloBattery` `ee15d11b`.
#[rustfmt::skip]
const BEHIND_OMNI: &[(u16, u16)] = &[
    (0x1C0E, 0x1C0C),
    (0x1D4E, 0x1D4C),
    (0x1B1A, 0x1B16),
    (0x1B18, 0x1B16),
    (0x1B65, 0x1B63),
    (0x1A94, 0x1A92),
    (0x1B68, 0x1B67),
    (0x1B69, 0x1B67),
    (0x1A72, 0x1A70),
    (0x1A68, 0x1A66),
    (0x1A6A, 0x1A66),
    (0x1AD7, STRIX_IMPACT_III_WIRELESS),
];
/// It has only the number that the receiver has for it: G-Helper knows no id of its cable.
const STRIX_IMPACT_III_WIRELESS: u16 = 0x1AD7;

/// The mouse that the Omni receiver has under `number`; `None` for one we do not know.
pub(super) fn behind_omni(number: u16) -> Option<u16> {
    let mut all = BEHIND_OMNI.iter();
    all.find(|(n, _)| *n == number).map(|(_, product)| *product)
}

/// The name of the mouse with the id `product`.
pub(super) fn name_of(product: u16) -> Option<&'static str> {
    if product == STRIX_IMPACT_III_WIRELESS {
        return Some("ROG Strix Impact III Wireless");
    }
    let mut all = MODELS.iter();
    all.find(|m| m.product == product).map(|m| m.name)
}

/// How a mouse tells its battery.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Level {
    /// It has none.
    None,
    /// In percent; a second source or a recording says so.
    Percent,
    /// In percent by G-Helper alone. Its older sisters count quarters, so a number from 1 to 4 is not shown.
    PercentUnless,
    /// In quarters: 1 to 4.
    Quarters,
    /// The same, two bytes further on.
    QuartersLater,
}

/// The lights of a mouse.
#[derive(Debug, Clone, Copy)]
pub(super) struct Lights {
    /// Each zone, with its number in a question and in a change.
    pub(super) zones: &'static [(LightZone, u8, u8)],
    /// Whether the brightness goes to 100; otherwise to 4.
    pub(super) percent: bool,
    /// Whether one answer has all zones.
    pub(super) together: bool,
    /// Whether it says zone 0 whichever zone it was asked for.
    pub(super) any_zone: bool,
    /// What can be chosen, with its number.
    pub(super) effects: &'static [(LightEffect, u8)],
}

/// A set of settings.
pub(super) type Fields = u16;
const DPI: Fields = 1;
/// Which stage is used.
pub(super) const STAGE: Fields = 1 << 1;
/// How many stages there are.
pub(super) const COUNT: Fields = 1 << 2;
const COLOURS: Fields = 1 << 3;
const RATE: Fields = 1 << 4;
const DELAY: Fields = 1 << 5;
const STRAIGHT: Fields = 1 << 6;
const SLEEP: Fields = 1 << 7;
const GLOW: Fields = 1 << 8;
const PROFILES: Fields = 1 << 9;
/// Faster rates while the receiver has its booster on.
pub(super) const FASTER: Fields = 1 << 10;

/// One of the settings that these mice have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Item {
    Profile,
    Stages,
    Colours,
    Rate,
    Sleep,
    Delay,
    Straight,
    Light(LightZone),
    Brightness(LightZone),
}

impl Item {
    /// The one that `field` is; `None` for a setting that none of them has.
    pub(super) fn of(field: InputField) -> Option<Self> {
        Some(match field {
            InputField::Profile => Self::Profile,
            InputField::DpiStages => Self::Stages,
            InputField::StageColours => Self::Colours,
            InputField::PollingRate => Self::Rate,
            InputField::SleepAfter => Self::Sleep,
            InputField::Debounce => Self::Delay,
            InputField::StraightLines => Self::Straight,
            InputField::Light(zone) => Self::Light(zone),
            InputField::Brightness(zone) => Self::Brightness(zone),
            InputField::Dpi
            | InputField::LiftOff
            | InputField::DpiShift
            | InputField::DpiStart
            | InputField::DpiActive
            | InputField::Sleep(_)
            | InputField::Wheel
            | InputField::WheelAcceleration
            | InputField::SmartReel
            | InputField::MotionSync
            | InputField::RippleControl
            | InputField::SensorMode
            | InputField::WheelRelease
            | InputField::WheelForce
            | InputField::WheelStage
            | InputField::KeyLight
            | InputField::KeysLit
            | InputField::PerformanceMode
            | InputField::ScrollReversed
            | InputField::ThumbWheelReversed
            | InputField::PointerSpeed
            | InputField::FnKeysFirst
            | InputField::OnboardProfiles
            | InputField::ArrowSwap
            | InputField::Layers
            | InputField::KeyOff(_)
            | InputField::KeySystem
            | InputField::LitFor(_)
            | InputField::Haptics
            | InputField::Rotation
            | InputField::DynamicSensitivity
            | InputField::SensitivityCurve
            | InputField::ReceiverLamp
            | InputField::ReceiverLamps
            | InputField::ScreenBrightness
            | InputField::More(_)
            | InputField::CrownSmooth
            | InputField::RapidAllTheWay
            | InputField::LayoutOptions => return None,
        })
    }

    /// Its name in every layer.
    pub(super) fn field(self) -> InputField {
        match self {
            Self::Profile => InputField::Profile,
            Self::Stages => InputField::DpiStages,
            Self::Colours => InputField::StageColours,
            Self::Rate => InputField::PollingRate,
            Self::Sleep => InputField::SleepAfter,
            Self::Delay => InputField::Debounce,
            Self::Straight => InputField::StraightLines,
            Self::Light(zone) => InputField::Light(zone),
            Self::Brightness(zone) => InputField::Brightness(zone),
        }
    }

    fn bit(self) -> Fields {
        match self {
            Self::Profile => PROFILES,
            Self::Stages => DPI,
            Self::Colours => COLOURS,
            Self::Rate => RATE,
            Self::Sleep => SLEEP,
            Self::Delay => DELAY,
            Self::Straight => STRAIGHT,
            Self::Light(_) | Self::Brightness(_) => GLOW,
        }
    }
}

/// The resolutions of a mouse. In a report they are counted from 0 in steps from the step itself.
#[derive(Debug, Clone, Copy)]
pub(super) struct Resolutions {
    pub(super) min: u16,
    pub(super) max: u16,
    pub(super) step: u16,
}

/// What a mouse has.
#[derive(Debug, Clone, Copy)]
pub(super) struct Traits {
    /// Its number by cable, or by its receiver when only that one is known.
    pub(super) product: u16,
    pub(super) level: Level,
    /// What is offered.
    fields: Fields,
    /// What somebody is known to have changed on a real one.
    tried: Fields,
    pub(super) dpi: Resolutions,
    /// Two or four stages. With two, the rate, the delay and the straight lines are where another mouse has its third stage and on.
    pub(super) stages: u8,
    /// Whether each stage has a resolution for each direction.
    pub(super) both_ways: bool,
    /// Whether a stage is written with its colour, which must then go back as it was read.
    pub(super) coloured: bool,
    pub(super) rates: &'static [u16],
    pub(super) profiles: u8,
    pub(super) lights: Lights,
    /// Where all this is said for the model ([`Traits::basis`]).
    sources: [&'static str; 2],
}

impl Traits {
    /// What this model rests on.
    pub(super) fn basis(&self) -> Basis {
        sources::basis(self.product, "the settings of the model", self.sources)
    }

    /// Its settings, in the order they are shown.
    pub(super) fn items(&self) -> Vec<Item> {
        let mut all = vec![
            Item::Profile,
            Item::Stages,
            Item::Colours,
            Item::Rate,
            Item::Sleep,
            Item::Delay,
            Item::Straight,
        ];
        for (zone, _, _) in self.lights.zones {
            all.extend([Item::Light(*zone), Item::Brightness(*zone)]);
        }
        all.retain(|item| self.can(item.bit()));
        all
    }

    /// Whether `part` of a setting, such as [`STAGE`], can be changed.
    pub(super) fn can(&self, part: Fields) -> bool {
        self.fields & part != 0
    }

    /// Whether somebody is known to have changed `item` on a real mouse of this model.
    pub(super) fn is_tried(&self, item: Item) -> bool {
        self.tried & item.bit() != 0
    }

    /// Whether anything can be changed.
    pub(super) fn has_settings(&self) -> bool {
        self.fields != 0
    }

    /// See [`super::has_battery`].
    pub(super) fn has_battery(&self) -> bool {
        self.level != Level::None
    }

    /// See [`super::is_lit`].
    pub(super) fn is_lit(&self) -> bool {
        self.can(GLOW)
    }
}

macro_rules! ghelper {
    ($rest:literal) => {
        concat!(
            "https://github.com/seerge/g-helper/blob/ddece35f5cb3b19b46ad88db1e06d3db036f511f/app/Peripherals/Mouse/",
            $rest
        )
    };
}
/// libratbag. ratbag-python is by the author of its driver for these mice: the two count as one.
macro_rules! ratbag {
    ($rest:literal) => {
        concat!(
            "https://github.com/libratbag/libratbag/blob/f77322f9c8fa3d6ef27685628a5bed8080954ac9/",
            $rest
        )
    };
}
macro_rules! ratbag_python {
    ($rest:literal) => {
        concat!(
            "https://github.com/kyokenn/ratbag-python/blob/cd6146e17fb4438619b22f53e875a982a279dd31/ratbag/devices/",
            $rest
        )
    };
}
macro_rules! gear_link {
    ($line:literal) => {
        concat!(
            "https://github.com/dvalfrid/rigstats/blob/0cc3106d5a1cd444bad81a3bc97079f1e0797a4f/docs/control-architecture.md#",
            $line
        )
    };
}
macro_rules! squire {
    ($rest:literal) => {
        concat!(
            "https://github.com/phifogg/squire-gear/blob/b1062ce2452e43c6ea640c5b8ac5c36c5f3143c2/",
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
pub(super) use {gear_link, ghelper, openmouse, ratbag, ratbag_python, squire};

const LOGO: (LightZone, u8, u8) = (LightZone::Logo, 0, 0);
const WHEEL: (LightZone, u8, u8) = (LightZone::Wheel, 1, 1);
const STRIP: (LightZone, u8, u8) = (LightZone::Strip, 2, 2);
const THREE: &[(LightZone, u8, u8)] = &[LOGO, WHEEL, STRIP];
const TWO: &[(LightZone, u8, u8)] = &[LOGO, WHEEL];
const ONE: &[(LightZone, u8, u8)] = &[LOGO];
/// A mouse with only a light in its wheel answers for zone 0, and takes a change for it (`squire-gear`, `protocol.json` 1764) or for all
/// zones (`SHD-ISAC/rog-harpe-mac` `b089491e`, `README.md` 5; `Nonempirical/keris-control` `c9584422`, `keris_control.py` 297). As zone 1,
/// as G-Helper has it, it did not keep one.
const WHEEL_AS_0: &[(LightZone, u8, u8)] = &[(LightZone::Wheel, 0, 0)];
const WHEEL_AS_ALL: &[(LightZone, u8, u8)] = &[(LightZone::Wheel, 0, 3)];

const STATIC: (LightEffect, u8) = (LightEffect::Static, 0);
const BREATHING: (LightEffect, u8) = (LightEffect::Breathing, 1);
const SPECTRUM: (LightEffect, u8) = (LightEffect::Spectrum, 2);
const REACTIVE: (LightEffect, u8) = (LightEffect::Reactive, 4);
const REACTIVE_AS_3: (LightEffect, u8) = (LightEffect::Reactive, 3);
const DARK: (LightEffect, u8) = (LightEffect::Off, super::report::DARK);
const USUAL: &[(LightEffect, u8)] = &[STATIC, BREATHING, SPECTRUM, REACTIVE];
const USUAL_AND_OFF: &[(LightEffect, u8)] = &[DARK, STATIC, BREATHING, SPECTRUM, REACTIVE];
/// Some mice have the reactive light where others have a wave: G-Helper and `OpenRGB` agree on which.
const THIRD: &[(LightEffect, u8)] = &[STATIC, BREATHING, SPECTRUM, REACTIVE_AS_3];

const fn lights(
    zones: &'static [(LightZone, u8, u8)],
    percent: bool,
    effects: &'static [(LightEffect, u8)],
) -> Lights {
    Lights {
        zones,
        percent,
        together: !percent,
        any_zone: false,
        effects,
    }
}
const NONE: Lights = lights(&[], true, &[]);

const fn dpi(min: u16, max: u16, step: u16) -> Resolutions {
    Resolutions { min, max, step }
}
const UNKNOWN: Resolutions = dpi(0, 0, 50);
const RATES: &[u16] = &[125, 250, 500, 1000];
const FROM_250: &[u16] = &[250, 500, 1000];
const TO_8000: &[u16] = &[125, 250, 500, 1000, 2000, 4000, 8000];

/// A mouse with four stages of which nothing is offered yet.
const fn mouse(product: u16, level: Level, sources: [&'static str; 2]) -> Traits {
    Traits {
        product,
        level,
        fields: 0,
        tried: 0,
        dpi: UNKNOWN,
        stages: 4,
        both_ways: false,
        coloured: false,
        rates: RATES,
        profiles: 0,
        lights: NONE,
        sources,
    }
}

impl Traits {
    const fn with(mut self, fields: Fields) -> Self {
        self.fields |= fields;
        self
    }

    const fn seen(mut self, fields: Fields) -> Self {
        self.tried = fields;
        self
    }

    /// One resolution for each stage.
    const fn stages(mut self, count: u8, dpi: Resolutions) -> Self {
        self.fields |= DPI;
        self.stages = count;
        self.dpi = dpi;
        self
    }

    /// A resolution for each direction, and a colour, for each of four stages.
    const fn newer(mut self, dpi: Resolutions) -> Self {
        self.fields |= DPI;
        self.dpi = dpi;
        self.both_ways = true;
        self.coloured = true;
        self
    }

    const fn two_stages(mut self) -> Self {
        self.stages = 2;
        self
    }

    const fn colours(mut self, coloured: bool) -> Self {
        self.coloured = coloured;
        self
    }

    const fn rates(mut self, rates: &'static [u16]) -> Self {
        self.rates = rates;
        self.fields |= RATE;
        self
    }

    const fn profiles(mut self, count: u8) -> Self {
        self.profiles = count;
        self.fields |= PROFILES;
        self
    }

    const fn lit(mut self, lights: Lights) -> Self {
        self.lights = lights;
        self.fields |= GLOW;
        self
    }

    const fn says_zone_0(mut self) -> Self {
        self.lights.any_zone = true;
        self
    }
}

/// The mice whose battery is known but not what can be changed: G-Helper alone has them.
const fn battery_only(product: u16, level: Level, source: &'static str) -> Traits {
    mouse(product, level, [source, gear_link!("L1548")])
}

const PLAIN_SENSOR: Fields = RATE | DELAY | STRAIGHT;

/// What each mouse has.
#[rustfmt::skip]
pub(super) const TRAITS: &[Traits] = &[
    // Recorded there with firmware 01.00.10, by cable and by the Omni receiver, on macOS, Linux and Windows, beside what Armoury Crate sent.
    mouse(0x1C0C, Level::Percent, [squire!("protocol.json#L400"), ghelper!("Models/KerisIIOrigin.cs#L6")])
        .newer(dpi(100, 42000, 50)).rates(RATES).profiles(5).lit(lights(THREE, true, USUAL_AND_OFF))
        .with(STAGE | COUNT | COLOURS | STRAIGHT | SLEEP)
        .seen(DPI | COLOURS | RATE | STRAIGHT | SLEEP | GLOW | PROFILES),
    // A user's report with firmware 08.00.17, on macOS: read by cable, changed by its receiver.
    mouse(0x1C69, Level::Percent, [squire!("protocol.json#L1740"), ghelper!("Models/HarpeIIAce.cs#L6")])
        .newer(dpi(100, 42000, 50)).rates(TO_8000).lit(lights(WHEEL_AS_0, true, &[STATIC, SPECTRUM]))
        .with(STAGE | COUNT | COLOURS | STRAIGHT | SLEEP)
        .seen(DPI | COLOURS | RATE | STRAIGHT | SLEEP | GLOW),
    // The module of ASUS Gear Link for it, and what its reader changed on a real one by the Omni receiver.
    mouse(0x1A92, Level::Percent, [gear_link!("L1840"), ghelper!("Models/HarpeAceAimLab.cs#L6")])
        .newer(dpi(100, 36000, 50)).profiles(5).lit(lights(WHEEL_AS_ALL, true, USUAL_AND_OFF))
        .with(STAGE | COLOURS | PLAIN_SENSOR | SLEEP | FASTER)
        .seen(DPI | COLOURS | RATE | STRAIGHT | GLOW | PROFILES),
    mouse(0x1B63, Level::Percent, [openmouse!("docs/asus-harpe-ace-mini.md"), ghelper!("Models/HarpeAceMini.cs#L7")])
        .newer(dpi(100, 42000, 50)).rates(RATES).profiles(5)
        .with(STAGE | COLOURS | STRAIGHT | SLEEP)
        .seen(DPI | COLOURS | RATE | STRAIGHT | SLEEP | PROFILES),
    mouse(0x1B16, Level::Percent, ["https://github.com/Nonempirical/keris-control/blob/c958442296b53733b27f4f1bad82aa4e08c7c914/keris_control.py#L225", ghelper!("Models/KerisIIAce.cs#L6")])
        .rates(RATES).lit(lights(WHEEL_AS_ALL, true, USUAL_AND_OFF)).with(SLEEP | FASTER)
        .seen(RATE | SLEEP | GLOW),
    // Read and written there by its own receiver, with firmware 02.00.11.
    mouse(0x1A70, Level::Percent, ["https://github.com/AriseFX/rogdrv-web/blob/ba6b93001d109ca656b6d9b7d2c5f9016da422cf/README.md#L23", ghelper!("Models/GladiusIIIAimpoint.cs#L6")])
        .newer(dpi(100, 36000, 50)).profiles(5).lit(lights(ONE, true, USUAL)).with(COLOURS | PLAIN_SENSOR)
        .seen(DPI | COLOURS | PLAIN_SENSOR | GLOW | PROFILES),
    mouse(0x1A66, Level::Percent, [ratbag!("data/devices/asus-rog-keris-wireless-aimpoint.device#L3"), ghelper!("Models/KerisWirelssAimpoint.cs#L6")])
        .newer(dpi(100, 36000, 50)).profiles(5).lit(lights(ONE, true, USUAL)).with(PLAIN_SENSOR),
    // Changed there by cable. Both read 125 Hz in no list for it, so that rate is left out.
    mouse(0x1A18, Level::Percent, ["https://github.com/RhoninSeiei/ChakramXControl/blob/fccef07febcd086a9078760a1dd4ab2703687c64/README.en.md#L49", ghelper!("Models/ChakramX.cs#L6")])
        .newer(dpi(100, 36000, 50)).rates(FROM_250).profiles(5).lit(lights(THREE, true, USUAL)).says_zone_0()
        .with(STAGE | PLAIN_SENSOR).seen(DPI | GLOW | PROFILES),
    mouse(STRIX_IMPACT_III_WIRELESS, Level::PercentUnless, [ratbag!("data/devices/asus-rog-strix-impact3-wireless.device#L3"), ghelper!("Models/StrixImpactIIIWireless.cs#L7")])
        .newer(dpi(100, 36000, 50)).rates(RATES).profiles(5).with(STRAIGHT),
    mouse(0x1A88, Level::None, [ratbag!("data/devices/asus-rog-strix-impact3.device#L3"), ghelper!("Models/StrixImpactIII.cs#L6")])
        .stages(4, dpi(100, 12000, 50)).rates(RATES).profiles(3).lit(lights(TWO, true, USUAL)).with(STRAIGHT),
    mouse(0x1977, Level::Percent, [ratbag!("data/devices/asus-rog-spatha-x.device#L3"), ghelper!("Models/SpathaX.cs#L7")])
        .stages(4, dpi(100, 19000, 50)).colours(true).rates(FROM_250).profiles(5).lit(lights(THREE, true, USUAL)).with(STRAIGHT),
    mouse(0x1C56, Level::PercentUnless, [ratbag!("data/devices/asus-tuf-gaming-mini-wl-miku.device#L3"), ghelper!("Models/TUFM4Wireless.cs#L156")])
        .newer(dpi(100, 12000, 50)).colours(false).lit(lights(ONE, true, USUAL)).with(PLAIN_SENSOR),
    // One source counts its resolutions in steps of 100 and the other in steps of 50.
    mouse(0x197B, Level::None, [ratbag_python!("asus-rog-gladius3.device#L3"), ghelper!("Models/GladiusIIIWireless.cs#L96")])
        .profiles(5).lit(lights(THREE, true, USUAL)).with(PLAIN_SENSOR),
    mouse(0x197D, Level::Percent, [ratbag_python!("asus-rog-gladius3-wireless.device#L3"), ghelper!("Models/GladiusIIIWireless.cs#L6")])
        .profiles(5).lit(lights(THREE, true, USUAL)).with(PLAIN_SENSOR),
    // The older ones: the lights of all zones in one answer, brightness 0 to 4, and a battery in quarters.
    mouse(0x195E, Level::Quarters, [ratbag!("data/devices/asus-rog-keris-wireless.device#L3"), ghelper!("Models/KerisWireless.cs#L6")])
        .stages(4, dpi(100, 16000, 100)).profiles(3).lit(lights(TWO, false, USUAL)).with(PLAIN_SENSOR),
    mouse(0x195C, Level::None, [ratbag!("data/devices/asus-rog-keris.device#L3"), ghelper!("Models/KerisWireless.cs#L165")])
        .stages(4, dpi(100, 16000, 100)).profiles(3).lit(lights(TWO, false, USUAL)).with(PLAIN_SENSOR),
    mouse(0x18E3, Level::Quarters, [ratbag!("data/devices/asus-rog-chakram.device#L3"), ghelper!("Models/Chakram.cs#L7")])
        .stages(4, dpi(100, 16000, 100)).lit(lights(THREE, false, USUAL)).with(PLAIN_SENSOR),
    mouse(0x1958, Level::None, [ratbag!("data/devices/asus-rog-chakram-core.device#L4"), ghelper!("Models/ChakramCore.cs#L7")])
        .stages(4, dpi(100, 16000, 100)).rates(RATES).lit(lights(TWO, false, THIRD)).with(STRAIGHT),
    mouse(0x18DD, Level::None, [ratbag_python!("asus-rog-gladius2-core.device#L3"), ghelper!("Models/GladiusII.cs#L478")])
        .stages(4, dpi(200, 6200, 100)).profiles(3).lit(lights(TWO, false, THIRD)).with(PLAIN_SENSOR),
    mouse(0x1877, Level::None, [ratbag!("data/devices/asus-rog-gladius2-origin.device#L4"), ghelper!("Models/GladiusII.cs#L6")])
        .stages(2, dpi(100, 12000, 100)).lit(lights(THREE, false, USUAL)).with(PLAIN_SENSOR),
    // Its lights have two colours each, which only G-Helper reads.
    mouse(0x18CD, Level::None, [ratbag!("data/devices/asus-rog-gladius2-origin-pink.device#L3"), ghelper!("Models/GladiusII.cs#L304")])
        .stages(2, dpi(100, 12000, 100)).profiles(3).with(PLAIN_SENSOR),
    mouse(0x1845, Level::None, [ratbag!("data/devices/asus-rog-gladius2.device#L3"), ghelper!("Models/GladiusII.cs#L286")])
        .two_stages().profiles(3).lit(lights(THREE, false, USUAL)).with(PLAIN_SENSOR),
    mouse(0x18A0, Level::Quarters, [ratbag_python!("asus-rog-gladius2-wireless.device#L3"), ghelper!("Models/GladiusIIWireless.cs#L5")])
        .stages(2, dpi(100, 16000, 100)).lit(lights(TWO, false, USUAL)).with(PLAIN_SENSOR),
    // One writes its rate where the other has its straight lines, and they call the third and fourth effect differently.
    mouse(0x1846, Level::None, [ratbag!("data/devices/asus-rog-pugio.device#L3"), ghelper!("Models/Pugio.cs#L6")])
        .stages(2, dpi(100, 7200, 50)).profiles(3).lit(lights(THREE, false, &[STATIC, BREATHING])),
    mouse(0x1906, Level::Quarters, [ratbag_python!("asus-rog-pugio2.device#L3"), ghelper!("Models/PugioII.cs#L7")])
        .profiles(3).lit(lights(THREE, false, USUAL)).with(PLAIN_SENSOR),
    mouse(0x1847, Level::None, [ratbag!("data/devices/asus-rog-strix-impact.device#L3"), ghelper!("Models/StrixImpact.cs#L6")])
        .stages(2, dpi(100, 5000, 50)).rates(RATES).lit(lights(ONE, false, USUAL)).with(DELAY),
    mouse(0x18E1, Level::None, [ratbag!("data/devices/asus-rog-strix-impact2.device#L3"), ghelper!("Models/StrixImpactII.cs#L6")])
        .profiles(3).lit(lights(THREE, false, THIRD)).with(PLAIN_SENSOR),
    mouse(0x1956, Level::None, [ratbag_python!("asus-rog-strix-impact2-electro-punk.device#L3"), ghelper!("Models/StrixImpactII.cs#L185")])
        .profiles(3).lit(lights(THREE, false, THIRD)).with(PLAIN_SENSOR),
    mouse(0x1947, Level::Quarters, [ratbag!("data/devices/asus-rog-strix-impact2-wireless.device#L3"), ghelper!("Models/StrixImpactIIWireless.cs#L6")])
        .profiles(3).lit(lights(TWO, false, &[STATIC, BREATHING, SPECTRUM])).with(PLAIN_SENSOR),
    // Which stage it uses is read in two places.
    mouse(0x18B4, Level::QuartersLater, [ratbag!("data/devices/asus-rog-strix-carry.device#L3"), ghelper!("Models/StrixCarry.cs#L6")])
        .two_stages().with(PLAIN_SENSOR),
    mouse(0x1910, Level::None, [ratbag_python!("asus-tuf-gaming-m3.device#L3"), ghelper!("Models/TUFM3.cs#L6")])
        .lit(lights(ONE, false, THIRD)).with(PLAIN_SENSOR),
    mouse(0x1A9B, Level::None, [ratbag!("data/devices/asus-tuf-gaming-m3-gen-ii.device#L3"), ghelper!("Models/TUFM3.cs#L119")])
        .lit(lights(ONE, true, THIRD)).with(PLAIN_SENSOR),
    mouse(0x1A03, Level::None, [ratbag!("data/devices/asus-tuf-gaming-m4-air.device#L3"), ghelper!("Models/TUFM4Air.cs#L6")])
        .rates(RATES).profiles(3).with(STRAIGHT),
    battery_only(0x1D4C, Level::PercentUnless, ghelper!("Models/KerisIIOrigin.cs#L140")),
    battery_only(0x1A57, Level::Quarters, ghelper!("Models/KerisWireless.cs#L204")),
    battery_only(0x1B67, Level::PercentUnless, ghelper!("Models/HarpeAceAimLab.cs#L177")),
    battery_only(0x1B0A, Level::PercentUnless, ghelper!("Models/GladiusIIIAimpoint.cs#L114")),
    battery_only(0x19F4, Level::PercentUnless, ghelper!("Models/TUFM4Wireless.cs#L6")),
    battery_only(0x1A8D, Level::PercentUnless, ghelper!("Models/TUFM4Wireless.cs#L93")),
    battery_only(0x1AF3, Level::PercentUnless, ghelper!("Models/TUFM4Wireless.cs#L108")),
    battery_only(0x1A24, Level::PercentUnless, ghelper!("Models/MD200.cs#L5")),
    // Read there on a real one, by its receiver.
    mouse(0x1CD5, Level::Percent, ["https://github.com/lukileczo/asus-md301-indicator/blob/b4cd08432529ad2946f086d58e177bcbf4cf98b3/mouse-panel.py#L36", ghelper!("Models/MD301.cs#L5")]),
    battery_only(SPEEDNOVA, Level::Percent, ghelper!("Models/HarpeIIAce.cs#L131")),
];

/// The receivers of their own, with the id of the mouse by its cable: the same mouse in every source.
#[rustfmt::skip]
const RECEIVERS: &[(u16, u16)] = &[
    (0x1A68, 0x1A66), (0x1960, 0x195E), (0x1A59, 0x1A57), (0x1A94, 0x1A92), (0x1A72, 0x1A70), (0x1B0C, 0x1B0A), (0x197F, 0x197D),
    (0x1A1A, 0x1A18), (0x18E5, 0x18E3), (0x1979, 0x1977), (0x1908, 0x1906), (0x1949, 0x1947), (0x1AF5, 0x1AF3), (0x1C57, 0x1C56),
    (0x1CD3, 0x1CD5),
];

/// What the mouse with the id `product`, by its cable or its own receiver, has; `None` when that rests on too little.
pub(super) fn traits(product: u16) -> Option<&'static Traits> {
    let own = RECEIVERS.iter().find(|(r, _)| *r == product);
    let mouse = own.map_or(product, |(_, cable)| *cable);
    let mut all = TRAITS.iter();
    all.find(|t| t.product == mouse && t.basis().lacks(mouse).is_none())
}
