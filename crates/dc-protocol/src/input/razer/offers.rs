//! Which settings each model has. A model that is not here offers nothing.
//!
//! The sources of every line: `docs/input-id-audit.md`, "Razer settings".

use dc_core::input::{InputField, LightZone, Limits, Offer};

use super::lighting::EFFECTS;
use super::settings::{DPI_MIN, RATES, SLEEP_RANGE, STAGES_MAX, WRITTEN};

/// Whether a mouse has several stored profiles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Profiles {
    /// One: there is nothing to ask.
    One,
    /// Several, and it says which one it uses.
    Several,
}

/// What a model has.
#[derive(Debug)]
pub(super) struct Has {
    products: &'static [u16],
    dpi_max: u16,
    pub profiles: Profiles,
    /// Whether resolution and light are read as the mouse has them now, and not from its stored profile. It is
    /// the better answer: it also shows a change that was stored and is not used.
    pub live: bool,
    /// The settings that can be changed.
    change: &'static [InputField],
    /// The settings that can only be read: no source changed them on this model and read them back.
    read: &'static [InputField],
}

const WHEEL_LIGHT: InputField = InputField::Light(LightZone::Wheel);
const LOGO_LIGHT: InputField = InputField::Light(LightZone::Logo);
const STRIP_LIGHT: InputField = InputField::Light(LightZone::Strip);
const WHEEL_BRIGHT: InputField = InputField::Brightness(LightZone::Wheel);
const LOGO_BRIGHT: InputField = InputField::Brightness(LightZone::Logo);
const STRIP_BRIGHT: InputField = InputField::Brightness(LightZone::Strip);

/// The Basilisk V3 Pro and its 35K version.
const BASILISK_V3_PRO: &[InputField] = &[
    InputField::Dpi,
    InputField::DpiStages,
    InputField::PollingRate,
    InputField::SleepAfter,
    InputField::Wheel,
    InputField::SmartReel,
    InputField::WheelAcceleration,
    WHEEL_BRIGHT,
    WHEEL_LIGHT,
    LOGO_BRIGHT,
    LOGO_LIGHT,
    STRIP_BRIGHT,
    STRIP_LIGHT,
];

static MODELS: &[Has] = &[
    // Basilisk V3 Pro.
    Has {
        products: &[0x00AA, 0x00AB],
        dpi_max: 30_000,
        profiles: Profiles::Several,
        live: true,
        change: BASILISK_V3_PRO,
        read: &[],
    },
    // Basilisk V3 Pro 35K.
    Has {
        products: &[0x00CC, 0x00CD],
        dpi_max: 35_000,
        profiles: Profiles::Several,
        live: true,
        change: BASILISK_V3_PRO,
        read: &[],
    },
    // Naga V2 HyperSpeed. It has one profile and no lights.
    Has {
        products: &[0x00B4],
        dpi_max: 30_000,
        profiles: Profiles::One,
        live: false,
        change: &[
            InputField::Dpi,
            InputField::DpiStages,
            InputField::PollingRate,
            InputField::SleepAfter,
        ],
        read: &[],
    },
    // Naga V2 Pro, on its receiver.
    Has {
        products: &[0x00A8],
        dpi_max: 30_000,
        profiles: Profiles::Several,
        live: false,
        change: &[
            InputField::Dpi,
            InputField::PollingRate,
            InputField::SleepAfter,
            LOGO_LIGHT,
        ],
        read: &[InputField::DpiStages, LOGO_BRIGHT],
    },
    // Naga V3 Pro, on its receiver.
    Has {
        products: &[0x00E8],
        dpi_max: 50_000,
        profiles: Profiles::Several,
        live: false,
        change: &[
            InputField::Dpi,
            InputField::PollingRate,
            InputField::SleepAfter,
            WHEEL_BRIGHT,
            WHEEL_LIGHT,
            LOGO_BRIGHT,
            LOGO_LIGHT,
        ],
        read: &[InputField::DpiStages],
    },
    // Naga V3 Pro, on its cable.
    Has {
        products: &[0x00E7],
        dpi_max: 50_000,
        profiles: Profiles::Several,
        live: false,
        change: &[
            InputField::Dpi,
            InputField::PollingRate,
            InputField::SleepAfter,
            WHEEL_BRIGHT,
            LOGO_BRIGHT,
        ],
        read: &[InputField::DpiStages, WHEEL_LIGHT, LOGO_LIGHT],
    },
    // Basilisk V4 HyperSpeed, on its receiver.
    Has {
        products: &[0x00EA],
        dpi_max: 33_000,
        profiles: Profiles::Several,
        live: false,
        change: &[InputField::SleepAfter],
        read: &[InputField::Dpi, InputField::DpiStages, STRIP_BRIGHT],
    },
    // Basilisk V3 X HyperSpeed, and Basilisk Mobile on its cable.
    Has {
        products: &[0x00B9, 0x00D3],
        dpi_max: 18_000,
        profiles: Profiles::One,
        live: false,
        change: &[InputField::PollingRate, InputField::SleepAfter],
        read: &[],
    },
    // Basilisk Mobile, on its receiver.
    Has {
        products: &[0x00D4],
        dpi_max: 18_000,
        profiles: Profiles::One,
        live: false,
        change: &[],
        read: &[InputField::PollingRate],
    },
];

/// What the model with this USB product id has.
pub(super) fn of(product: u16) -> Option<&'static Has> {
    MODELS.iter().find(|m| m.products.contains(&product))
}

/// Whether each profile of the mouse has its own value of `field`.
pub(super) fn per_profile(field: InputField) -> bool {
    match field {
        InputField::Dpi
        | InputField::DpiStages
        | InputField::Debounce
        | InputField::Wheel
        | InputField::WheelAcceleration
        | InputField::SmartReel
        | InputField::Light(_)
        | InputField::Brightness(_) => true,
        InputField::PollingRate
        | InputField::SleepAfter
        | InputField::Sleep(_)
        | InputField::Profile
        | InputField::ArrowSwap => false,
    }
}

/// Whether `field` can be read as the mouse has it now, whatever its profile.
pub(super) fn has_live_value(field: InputField) -> bool {
    match field {
        InputField::Dpi
        | InputField::DpiStages
        | InputField::Light(_)
        | InputField::Brightness(_) => true,
        InputField::Debounce
        | InputField::Wheel
        | InputField::WheelAcceleration
        | InputField::SmartReel
        | InputField::PollingRate
        | InputField::SleepAfter
        | InputField::Sleep(_)
        | InputField::ArrowSwap
        | InputField::Profile => false,
    }
}

impl Has {
    /// The settings, in the order they are shown.
    pub(super) fn fields(&self) -> Vec<InputField> {
        let mut all: Vec<_> = self.change.iter().chain(self.read).copied().collect();
        all.sort_unstable();
        all
    }

    fn limits(&self, field: InputField) -> Limits {
        let dpi = |stages| Limits::Dpi {
            min: DPI_MIN,
            max: self.dpi_max,
            step: 1,
            stages,
        };
        match field {
            InputField::Dpi => dpi(1),
            InputField::DpiStages => dpi(STAGES_MAX),
            InputField::PollingRate => Limits::Choices(RATES.iter().map(|r| r.0).collect()),
            InputField::SleepAfter => {
                let (min, max, step) = SLEEP_RANGE;
                Limits::Range { min, max, step }
            }
            InputField::Brightness(_) => Limits::Range {
                min: 0,
                max: 100,
                step: 1,
            },
            InputField::Light(_) => Limits::Light {
                effects: EFFECTS.to_vec(),
                speeds: 0,
            },
            InputField::Debounce
            | InputField::Sleep(_)
            | InputField::ArrowSwap
            | InputField::Wheel
            | InputField::WheelAcceleration
            | InputField::SmartReel
            | InputField::Profile => Limits::Fixed,
        }
    }

    /// The offer of `field` while the mouse uses `profile`; `None` when it did not say which.
    pub(super) fn offer(&self, field: InputField, profile: Option<u8>) -> Offer {
        let read_only = if self.read.contains(&field) {
            Some("Nobody has shown yet that this model keeps a change of it.".to_owned())
        } else if !per_profile(field) {
            None
        } else {
            match profile {
                Some(WRITTEN) => None,
                Some(other) => Some(format!(
                    "The mouse uses its stored profile {other}. Switch it to profile 1 to change this here."
                )),
                None => Some("The mouse did not say which of its profiles it uses.".to_owned()),
            }
        };
        Offer {
            field,
            limits: self.limits(field),
            read_only,
        }
    }
}
