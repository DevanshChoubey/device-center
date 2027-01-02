//! `dcx set <device> nothing …`: the Nothing and CMF settings on the command line, and how they
//! become dc-api settings. A value the model does not have is refused here, before anything is
//! asked of the device, with the values it does have.

use clap::{Subcommand, ValueEnum};
use dc_api::DeviceSnapshot;
use dc_api::Setting;
use dc_api::nothing::{
    EnhancedBass, NothingAction, NothingControl, NothingCurve, NothingEq, NothingGesture,
    NothingNoise, NothingPress, NothingSetting,
};

use crate::Failure;
use crate::args::OnOff;
use crate::render_nothing::{action, control, eq_word, noise_word, press};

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
    /// After how many minutes the headphones turn themselves off: 30, 60, 120, 180 or 240 (CMF Headphone Pro). Nobody that we
    /// know of has tried a change.
    PowerOffTimer {
        /// The minutes.
        after: u16,
    },
    /// Put back what the power-off timer said before Device Center first changed it.
    PowerOffTimerPutBack,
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
    /// The custom equalizer curve, each gain from -6 to 6 dB. It sounds while the custom preset
    /// is selected (`eq custom`).
    CustomEq {
        /// Bass, in dB.
        #[arg(allow_negative_numbers = true, value_parser = clap::value_parser!(i8).range(-6..=6))]
        bass: i8,
        /// Mid, in dB.
        #[arg(allow_negative_numbers = true, value_parser = clap::value_parser!(i8).range(-6..=6))]
        mid: i8,
        /// Treble, in dB.
        #[arg(allow_negative_numbers = true, value_parser = clap::value_parser!(i8).range(-6..=6))]
        treble: i8,
    },
    /// What a press does (the model's own list is shown when an action is not on it). Press and
    /// hold is one setting for both earbuds.
    Gesture {
        /// What is pressed.
        control: ControlArg,
        /// How.
        press: PressArg,
        /// What it does.
        action: ActionArg,
    },
}

/// What is pressed, on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
#[value(rename_all = "kebab-case")]
pub(crate) enum ControlArg {
    /// The left earbud.
    Left,
    /// The right earbud.
    Right,
    /// The dial on the case.
    CaseDial,
    /// The dial on the case during a call.
    CaseDialInCall,
    /// The wheel of a headphone.
    Wheel,
    /// The button of a headphone.
    Button,
}

impl ControlArg {
    fn control(self) -> NothingControl {
        match self {
            Self::Left => NothingControl::Left,
            Self::Right => NothingControl::Right,
            Self::CaseDial => NothingControl::CaseDial,
            Self::CaseDialInCall => NothingControl::CaseDialInCall,
            Self::Wheel => NothingControl::Wheel,
            Self::Button => NothingControl::Button,
        }
    }
}

/// How it is pressed, on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
#[value(rename_all = "kebab-case")]
pub(crate) enum PressArg {
    /// Once.
    Single,
    /// Twice.
    Double,
    /// Three times.
    Triple,
    /// Pressed and held.
    Hold,
    /// Pressed, then pressed and held.
    DoubleHold,
    /// Turned.
    Rotate,
}

impl PressArg {
    fn press(self) -> NothingPress {
        match self {
            Self::Single => NothingPress::Single,
            Self::Double => NothingPress::Double,
            Self::Triple => NothingPress::Triple,
            Self::Hold => NothingPress::Hold,
            Self::DoubleHold => NothingPress::DoubleHold,
            Self::Rotate => NothingPress::Rotate,
        }
    }
}

/// What a press does, on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
#[value(rename_all = "kebab-case")]
pub(crate) enum ActionArg {
    /// Nothing.
    None,
    /// Play or pause.
    PlayPause,
    /// Previous track.
    PreviousTrack,
    /// Next track.
    NextTrack,
    /// Noise cancelling, transparency, off.
    NoiseControlCycle,
    /// Noise cancelling or off.
    NoiseCancellingOff,
    /// Transparency or off.
    TransparencyOff,
    /// Noise cancelling or transparency.
    NoiseCancellingTransparency,
    /// The voice assistant.
    VoiceAssistant,
    /// Low latency mode.
    LowLatency,
    /// Volume up.
    VolumeUp,
    /// Volume down.
    VolumeDown,
    /// Volume, for the dial.
    Volume,
    /// Mute the microphone in a call.
    MuteMicrophone,
    /// Hang up or decline a call.
    HangUp,
    /// Spatial audio.
    SpatialAudio,
    /// The next equalizer preset.
    NextEqualizerPreset,
}

impl ActionArg {
    /// The action; the microphone has one number on the dial and another on a headphone.
    fn action(self, control: NothingControl) -> NothingAction {
        match self {
            Self::None => NothingAction::None,
            Self::PlayPause => NothingAction::PlayPause,
            Self::PreviousTrack => NothingAction::Previous,
            Self::NextTrack => NothingAction::Next,
            Self::NoiseControlCycle => NothingAction::NoiseCycle,
            Self::NoiseCancellingOff => NothingAction::NoiseAncOff,
            Self::TransparencyOff => NothingAction::NoiseTransparencyOff,
            Self::NoiseCancellingTransparency => NothingAction::NoiseAncTransparency,
            Self::VoiceAssistant => NothingAction::Assistant,
            Self::LowLatency => NothingAction::LowLatency,
            Self::VolumeUp => NothingAction::VolumeUp,
            Self::VolumeDown => NothingAction::VolumeDown,
            Self::Volume => NothingAction::Volume,
            Self::MuteMicrophone if control == NothingControl::Button => {
                NothingAction::MuteMicButton
            }
            Self::MuteMicrophone => NothingAction::MuteMic,
            Self::HangUp => NothingAction::HangUp,
            Self::SpatialAudio => NothingAction::Spatial,
            Self::NextEqualizerPreset => NothingAction::NextEqPreset,
        }
    }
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
                    level: None,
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
                        level: Some(level),
                    })
                }
            },
            Self::Latency { state } => NothingSetting::LowLatency(state.is_on()),
            Self::PowerOffTimer { after } => NothingSetting::PowerOffTime(*after),
            Self::PowerOffTimerPutBack => NothingSetting::PutBackPowerOffTime,
            Self::InEar { state } => NothingSetting::InEarDetection(state.is_on()),
            Self::PersonalizedAnc { state } => NothingSetting::PersonalizedAnc(state.is_on()),
            Self::Spatial { state } => NothingSetting::SpatialAudio(state.is_on()),
            Self::Multipoint { state } => NothingSetting::Multipoint(state.is_on()),
            Self::CustomEq { bass, mid, treble } => NothingSetting::CustomEq(NothingCurve {
                bass: *bass,
                mid: *mid,
                treble: *treble,
            }),
            Self::Gesture {
                control: c,
                press: p,
                action: a,
            } => {
                let gesture = NothingGesture {
                    control: c.control(),
                    press: p.press(),
                    action: a.action(c.control()),
                };
                check_gesture(s, gesture)?;
                NothingSetting::Gesture(gesture)
            }
        };
        Ok(Setting::Nothing(setting))
    }
}

/// Refuses a press the model does not have, or an action it does not take there, with what it has.
/// A model whose gestures cannot be changed has no list: the device API says why.
fn check_gesture(s: &DeviceSnapshot, g: NothingGesture) -> Result<(), Failure> {
    let Some(choices) = s
        .nothing
        .as_ref()
        .map(|n| &n.choices.gestures)
        .filter(|c| !c.is_empty())
    else {
        return Ok(());
    };
    let name = |c, p| format!("{} {}", control(c), press(p));
    let Some(choice) = choices
        .iter()
        .find(|c| c.control == g.control && c.press == g.press)
    else {
        let have: Vec<String> = choices.iter().map(|c| name(c.control, c.press)).collect();
        let have: Vec<&str> = have.iter().map(String::as_str).collect();
        return Err(not_on_model(s, "gesture", &name(g.control, g.press), &have));
    };
    if choice.actions.contains(&g.action) {
        return Ok(());
    }
    let have: Vec<String> = choice.actions.iter().map(|a| action(*a)).collect();
    let have: Vec<&str> = have.iter().map(String::as_str).collect();
    let what = format!("{} action", name(g.control, g.press));
    Err(not_on_model(s, &what, &action(g.action), &have))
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

    // The words `dcx status` and a refusal print are the words the command takes.
    #[test]
    fn gesture_words_are_the_printed_ones() {
        let word = |v: &dyn Fn() -> Option<clap::builder::PossibleValue>| {
            v().map(|p| p.get_name().to_owned()).unwrap()
        };
        for c in ControlArg::value_variants() {
            assert_eq!(word(&|| c.to_possible_value()), control(c.control()));
            for a in ActionArg::value_variants() {
                assert_eq!(
                    word(&|| a.to_possible_value()),
                    action(a.action(c.control()))
                );
            }
        }
        for p in PressArg::value_variants() {
            assert_eq!(word(&|| p.to_possible_value()), press(p.press()));
        }
    }
}
