//! The settings beside sidetone and timer: what they are called and which values they take.

/// A setting beside those every headset can have. What each model has and takes is in [`super::models::Model::extras`].
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub enum Extra {
    /// How much of the sounds around you the microphone leaves out.
    NoiseFilter,
    /// Noise cancelling, ambient sound or neither.
    NoiseControl,
    /// How much ambient sound comes through.
    AmbientLevel,
    /// Voices come through more than other ambient sound.
    VoiceFocus,
    /// The balance of game and chat, where the headset takes a change.
    Balance,
    /// Noise control when the headset is switched on.
    StartNoise,
    /// Bluetooth when the headset is switched on.
    StartBluetooth,
    /// Spoken messages of the headset.
    VoicePrompts,
    /// The language of those messages.
    VoiceLanguage,
    /// The sound preset, of a headset that has its own numbers for them.
    Preset,
    /// Calls over Bluetooth are kept out.
    BlockCalls,
    /// What the light of the dongle shows.
    DongleLight,
    /// How strong noise cancelling or ambient sound is, of a headset with one level for both.
    NoiseLevel,
    /// How strong noise cancelling is, of a headset with another level for ambient sound.
    CancellingLevel,
    /// Whether earbuds notice that they are taken out.
    WearSensor,
    /// What the game does while a call over Bluetooth is on.
    CallSound,
    /// What the function key does.
    FunctionKey,
    /// It saves power when it is not used.
    PowerSaving,
    /// How loud the microphone is.
    MicrophoneLevel,
    /// From which loudness on the microphone sends.
    NoiseGate,
    /// How loud the microphone is on the stream port of a base.
    StreamMicrophone,
    /// The same of the chat.
    StreamChat,
    /// The same of the game.
    StreamGame,
    /// The same of what is plugged into its aux input.
    StreamAux,
    /// The same of the sound of the computer.
    StreamMain,
    /// What the line-out of a base is for.
    LineOut,
    /// How bright the light of the microphone is while it is muted.
    MuteLight,
    /// How bright the screen of a base is.
    ScreenBrightness,
    /// When the screen of a base goes dark.
    ScreenOff,
    /// What the screen of a base shows.
    HomeScreen,
    /// Surround sound.
    Surround,
    /// The light of the logo.
    LogoLight,
    /// The light at the sides or the front.
    SideLight,
    /// How loud you hear the microphone in the ear cup, of a headset that has another one at an arm.
    EarSidetone,
    /// How bright the lights of the headset are, in percent.
    LightLevel,
    /// What a tap on an earbud does.
    Tap(Tap),
    /// One band of the equalizer, counted from 0.
    Band(u8),
    /// The same of the equalizer for sound over Bluetooth.
    BluetoothBand(u8),
    /// The same of the equalizer of the microphone.
    MicrophoneBand(u8),
}

/// A tap on an earbud.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub enum Tap {
    /// One on the left earbud.
    LeftSingle,
    /// Two on the left earbud.
    LeftDouble,
    /// One on the right earbud.
    RightSingle,
    /// Two on the right earbud.
    RightDouble,
}

impl Tap {
    /// What it is called.
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::LeftSingle => "Left single tap",
            Self::LeftDouble => "Left double tap",
            Self::RightSingle => "Right single tap",
            Self::RightDouble => "Right double tap",
        }
    }
}

/// The names of ten bands.
macro_rules! ten {
    ($of:literal) => {
        [
            concat!($of, " band 1"),
            concat!($of, " band 2"),
            concat!($of, " band 3"),
            concat!($of, " band 4"),
            concat!($of, " band 5"),
            concat!($of, " band 6"),
            concat!($of, " band 7"),
            concat!($of, " band 8"),
            concat!($of, " band 9"),
            concat!($of, " band 10"),
        ]
    };
}
const BANDS: [&str; 10] = ten!("Equalizer");
const BLUETOOTH_BANDS: [&str; 10] = ten!("Bluetooth equalizer");
const MICROPHONE_BANDS: [&str; 10] = ten!("Microphone equalizer");

/// The name of a band; `of` where there is no such band.
fn band_title(names: &'static [&'static str], band: u8, of: &'static str) -> &'static str {
    names.get(usize::from(band)).copied().unwrap_or(of)
}

impl Extra {
    /// What it is called.
    #[must_use]
    pub fn title(self) -> &'static str {
        match self {
            Self::NoiseFilter => "Noise filter",
            Self::NoiseControl => "Noise control",
            Self::AmbientLevel => "Ambient sound level",
            Self::VoiceFocus => "Focus on voices",
            Self::Balance => "Balance",
            Self::StartNoise => "Noise control when switched on",
            Self::StartBluetooth => "Bluetooth when switched on",
            Self::VoicePrompts => "Voice prompts",
            Self::VoiceLanguage => "Language of the voice prompts",
            Self::Preset => "Equalizer",
            Self::BlockCalls => "Block Bluetooth calls",
            Self::DongleLight => "Light on the dongle",
            Self::NoiseLevel => "Noise control level",
            Self::CancellingLevel => "Noise cancelling level",
            Self::WearSensor => "In-ear detection",
            Self::CallSound => "Game sound during a call",
            Self::FunctionKey => "Function key",
            Self::PowerSaving => "Power saving",
            Self::MicrophoneLevel => "Microphone level",
            Self::NoiseGate => "Noise gate",
            Self::StreamMicrophone => "Stream, microphone",
            Self::StreamChat => "Stream, chat",
            Self::StreamGame => "Stream, game",
            Self::StreamAux => "Stream, aux",
            Self::StreamMain => "Stream, computer",
            Self::LineOut => "Line-out",
            Self::MuteLight => "Light of the muted microphone",
            Self::ScreenBrightness => "Brightness of the screen",
            Self::ScreenOff => "Screen goes dark",
            Self::HomeScreen => "Home screen",
            Self::Surround => "Surround sound",
            Self::LogoLight => "Logo",
            Self::SideLight => "Strips",
            Self::EarSidetone => "Hear your own voice, ear cup microphone",
            Self::LightLevel => "Brightness of the lights",
            Self::Tap(tap) => tap.title(),
            Self::Band(n) => band_title(&BANDS, n, "Equalizer"),
            Self::BluetoothBand(n) => band_title(&BLUETOOTH_BANDS, n, "Bluetooth equalizer"),
            Self::MicrophoneBand(n) => band_title(&MICROPHONE_BANDS, n, "Microphone equalizer"),
        }
    }

    /// Which band of an equalizer it is, counted from 0; `None` for every other setting.
    #[must_use]
    pub const fn band(self) -> Option<u8> {
        match self {
            Self::Band(n) | Self::BluetoothBand(n) | Self::MicrophoneBand(n) => Some(n),
            Self::NoiseFilter
            | Self::NoiseControl
            | Self::AmbientLevel
            | Self::VoiceFocus
            | Self::Balance
            | Self::StartNoise
            | Self::StartBluetooth
            | Self::VoicePrompts
            | Self::VoiceLanguage
            | Self::Preset
            | Self::BlockCalls
            | Self::DongleLight
            | Self::NoiseLevel
            | Self::CancellingLevel
            | Self::WearSensor
            | Self::CallSound
            | Self::FunctionKey
            | Self::PowerSaving
            | Self::MicrophoneLevel
            | Self::NoiseGate
            | Self::StreamMicrophone
            | Self::StreamChat
            | Self::StreamGame
            | Self::StreamAux
            | Self::StreamMain
            | Self::LineOut
            | Self::MuteLight
            | Self::ScreenBrightness
            | Self::ScreenOff
            | Self::HomeScreen
            | Self::Surround
            | Self::LogoLight
            | Self::SideLight
            | Self::EarSidetone
            | Self::LightLevel
            | Self::Tap(_) => None,
        }
    }
}

/// The values an [`Extra`] takes on a model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Values {
    /// These, each with its name.
    Named(&'static [(u8, &'static str)]),
    /// 0 is off and 1 is on.
    Switch,
    /// Every level of a range.
    Level {
        /// The lowest.
        min: u8,
        /// The highest.
        max: u8,
    },
    /// 0 is all game and `max` all chat, in steps.
    Balance {
        /// All chat; half of it is even.
        max: u8,
        /// One step.
        step: u8,
    },
    /// Decibels: the value counts steps from `min`.
    Decibels {
        /// The lowest, value 0.
        min: i8,
        /// The highest.
        max: i8,
        /// How many steps one decibel has.
        per: u8,
        /// Every how many steps a value is offered. The headset can have one between them.
        every: u8,
    },
}

/// An [`Extra`] of a model, and the values it takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExtraOffer {
    /// Which one.
    pub what: Extra,
    /// Its values.
    pub values: Values,
}

impl ExtraOffer {
    /// Whether it takes a value.
    #[must_use]
    pub fn takes(&self, value: u8) -> bool {
        match self.values {
            Values::Named(all) => all.iter().any(|(v, _)| *v == value),
            Values::Switch => value <= 1,
            Values::Level { min, max } => (min..=max).contains(&value),
            Values::Balance { max, step } => value <= max && value.checked_rem(step) == Some(0),
            Values::Decibels {
                min,
                max,
                per,
                every,
            } => {
                let steps = i16::from(max.abs_diff(min)).checked_mul(i16::from(per));
                steps.is_some_and(|steps| i16::from(value) <= steps)
                    && value.checked_rem(every) == Some(0)
            }
        }
    }

    /// Every value it takes, in order.
    #[must_use]
    pub fn all(&self) -> Vec<u8> {
        (0..=u8::MAX).filter(|v| self.takes(*v)).collect()
    }

    /// A value in words, also one that it does not take but the headset has.
    #[must_use]
    pub fn words(&self, value: u8) -> String {
        match self.values {
            Values::Named(all) => all.iter().find(|(v, _)| *v == value).map_or_else(
                || {
                    let light = matches!(self.what, Extra::LogoLight | Extra::SideLight);
                    if light && value == super::guard::logitech::OTHER_COLOUR {
                        "Another colour".to_owned()
                    } else if light {
                        "Another effect".to_owned()
                    } else if self.what == Extra::Preset
                        && super::razer_pa::ESPORTS.contains(&value)
                    {
                        "Esports preset".to_owned()
                    } else if matches!(self.what, Extra::Tap(_)) {
                        if value == super::guard::nova::DIFFERENT {
                            "Another one over Bluetooth".to_owned()
                        } else {
                            "Another action".to_owned()
                        }
                    } else {
                        format!("Value {value}")
                    }
                },
                |(_, name)| (*name).to_owned(),
            ),
            Values::Switch if value == 0 => "Off".to_owned(),
            Values::Switch => "On".to_owned(),
            Values::Level { .. } if self.what == Extra::LightLevel => format!("{value}%"),
            Values::Level { max, .. } => format!("{value} of {max}"),
            Values::Balance { max, step } => {
                let even = max.checked_div(2).unwrap_or(0);
                let steps = value.abs_diff(even).checked_div(step).unwrap_or(0);
                match value.cmp(&even) {
                    std::cmp::Ordering::Equal => "Even".to_owned(),
                    std::cmp::Ordering::Less => format!("Game +{steps}"),
                    std::cmp::Ordering::Greater => format!("Chat +{steps}"),
                }
            }
            Values::Decibels { min, per, .. } => decibels(min, per, value),
        }
    }
}

/// `value` steps of a decibel from `min`, such as "+1.5 dB".
fn decibels(min: i8, per: u8, value: u8) -> String {
    let above = i32::from(value).saturating_mul(100);
    let above = above.checked_div(i32::from(per)).unwrap_or(0);
    let hundredths = above.saturating_add(i32::from(min).saturating_mul(100));
    let sign = match hundredths.signum() {
        1 => "+",
        -1 => "-",
        _ => "",
    };
    let digit = |unit: u32| {
        let of = hundredths.unsigned_abs().checked_div(unit).unwrap_or(0);
        of.checked_rem(10).unwrap_or(0)
    };
    let whole = hundredths.unsigned_abs().checked_div(100).unwrap_or(0);
    let rest = match (digit(10), digit(1)) {
        (0, 0) => String::new(),
        (tenths, 0) => format!(".{tenths}"),
        (tenths, more) => format!(".{tenths}{more}"),
    };
    format!("{sign}{whole}{rest} dB")
}

/// A setting that takes one of `values`.
pub(super) const fn offer_of(what: Extra, values: Values) -> ExtraOffer {
    ExtraOffer { what, values }
}
