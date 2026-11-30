//! `dc set <device> xiaomi …`: the Xiaomi and Redmi earbud settings, and how they become dc-api
//! settings. They are nested under `xiaomi` so that no brand's setting names share the flat
//! `dc set` namespace.

use clap::{ArgGroup, Subcommand, ValueEnum};
use dc_api::Setting;
use dc_api::xiaomi::{
    GestureAction, GestureKind, ModeStrength, NcLevel, NoiseMode, Side, Spatial, SpatialScene,
    TransparencyLevel, XiaomiEq, XiaomiNoiseCycle, XiaomiSetting,
};

use crate::args::OnOff;

/// A Xiaomi or Redmi earbud setting to change.
///
/// Which of them a model has is checked by the device API, which refuses a setting the model
/// lacks (or a value it does not accept) before anything is sent.
#[derive(Debug, Subcommand)]
pub(crate) enum XiaomiChange {
    /// Noise control: off, noise cancelling or transparency. Without `--strength` the strength
    /// the device last confirmed for that mode is kept.
    NoiseControl {
        /// The mode.
        mode: ModeArg,
        /// The strength: low, mid, high or adaptive (noise cancelling); regular, voice or
        /// ambient (transparency); or a level from 0 to 20 (noise cancelling).
        #[arg(long, value_parser = parse_strength)]
        strength: Option<ModeStrength>,
    },
    /// Adaptive noise cancelling on or off.
    AdaptiveNc {
        /// On or off.
        state: OnOff,
    },
    /// Answer calls automatically, on or off.
    AutoAnswer {
        /// On or off.
        state: OnOff,
    },
    /// Connect to two devices at once, on or off.
    DualConnection {
        /// On or off.
        state: OnOff,
    },
    /// Adaptive sound on or off.
    AdaptiveSound {
        /// On or off.
        state: OnOff,
    },
    /// Low latency (game) mode on or off.
    LowLatency {
        /// On or off.
        state: OnOff,
    },
    /// Select an equalizer preset.
    EqPreset {
        /// The preset.
        preset: EqArg,
    },
    /// Set the ten custom equalizer bands, each -6 to 6, for example 0,1,2,0,0,0,0,-1,-2,0.
    CustomEq {
        /// Ten gains, comma separated.
        #[arg(
            num_args = 1..=10,
            required = true,
            value_delimiter = ',',
            allow_hyphen_values = true,
            value_parser = clap::value_parser!(i8).range(-6..=6)
        )]
        gains: Vec<i8>,
    },
    /// What a gesture does on one earbud.
    #[command(group = ArgGroup::new("side").required(true))]
    Gesture {
        /// The gesture.
        kind: GestureArg,
        /// Set the left earbud.
        #[arg(long, group = "side", value_name = "ACTION")]
        left: Option<ActionArg>,
        /// Set the right earbud.
        #[arg(long, group = "side", value_name = "ACTION")]
        right: Option<ActionArg>,
    },
    /// The modes touch and hold cycles through on one earbud: a comma-separated list of off,
    /// transparency and nc.
    #[command(group = ArgGroup::new("side").required(true))]
    NoiseCycle {
        /// The left earbud's modes, for example off,nc.
        #[arg(long, group = "side", value_delimiter = ',', value_name = "MODES")]
        left: Option<Vec<CycleArg>>,
        /// The right earbud's modes, for example transparency,nc.
        #[arg(long, group = "side", value_delimiter = ',', value_name = "MODES")]
        right: Option<Vec<CycleArg>>,
    },
    /// Immersive sound: off, on or head-tracking.
    Immersive {
        /// The state.
        state: ImmersiveArg,
    },
    /// The immersive sound scene.
    SpatialScene {
        /// The scene.
        scene: SceneArg,
    },
}

/// A noise control mode on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum ModeArg {
    /// Noise control off.
    Off,
    /// Noise cancelling.
    Nc,
    /// Transparency.
    Transparency,
}

impl ModeArg {
    fn mode(self) -> NoiseMode {
        match self {
            Self::Off => NoiseMode::Off,
            Self::Nc => NoiseMode::NoiseCancelling,
            Self::Transparency => NoiseMode::Transparency,
        }
    }
}

/// A noise control strength: a name or a level from 0 to 20.
fn parse_strength(text: &str) -> Result<ModeStrength, String> {
    match text {
        "low" => Ok(ModeStrength::Nc(NcLevel::Low)),
        "mid" => Ok(ModeStrength::Nc(NcLevel::Mid)),
        "high" => Ok(ModeStrength::Nc(NcLevel::High)),
        "adaptive" => Ok(ModeStrength::Nc(NcLevel::Adaptive)),
        "regular" => Ok(ModeStrength::Transparency(TransparencyLevel::Regular)),
        "voice" => Ok(ModeStrength::Transparency(TransparencyLevel::Voice)),
        "ambient" => Ok(ModeStrength::Transparency(TransparencyLevel::Ambient)),
        other => match other.parse::<u8>() {
            Ok(level) if level <= 20 => Ok(ModeStrength::NcLevel(level)),
            Ok(_) | Err(_) => Err(
                "not a strength: use low, mid, high, adaptive, regular, voice, ambient or a \
                 level from 0 to 20"
                    .to_owned(),
            ),
        },
    }
}

/// A Xiaomi equalizer preset on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
#[value(rename_all = "kebab-case")]
pub(crate) enum EqArg {
    /// Standard.
    Standard,
    /// Voice.
    Voice,
    /// Bass.
    Bass,
    /// Treble.
    Treble,
    /// Boost volume.
    BoostVolume,
    /// The custom ten-band curve.
    Custom,
    /// Classic.
    Classic,
    /// Legendary.
    Legendary,
    /// Soothing boost.
    SoothingBoost,
    /// Harman.
    Harman,
    /// Harman master.
    HarmanMaster,
    /// Standard 2.
    #[value(name = "standard2")]
    Standard2,
    /// Outdoor.
    Outdoor,
    /// Underwater.
    Underwater,
    /// Balanced.
    Balanced,
}

impl EqArg {
    fn preset(self) -> XiaomiEq {
        match self {
            Self::Standard => XiaomiEq::Standard,
            Self::Voice => XiaomiEq::Voice,
            Self::Bass => XiaomiEq::Bass,
            Self::Treble => XiaomiEq::Treble,
            Self::BoostVolume => XiaomiEq::BoostVolume,
            Self::Custom => XiaomiEq::Custom,
            Self::Classic => XiaomiEq::Classic,
            Self::Legendary => XiaomiEq::Legendary,
            Self::SoothingBoost => XiaomiEq::SoothingBoost,
            Self::Harman => XiaomiEq::Harman,
            Self::HarmanMaster => XiaomiEq::HarmanMaster,
            Self::Standard2 => XiaomiEq::Standard2,
            Self::Outdoor => XiaomiEq::Outdoor,
            Self::Underwater => XiaomiEq::Underwater,
            Self::Balanced => XiaomiEq::Balanced,
        }
    }
}

/// A gesture on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum GestureArg {
    /// A single tap.
    Single,
    /// A double tap.
    Double,
    /// A triple tap.
    Triple,
    /// Touch and hold.
    Hold,
    /// A swipe.
    Swipe,
}

impl GestureArg {
    fn kind(self) -> GestureKind {
        match self {
            Self::Single => GestureKind::Single,
            Self::Double => GestureKind::Double,
            Self::Triple => GestureKind::Triple,
            Self::Hold => GestureKind::Hold,
            Self::Swipe => GestureKind::Swipe,
        }
    }
}

/// What a gesture does, on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
#[value(rename_all = "kebab-case")]
pub(crate) enum ActionArg {
    /// Nothing.
    NoAction,
    /// Play or pause.
    PlayPause,
    /// Previous track.
    SkipBack,
    /// Next track.
    SkipForward,
    /// Volume up.
    VolumeUp,
    /// Volume down.
    VolumeDown,
    /// Game mode.
    GameMode,
    /// Take a photo.
    TakePhoto,
    /// The voice assistant.
    VoiceAssistant,
    /// Cycle noise control.
    NoiseControl,
    /// Change the volume (swipe).
    ChangeVolume,
}

impl ActionArg {
    fn action(self) -> GestureAction {
        match self {
            Self::NoAction => GestureAction::NoAction,
            Self::PlayPause => GestureAction::PlayPause,
            Self::SkipBack => GestureAction::SkipBack,
            Self::SkipForward => GestureAction::SkipForward,
            Self::VolumeUp => GestureAction::VolumeUp,
            Self::VolumeDown => GestureAction::VolumeDown,
            Self::GameMode => GestureAction::GameMode,
            Self::TakePhoto => GestureAction::TakePhoto,
            Self::VoiceAssistant => GestureAction::VoiceAssistant,
            Self::NoiseControl => GestureAction::NoiseControl,
            Self::ChangeVolume => GestureAction::ChangeVolume,
        }
    }
}

/// A mode in a noise cycle on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum CycleArg {
    /// Noise control off.
    Off,
    /// Transparency.
    Transparency,
    /// Noise cancelling.
    Nc,
}

/// The set of modes a list names. A mode named twice is the same as once.
fn cycle(modes: &[CycleArg]) -> XiaomiNoiseCycle {
    XiaomiNoiseCycle {
        off: modes.contains(&CycleArg::Off),
        transparency: modes.contains(&CycleArg::Transparency),
        noise_cancelling: modes.contains(&CycleArg::Nc),
    }
}

/// Immersive sound on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
#[value(rename_all = "kebab-case")]
pub(crate) enum ImmersiveArg {
    /// Off.
    Off,
    /// On.
    On,
    /// On, following head movement.
    HeadTracking,
}

impl ImmersiveArg {
    fn spatial(self) -> Spatial {
        match self {
            Self::Off => Spatial::Off,
            Self::On => Spatial::On,
            Self::HeadTracking => Spatial::OnWithHeadTracking,
        }
    }
}

/// An immersive sound scene on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum SceneArg {
    /// Standard.
    Standard,
    /// Music.
    Music,
    /// Video.
    Video,
    /// Game.
    Game,
    /// Audiobooks.
    Audiobooks,
}

impl SceneArg {
    fn scene(self) -> SpatialScene {
        match self {
            Self::Standard => SpatialScene::Standard,
            Self::Music => SpatialScene::Music,
            Self::Video => SpatialScene::Video,
            Self::Game => SpatialScene::Game,
            Self::Audiobooks => SpatialScene::Audiobooks,
        }
    }
}

/// The side a `--left` / `--right` pair names (clap guarantees exactly one is given).
fn one_side<T>(left: Option<T>, right: Option<T>) -> Option<(Side, T)> {
    match (left, right) {
        (Some(v), None) => Some((Side::Left, v)),
        (None, Some(v)) => Some((Side::Right, v)),
        (Some(_), Some(_)) | (None, None) => None,
    }
}

impl XiaomiChange {
    /// The setting to send, or why the arguments name none.
    pub(crate) fn setting(&self) -> Result<Setting, String> {
        let xiaomi = match self {
            Self::NoiseControl { mode, strength } => XiaomiSetting::NoiseControl {
                mode: mode.mode(),
                strength: *strength,
            },
            Self::AdaptiveNc { state } => XiaomiSetting::AdaptiveNc(state.is_on()),
            Self::AutoAnswer { state } => XiaomiSetting::AutoAnswer(state.is_on()),
            Self::DualConnection { state } => XiaomiSetting::DualConnection(state.is_on()),
            Self::AdaptiveSound { state } => XiaomiSetting::AdaptiveSound(state.is_on()),
            Self::LowLatency { state } => XiaomiSetting::LowLatency(state.is_on()),
            Self::EqPreset { preset } => XiaomiSetting::EqPreset(preset.preset()),
            Self::CustomEq { gains } => <[i8; 10]>::try_from(gains.as_slice())
                .map(XiaomiSetting::CustomEq)
                .map_err(|_| "custom-eq takes exactly ten values".to_owned())?,
            Self::Gesture { kind, left, right } => {
                let (side, action) = one_side(*left, *right)
                    .ok_or_else(|| "give exactly one of --left and --right".to_owned())?;
                XiaomiSetting::Gesture {
                    kind: kind.kind(),
                    side,
                    action: action.action(),
                }
            }
            Self::NoiseCycle { left, right } => {
                let (side, modes) = one_side(left.as_deref(), right.as_deref())
                    .ok_or_else(|| "give exactly one of --left and --right".to_owned())?;
                XiaomiSetting::NoiseCycle {
                    side,
                    cycle: cycle(modes),
                }
            }
            Self::Immersive { state } => XiaomiSetting::Immersive(state.spatial()),
            Self::SpatialScene { scene } => XiaomiSetting::SpatialScene(scene.scene()),
        };
        Ok(Setting::Xiaomi(xiaomi))
    }
}
