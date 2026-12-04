//! `dcx set <device> nothing …`: the Nothing and CMF settings on the command line, and how they
//! become dc-api settings. A value the model does not have is refused here, before anything is
//! asked of the device, with the values it does have.

use clap::{Subcommand, ValueEnum};
use dc_api::DeviceSnapshot;
use dc_api::Setting;
use dc_api::nothing::{EnhancedBass, NothingEq, NothingNoise, NothingSetting};

use crate::Failure;
use crate::args::OnOff;
use crate::render_nothing::{eq_word, noise_word};

/// A Nothing or CMF setting to change.
#[derive(Debug, Subcommand)]
pub(crate) enum NothingChange {
    /// Noise control: off, transparency, anc, anc-low, anc-mid, anc-high or adaptive (the
    /// model's own list is shown when one is not on it).
    Noise {
        /// The mode.
        mode: NoiseArg,
    },
    /// Equalizer preset (the model's own list is shown when one is not on it).
    Eq {
        /// The preset.
        preset: EqArg,
    },
    /// Enhanced bass: off, or a level from 1 up to the model's highest (at most 5).
    Bass {
        /// off, or the level.
        #[arg(value_parser = parse_bass)]
        value: BassArg,
    },
    /// Low latency mode on or off.
    Latency {
        /// On or off.
        state: OnOff,
    },
    /// In-ear detection on or off.
    InEar {
        /// On or off.
        state: OnOff,
    },
    /// Personalised noise cancelling on or off.
    PersonalizedAnc {
        /// On or off.
        state: OnOff,
    },
    /// Spatial audio on or off.
    Spatial {
        /// On or off.
        state: OnOff,
    },
    /// Multipoint (two devices at once) on or off. Refused on models that restart when it
    /// changes.
    Multipoint {
        /// On or off.
        state: OnOff,
    },
}

/// A noise control mode on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
#[value(rename_all = "kebab-case")]
pub(crate) enum NoiseArg {
    /// Noise control off.
    Off,
    /// Transparency.
    Transparency,
    /// Noise cancelling (models without levels).
    Anc,
    /// Noise cancelling, low.
    AncLow,
    /// Noise cancelling, mid.
    AncMid,
    /// Noise cancelling, high.
    AncHigh,
    /// Adaptive noise cancelling.
    Adaptive,
}

impl NoiseArg {
    fn mode(self) -> NothingNoise {
        match self {
            Self::Off => NothingNoise::Off,
            Self::Transparency => NothingNoise::Transparency,
            Self::Anc => NothingNoise::NoiseCancelling,
            Self::AncLow => NothingNoise::AncLow,
            Self::AncMid => NothingNoise::AncMid,
            Self::AncHigh => NothingNoise::AncHigh,
            Self::Adaptive => NothingNoise::AncAdaptive,
        }
    }
}

/// An equalizer preset on the command line. `Advanced` is not one: the device sets it itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
#[value(rename_all = "kebab-case")]
pub(crate) enum EqArg {
    /// Balanced.
    Balanced,
    /// Voice.
    Voice,
    /// More treble.
    MoreTreble,
    /// More bass.
    MoreBass,
    /// Custom.
    Custom,
    /// Dirac.
    Dirac,
    /// Pop.
    Pop,
    /// Rock.
    Rock,
    /// Electronic.
    Electronic,
    /// Enhance vocals.
    EnhanceVocals,
    /// Classical.
    Classical,
}

impl EqArg {
    fn preset(self) -> NothingEq {
        match self {
            Self::Balanced => NothingEq::Balanced,
            Self::Voice => NothingEq::Voice,
            Self::MoreTreble => NothingEq::MoreTreble,
            Self::MoreBass => NothingEq::MoreBass,
            Self::Custom => NothingEq::Custom,
            Self::Dirac => NothingEq::Dirac,
            Self::Pop => NothingEq::Pop,
            Self::Rock => NothingEq::Rock,
            Self::Electronic => NothingEq::Electronic,
            Self::EnhanceVocals => NothingEq::EnhanceVocals,
            Self::Classical => NothingEq::Classical,
        }
    }
}

/// The enhanced bass value on the command line: `off`, or a level from 1 to 5.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BassArg {
    /// Turn it off (the device keeps its level).
    Off,
    /// Turn it on at this level.
    Level(u8),
}

fn parse_bass(text: &str) -> Result<BassArg, String> {
    if text == "off" {
        return Ok(BassArg::Off);
    }
    match text.parse::<u8>() {
        Ok(level @ 1..=5) => Ok(BassArg::Level(level)),
        Ok(_) | Err(_) => Err("expected off or a level from 1 to 5".to_owned()),
    }
}

impl NothingChange {
    /// The setting to send, after checking the value against what the model offers (read on this
    /// link). A device whose model is not known has no list to check against: the device API
    /// refuses there.
    pub(crate) fn setting(&self, s: &DeviceSnapshot) -> Result<Setting, Failure> {
        let choices = s.nothing.as_ref().map(|n| &n.choices);
        let setting = match self {
            Self::Noise { mode } => {
                let mode = mode.mode();
                if let Some(c) = choices
                    && !c.noise.is_empty()
                    && !c.noise.contains(&mode)
                {
                    let have: Vec<&str> = c.noise.iter().map(|m| noise_word(*m)).collect();
                    return Err(not_on_model(s, "noise control", noise_word(mode), &have));
                }
                NothingSetting::NoiseControl(mode)
            }
            Self::Eq { preset } => {
                let preset = preset.preset();
                if let Some(c) = choices
                    && !c.eq.is_empty()
                    && !c.eq.contains(&preset)
                    // Turned off, not missing: the device API refuses it and says why.
                    && !c.eq_off.contains(&preset)
                {
                    let have: Vec<&str> = c.eq.iter().map(|p| eq_word(*p)).collect();
                    return Err(not_on_model(s, "equalizer preset", eq_word(preset), &have));
                }
                NothingSetting::EqPreset(preset)
            }
            Self::Bass { value } => match *value {
                BassArg::Off => NothingSetting::EnhancedBass(EnhancedBass {
                    enabled: false,
                    level: 0,
                }),
                BassArg::Level(level) => {
                    if let Some(max) = choices.and_then(|c| c.bass_max)
                        && level > max
                    {
                        return Err(Failure::new(
                            1,
                            format!(
                                "{} takes an enhanced bass level from 1 to {max}, not {level}.",
                                crate::render::device(s)
                            ),
                        ));
                    }
                    NothingSetting::EnhancedBass(EnhancedBass {
                        enabled: true,
                        level,
                    })
                }
            },
            Self::Latency { state } => NothingSetting::LowLatency(state.is_on()),
            Self::InEar { state } => NothingSetting::InEarDetection(state.is_on()),
            Self::PersonalizedAnc { state } => NothingSetting::PersonalizedAnc(state.is_on()),
            Self::Spatial { state } => NothingSetting::SpatialAudio(state.is_on()),
            Self::Multipoint { state } => NothingSetting::Multipoint(state.is_on()),
        };
        Ok(Setting::Nothing(setting))
    }
}

/// "Noise control adaptive is not on X. It has: off, transparency, anc."
fn not_on_model(s: &DeviceSnapshot, what: &str, asked: &str, have: &[&str]) -> Failure {
    Failure::new(
        1,
        format!(
            "{} has no {what} \"{asked}\". It has: {}.",
            crate::render::device(s),
            have.join(", ")
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bass_takes_off_or_one_to_five() {
        assert_eq!(parse_bass("off"), Ok(BassArg::Off));
        assert_eq!(parse_bass("3"), Ok(BassArg::Level(3)));
        for bad in ["0", "6", "-1", "on", "", "Off"] {
            assert!(parse_bass(bad).is_err(), "{bad}");
        }
    }
}
