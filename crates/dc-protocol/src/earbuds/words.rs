//! The settings and their values, in our words.

use super::eq::Curve;

/// Which earbud a key is on.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub enum Side {
    /// The left one.
    Left,
    /// The right one.
    Right,
}

/// How a key is pressed.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub enum Press {
    /// One tap.
    Single,
    /// Two taps.
    Double,
    /// Three taps.
    Triple,
    /// Press and hold.
    Hold,
}

/// A gesture on one earbud.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub struct Key {
    /// On which earbud.
    pub side: Side,
    /// Which gesture.
    pub press: Press,
}

/// An equalizer preset.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub enum Preset {
    /// Studio.
    Studio,
    /// Less bass.
    LessBass,
    /// More bass.
    MoreBass,
    /// Acoustic.
    Acoustic,
    /// Classical.
    Classical,
    /// Podcast.
    Podcast,
    /// Deep.
    Deep,
    /// Electronic.
    Electronic,
    /// Hip-hop.
    HipHop,
    /// Lounge.
    Lounge,
    /// Pop.
    Pop,
    /// Loud.
    Loud,
    /// Custom.
    Custom,
    /// Direct.
    Direct,
    /// Vocal.
    Vocal,
    /// More treble.
    MoreTreble,
    /// Dynamic.
    Dynamic,
    /// Super bass.
    MostBass,
    /// Custom 2.
    Custom2,
    /// Custom 3.
    Custom3,
    /// Reference.
    Reference,
    /// Basshead.
    Basshead,
    /// Monitor.
    Monitor,
}

impl Preset {
    const fn word(self) -> (&'static str, &'static str) {
        match self {
            Self::Studio => ("Studio", "studio"),
            Self::LessBass => ("Less bass", "less-bass"),
            Self::MoreBass => ("More bass", "more-bass"),
            Self::Acoustic => ("Acoustic", "acoustic"),
            Self::Classical => ("Classical", "classical"),
            Self::Podcast => ("Podcast", "podcast"),
            Self::Deep => ("Deep", "deep"),
            Self::Electronic => ("Electronic", "electronic"),
            Self::HipHop => ("Hip-hop", "hip-hop"),
            Self::Lounge => ("Lounge", "lounge"),
            Self::Pop => ("Pop", "pop"),
            Self::Loud => ("Loud", "loud"),
            Self::Custom => ("Custom", "custom"),
            Self::Direct => ("Direct", "direct"),
            Self::Vocal => ("Vocal", "vocal"),
            Self::MoreTreble => ("More treble", "more-treble"),
            Self::Dynamic => ("Dynamic", "dynamic"),
            Self::MostBass => ("Super bass", "super-bass"),
            Self::Custom2 => ("Custom 2", "custom-2"),
            Self::Custom3 => ("Custom 3", "custom-3"),
            Self::Reference => ("Reference", "reference"),
            Self::Basshead => ("Basshead", "basshead"),
            Self::Monitor => ("Monitor", "monitor"),
        }
    }
}

/// A setting.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub enum What {
    /// Noise control.
    Noise,
    /// The kind or level of noise cancelling.
    Cancelling,
    /// What transparency lets through.
    Ambient,
    /// Game mode.
    GameMode,
    /// Movie mode.
    MovieMode,
    /// Spatial audio.
    SpatialAudio,
    /// Dynamic equalizer.
    DynamicEq,
    /// More bass.
    Bass,
    /// Two devices at once.
    TwoDevices,
    /// In-ear detection.
    InEar,
    /// Touch controls.
    Touch,
    /// Which earbud's microphone is used.
    Microphone,
    /// Automatic power off.
    AutoOff,
    /// The equalizer preset.
    Equalizer,
    /// An equalizer curve of the person's own.
    Curve,
    /// What the connection is best at.
    Connection,
    /// What happens when an earbud is taken out.
    TakenOut,
    /// Noise cancelling that sets its own strength.
    AdaptiveCancelling,
    /// How the sound's delay is handled.
    Delay,
    /// Less wind noise.
    WindNoise,
    /// Sound that follows the noise around.
    AdaptiveSound,
    /// More bass and treble while it is quiet.
    Loudness,
    /// How much bass, in steps.
    BassLevel,
    /// Notices that two people share the earbuds.
    Sharing,
    /// Notices certain sounds around, and says so.
    Alerts,
    /// One of these sounds: a crying baby.
    AlertBaby,
    /// A barking dog.
    AlertDog,
    /// Sirens.
    AlertSiren,
    /// Noise cancelling while only one earbud is worn.
    OneEarbud,
    /// The sounds of the case.
    CaseTones,
    /// How much of your own voice you hear in a call: on or off.
    VoiceAware,
    /// What the messages of the device are.
    Prompts,
    /// The microphone's own noise reduction in calls.
    CallNoise,
    /// Ignores touches while the earbuds are being fitted.
    Mistouch,
    /// Holding a button keeps changing the volume.
    HoldVolume,
    /// Either earbud can go in either ear.
    SwapSides,
    /// A warning when an earbud falls out.
    DropAlert,
    /// Both sides of the sound in one earbud.
    OneEarStereo,
    /// A sound at each press of a button.
    ButtonSounds,
    /// The light that shows others that you are in a call.
    BusyLight,
    /// Calls are refused.
    RefuseCalls,
    /// A reminder while the microphone is muted.
    MuteReminder,
    /// Lifting the microphone arm mutes it.
    LiftToMute,
    /// What a gesture does.
    Key(Key),
}

/// A value of a setting.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub enum Choice {
    /// Off.
    Off,
    /// On.
    On,
    /// Noise cancelling.
    NoiseCancelling,
    /// Transparency, or ambient sound.
    Transparency,
    /// Adapts to the surroundings.
    Adaptive,
    /// Adapts to the ear.
    EarAdaptive,
    /// Against wind noise.
    Wind,
    /// The usual kind.
    Standard,
    /// Balanced.
    Balanced,
    /// For indoors.
    Indoor,
    /// For outdoors.
    Outdoor,
    /// For traffic.
    Traffic,
    /// For the way to work.
    Commuting,
    /// For travelling.
    Travelling,
    /// A numbered level.
    Level(u8),
    /// Voices.
    Voice,
    /// Everything around.
    Full,
    /// Sounding natural.
    Natural,
    /// The earbuds choose.
    Automatic,
    /// The left earbud.
    Left,
    /// The right earbud.
    Right,
    /// After so many minutes.
    Minutes(u8),
    /// Never.
    Never,
    /// Nothing.
    Nothing,
    /// Play or pause.
    PlayPause,
    /// The next track.
    Next,
    /// The previous track.
    Previous,
    /// Louder.
    VolumeUp,
    /// Quieter.
    VolumeDown,
    /// The voice assistant.
    Assistant,
    /// Game mode on or off.
    GameMode,
    /// The next noise control mode.
    NoiseControl,
    /// Noise cancelling on or off.
    NoiseSwitch,
    /// Call the last number again.
    Redial,
    /// Spatial audio on or off.
    SpatialAudio,
    /// More bass on or off.
    Bass,
    /// Strong noise cancelling.
    Strong,
    /// Mild noise cancelling.
    Mild,
    /// Better sound, over the LDAC codec.
    HighQuality,
    /// Pause only.
    Pause,
    /// Pause, and play again when it is back.
    PauseAndPlay,
    /// A preset that only the maker's server has a name for, counted from 1.
    Slot(u8),
    /// A step up or down from the middle.
    Step(i8),
    /// Voices around, and the music stops.
    Attention,
    /// For music: fewer gaps.
    Music,
    /// For films and games: less delay.
    Video,
    /// `TalkThru`: voices, and the music gets quiet.
    TalkThru,
    /// Ambient Aware: what is around, with the music.
    AmbientAware,
    /// A voice.
    Spoken,
    /// Tones.
    Tones,
    /// An equalizer preset.
    Preset(Preset),
    /// Sound that follows the picture closely.
    LowLatency,
    /// A link that drops less.
    HighStability,
    /// An equalizer curve of the person's own, which is sent and never read back.
    Curve(Curve),
    /// A value this app does not know, as the earbuds sent it.
    Unknown(u8),
}

impl Side {
    const fn word(self) -> (&'static str, &'static str) {
        match self {
            Self::Left => ("Left", "left"),
            Self::Right => ("Right", "right"),
        }
    }
}

impl Press {
    const fn word(self) -> (&'static str, &'static str) {
        match self {
            Self::Single => ("single tap", "single"),
            Self::Double => ("double tap", "double"),
            Self::Triple => ("triple tap", "triple"),
            Self::Hold => ("touch and hold", "hold"),
        }
    }
}

impl What {
    /// Its name on the page.
    #[must_use]
    pub fn label(self) -> String {
        match self {
            Self::Noise => "Noise control".to_owned(),
            Self::Cancelling => "Noise cancelling".to_owned(),
            Self::Ambient => "Transparency lets in".to_owned(),
            Self::GameMode => "Game mode".to_owned(),
            Self::MovieMode => "Movie mode".to_owned(),
            Self::SpatialAudio => "Spatial audio".to_owned(),
            Self::DynamicEq => "Dynamic equalizer".to_owned(),
            Self::Bass => "Bass boost".to_owned(),
            Self::TwoDevices => "Two devices at once".to_owned(),
            Self::InEar => "In-ear detection".to_owned(),
            Self::Touch => "Touch controls".to_owned(),
            Self::Microphone => "Microphone".to_owned(),
            Self::AutoOff => "Automatic power off".to_owned(),
            Self::Equalizer => "Equalizer preset".to_owned(),
            Self::Connection => "Connection".to_owned(),
            Self::TakenOut => "When an earbud is taken out".to_owned(),
            Self::AdaptiveCancelling => "Adaptive noise cancelling".to_owned(),
            Self::Delay => "Audio delay".to_owned(),
            Self::WindNoise => "Wind noise reduction".to_owned(),
            Self::AdaptiveSound => "Adaptive Sound".to_owned(),
            Self::Loudness => "Loudness compensation".to_owned(),
            Self::BassLevel => "Bass".to_owned(),
            Self::Sharing => "Sharing detection".to_owned(),
            Self::Alerts => "Attention alerts".to_owned(),
            Self::AlertBaby => "Alert for a crying baby".to_owned(),
            Self::AlertDog => "Alert for a barking dog".to_owned(),
            Self::AlertSiren => "Alert for sirens".to_owned(),
            Self::OneEarbud => "Noise cancelling with one earbud".to_owned(),
            Self::CaseTones => "Case sounds".to_owned(),
            Self::VoiceAware => "VoiceAware".to_owned(),
            Self::Prompts => "Voice prompts".to_owned(),
            Self::CallNoise => "Microphone noise reduction in calls".to_owned(),
            Self::Mistouch => "Ignore touches while fitting".to_owned(),
            Self::HoldVolume => "Hold to change the volume".to_owned(),
            Self::SwapSides => "Wear either earbud in either ear".to_owned(),
            Self::DropAlert => "Alert when an earbud drops".to_owned(),
            Self::OneEarStereo => "Both channels in one earbud".to_owned(),
            Self::ButtonSounds => "Button sounds".to_owned(),
            Self::BusyLight => "Busy light".to_owned(),
            Self::RefuseCalls => "Refuse calls".to_owned(),
            Self::MuteReminder => "Reminder while muted".to_owned(),
            Self::LiftToMute => "Lift the microphone to mute".to_owned(),
            Self::Curve => "Your own equalizer".to_owned(),
            Self::Key(Key { side, press }) => format!("{} {}", side.word().0, press.word().0),
        }
    }

    /// Its name in `dcx` and JSON.
    #[must_use]
    pub fn key(self) -> String {
        match self {
            Self::Noise => "noise-control".to_owned(),
            Self::Cancelling => "noise-cancelling".to_owned(),
            Self::Ambient => "transparency".to_owned(),
            Self::GameMode => "game-mode".to_owned(),
            Self::MovieMode => "movie-mode".to_owned(),
            Self::SpatialAudio => "spatial-audio".to_owned(),
            Self::DynamicEq => "dynamic-equalizer".to_owned(),
            Self::Bass => "bass-boost".to_owned(),
            Self::TwoDevices => "two-devices".to_owned(),
            Self::InEar => "in-ear-detection".to_owned(),
            Self::Touch => "touch-controls".to_owned(),
            Self::Microphone => "microphone".to_owned(),
            Self::AutoOff => "auto-power-off".to_owned(),
            Self::Equalizer => "equalizer".to_owned(),
            Self::Connection => "connection".to_owned(),
            Self::TakenOut => "taken-out".to_owned(),
            Self::AdaptiveCancelling => "adaptive-noise-cancelling".to_owned(),
            Self::Delay => "audio-delay".to_owned(),
            Self::WindNoise => "wind-noise-reduction".to_owned(),
            Self::AdaptiveSound => "adaptive-sound".to_owned(),
            Self::Loudness => "loudness-compensation".to_owned(),
            Self::BassLevel => "bass-level".to_owned(),
            Self::Sharing => "sharing-detection".to_owned(),
            Self::Alerts => "attention-alerts".to_owned(),
            Self::AlertBaby => "alert-baby".to_owned(),
            Self::AlertDog => "alert-dog".to_owned(),
            Self::AlertSiren => "alert-sirens".to_owned(),
            Self::OneEarbud => "one-earbud-noise-cancelling".to_owned(),
            Self::CaseTones => "case-sounds".to_owned(),
            Self::VoiceAware => "voice-aware".to_owned(),
            Self::Prompts => "voice-prompts".to_owned(),
            Self::CallNoise => "call-noise-reduction".to_owned(),
            Self::Mistouch => "mistouch-prevention".to_owned(),
            Self::HoldVolume => "hold-volume".to_owned(),
            Self::SwapSides => "swap-sides".to_owned(),
            Self::DropAlert => "drop-alert".to_owned(),
            Self::OneEarStereo => "one-ear-stereo".to_owned(),
            Self::ButtonSounds => "button-sounds".to_owned(),
            Self::BusyLight => "busy-light".to_owned(),
            Self::RefuseCalls => "refuse-calls".to_owned(),
            Self::MuteReminder => "mute-reminder".to_owned(),
            Self::LiftToMute => "lift-to-mute".to_owned(),
            Self::Curve => "equalizer-curve".to_owned(),
            Self::Key(Key { side, press }) => format!("{}-{}", side.word().1, press.word().1),
        }
    }
}

/// A gain in tenths of a dB as a number of dB: `-3.5`, `0`; `plus` goes before a raise.
fn tenths(gain: i8, plus: &str) -> String {
    let sign = match gain.signum() {
        1 => plus,
        -1 => "-",
        _ => "",
    };
    let size = gain.unsigned_abs();
    match (size / 10, size % 10) {
        (whole, 0) => format!("{sign}{whole}"),
        (whole, part) => format!("{sign}{whole}.{part}"),
    }
}

impl Choice {
    /// Its name on the page and in `dcx`'s output.
    #[must_use]
    pub fn label(self) -> String {
        let word = match self {
            Self::Off => "Off",
            Self::On => "On",
            Self::NoiseCancelling => "Noise cancelling",
            Self::Transparency => "Transparency",
            Self::Adaptive => "Adaptive",
            Self::EarAdaptive => "Adapts to your ear",
            Self::Wind => "Against wind",
            Self::Standard => "Standard",
            Self::Balanced => "Balanced",
            Self::Indoor => "Indoor",
            Self::Outdoor => "Outdoor",
            Self::Traffic => "Traffic",
            Self::Commuting => "Commuting",
            Self::Travelling => "Travelling",
            Self::Level(n) => return format!("Level {n}"),
            Self::Voice => "Voices",
            Self::Full => "Everything",
            Self::Natural => "Natural",
            Self::Automatic => "Automatic",
            Self::Left => "Left",
            Self::Right => "Right",
            Self::Minutes(n) => return format!("After {n} min"),
            Self::Never => "Never",
            Self::Nothing => "Nothing",
            Self::PlayPause => "Play or pause",
            Self::Next => "Next track",
            Self::Previous => "Previous track",
            Self::VolumeUp => "Volume up",
            Self::VolumeDown => "Volume down",
            Self::Assistant => "Voice assistant",
            Self::GameMode => "Game mode",
            Self::NoiseControl => "Noise control",
            Self::NoiseSwitch => "Noise cancelling on or off",
            Self::Redial => "Call again",
            Self::SpatialAudio => "Spatial audio",
            Self::Bass => "Bass boost",
            Self::Strong => "Strong noise cancelling",
            Self::Mild => "Mild noise cancelling",
            Self::HighQuality => "Better sound (LDAC)",
            Self::Pause => "Pause",
            Self::PauseAndPlay => "Pause, and play again",
            Self::Slot(n) => return format!("Preset {n}"),
            Self::Step(0) => "0",
            Self::Step(n) => return format!("{n:+}"),
            Self::Attention => "Voices, and the music stops",
            Self::Music => "Music: fewer gaps",
            Self::Video => "Video: less delay",
            Self::TalkThru => "TalkThru",
            Self::AmbientAware => "Ambient Aware",
            Self::Spoken => "Voice",
            Self::Tones => "Tones",
            Self::LowLatency => "Low delay",
            Self::HighStability => "Steadier link",
            Self::Preset(preset) => preset.word().0,
            Self::Curve(curve) => {
                let steps = curve.steps().iter().map(|s| tenths(*s, "+"));
                return format!("{} dB", steps.collect::<Vec<_>>().join(" "));
            }
            Self::Unknown(raw) => return format!("Unrecognised ({raw})"),
        };
        word.to_owned()
    }

    /// Its name as `dcx` takes it and JSON gives it.
    #[must_use]
    pub fn key(self) -> String {
        let word = match self {
            Self::Off => "off",
            Self::On => "on",
            Self::NoiseCancelling => "noise-cancelling",
            Self::Transparency => "transparency",
            Self::Adaptive => "adaptive",
            Self::EarAdaptive => "ear-adaptive",
            Self::Wind => "wind",
            Self::Standard => "standard",
            Self::Balanced => "balanced",
            Self::Indoor => "indoor",
            Self::Outdoor => "outdoor",
            Self::Traffic => "traffic",
            Self::Commuting => "commuting",
            Self::Travelling => "travelling",
            Self::Level(n) => return format!("level-{n}"),
            Self::Voice | Self::Spoken => "voice",
            Self::Full => "full",
            Self::Natural => "natural",
            Self::Automatic => "automatic",
            Self::Left => "left",
            Self::Right => "right",
            Self::Minutes(n) => return n.to_string(),
            Self::Never => "never",
            Self::Nothing => "nothing",
            Self::PlayPause => "play-pause",
            Self::Next => "next",
            Self::Previous => "previous",
            Self::VolumeUp => "volume-up",
            Self::VolumeDown => "volume-down",
            Self::Assistant => "assistant",
            Self::GameMode => "game-mode",
            Self::NoiseControl => "noise-control",
            Self::NoiseSwitch => "noise-switch",
            Self::Redial => "redial",
            Self::SpatialAudio => "spatial-audio",
            Self::Bass => "bass-boost",
            Self::Strong => "strong",
            Self::Mild => "mild",
            Self::HighQuality => "high-quality",
            Self::Pause => "pause",
            Self::PauseAndPlay => "pause-and-play",
            Self::Slot(n) => return format!("preset-{n}"),
            Self::Step(n) => return n.to_string(),
            Self::Attention => "attention",
            Self::Music => "music",
            Self::Video => "video",
            Self::TalkThru => "talkthru",
            Self::AmbientAware => "ambient-aware",
            Self::Tones => "tones",
            Self::LowLatency => "low-delay",
            Self::HighStability => "high-stability",
            Self::Preset(preset) => preset.word().1,
            Self::Curve(curve) => {
                let steps = curve.steps().iter().map(|s| tenths(*s, ""));
                return steps.collect::<Vec<_>>().join(",");
            }
            Self::Unknown(raw) => return format!("unknown-{raw}"),
        };
        word.to_owned()
    }
}
