//! `dcx set <device> edifier …`, and how it becomes a dc-api setting.

use clap::{Subcommand, ValueEnum};
use dc_api::Setting;
use dc_api::edifier::{EdifierSetting, EqPreset, Gesture, NoiseMode, SoundMode, TouchAction};

/// An Edifier setting to change. What a model does not have is refused.
#[derive(Debug, Subcommand)]
pub(crate) enum EdifierChange {
    /// The noise control mode.
    NoiseControl {
        /// The mode.
        mode: Mode,
    },
    /// The sound mode (game mode).
    SoundMode {
        /// The mode.
        mode: Sound,
    },
    /// The equalizer preset.
    Equalizer {
        /// The preset.
        preset: Preset,
    },
    /// What a tap or hold does. `dcx status` lists those of the earbuds; nobody that we know of has tried a change.
    Touch {
        /// Which tap or hold, such as left-double or right-hold.
        #[arg(value_parser = gesture)]
        gesture: Gesture,
        /// What it is to do, such as play-pause or next-track.
        #[arg(value_parser = action)]
        action: TouchAction,
    },
    /// Put back what a tap or hold did before Device Center first changed it.
    TouchPutBack {
        /// Which tap or hold, such as left-double.
        #[arg(value_parser = gesture)]
        gesture: Gesture,
    },
    /// After how many minutes the earbuds turn themselves off. `dcx status` lists the timer of the earbuds that have one;
    /// nobody that we know of has tried a change.
    PowerOffTimer {
        /// The minutes, or off.
        #[arg(value_parser = minutes)]
        after: u16,
    },
    /// Put back what the power-off timer said before Device Center first changed it.
    PowerOffTimerPutBack,
}

fn minutes(word: &str) -> Result<u16, String> {
    if word == "off" {
        return Ok(0);
    }
    word.parse()
        .map_err(|_| "a number of minutes, or off".to_owned())
}

fn gesture(word: &str) -> Result<Gesture, String> {
    Gesture::ALL
        .into_iter()
        .find(|g| g.name() == word)
        .ok_or_else(|| format!("one of {}", Gesture::ALL.map(Gesture::name).join(", ")))
}

fn action(word: &str) -> Result<TouchAction, String> {
    let writable = TouchAction::ALL.into_iter().filter(|a| a.writable());
    writable.clone().find(|a| a.name() == word).ok_or_else(|| {
        let all: Vec<_> = writable.map(TouchAction::name).collect();
        format!("one of {}", all.join(", "))
    })
}

/// A noise control mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum Mode {
    /// Noise cancelling, on a model with one strength.
    NoiseCancelling,
    /// Deep noise cancelling.
    Deep,
    /// Comfort noise cancelling.
    Comfort,
    /// Light noise cancelling.
    Light,
    /// Broadband noise cancelling.
    Broadband,
    /// Noise cancelling whose strength the earbuds choose.
    Adaptive,
    /// Wind noise reduction.
    Wind,
    /// Ambient sound.
    Ambient,
    /// No noise control.
    Off,
}

/// A sound mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum Sound {
    /// The normal mode; game mode is off.
    Music,
    /// Game mode.
    Game,
    /// Spatial sound.
    Spatial,
}

/// An equalizer preset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum Preset {
    /// The maker's own sound.
    Classic,
    /// Pop.
    Pop,
    /// Classical music.
    Classical,
    /// Rock.
    Rock,
}

impl EdifierChange {
    /// The setting to send.
    pub(crate) fn setting(&self) -> Setting {
        Setting::Edifier(match self {
            Self::NoiseControl { mode } => EdifierSetting::NoiseControl(match mode {
                Mode::NoiseCancelling => NoiseMode::NoiseCancelling,
                Mode::Deep => NoiseMode::Deep,
                Mode::Comfort => NoiseMode::Comfort,
                Mode::Light => NoiseMode::Light,
                Mode::Broadband => NoiseMode::Broadband,
                Mode::Adaptive => NoiseMode::Adaptive,
                Mode::Wind => NoiseMode::Wind,
                Mode::Ambient => NoiseMode::Ambient,
                Mode::Off => NoiseMode::Off,
            }),
            Self::SoundMode { mode } => EdifierSetting::SoundMode(match mode {
                Sound::Music => SoundMode::Music,
                Sound::Game => SoundMode::Game,
                Sound::Spatial => SoundMode::Spatial,
            }),
            Self::Touch { gesture, action } => EdifierSetting::Touch(*gesture, *action),
            Self::TouchPutBack { gesture } => EdifierSetting::PutBackTouch(*gesture),
            Self::PowerOffTimer { after } => EdifierSetting::PowerOffTimer(*after),
            Self::PowerOffTimerPutBack => EdifierSetting::PutBackPowerOffTimer,
            Self::Equalizer { preset } => EdifierSetting::Equalizer(match preset {
                Preset::Classic => EqPreset::Classic,
                Preset::Pop => EqPreset::Pop,
                Preset::Classical => EqPreset::Classical,
                Preset::Rock => EqPreset::Rock,
            }),
        })
    }
}
