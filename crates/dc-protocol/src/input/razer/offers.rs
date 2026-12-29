//! Which settings each model has, and how it is asked for them. A model that is not in [`super::has`] offers
//! nothing.

use dc_core::ReadError;
use dc_core::input::{InputField, InputSetting, LightEffect, LightZone, Limits, Offer, WheelMode};

use dc_core::more::More;

use super::lighting::{ANY_LED, Glow, TIMED};
use super::plain;
use super::settings::{
    self as wire, Command, DPI_MIN, FIRST, LONG_SLEEP_RANGE, SLEEP_RANGE, STAGES_MAX, WHEEL_STAGES,
};

/// Whether a device has several stored profiles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Profiles {
    /// One: there is nothing to ask.
    One,
    /// One, says the maker's list. It is asked all the same, but may refuse: such a mouse was seen to.
    Single,
    /// Several, and it says which one it uses.
    Several,
    /// Nobody wrote down whether it answers that question. One that does not know the command has only one.
    Perhaps,
}

/// Which settings of the stored profiles 2 to 5 were seen to be kept and used. Those of profile 1 always are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Banks {
    /// None that we know of.
    First,
    /// Resolution, stages and lights.
    DpiAndLights,
    /// Those, and how the wheel turns.
    All,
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

/// Which commands a model has where models differ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Ways {
    pub polling: Polling,
    /// Its wheel has three modes, and commands of its own for them.
    pub wheel_of_three: bool,
    pub glow: Glow,
}

impl From<Polling> for Ways {
    fn from(polling: Polling) -> Self {
        Self {
            polling,
            wheel_of_three: false,
            glow: Glow::PLAIN,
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
    /// For the sleep time.
    pub sleep: u8,
}

/// What a model has.
#[derive(Debug, Clone, Copy)]
pub(super) struct Has {
    pub products: &'static [u16],
    pub ids: Ids,
    /// The highest resolution; 0 for a keyboard.
    dpi_max: u16,
    pub profiles: Profiles,
    /// The length of the question for the list of profiles, on a model whose profile can be chosen.
    pub choose: Option<u8>,
    banks: Banks,
    pub live: Live,
    pub polling: Polling,
    wheel_of_three: bool,
    glow: Glow,
    /// The polling rates it has, when it is not all of [`Polling::rates`].
    rates: Option<&'static [u16]>,
    /// The effects its lights have.
    effects: &'static [LightEffect],
    /// Of the wave and the light when pressed, those somebody was seen to choose on a real one.
    seen: &'static [LightEffect],
    /// The lowest brightness, in percent.
    dimmest: u16,
    /// Whether its one light is changed by the number 0, although it is read by its own.
    pub by_zero: bool,
    /// Whether it can be told not to sleep, and then takes longer times. It is asked before its sleep time counts.
    pub sleep_switch: bool,
    /// The settings that can be changed.
    change: &'static [InputField],
    /// Those that can be changed too, though nobody was seen to do it on this model: two sources agree on how.
    untried: &'static [InputField],
    /// The settings that can only be read: the sources do not agree, or only one says how.
    read: &'static [InputField],
    /// The lights whose brightness and effect can both be changed.
    lights: &'static [LightZone],
    /// What a person opened on their own device ([`super::trial`]).
    more: [Option<InputField>; 4],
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
                sleep: id,
            },
            dpi_max,
            profiles: Profiles::Perhaps,
            choose: None,
            banks: Banks::First,
            live: Live::Nothing,
            polling: Polling::Classic,
            wheel_of_three: false,
            glow: Glow::PLAIN,
            rates: None,
            effects: EFFECTS,
            seen: &[],
            dimmest: 0,
            by_zero: false,
            sleep_switch: false,
            change: &[],
            untried: &[],
            read: &[],
            lights: &[],
            more: [None; 4],
        }
    }

    /// The same with one setting more, which a person opened.
    pub(super) fn opened(mut self, field: InputField) -> Self {
        self.wheel_of_three |= field == InputField::Wheel;
        if let Some(free) = self.more.iter_mut().find(|f| f.is_none()) {
            *free = Some(field);
        }
        self
    }

    /// Whether a person opened `field`.
    pub(super) fn is_opened(&self, field: InputField) -> bool {
        self.more.contains(&Some(field))
    }

    pub(super) const fn change(mut self, fields: &'static [InputField]) -> Self {
        self.change = fields;
        self
    }

    pub(super) const fn untried(mut self, fields: &'static [InputField]) -> Self {
        self.untried = fields;
        self
    }

    /// Whether nobody was seen to change `field` on this model.
    pub(super) fn is_untried(&self, field: InputField) -> bool {
        self.untried.contains(&field)
    }

    pub(super) const fn rates(mut self, rates: &'static [u16]) -> Self {
        self.rates = Some(rates);
        self
    }

    pub(super) const fn sleep_id(mut self, id: u8) -> Self {
        self.ids.sleep = id;
        self
    }

    pub(super) const fn sleep_switch(mut self) -> Self {
        self.sleep_switch = true;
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

    pub(super) const fn seen(mut self, effects: &'static [LightEffect]) -> Self {
        self.seen = effects;
        self
    }

    /// The effects its lights have that nobody was seen to choose, though others were.
    pub(super) fn new_effects(&self) -> Vec<LightEffect> {
        let late = [
            LightEffect::Wave,
            LightEffect::Reactive,
            LightEffect::BreathingTwo,
            LightEffect::BreathingRandom,
            LightEffect::WaveBack,
            LightEffect::Starlight,
            LightEffect::Ripple,
        ];
        let has = |e: &LightEffect| self.effects.contains(e) && !self.seen.contains(e);
        late.into_iter().filter(has).collect()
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

    /// For a mouse whose one light is changed as [`ANY_LED`]: it refuses a question for that number, and answers for
    /// the light's own.
    pub(super) const fn lit_by_zero(mut self) -> Self {
        self.by_zero = true;
        self
    }

    /// `command` as this model takes it.
    pub(super) fn addressed(&self, mut command: Command) -> Command {
        if self.by_zero
            && [wire::SET_BRIGHTNESS, wire::SET_LIGHT].contains(&command.id)
            && let Some(led) = command.arguments.get_mut(1)
        {
            *led = ANY_LED;
        }
        command
    }

    pub(super) const fn profiles(mut self, profiles: Profiles) -> Self {
        self.profiles = profiles;
        self
    }

    /// For a model that has several profiles and was seen to change to the one it was told to.
    pub(super) const fn choose(mut self, length: u8, banks: Banks) -> Self {
        self.profiles = Profiles::Several;
        self.choose = Some(length);
        self.banks = banks;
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

    pub(super) const fn glow(mut self, glow: Glow) -> Self {
        self.glow = glow;
        self
    }

    pub(super) const fn wheel_of_three(mut self) -> Self {
        self.wheel_of_three = true;
        self
    }

    /// Which commands it has.
    pub(super) const fn ways(&self) -> Ways {
        Ways {
            polling: self.polling,
            wheel_of_three: self.wheel_of_three,
            glow: self.glow,
        }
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
            wire::SLEEP | wire::SET_SLEEP | wire::SLEEPS => self.ids.sleep,
            wire::BRIGHTNESS | wire::SET_BRIGHTNESS | wire::LIGHT | wire::SET_LIGHT => {
                self.ids.lights
            }
            // The receiver itself, and not what is behind it.
            plain::LAMP | plain::SET_LAMP => plain::RECEIVER,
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
            .chain(self.untried)
            .chain(self.read)
            .copied()
            .chain(self.more.into_iter().flatten())
            .chain(lights)
            .chain(self.choose.map(|_| InputField::Profile))
            .collect();
        all.sort_unstable();
        all
    }

    /// Whether a light of it can be changed.
    pub(super) fn is_lit(&self) -> bool {
        let light = |f: &InputField| matches!(f, InputField::Light(_) | InputField::Brightness(_));
        !self.lights.is_empty() || self.change.iter().chain(self.untried).any(light)
    }

    /// The commands that set `setting` of `profile`, in order ([`wire::set`]).
    pub(super) fn set(
        &self,
        setting: &InputSetting,
        profile: u8,
        first: u8,
    ) -> Option<Vec<Command>> {
        if let InputSetting::SleepAfter(seconds) = setting
            && self.sleep_switch
        {
            return wire::set_long_sleep(*seconds).map(|command| vec![command]);
        }
        wire::set(self.ways(), setting, profile, first)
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
            | InputField::WheelStage
            | InputField::Light(_)
            | InputField::Brightness(_) => true,
            InputField::SleepAfter
            | InputField::Sleep(_)
            | InputField::StageColours
            | InputField::ArrowSwap
            | InputField::StraightLines
            | InputField::MotionSync
            | InputField::RippleControl
            | InputField::SensorAngle
            | InputField::SensorMode
            | InputField::DpiShift
            | InputField::DpiStart
            | InputField::LiftOff
            | InputField::OnboardProfiles
            | InputField::Layers
            | InputField::LitFor(_)
            | InputField::Haptics
            | InputField::WheelForce
            | InputField::WheelRelease
            | InputField::KeyLight
            | InputField::ScrollReversed
            | InputField::KeysLit
            | InputField::KeyOff(_)
            | InputField::PerformanceMode
            | InputField::ThumbWheelReversed
            | InputField::Rotation
            | InputField::DynamicSensitivity
            | InputField::SensitivityCurve
            | InputField::ReceiverLamp
            | InputField::ReceiverLamps
            | InputField::ScreenBrightness
            | InputField::More(_)
            | InputField::CrownSmooth
            | InputField::PointerSpeed
            | InputField::RapidAllTheWay
            | InputField::FnKeysFirst
            | InputField::KeySystem
            | InputField::LayoutOptions
            | InputField::Profile => false,
        }
    }

    /// Whether a change of `field` is written while the device uses `profile`.
    pub(super) fn writes(&self, field: InputField, profile: u8) -> bool {
        if profile == FIRST || !self.per_profile(field) {
            return true;
        }
        match field {
            InputField::Dpi
            | InputField::DpiStages
            | InputField::Light(_)
            | InputField::Brightness(_) => self.banks != Banks::First,
            InputField::Wheel | InputField::WheelAcceleration | InputField::SmartReel => {
                self.banks == Banks::All
            }
            InputField::Debounce
            | InputField::PollingRate
            | InputField::LitFor(_)
            | InputField::SleepAfter
            | InputField::Sleep(_)
            | InputField::StageColours
            | InputField::ArrowSwap
            | InputField::StraightLines
            | InputField::MotionSync
            | InputField::RippleControl
            | InputField::SensorAngle
            | InputField::SensorMode
            | InputField::DpiShift
            | InputField::DpiStart
            | InputField::LiftOff
            | InputField::OnboardProfiles
            | InputField::Layers
            | InputField::Haptics
            | InputField::WheelForce
            | InputField::WheelRelease
            | InputField::KeyLight
            | InputField::WheelStage
            | InputField::ScrollReversed
            | InputField::KeysLit
            | InputField::KeyOff(_)
            | InputField::PerformanceMode
            | InputField::ThumbWheelReversed
            | InputField::Rotation
            | InputField::DynamicSensitivity
            | InputField::SensitivityCurve
            | InputField::ReceiverLamp
            | InputField::ReceiverLamps
            | InputField::ScreenBrightness
            | InputField::More(_)
            | InputField::CrownSmooth
            | InputField::PointerSpeed
            | InputField::RapidAllTheWay
            | InputField::FnKeysFirst
            | InputField::KeySystem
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
                | InputField::LitFor(_)
                | InputField::SleepAfter
                | InputField::Sleep(_)
                | InputField::StageColours
                | InputField::ArrowSwap
                | InputField::StraightLines
                | InputField::MotionSync
                | InputField::RippleControl
                | InputField::SensorAngle
                | InputField::SensorMode
                | InputField::DpiShift
                | InputField::DpiStart
                | InputField::LiftOff
                | InputField::OnboardProfiles
                | InputField::Layers
                | InputField::Haptics
                | InputField::WheelForce
                | InputField::WheelRelease
                | InputField::KeyLight
                | InputField::WheelStage
                | InputField::ScrollReversed
                | InputField::KeysLit
                | InputField::KeyOff(_)
                | InputField::PerformanceMode
                | InputField::ThumbWheelReversed
                | InputField::Rotation
                | InputField::DynamicSensitivity
                | InputField::SensitivityCurve
                | InputField::ReceiverLamp
                | InputField::ReceiverLamps
                | InputField::ScreenBrightness
                | InputField::More(_)
                | InputField::CrownSmooth
                | InputField::PointerSpeed
                | InputField::RapidAllTheWay
                | InputField::FnKeysFirst
                | InputField::KeySystem
                | InputField::LayoutOptions
                | InputField::Profile,
            ) => false,
        }
    }

    fn light_limits(&self) -> Limits {
        let timed: &[LightEffect] = if self.glow.speeds { &TIMED } else { &[] };
        Limits::Light {
            effects: self.effects.to_vec(),
            speeds: if self.glow.speeds { 2 } else { 0 },
            timed: timed.to_vec(),
            colours: true,
        }
    }

    fn limits(&self, field: InputField) -> Limits {
        let range = |(min, max, step)| Limits::Range { min, max, step };
        let dpi = |stages| Limits::Dpi {
            fewest: 1,
            min: DPI_MIN,
            max: self.dpi_max,
            step: 1,
            stages,
        };
        match field {
            InputField::Dpi => dpi(1),
            InputField::DpiStages => dpi(STAGES_MAX),
            InputField::PollingRate => {
                let has = |rate: &u16| self.rates.is_none_or(|all| all.contains(rate));
                let all = self.polling.rates().iter().map(|r| r.0);
                Limits::Choices(all.filter(has).collect())
            }
            InputField::SleepAfter if self.sleep_switch => range(LONG_SLEEP_RANGE),
            InputField::SleepAfter => range(SLEEP_RANGE),
            InputField::WheelStage => {
                Limits::Choices((FIRST..=WHEEL_STAGES).map(u16::from).collect())
            }
            InputField::Wheel if self.wheel_of_three => {
                Limits::Choices(WheelMode::ALL.map(WheelMode::number).to_vec())
            }
            InputField::ReceiverLamp => Limits::Choices(plain::lamp_choices(1)),
            InputField::ReceiverLamps => Limits::Choices(plain::lamp_choices(3)),
            InputField::ScreenBrightness => range((0, 100, 1)),
            InputField::More(More::DimOnBattery) => Limits::Choices(plain::DIM_OFFERED.to_vec()),
            InputField::More(More::Dial) => {
                Limits::Choices((0..u16::from(plain::DIAL_MODES)).collect())
            }
            InputField::Brightness(_) => range((self.dimmest, 100, 1)),
            InputField::Light(_) => self.light_limits(),
            InputField::Debounce
            | InputField::Sleep(_)
            | InputField::StageColours
            | InputField::ArrowSwap
            | InputField::StraightLines
            | InputField::MotionSync
            | InputField::RippleControl
            | InputField::SensorAngle
            | InputField::SensorMode
            | InputField::DpiShift
            | InputField::DpiStart
            | InputField::LiftOff
            | InputField::OnboardProfiles
            | InputField::Layers
            | InputField::LitFor(_)
            | InputField::Haptics
            | InputField::WheelForce
            | InputField::WheelRelease
            | InputField::KeyLight
            | InputField::ScrollReversed
            | InputField::KeysLit
            | InputField::KeyOff(_)
            | InputField::PerformanceMode
            | InputField::ThumbWheelReversed
            | InputField::Rotation
            | InputField::DynamicSensitivity
            | InputField::SensitivityCurve
            | InputField::More(_)
            | InputField::CrownSmooth
            | InputField::PointerSpeed
            | InputField::RapidAllTheWay
            | InputField::FnKeysFirst
            | InputField::KeySystem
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
            Some("Too little is known yet about changing this on this model.".to_owned())
        } else if !self.per_profile(field) {
            None
        } else {
            match profile {
                Some(used) if self.writes(field, used) => None,
                Some(other) if self.choose.is_some() => Some(format!(
                    "It uses its stored profile {other}. This can only be changed in profile 1: choose that first."
                )),
                Some(other) => Some(format!(
                    "It uses its stored profile {other}. Switch it to profile 1 with its own button to change this here."
                )),
                None => Some("It did not say which of its profiles it uses.".to_owned()),
            }
        };
        Offer {
            field,
            limits: self.limits(field),
            read_only,
            // Only what it does now is written.
            kept: !matches!(
                field,
                InputField::RapidAllTheWay
                    | InputField::ScreenBrightness
                    | InputField::More(More::TunedPresses | More::DimOnBattery)
            ),
        }
    }
}

/// The offer of the profile, on a device that `has` these.
pub(super) fn offer_of_profiles(has: &Result<Vec<u8>, ReadError>) -> Offer {
    let (all, read_only) = match has {
        Ok(all) if all.len() > 1 => (all.as_slice(), None),
        Ok(all) => (
            all.as_slice(),
            Some("It has only this profile. The maker's app can add more.".to_owned()),
        ),
        Err(_) => (
            &[][..],
            Some("It did not say which profiles it has.".to_owned()),
        ),
    };
    let choices = all.iter().map(|p| p.saturating_sub(FIRST).into());
    Offer {
        field: InputField::Profile,
        limits: Limits::Choices(choices.collect()),
        read_only,
        kept: true,
    }
}
