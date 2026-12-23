//! Which settings each model has, and how it is asked for them. A model that is not in [`super::has`] offers
//! nothing.

use dc_core::input::{InputField, LightEffect, LightZone, Limits, Offer};

use super::settings::{self as wire, Command, DPI_MIN, SLEEP_RANGE, STAGES_MAX, WRITTEN};

/// Whether a device has several stored profiles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Profiles {
    /// One: there is nothing to ask.
    One,
    /// Several, and it says which one it uses.
    Several,
    /// Nobody wrote down whether it answers that question. One that does not know the command has only one.
    Perhaps,
}

/// What is read as the device has it now, and not from its stored profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Live {
    /// Nothing: no source read it on this model.
    Nothing,
    /// The effect of its lights.
    Effect,
    /// Resolution, stages and lights.
    All,
}

/// Which commands its polling rate has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Polling {
    /// 125, 500 and 1000 Hz.
    Classic,
    /// 125 to 8000 Hz.
    High,
    /// The rates of the first, kept per profile.
    PerProfile,
}

impl Polling {
    /// The rates in Hz, and the byte that stands for each.
    pub(super) fn rates(self) -> &'static [(u16, u8)] {
        match self {
            Self::Classic | Self::PerProfile => &[(125, 8), (500, 2), (1000, 1)],
            Self::High => &[
                (125, 0x40),
                (250, 0x20),
                (500, 0x10),
                (1000, 8),
                (2000, 4),
                (4000, 2),
                (8000, 1),
            ],
        }
    }
}

/// The transaction ids a model answers. Most have one for everything.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Ids {
    /// For everything that is not named below.
    pub rest: u8,
    /// For the DPI stages.
    pub stages: u8,
    /// For the lights.
    pub lights: u8,
}

/// What a model has.
#[derive(Debug, Clone, Copy)]
pub(super) struct Has {
    pub products: &'static [u16],
    pub ids: Ids,
    /// The highest resolution; 0 for a keyboard.
    dpi_max: u16,
    pub profiles: Profiles,
    pub live: Live,
    pub polling: Polling,
    /// The effects its lights have.
    effects: &'static [LightEffect],
    /// The lowest brightness, in percent.
    dimmest: u16,
    /// The settings that can be changed.
    change: &'static [InputField],
    /// The settings that can only be read: no source changed them on this model.
    read: &'static [InputField],
    /// The lights whose brightness and effect can both be changed.
    lights: &'static [LightZone],
}

/// The effects most lights have. Breathing is the one with one colour.
const EFFECTS: &[LightEffect] = &[
    LightEffect::Off,
    LightEffect::Static,
    LightEffect::Breathing,
    LightEffect::Spectrum,
];

impl Has {
    /// A model that answers `id`, with resolutions up to `dpi_max`.
    pub(super) const fn new(products: &'static [u16], id: u8, dpi_max: u16) -> Self {
        Self {
            products,
            ids: Ids {
                rest: id,
                stages: id,
                lights: id,
            },
            dpi_max,
            profiles: Profiles::Perhaps,
            live: Live::Nothing,
            polling: Polling::Classic,
            effects: EFFECTS,
            dimmest: 0,
            change: &[],
            read: &[],
            lights: &[],
        }
    }

    pub(super) const fn change(mut self, fields: &'static [InputField]) -> Self {
        self.change = fields;
        self
    }

    pub(super) const fn read(mut self, fields: &'static [InputField]) -> Self {
        self.read = fields;
        self
    }

    pub(super) const fn lights(mut self, zones: &'static [LightZone]) -> Self {
        self.lights = zones;
        self
    }

    pub(super) const fn effects(mut self, effects: &'static [LightEffect]) -> Self {
        self.effects = effects;
        self
    }

    /// For a light that stays dark after it was at 0.
    pub(super) const fn never_dark(mut self) -> Self {
        self.dimmest = 1;
        self
    }

    pub(super) const fn profiles(mut self, profiles: Profiles) -> Self {
        self.profiles = profiles;
        self
    }

    pub(super) const fn live(mut self, live: Live) -> Self {
        self.live = live;
        self
    }

    pub(super) const fn polling(mut self, polling: Polling) -> Self {
        self.polling = polling;
        self
    }

    pub(super) const fn stages_id(mut self, id: u8) -> Self {
        self.ids.stages = id;
        self
    }

    pub(super) const fn lights_id(mut self, id: u8) -> Self {
        self.ids.lights = id;
        self
    }

    /// The transaction id for `command`.
    pub(super) fn id_for(&self, command: &Command) -> u8 {
        match command.id {
            wire::STAGES | wire::SET_STAGES => self.ids.stages,
            wire::BRIGHTNESS | wire::SET_BRIGHTNESS | wire::LIGHT | wire::SET_LIGHT => {
                self.ids.lights
            }
            // An open list: the other commands of the wire.
            _ => self.ids.rest,
        }
    }

    /// The settings, in the order they are shown.
    pub(super) fn fields(&self) -> Vec<InputField> {
        let lights = self
            .lights
            .iter()
            .flat_map(|z| [InputField::Light(*z), InputField::Brightness(*z)]);
        let mut all: Vec<_> = self
            .change
            .iter()
            .chain(self.read)
            .copied()
            .chain(lights)
            .collect();
        all.sort_unstable();
        all
    }

    /// Whether each profile of the device has its own value of `field`.
    pub(super) fn per_profile(&self, field: InputField) -> bool {
        match field {
            InputField::PollingRate => self.polling == Polling::PerProfile,
            InputField::Dpi
            | InputField::DpiStages
            | InputField::Debounce
            | InputField::Wheel
            | InputField::WheelAcceleration
            | InputField::SmartReel
            | InputField::Light(_)
            | InputField::Brightness(_) => true,
            InputField::SleepAfter
            | InputField::Sleep(_)
            | InputField::ArrowSwap
            | InputField::Layers
            | InputField::LayoutOptions
            | InputField::Profile => false,
        }
    }

    /// Whether `field` is read as the device has it now, whatever its profile.
    pub(super) fn reads_live(&self, field: InputField) -> bool {
        match (self.live, field) {
            (Live::Effect | Live::All, InputField::Light(_))
            | (Live::All, InputField::Dpi | InputField::DpiStages | InputField::Brightness(_)) => {
                true
            }
            (Live::Nothing, InputField::Light(_))
            | (
                Live::Nothing | Live::Effect,
                InputField::Dpi | InputField::DpiStages | InputField::Brightness(_),
            )
            | (
                Live::Nothing | Live::Effect | Live::All,
                InputField::Debounce
                | InputField::Wheel
                | InputField::WheelAcceleration
                | InputField::SmartReel
                | InputField::PollingRate
                | InputField::SleepAfter
                | InputField::Sleep(_)
                | InputField::ArrowSwap
                | InputField::Layers
                | InputField::LayoutOptions
                | InputField::Profile,
            ) => false,
        }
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
            InputField::PollingRate => {
                Limits::Choices(self.polling.rates().iter().map(|r| r.0).collect())
            }
            InputField::SleepAfter => {
                let (min, max, step) = SLEEP_RANGE;
                Limits::Range { min, max, step }
            }
            InputField::Brightness(_) => Limits::Range {
                min: self.dimmest,
                max: 100,
                step: 1,
            },
            InputField::Light(_) => Limits::Light {
                effects: self.effects.to_vec(),
                speeds: 0,
                colours: true,
            },
            InputField::Debounce
            | InputField::Sleep(_)
            | InputField::ArrowSwap
            | InputField::Layers
            | InputField::LayoutOptions
            | InputField::Wheel
            | InputField::WheelAcceleration
            | InputField::SmartReel
            | InputField::Profile => Limits::Fixed,
        }
    }

    /// The offer of `field` while the device uses `profile`; `None` when it did not say which.
    pub(super) fn offer(&self, field: InputField, profile: Option<u8>) -> Offer {
        let read_only = if self.read.contains(&field) {
            Some("Nobody has shown yet that this model keeps a change of it.".to_owned())
        } else if !self.per_profile(field) {
            None
        } else {
            match profile {
                Some(WRITTEN) => None,
                Some(other) => Some(format!(
                    "It uses its stored profile {other}. Switch it to profile 1 to change this here."
                )),
                None => Some("It did not say which of its profiles it uses.".to_owned()),
            }
        };
        Offer {
            field,
            limits: self.limits(field),
            read_only,
            kept: true,
        }
    }
}
