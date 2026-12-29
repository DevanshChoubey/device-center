//! `dcx set` subcommands for Galaxy Buds, and how they become dc-api settings.

use clap::{Subcommand, ValueEnum};
use dc_api::{
    AmbientCustom, ConversationTimeout, CycleSet, DeviceSnapshot, GALAXY_CURVE_BANDS,
    GALAXY_CURVE_LIMIT, GalaxyCurve, GalaxyEq, GalaxySetting, GalaxySwitch, NoiseControl,
    NoiseCycle, Setting, TouchAction, galaxy_switch_key,
};

use crate::Failure;
use crate::args::OnOff;
use crate::oppo::FindArg;

/// A Galaxy Buds setting to change, on any Galaxy Buds model. A setting the model has no feature
/// for, or whose change the protocol does not carry yet (the equalizer, the touch lock of a model
/// with the advanced lock), is refused before anything is sent.
///
/// Ranges that depend on the model (the ambient and noise-cancelling levels, the ambient
/// customization values) are checked by the device API, which refuses a value the model does not
/// accept before anything is sent.
#[derive(Debug, Subcommand)]
pub(crate) enum GalaxyChange {
    /// Noise control: off, ambient sound, noise cancelling or adaptive, whichever the model has.
    /// The Galaxy Buds and Buds+ have ambient sound only and the Buds Live noise cancelling only;
    /// adaptive is taken on the Buds3 Pro, Buds4 and Buds4 Pro. A mode the model lacks, or one not
    /// confirmed for it, is refused and nothing is sent.
    NoiseControl {
        /// The mode.
        mode: NoiseControlArg,
    },
    /// Ambient sound level, 0 up to the model's maximum.
    AmbientLevel {
        /// The level.
        level: u8,
    },
    /// Noise-cancelling level, 0 up to the model's maximum.
    AncLevel {
        /// The level.
        level: u8,
    },
    /// The modes touch and hold cycles through, per earbud: a comma-separated list of off,
    /// ambient, anc and, on the Buds4 and Buds4 Pro, adaptive.
    NoiseCycle {
        /// The left earbud's modes, for example off,anc.
        #[arg(long, required = true, value_delimiter = ',')]
        left: Vec<CycleArg>,
        /// The right earbud's modes, for example ambient,anc.
        #[arg(long, required = true, value_delimiter = ',')]
        right: Vec<CycleArg>,
    },
    /// Voice detection (detect conversations) on or off.
    DetectConversations {
        /// On or off.
        state: OnOff,
    },
    /// How long voice detection waits before it ends: 5s, 10s or 15s.
    ConversationTimeout {
        /// The wait.
        timeout: TimeoutArg,
    },
    /// Equalizer preset (Buds2, Buds2 Pro, Buds3 Pro, Buds4 and Buds4 Pro).
    ///
    /// On every other Galaxy model it is turned off in this version while a safety fix is
    /// checked: the command is refused and nothing is sent.
    EqPreset {
        /// The preset.
        preset: GalaxyEqArg,
    },
    /// Stereo balance, 0 to 32.
    StereoBalance {
        /// The balance.
        #[arg(value_parser = clap::value_parser!(u8).range(0..=32))]
        balance: u8,
    },
    /// Lock or unlock the touchpad.
    TouchLock {
        /// On or off.
        state: OnOff,
    },
    /// What touch and hold does on each earbud. A side not given keeps the action the device
    /// last reported for it.
    #[command(group = clap::ArgGroup::new("side").required(true).multiple(true))]
    TouchHold {
        /// The left earbud's action.
        #[arg(long, group = "side")]
        left: Option<TouchArg>,
        /// The right earbud's action.
        #[arg(long, group = "side")]
        right: Option<TouchArg>,
    },
    /// Sidetone (hearing yourself on calls) on or off.
    Sidetone {
        /// On or off.
        state: OnOff,
    },
    /// Noise control with one earbud on or off.
    OneEarbudAnc {
        /// On or off.
        state: OnOff,
    },
    /// Double tap on the outside edge for volume, on or off.
    DoubleTapVolume {
        /// On or off.
        state: OnOff,
    },
    /// Custom ambient sound on or off. A value not given keeps the one the device last reported.
    AmbientCustom {
        /// On or off.
        state: OnOff,
        /// The left earbud's level.
        #[arg(long)]
        left: Option<u8>,
        /// The right earbud's level.
        #[arg(long)]
        right: Option<u8>,
        /// The tone.
        #[arg(long)]
        tone: Option<u8>,
    },
    /// A setting of the newer models, on or off, such as siren-detection or double-tap. `dcx status` lists the ones the earbuds
    /// have. Turning siren detection off asks first.
    GalaxySetting {
        /// The setting.
        #[arg(value_parser = switch)]
        setting: GalaxySwitch,
        /// On or off.
        state: OnOff,
    },
    /// The own equalizer curve of the Buds3 Pro, Buds4 and Buds4 Pro, and with it the preset "own-curve".
    ///
    /// Nine whole numbers from -10 to 10, lowest band first: 63, 125, 250, 500 Hz, 1, 2, 4, 8 and 16 kHz. They are the steps of
    /// Samsung's app, not decibels. The earbuds forget the curve when they turn off.
    GalaxyCurve {
        /// The nine gains, separated by commas.
        #[arg(value_name = "GAINS", allow_hyphen_values = true, value_parser = curve)]
        gains: GalaxyCurve,
    },
    /// Low latency (Samsung's Gaming mode) on or off.
    ///
    /// Sets the switch the earbuds keep. How much delay it removes is not known, and the sound may
    /// break up where many wireless devices are in use.
    LowLatency {
        /// On or off.
        state: OnOff,
    },
    /// Find my earbuds: both earbuds beep until you stop them. `start` asks first and stays open;
    /// press Enter or Ctrl-C to stop. It is refused while an earbud is in your ear, when that is
    /// not known, and on models with no proven safe start (Buds+, FE, Core, 3, 3 Pro, 3 FE, 4
    /// and 4 Pro). `stop` works on every model and does not ask.
    Find {
        /// Start or stop.
        action: FindArg,
    },
}

/// A noise control mode on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum NoiseControlArg {
    /// Noise control off.
    Off,
    /// Ambient sound.
    Ambient,
    /// Noise cancelling.
    Anc,
    /// Adaptive noise control.
    Adaptive,
}

impl NoiseControlArg {
    fn mode(self) -> NoiseControl {
        match self {
            Self::Off => NoiseControl::Off,
            Self::Ambient => NoiseControl::Ambient,
            Self::Anc => NoiseControl::NoiseReduction,
            Self::Adaptive => NoiseControl::Adaptive,
        }
    }
}

/// A mode in a noise cycle on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum CycleArg {
    /// Noise control off.
    Off,
    /// Ambient sound.
    Ambient,
    /// Noise cancelling.
    Anc,
    /// Adaptive noise control.
    Adaptive,
}

/// The set of modes a list names. A mode named twice is the same as once.
fn cycle(modes: &[CycleArg]) -> CycleSet {
    CycleSet {
        off: modes.contains(&CycleArg::Off),
        ambient: modes.contains(&CycleArg::Ambient),
        anc: modes.contains(&CycleArg::Anc),
        adaptive: modes.contains(&CycleArg::Adaptive),
    }
}

/// A conversation timeout on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum TimeoutArg {
    /// 5 seconds.
    #[value(name = "5s")]
    Seconds5,
    /// 10 seconds.
    #[value(name = "10s")]
    Seconds10,
    /// 15 seconds.
    #[value(name = "15s")]
    Seconds15,
}

impl TimeoutArg {
    fn timeout(self) -> ConversationTimeout {
        match self {
            Self::Seconds5 => ConversationTimeout::Seconds5,
            Self::Seconds10 => ConversationTimeout::Seconds10,
            Self::Seconds15 => ConversationTimeout::Seconds15,
        }
    }
}

/// A Galaxy equalizer preset on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
#[value(rename_all = "kebab-case")]
pub(crate) enum GalaxyEqArg {
    /// Flat.
    Off,
    /// Bass boost.
    BassBoost,
    /// Soft.
    Soft,
    /// Dynamic.
    Dynamic,
    /// Clear.
    Clear,
    /// Treble boost.
    TrebleBoost,
    /// Your own curve (Buds3 Pro, Buds4 and Buds4 Pro).
    OwnCurve,
}

impl GalaxyEqArg {
    fn preset(self) -> GalaxyEq {
        match self {
            Self::Off => GalaxyEq::Off,
            Self::BassBoost => GalaxyEq::BassBoost,
            Self::Soft => GalaxyEq::Soft,
            Self::Dynamic => GalaxyEq::Dynamic,
            Self::Clear => GalaxyEq::Clear,
            Self::TrebleBoost => GalaxyEq::TrebleBoost,
            Self::OwnCurve => GalaxyEq::Custom,
        }
    }
}

/// A touch-and-hold action on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum TouchArg {
    /// The voice assistant.
    VoiceAssistant,
    /// Cycle noise control.
    NoiseControl,
    /// Volume.
    Volume,
    /// Spotify.
    Spotify,
    /// The app-defined action of that earbud.
    Other,
}

/// Which earbud a touch action is for ("other" is a different action on each).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    Left,
    Right,
}

impl TouchArg {
    fn action(self, side: Side) -> TouchAction {
        match self {
            Self::VoiceAssistant => TouchAction::VoiceAssistant,
            Self::NoiseControl => TouchAction::NoiseControl,
            Self::Volume => TouchAction::Volume,
            Self::Spotify => TouchAction::SpotifySpotOn,
            Self::Other => match side {
                Side::Left => TouchAction::OtherLeft,
                Side::Right => TouchAction::OtherRight,
            },
        }
    }
}

/// The word of a switch on the command line.
fn switch_word(which: GalaxySwitch) -> String {
    galaxy_switch_key(which).replace('_', "-")
}

fn switch(text: &str) -> Result<GalaxySwitch, String> {
    GalaxySwitch::ALL
        .into_iter()
        .find(|which| switch_word(*which) == text)
        .ok_or_else(|| {
            let all: Vec<_> = GalaxySwitch::ALL.into_iter().map(switch_word).collect();
            format!("possible values: {}", all.join(", "))
        })
}

fn curve(text: &str) -> Result<GalaxyCurve, String> {
    let limit = GALAXY_CURVE_LIMIT;
    let gains: Vec<i8> = text
        .split(',')
        .map(|gain| gain.trim().parse())
        .collect::<Result<_, _>>()
        .map_err(|_| "give whole numbers, separated by commas".to_owned())?;
    if gains
        .iter()
        .any(|gain| gain.unsigned_abs() > limit.unsigned_abs())
    {
        return Err(format!("each gain is from -{limit} to {limit}"));
    }
    <[i8; GALAXY_CURVE_BANDS]>::try_from(gains)
        .map(GalaxyCurve)
        .map_err(|_| format!("give {GALAXY_CURVE_BANDS} gains"))
}

impl GalaxyChange {
    /// The setting to send. A part of the custom ambient sound not given is the value the device
    /// reported on this link, never a default; the touch-and-hold sides are kept by the device
    /// API, which has the same rule.
    pub(crate) fn setting(&self, s: &DeviceSnapshot) -> Result<Setting, Failure> {
        let galaxy = match self {
            Self::NoiseControl { mode } => GalaxySetting::NoiseControl(mode.mode()),
            Self::AmbientLevel { level } => GalaxySetting::AmbientLevel(*level),
            Self::AncLevel { level } => GalaxySetting::AncLevel(*level),
            Self::NoiseCycle { left, right } => GalaxySetting::NoiseCycle(NoiseCycle {
                left: cycle(left),
                right: cycle(right),
            }),
            Self::DetectConversations { state } => {
                GalaxySetting::DetectConversations(state.is_on())
            }
            Self::ConversationTimeout { timeout } => {
                GalaxySetting::ConversationTimeout(timeout.timeout())
            }
            Self::EqPreset { preset } => GalaxySetting::Eq(preset.preset()),
            Self::StereoBalance { balance } => GalaxySetting::StereoBalance(*balance),
            Self::TouchLock { state } => GalaxySetting::TouchLock(state.is_on()),
            Self::TouchHold { left, right } => GalaxySetting::TouchAndHold {
                left: left.map(|a| a.action(Side::Left)),
                right: right.map(|a| a.action(Side::Right)),
            },
            Self::Sidetone { state } => GalaxySetting::Sidetone(state.is_on()),
            Self::OneEarbudAnc { state } => GalaxySetting::OneEarbud(state.is_on()),
            Self::DoubleTapVolume { state } => GalaxySetting::OutsideDoubleTap(state.is_on()),
            Self::AmbientCustom {
                state,
                left,
                right,
                tone,
            } => GalaxySetting::AmbientCustom(ambient_custom(
                s,
                state.is_on(),
                *left,
                *right,
                *tone,
            )?),
            Self::LowLatency { state } => GalaxySetting::LowLatency(state.is_on()),
            Self::GalaxySetting { setting, state } => {
                GalaxySetting::Switch(*setting, state.is_on())
            }
            Self::GalaxyCurve { gains } => GalaxySetting::Curve(*gains),
            Self::Find { action } => GalaxySetting::Find(action.action()),
        };
        Ok(Setting::Galaxy(galaxy))
    }
}

fn ambient_custom(
    s: &DeviceSnapshot,
    enabled: bool,
    left: Option<u8>,
    right: Option<u8>,
    tone: Option<u8>,
) -> Result<AmbientCustom, Failure> {
    let reading = s.galaxy.as_ref().map(|g| &g.ambient_custom);
    let current = reading.and_then(crate::confirmed_now);
    match (
        left.or(current.map(|c| c.left)),
        right.or(current.map(|c| c.right)),
        tone.or(current.map(|c| c.tone)),
    ) {
        (Some(left), Some(right), Some(tone)) => Ok(AmbientCustom {
            enabled,
            left,
            right,
            tone,
        }),
        (None, _, _) | (_, None, _) | (_, _, None) => Err(Failure::new(
            1,
            format!(
                "The current custom ambient sound of {} is not known ({}), so the part you did \
                 not give cannot be kept. Give --left, --right and --tone, or try again once \
                 `dcx status` shows it.",
                crate::render::device(s),
                reading.map_or_else(
                    || "the device has no Galaxy Buds readings".to_owned(),
                    |r| crate::reason(r, s.silence)
                )
            ),
        )),
    }
}

#[cfg(test)]
mod tests {
    use clap::Parser as _;

    use super::*;
    use crate::args::{Change, Cli, Command};

    fn galaxy(args: &[&str]) -> GalaxyChange {
        let mut all = vec!["dcx", "set", "x"];
        all.extend_from_slice(args);
        let Command::Set {
            change: Change::Galaxy(change),
            ..
        } = Cli::try_parse_from(all).unwrap().command
        else {
            panic!("not a Galaxy change");
        };
        change
    }

    fn rejected(args: &[&str]) -> bool {
        let mut all = vec!["dcx", "set", "x"];
        all.extend_from_slice(args);
        Cli::try_parse_from(all).is_err()
    }

    fn snapshot() -> DeviceSnapshot {
        DeviceSnapshot::not_connected(
            dc_core::DeviceId::from_bytes([1; 16]),
            Some("Pocket Buds".to_owned()),
            Some("Galaxy Buds Pro"),
            Some(dc_core::DeviceClass::Earbuds),
        )
    }

    fn built(args: &[&str]) -> GalaxySetting {
        match galaxy(args).setting(&snapshot()) {
            Ok(Setting::Galaxy(setting)) => setting,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn the_settings_of_the_newer_models() {
        for which in GalaxySwitch::ALL {
            assert_eq!(
                built(&["galaxy-setting", &switch_word(which), "off"]),
                GalaxySetting::Switch(which, false)
            );
        }
        assert!(rejected(&["galaxy-setting", "neck-stretch", "on"]));
        assert_eq!(
            built(&["galaxy-curve", "-10,0,1,2,3,4,5,6,10"]),
            GalaxySetting::Curve(GalaxyCurve([-10, 0, 1, 2, 3, 4, 5, 6, 10]))
        );
        assert!(rejected(&["galaxy-curve", "0,0,0,0,0,0,0,0,11"]));
        assert!(rejected(&["galaxy-curve", "0,0,0"]));
        assert_eq!(
            built(&["eq-preset", "own-curve"]),
            GalaxySetting::Eq(GalaxyEq::Custom)
        );
    }

    #[test]
    fn the_names_do_not_collide_with_sony_and_parse() {
        assert_eq!(
            built(&["noise-control", "anc"]),
            GalaxySetting::NoiseControl(NoiseControl::NoiseReduction)
        );
        assert_eq!(
            built(&["noise-control", "ambient"]),
            GalaxySetting::NoiseControl(NoiseControl::Ambient)
        );
        assert_eq!(
            built(&["ambient-level", "3"]),
            GalaxySetting::AmbientLevel(3)
        );
        assert_eq!(built(&["anc-level", "1"]), GalaxySetting::AncLevel(1));
        assert_eq!(
            built(&["conversation-timeout", "15s"]),
            GalaxySetting::ConversationTimeout(ConversationTimeout::Seconds15)
        );
        assert_eq!(
            built(&["eq-preset", "treble-boost"]),
            GalaxySetting::Eq(GalaxyEq::TrebleBoost)
        );
        assert_eq!(
            built(&["double-tap-volume", "on"]),
            GalaxySetting::OutsideDoubleTap(true)
        );
        assert_eq!(
            built(&["low-latency", "on"]),
            GalaxySetting::LowLatency(true)
        );
        assert_eq!(
            built(&["one-earbud-anc", "off"]),
            GalaxySetting::OneEarbud(false)
        );
        // provenance: derived-upstream: BudsLink galaxyBudsConfig.js:127-132 (a7fce99), 3 is
        // adaptive; which models take it is the device API's answer, not the parser's.
        assert_eq!(
            built(&["noise-control", "adaptive"]),
            GalaxySetting::NoiseControl(NoiseControl::Adaptive)
        );
        assert!(rejected(&["conversation-timeout", "20s"]));
    }

    #[test]
    fn stereo_balance_is_0_to_32() {
        assert_eq!(
            built(&["stereo-balance", "32"]),
            GalaxySetting::StereoBalance(32)
        );
        assert!(rejected(&["stereo-balance", "33"]));
    }

    #[test]
    fn a_noise_cycle_names_both_sides() {
        assert_eq!(
            built(&["noise-cycle", "--left", "off,anc", "--right", "ambient,anc"]),
            GalaxySetting::NoiseCycle(NoiseCycle {
                left: CycleSet {
                    off: true,
                    ambient: false,
                    anc: true,
                    adaptive: false,
                },
                right: CycleSet {
                    off: false,
                    ambient: true,
                    anc: true,
                    adaptive: false,
                },
            })
        );
        assert_eq!(
            built(&[
                "noise-cycle",
                "--left",
                "adaptive,anc",
                "--right",
                "off,adaptive"
            ]),
            GalaxySetting::NoiseCycle(NoiseCycle {
                left: CycleSet {
                    off: false,
                    ambient: false,
                    anc: true,
                    adaptive: true
                },
                right: CycleSet {
                    off: true,
                    ambient: false,
                    anc: false,
                    adaptive: true
                },
            })
        );
        assert!(rejected(&["noise-cycle", "--left", "off,anc"]));
        assert!(rejected(&[
            "noise-cycle",
            "--left",
            "off",
            "--right",
            "wind"
        ]));
    }

    #[test]
    fn touch_hold_needs_a_side_and_other_is_per_earbud() {
        assert!(rejected(&["touch-hold"]));
        assert_eq!(
            built(&["touch-hold", "--left", "other", "--right", "other"]),
            GalaxySetting::TouchAndHold {
                left: Some(TouchAction::OtherLeft),
                right: Some(TouchAction::OtherRight),
            }
        );
        assert_eq!(
            built(&["touch-hold", "--right", "spotify"]),
            GalaxySetting::TouchAndHold {
                left: None,
                right: Some(TouchAction::SpotifySpotOn),
            }
        );
    }

    #[test]
    fn ambient_custom_never_fills_in_what_the_device_did_not_report() {
        // all three given: nothing to keep
        assert_eq!(
            built(&[
                "ambient-custom",
                "on",
                "--left",
                "1",
                "--right",
                "2",
                "--tone",
                "3"
            ]),
            GalaxySetting::AmbientCustom(AmbientCustom {
                enabled: true,
                left: 1,
                right: 2,
                tone: 3
            })
        );
        // one missing and no reading: refused with exit 1, not a default
        let err = galaxy(&["ambient-custom", "off", "--left", "1"])
            .setting(&snapshot())
            .unwrap_err();
        assert_eq!(err.code, 1);
        assert!(err.message.contains("is not known"), "{}", err.message);
    }
}
