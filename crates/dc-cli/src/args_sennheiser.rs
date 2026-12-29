//! `dcx set <device> sennheiser …`, and how it becomes a dc-api setting.

use clap::{Subcommand, ValueEnum};
use dc_api::Setting;
use dc_api::sennheiser::{
    AntiWind, Pick, PowerOff, Press, Prompts, SennheiserSetting, SoundMode, Switch, TapAction,
    TapSensitivity, pick_choices, pick_key,
};

use crate::Failure;
use crate::args::OnOff;

/// A Sennheiser setting to change. A model without it says so.
#[derive(Debug, Subcommand)]
pub(crate) enum SennheiserChange {
    /// Noise cancelling.
    NoiseCancelling {
        /// On or off.
        state: OnOff,
    },
    /// Adaptive noise cancelling.
    Adaptive {
        /// On or off.
        state: OnOff,
    },
    /// Anti-wind.
    AntiWind {
        /// Off, max or auto.
        mode: AntiWindArg,
    },
    /// How much outside sound comes through. On headphones 0 is full noise cancelling and 100 full
    /// transparency, and it changes only while adaptive is off. The Momentum Sport and the True Wireless
    /// models but the Momentum 4 take 1, 50 and 100.
    TransparencyLevel {
        /// The level, 0 to 100.
        #[arg(value_parser = clap::value_parser!(u8).range(0..=100))]
        level: u8,
    },
    /// Turn off after this long without use.
    AutoPowerOff {
        /// The time.
        time: PowerOffArg,
    },
    /// How loud your own voice is on calls. The highest level differs per model: 2 or 4.
    Sidetone {
        /// The level, 0 (off) to 4.
        #[arg(value_parser = clap::value_parser!(u8).range(0..=4))]
        level: u8,
    },
    /// The sound mode: the equalizer, or clearer voices without it.
    SoundMode {
        /// Equalizer or speech-clarity.
        mode: SoundModeArg,
    },
    /// One band of the equalizer: five bands, or eight on the Momentum 5. The others keep theirs.
    /// It is heard only while the sound mode is the equalizer.
    EqBand {
        /// The band, 1 (lowest) to 5 or 8.
        #[arg(value_parser = clap::value_parser!(u8).range(1..=8))]
        band: u8,
        /// The gain in tenths of a decibel, -60 to 60.
        #[arg(allow_negative_numbers = true, value_parser = clap::value_parser!(i8).range(-60..=60))]
        gain: i8,
    },
    /// Transparency: hear what is around you.
    Transparency {
        /// On or off.
        state: OnOff,
    },
    /// Pause playback while transparency is on.
    PauseInTransparency {
        /// On or off.
        state: OnOff,
    },
    /// On-head detection. Off, smart pause, auto answer and auto power off may stop working too.
    OnHeadDetection {
        /// On or off.
        state: OnOff,
    },
    /// Pause playback when the headphones are taken off.
    SmartPause {
        /// On or off.
        state: OnOff,
    },
    /// Answer calls when the headphones are put on.
    AutoAnswer {
        /// On or off.
        state: OnOff,
    },
    /// Comfort call.
    ComfortCall {
        /// On or off.
        state: OnOff,
    },
    /// Bass boost.
    BassBoost {
        /// On or off.
        state: OnOff,
    },
    /// The touch controls: whether the device takes taps.
    TouchControls {
        /// On or off.
        state: OnOff,
    },
    /// Spare the battery: it charges more slowly and not to the full.
    BatteryProtection {
        /// On or off.
        state: OnOff,
    },
    /// Low latency, for games and video.
    LowLatency {
        /// On or off.
        state: OnOff,
    },
    /// Immersive audio (Momentum 5).
    ImmersiveAudio {
        /// On or off.
        state: OnOff,
    },
    /// Keep immersive audio in its place when you turn your head (Momentum 5).
    HeadTracking {
        /// On or off.
        state: OnOff,
    },
    /// What the device says and plays by itself.
    VoicePrompts {
        /// Off, tones, or a voice and tones.
        prompts: PromptsArg,
    },
    /// How light a tap may be (Momentum Sport).
    TapSensitivity {
        /// High takes a light tap, low only a firm one.
        level: TapArg,
    },
    /// What a tap on an earbud does (the True Wireless models and the Momentum Sport). Not every tap can do everything: `dcx`
    /// says so before anything is sent.
    Tap {
        /// The earbud.
        side: SideArg,
        /// The tap.
        tap: KindArg,
        /// What it does.
        action: ActionArg,
    },
    /// Another setting, for the Momentum 3 and the PXC 550 and 550-II: `dcx status --json` names those the headphones have.
    Other {
        /// Its name there, with - for _, such as sound-preset or voice-language.
        #[arg(value_parser = pick)]
        setting: &'static str,
        /// Its value, as the app shows it, such as on, off or director.
        value: String,
    },
}

fn word(pick: Pick) -> String {
    pick_key(pick).replace('_', "-")
}

/// The name of a setting. The noise cancelling of the Momentum 3 and of the PXC 550s share one: the device decides ([`place`]).
fn pick(text: &str) -> Result<&'static str, String> {
    Pick::ALL
        .into_iter()
        .find(|p| word(*p) == text)
        .map(pick_key)
        .ok_or_else(|| {
            let mut all: Vec<_> = Pick::ALL.into_iter().map(word).collect();
            all.sort();
            all.dedup();
            format!("possible values: {}", all.join(", "))
        })
}

/// The setting `key` of headphones that have `these`. On others the first of that name is asked for, which dc-api refuses with its reason.
fn place(key: &str, value: &str, these: &[Pick]) -> Result<SennheiserSetting, Failure> {
    let named = |p: &&Pick| pick_key(**p) == key;
    let Some(pick) = these
        .iter()
        .find(named)
        .or_else(|| Pick::ALL.iter().find(named))
        .copied()
    else {
        return Err(Failure::new(2, "Unknown setting."));
    };
    let choices = pick_choices(pick);
    let found = (0_u8..)
        .zip(choices)
        .find(|(_, word)| word.eq_ignore_ascii_case(value));
    found
        .map(|(place, _)| SennheiserSetting::Pick(pick, place))
        .ok_or_else(|| {
            let words: Vec<_> = choices.iter().map(|w| w.to_lowercase()).collect();
            Failure::new(2, format!("{} can be: {}.", word(pick), words.join(", ")))
        })
}

/// An earbud on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum SideArg {
    /// The left one.
    Left,
    /// The right one.
    Right,
}

/// A tap on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum KindArg {
    /// One tap.
    Single,
    /// Two taps.
    Double,
    /// Three taps.
    Triple,
    /// Touch and hold.
    Hold,
}

/// What a tap does, on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum ActionArg {
    /// Nothing.
    None,
    /// Play or pause.
    PlayPause,
    /// The next track.
    NextTrack,
    /// The previous track.
    PreviousTrack,
    /// Louder.
    VolumeUp,
    /// Quieter.
    VolumeDown,
    /// Transparency on or off.
    Transparency,
    /// The voice assistant.
    VoiceAssistant,
    /// Noise cancelling on or off.
    NoiseCancelling,
    /// From noise cancelling to transparency and back.
    NoiseMode,
    /// Lock or unlock the touch controls.
    Lock,
}

const fn press(side: SideArg, tap: KindArg) -> Press {
    match (side, tap) {
        (SideArg::Left, KindArg::Single) => Press::LeftSingle,
        (SideArg::Left, KindArg::Double) => Press::LeftDouble,
        (SideArg::Left, KindArg::Triple) => Press::LeftTriple,
        (SideArg::Left, KindArg::Hold) => Press::LeftHold,
        (SideArg::Right, KindArg::Single) => Press::RightSingle,
        (SideArg::Right, KindArg::Double) => Press::RightDouble,
        (SideArg::Right, KindArg::Triple) => Press::RightTriple,
        (SideArg::Right, KindArg::Hold) => Press::RightHold,
    }
}

const fn action(action: ActionArg) -> TapAction {
    match action {
        ActionArg::None => TapAction::None,
        ActionArg::PlayPause => TapAction::PlayPause,
        ActionArg::NextTrack => TapAction::Next,
        ActionArg::PreviousTrack => TapAction::Previous,
        ActionArg::VolumeUp => TapAction::VolumeUp,
        ActionArg::VolumeDown => TapAction::VolumeDown,
        ActionArg::Transparency => TapAction::Transparency,
        ActionArg::VoiceAssistant => TapAction::Assistant,
        ActionArg::NoiseCancelling => TapAction::NoiseCancelling,
        ActionArg::NoiseMode => TapAction::NoiseMode,
        ActionArg::Lock => TapAction::Lock,
    }
}

/// What the device says, on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum PromptsArg {
    /// Nothing.
    Off,
    /// Tones only.
    Tones,
    /// A voice and tones.
    Voice,
}

/// A tap sensitivity on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum TapArg {
    /// A light tap is enough.
    High,
    /// In between.
    Medium,
    /// Only a firm tap.
    Low,
}

/// An anti-wind setting on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum AntiWindArg {
    /// Off.
    Off,
    /// Always at its strongest.
    Max,
    /// Automatic.
    Auto,
}

/// A sound mode on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum SoundModeArg {
    /// The equalizer.
    Equalizer,
    /// Clearer voices.
    SpeechClarity,
}

/// An auto-power-off time on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum PowerOffArg {
    /// Never.
    Never,
    /// After 15 minutes.
    #[value(name = "15m")]
    Min15,
    /// After 30 minutes.
    #[value(name = "30m")]
    Min30,
    /// After 1 hour.
    #[value(name = "1h")]
    Hour1,
}

impl SennheiserChange {
    /// The setting to send to headphones or earbuds with `these` other settings.
    pub(crate) fn setting(&self, these: &[Pick]) -> Result<Setting, Failure> {
        Ok(Setting::Sennheiser(match self {
            Self::Other { setting, value } => place(setting, value, these)?,
            Self::NoiseCancelling { state } => SennheiserSetting::NoiseCancelling(state.is_on()),
            Self::Adaptive { state } => SennheiserSetting::Adaptive(state.is_on()),
            Self::AntiWind { mode } => SennheiserSetting::AntiWind(match mode {
                AntiWindArg::Off => AntiWind::Off,
                AntiWindArg::Max => AntiWind::Max,
                AntiWindArg::Auto => AntiWind::Auto,
            }),
            Self::TransparencyLevel { level } => SennheiserSetting::TransparencyLevel(*level),
            Self::AutoPowerOff { time } => SennheiserSetting::AutoPowerOff(match time {
                PowerOffArg::Never => PowerOff::Never,
                PowerOffArg::Min15 => PowerOff::Minutes15,
                PowerOffArg::Min30 => PowerOff::Minutes30,
                PowerOffArg::Hour1 => PowerOff::Minutes60,
            }),
            Self::Sidetone { level } => SennheiserSetting::Sidetone(*level),
            Self::SoundMode { mode } => SennheiserSetting::SoundMode(match mode {
                SoundModeArg::Equalizer => SoundMode::Equalizer,
                SoundModeArg::SpeechClarity => SoundMode::SpeechClarity,
            }),
            Self::EqBand { band, gain } => SennheiserSetting::EqualizerBand {
                band: band.saturating_sub(1),
                gain: *gain,
            },
            Self::Transparency { state } => {
                SennheiserSetting::Switch(Switch::Transparency, state.is_on())
            }
            Self::PauseInTransparency { state } => {
                SennheiserSetting::Switch(Switch::PauseInTransparency, state.is_on())
            }
            Self::OnHeadDetection { state } => {
                SennheiserSetting::Switch(Switch::OnHead, state.is_on())
            }
            Self::SmartPause { state } => {
                SennheiserSetting::Switch(Switch::SmartPause, state.is_on())
            }
            Self::AutoAnswer { state } => {
                SennheiserSetting::Switch(Switch::AutoAnswer, state.is_on())
            }
            Self::ComfortCall { state } => {
                SennheiserSetting::Switch(Switch::ComfortCall, state.is_on())
            }
            Self::BassBoost { state } => {
                SennheiserSetting::Switch(Switch::BassBoost, state.is_on())
            }
            Self::TouchControls { state } => {
                SennheiserSetting::Switch(Switch::Touch, state.is_on())
            }
            Self::BatteryProtection { state } => {
                SennheiserSetting::Switch(Switch::BatteryProtection, state.is_on())
            }
            Self::LowLatency { state } => {
                SennheiserSetting::Switch(Switch::LowLatency, state.is_on())
            }
            Self::ImmersiveAudio { state } => {
                SennheiserSetting::Switch(Switch::Immersive, state.is_on())
            }
            Self::HeadTracking { state } => {
                SennheiserSetting::Switch(Switch::HeadTracking, state.is_on())
            }
            Self::VoicePrompts { prompts } => SennheiserSetting::Prompts(match prompts {
                PromptsArg::Off => Prompts::Off,
                PromptsArg::Tones => Prompts::Tones,
                PromptsArg::Voice => Prompts::Voice,
            }),
            Self::TapSensitivity { level } => SennheiserSetting::TapSensitivity(match level {
                TapArg::High => TapSensitivity::High,
                TapArg::Medium => TapSensitivity::Medium,
                TapArg::Low => TapSensitivity::Low,
            }),
            Self::Tap {
                side,
                tap,
                action: does,
            } => SennheiserSetting::Tap(press(*side, *tap), action(*does)),
        }))
    }
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use super::*;

    #[derive(Parser)]
    struct Line {
        #[command(subcommand)]
        change: SennheiserChange,
    }

    // our rule: what the app changes, `dcx` changes too
    #[test]
    fn every_other_setting_takes_the_words_the_app_shows() {
        for pick in Pick::ALL {
            for (at, shown) in (0_u8..).zip(pick_choices(pick)) {
                let line = ["sennheiser", "other", &word(pick), &shown.to_lowercase()];
                let change = Line::try_parse_from(line).unwrap().change;
                let want = Setting::Sennheiser(SennheiserSetting::Pick(pick, at));
                assert_eq!(change.setting(&[pick]).ok(), Some(want), "{line:?}");
            }
            assert!(place(pick_key(pick), "something", &[]).is_err());
        }
        assert!(Line::try_parse_from(["sennheiser", "other", "equalizer", "on"]).is_err());
    }
}
