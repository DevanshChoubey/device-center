//! What the earbuds' taps and holds do, by the group a listed model names in its capability answer (byte 16).
//!
//! derived-upstream: PairFree 67877f47, `android/protocol/.../edifier/EdifierModeTables.kt` (`TOUCH_CONTROL`,
//! `TOUCH_GESTURE_VALUES`), which reads Edifier Connect 8.5.8's `ProtocolConfigurations.getControl`, lines 1241-2969, and
//! `docs/edifier/PROTOCOL.md` section 4. Made from those tables by a script; the groups the app fills from a list of the
//! model's own (17, 26, 31, 39, 42, 48, 49, 64, 71, 72) are not in them, and neither are these.
//!
//! An action that the app fills from a list of its own (noise control, scene and game mode: it names one entry of the list,
//! which the reading never sends) is read and never written.

/// A tap or hold that can be given something to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Gesture {
    /// Left earbud, double tap.
    LeftDouble,
    /// Right earbud, double tap.
    RightDouble,
    /// Left earbud, triple tap.
    LeftTriple,
    /// Right earbud, triple tap.
    RightTriple,
    /// Double tap.
    Double,
    /// Triple tap.
    Triple,
    /// Press and hold.
    Long,
    /// Left earbud, press and hold.
    LeftLong,
    /// Right earbud, press and hold.
    RightLong,
    /// Single tap.
    Single,
    /// Left earbud, slide.
    LeftSlide,
    /// Right earbud, slide.
    RightSlide,
    /// In a call, double tap.
    CallOnlyDouble,
    /// In a call, triple tap.
    CallOnlyTriple,
    /// In a call, press and hold.
    CallOnlyLongS201,
    /// Left earbud, single tap.
    LeftSingle,
    /// Right earbud, single tap.
    RightSingle,
}

impl Gesture {
    /// Every gesture, in the order to show them.
    pub const ALL: [Self; 17] = [
        Self::LeftDouble,
        Self::RightDouble,
        Self::LeftTriple,
        Self::RightTriple,
        Self::Double,
        Self::Triple,
        Self::Long,
        Self::LeftLong,
        Self::RightLong,
        Self::Single,
        Self::LeftSlide,
        Self::RightSlide,
        Self::CallOnlyDouble,
        Self::CallOnlyTriple,
        Self::CallOnlyLongS201,
        Self::LeftSingle,
        Self::RightSingle,
    ];

    /// Its number on the wire.
    #[must_use]
    pub const fn wire(self) -> u8 {
        match self {
            Self::LeftDouble => 1,
            Self::RightDouble => 2,
            Self::LeftTriple => 3,
            Self::RightTriple => 4,
            Self::Double => 5,
            Self::Triple => 6,
            Self::Long => 7,
            Self::LeftLong => 8,
            Self::RightLong => 9,
            Self::Single => 10,
            Self::LeftSlide => 11,
            Self::RightSlide => 12,
            Self::CallOnlyDouble => 21,
            Self::CallOnlyTriple => 22,
            Self::CallOnlyLongS201 => 23,
            Self::LeftSingle => 28,
            Self::RightSingle => 29,
        }
    }

    /// What it is called.
    #[must_use]
    pub const fn words(self) -> &'static str {
        match self {
            Self::LeftDouble => "Left earbud, double tap",
            Self::RightDouble => "Right earbud, double tap",
            Self::LeftTriple => "Left earbud, triple tap",
            Self::RightTriple => "Right earbud, triple tap",
            Self::Double => "Double tap",
            Self::Triple => "Triple tap",
            Self::Long => "Press and hold",
            Self::LeftLong => "Left earbud, press and hold",
            Self::RightLong => "Right earbud, press and hold",
            Self::Single => "Single tap",
            Self::LeftSlide => "Left earbud, slide",
            Self::RightSlide => "Right earbud, slide",
            Self::CallOnlyDouble => "In a call, double tap",
            Self::CallOnlyTriple => "In a call, triple tap",
            Self::CallOnlyLongS201 => "In a call, press and hold",
            Self::LeftSingle => "Left earbud, single tap",
            Self::RightSingle => "Right earbud, single tap",
        }
    }

    /// The word for it in `dcx`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::LeftDouble => "left-double",
            Self::RightDouble => "right-double",
            Self::LeftTriple => "left-triple",
            Self::RightTriple => "right-triple",
            Self::Double => "double",
            Self::Triple => "triple",
            Self::Long => "hold",
            Self::LeftLong => "left-hold",
            Self::RightLong => "right-hold",
            Self::Single => "single",
            Self::LeftSlide => "left-slide",
            Self::RightSlide => "right-slide",
            Self::CallOnlyDouble => "call-double",
            Self::CallOnlyTriple => "call-triple",
            Self::CallOnlyLongS201 => "call-hold",
            Self::LeftSingle => "left-single",
            Self::RightSingle => "right-single",
        }
    }
}

/// What a tap or hold does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum TouchAction {
    /// Play or pause.
    PlayPause,
    /// Next track.
    NextTrack,
    /// Previous track.
    PreviousTrack,
    /// Volume up.
    VolumeUp,
    /// Volume down.
    VolumeDown,
    /// Nothing.
    Nothing,
    /// Not set.
    NotSet,
    /// Voice assistant.
    VoiceAssistant,
    /// AI assistant.
    AiAssistant,
    /// Game mode.
    GameMode,
    /// Game mode on or off.
    GameSwitch,
    /// Scene mode.
    SceneMode,
    /// Noise control.
    NoiseMode,
    /// Next sound mode.
    ModeSelect,
    /// Translation.
    Translation,
    /// Volume.
    Volume,
    /// Take a photo.
    Photo,
    /// Next equalizer.
    Equalizer,
    /// Next sound effect.
    SoundEffect,
    /// Connection mode.
    ConnectionMode,
    /// Bluetooth mode.
    BluetoothMode,
    /// Slide for volume off.
    SlideVolumeOff,
    /// Slide for volume on.
    SlideVolumeOn,
    /// Reject the call.
    RejectCall,
    /// Mute the microphone.
    CallMute,
    /// Say the battery level.
    SayBattery,
    /// Next light effect.
    LightEffect,
    /// Monitor mode.
    Monitor,
    /// Cycle noise control.
    NoiseCycle,
    /// Ambient sound.
    AmbientSound,
    /// Ear tip mode.
    EarTip,
    /// Transparency.
    Transparency,
    /// Music, game or Dolby.
    MusicGameDolby,
    /// Standard mode.
    StandardMode,
    /// Noise cancelling.
    NoiseCancelling,
    /// Deep noise cancelling.
    DeepCancelling,
    /// Comfort noise cancelling.
    ComfortCancelling,
    /// Wind noise reduction.
    WindReduction,
    /// Noise cancelling off.
    CancellingOff,
    /// Music mode.
    MusicMode,
    /// Theater mode.
    TheaterMode,
}

impl TouchAction {
    /// Every action.
    pub const ALL: [Self; 41] = [
        Self::PlayPause,
        Self::NextTrack,
        Self::PreviousTrack,
        Self::VolumeUp,
        Self::VolumeDown,
        Self::Nothing,
        Self::NotSet,
        Self::VoiceAssistant,
        Self::AiAssistant,
        Self::GameMode,
        Self::GameSwitch,
        Self::SceneMode,
        Self::NoiseMode,
        Self::ModeSelect,
        Self::Translation,
        Self::Volume,
        Self::Photo,
        Self::Equalizer,
        Self::SoundEffect,
        Self::ConnectionMode,
        Self::BluetoothMode,
        Self::SlideVolumeOff,
        Self::SlideVolumeOn,
        Self::RejectCall,
        Self::CallMute,
        Self::SayBattery,
        Self::LightEffect,
        Self::Monitor,
        Self::NoiseCycle,
        Self::AmbientSound,
        Self::EarTip,
        Self::Transparency,
        Self::MusicGameDolby,
        Self::StandardMode,
        Self::NoiseCancelling,
        Self::DeepCancelling,
        Self::ComfortCancelling,
        Self::WindReduction,
        Self::CancellingOff,
        Self::MusicMode,
        Self::TheaterMode,
    ];

    /// What it is called.
    #[must_use]
    pub const fn words(self) -> &'static str {
        match self {
            Self::PlayPause => "Play or pause",
            Self::NextTrack => "Next track",
            Self::PreviousTrack => "Previous track",
            Self::VolumeUp => "Volume up",
            Self::VolumeDown => "Volume down",
            Self::Nothing => "Nothing",
            Self::NotSet => "Not set",
            Self::VoiceAssistant => "Voice assistant",
            Self::AiAssistant => "AI assistant",
            Self::GameMode => "Game mode",
            Self::GameSwitch => "Game mode on or off",
            Self::SceneMode => "Scene mode",
            Self::NoiseMode => "Noise control",
            Self::ModeSelect => "Next sound mode",
            Self::Translation => "Translation",
            Self::Volume => "Volume",
            Self::Photo => "Take a photo",
            Self::Equalizer => "Next equalizer",
            Self::SoundEffect => "Next sound effect",
            Self::ConnectionMode => "Connection mode",
            Self::BluetoothMode => "Bluetooth mode",
            Self::SlideVolumeOff => "Slide for volume off",
            Self::SlideVolumeOn => "Slide for volume on",
            Self::RejectCall => "Reject the call",
            Self::CallMute => "Mute the microphone",
            Self::SayBattery => "Say the battery level",
            Self::LightEffect => "Next light effect",
            Self::Monitor => "Monitor mode",
            Self::NoiseCycle => "Cycle noise control",
            Self::AmbientSound => "Ambient sound",
            Self::EarTip => "Ear tip mode",
            Self::Transparency => "Transparency",
            Self::MusicGameDolby => "Music, game or Dolby",
            Self::StandardMode => "Standard mode",
            Self::NoiseCancelling => "Noise cancelling",
            Self::DeepCancelling => "Deep noise cancelling",
            Self::ComfortCancelling => "Comfort noise cancelling",
            Self::WindReduction => "Wind noise reduction",
            Self::CancellingOff => "Noise cancelling off",
            Self::MusicMode => "Music mode",
            Self::TheaterMode => "Theater mode",
        }
    }

    /// The word for it in `dcx`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::PlayPause => "play-pause",
            Self::NextTrack => "next-track",
            Self::PreviousTrack => "previous-track",
            Self::VolumeUp => "volume-up",
            Self::VolumeDown => "volume-down",
            Self::Nothing => "nothing",
            Self::NotSet => "not-set",
            Self::VoiceAssistant => "voice-assistant",
            Self::AiAssistant => "ai-assistant",
            Self::GameMode => "game-mode",
            Self::GameSwitch => "game-switch",
            Self::SceneMode => "scene-mode",
            Self::NoiseMode => "noise-mode",
            Self::ModeSelect => "mode-select",
            Self::Translation => "translation",
            Self::Volume => "volume",
            Self::Photo => "photo",
            Self::Equalizer => "equalizer",
            Self::SoundEffect => "sound-effect",
            Self::ConnectionMode => "connection-mode",
            Self::BluetoothMode => "bluetooth-mode",
            Self::SlideVolumeOff => "slide-volume-off",
            Self::SlideVolumeOn => "slide-volume-on",
            Self::RejectCall => "reject-call",
            Self::CallMute => "call-mute",
            Self::SayBattery => "say-battery",
            Self::LightEffect => "light-effect",
            Self::Monitor => "monitor",
            Self::NoiseCycle => "noise-cycle",
            Self::AmbientSound => "ambient-sound",
            Self::EarTip => "ear-tip",
            Self::Transparency => "transparency",
            Self::MusicGameDolby => "music-game-dolby",
            Self::StandardMode => "standard-mode",
            Self::NoiseCancelling => "noise-cancelling",
            Self::DeepCancelling => "deep-cancelling",
            Self::ComfortCancelling => "comfort-cancelling",
            Self::WindReduction => "wind-reduction",
            Self::CancellingOff => "cancelling-off",
            Self::MusicMode => "music-mode",
            Self::TheaterMode => "theater-mode",
        }
    }

    /// Whether it can be written: not one that names an entry of a list of its own, and not "connection mode" or "Bluetooth
    /// mode", of which no source says what they switch: it may be pairing.
    #[must_use]
    pub const fn writable(self) -> bool {
        !matches!(
            self,
            Self::NoiseMode
                | Self::SceneMode
                | Self::GameMode
                | Self::ConnectionMode
                | Self::BluetoothMode
        )
    }
}

/// One gesture of a group: what it may be told to do, by the number each action has there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TouchRow {
    /// The gesture.
    pub gesture: Gesture,
    /// The actions and their numbers.
    pub actions: &'static [(u8, TouchAction)],
}

impl TouchRow {
    /// The action with number `index`.
    #[must_use]
    pub fn action(&self, index: u8) -> Option<TouchAction> {
        self.actions
            .iter()
            .find(|(i, _)| *i == index)
            .map(|(_, a)| *a)
    }

    /// The number of `action`, if it may be written.
    #[must_use]
    pub fn settable(&self, action: TouchAction) -> Option<u8> {
        self.actions
            .iter()
            .find(|(_, a)| *a == action && a.writable())
            .map(|(i, _)| *i)
    }
}

const L0: &[(u8, TouchAction)] = &[
    (1, TouchAction::Monitor),
    (2, TouchAction::PlayPause),
    (3, TouchAction::PreviousTrack),
    (4, TouchAction::VolumeUp),
    (5, TouchAction::VoiceAssistant),
];
const L1: &[(u8, TouchAction)] = &[
    (1, TouchAction::Monitor),
    (2, TouchAction::PlayPause),
    (3, TouchAction::NextTrack),
    (4, TouchAction::VolumeDown),
    (5, TouchAction::VoiceAssistant),
];
const L2: &[(u8, TouchAction)] = &[
    (1, TouchAction::PlayPause),
    (2, TouchAction::PreviousTrack),
    (3, TouchAction::VolumeUp),
    (4, TouchAction::VoiceAssistant),
];
const L3: &[(u8, TouchAction)] = &[
    (1, TouchAction::PlayPause),
    (2, TouchAction::NextTrack),
    (3, TouchAction::VolumeDown),
    (4, TouchAction::VoiceAssistant),
];
const L4: &[(u8, TouchAction)] = &[
    (1, TouchAction::NoiseCycle),
    (2, TouchAction::PlayPause),
    (3, TouchAction::PreviousTrack),
    (4, TouchAction::VoiceAssistant),
];
const L5: &[(u8, TouchAction)] = &[
    (1, TouchAction::NoiseCycle),
    (2, TouchAction::PlayPause),
    (3, TouchAction::NextTrack),
    (4, TouchAction::VoiceAssistant),
];
const L6: &[(u8, TouchAction)] = &[
    (1, TouchAction::ModeSelect),
    (2, TouchAction::PreviousTrack),
    (3, TouchAction::VolumeUp),
    (4, TouchAction::PlayPause),
    (5, TouchAction::VoiceAssistant),
];
const L7: &[(u8, TouchAction)] = &[
    (1, TouchAction::ModeSelect),
    (2, TouchAction::NextTrack),
    (3, TouchAction::VolumeDown),
    (4, TouchAction::PlayPause),
    (5, TouchAction::VoiceAssistant),
];
const L8: &[(u8, TouchAction)] = &[
    (1, TouchAction::PlayPause),
    (2, TouchAction::VolumeUp),
    (3, TouchAction::PreviousTrack),
    (4, TouchAction::VoiceAssistant),
    (5, TouchAction::GameSwitch),
];
const L9: &[(u8, TouchAction)] = &[
    (1, TouchAction::PlayPause),
    (2, TouchAction::VolumeDown),
    (3, TouchAction::NextTrack),
    (4, TouchAction::VoiceAssistant),
    (5, TouchAction::GameSwitch),
];
const L10: &[(u8, TouchAction)] = &[
    (1, TouchAction::PlayPause),
    (2, TouchAction::VolumeUp),
    (3, TouchAction::NextTrack),
    (4, TouchAction::VoiceAssistant),
    (5, TouchAction::GameSwitch),
    (6, TouchAction::ModeSelect),
];
const L11: &[(u8, TouchAction)] = &[
    (1, TouchAction::PlayPause),
    (2, TouchAction::VolumeDown),
    (3, TouchAction::NextTrack),
    (4, TouchAction::VoiceAssistant),
    (5, TouchAction::GameSwitch),
    (6, TouchAction::ModeSelect),
];
const L12: &[(u8, TouchAction)] = &[
    (1, TouchAction::PlayPause),
    (2, TouchAction::NoiseMode),
    (3, TouchAction::VoiceAssistant),
];
const L13: &[(u8, TouchAction)] = &[
    (1, TouchAction::SoundEffect),
    (2, TouchAction::PreviousTrack),
    (3, TouchAction::NextTrack),
];
const L14: &[(u8, TouchAction)] = &[
    (1, TouchAction::PlayPause),
    (2, TouchAction::VolumeUp),
    (3, TouchAction::PreviousTrack),
    (4, TouchAction::NextTrack),
    (5, TouchAction::GameMode),
    (6, TouchAction::VoiceAssistant),
    (7, TouchAction::ModeSelect),
];
const L15: &[(u8, TouchAction)] = &[
    (1, TouchAction::PlayPause),
    (2, TouchAction::VolumeDown),
    (3, TouchAction::PreviousTrack),
    (4, TouchAction::NextTrack),
    (5, TouchAction::GameMode),
    (6, TouchAction::VoiceAssistant),
    (7, TouchAction::ModeSelect),
];
const L16: &[(u8, TouchAction)] = &[
    (1, TouchAction::ModeSelect),
    (2, TouchAction::PreviousTrack),
    (3, TouchAction::VolumeUp),
    (4, TouchAction::PlayPause),
    (5, TouchAction::VoiceAssistant),
    (6, TouchAction::GameMode),
];
const L17: &[(u8, TouchAction)] = &[
    (1, TouchAction::ModeSelect),
    (2, TouchAction::NextTrack),
    (3, TouchAction::VolumeDown),
    (4, TouchAction::PlayPause),
    (5, TouchAction::VoiceAssistant),
    (6, TouchAction::GameMode),
];
const L18: &[(u8, TouchAction)] = &[
    (1, TouchAction::PlayPause),
    (2, TouchAction::GameMode),
    (3, TouchAction::SoundEffect),
    (4, TouchAction::VoiceAssistant),
];
const L19: &[(u8, TouchAction)] = &[
    (1, TouchAction::PlayPause),
    (2, TouchAction::VolumeUp),
    (3, TouchAction::PreviousTrack),
    (4, TouchAction::NextTrack),
    (5, TouchAction::GameMode),
    (6, TouchAction::VoiceAssistant),
];
const L20: &[(u8, TouchAction)] = &[
    (1, TouchAction::PlayPause),
    (2, TouchAction::VolumeDown),
    (3, TouchAction::PreviousTrack),
    (4, TouchAction::NextTrack),
    (5, TouchAction::GameMode),
    (6, TouchAction::VoiceAssistant),
];
const L21: &[(u8, TouchAction)] = &[
    (1, TouchAction::ModeSelect),
    (2, TouchAction::PreviousTrack),
    (3, TouchAction::NextTrack),
    (4, TouchAction::VolumeUp),
    (5, TouchAction::VolumeDown),
    (6, TouchAction::VoiceAssistant),
    (7, TouchAction::GameMode),
];
const L22: &[(u8, TouchAction)] = &[
    (1, TouchAction::NotSet),
    (2, TouchAction::RejectCall),
    (3, TouchAction::CallMute),
];
const L23: &[(u8, TouchAction)] = &[
    (1, TouchAction::PreviousTrack),
    (2, TouchAction::NextTrack),
    (3, TouchAction::GameMode),
    (4, TouchAction::VolumeUp),
    (5, TouchAction::VolumeDown),
    (6, TouchAction::VoiceAssistant),
];
const L24: &[(u8, TouchAction)] = &[
    (1, TouchAction::PlayPause),
    (2, TouchAction::PreviousTrack),
    (3, TouchAction::NextTrack),
    (4, TouchAction::GameMode),
    (5, TouchAction::VoiceAssistant),
];
const L25: &[(u8, TouchAction)] = &[
    (1, TouchAction::StandardMode),
    (2, TouchAction::NoiseCancelling),
    (3, TouchAction::AmbientSound),
];
const L26: &[(u8, TouchAction)] = &[
    (1, TouchAction::DeepCancelling),
    (2, TouchAction::ComfortCancelling),
    (3, TouchAction::WindReduction),
    (4, TouchAction::AmbientSound),
    (5, TouchAction::CancellingOff),
];
const L27: &[(u8, TouchAction)] = &[
    (1, TouchAction::MusicMode),
    (2, TouchAction::GameMode),
    (3, TouchAction::TheaterMode),
];
const L28: &[(u8, TouchAction)] = &[(0, TouchAction::Nothing), (1, TouchAction::VoiceAssistant)];
const L29: &[(u8, TouchAction)] = &[
    (1, TouchAction::PlayPause),
    (2, TouchAction::VolumeUp),
    (3, TouchAction::PreviousTrack),
    (4, TouchAction::VoiceAssistant),
    (5, TouchAction::SceneMode),
];
const L30: &[(u8, TouchAction)] = &[
    (1, TouchAction::PlayPause),
    (2, TouchAction::VolumeDown),
    (3, TouchAction::NextTrack),
    (4, TouchAction::VoiceAssistant),
    (5, TouchAction::SceneMode),
];
const L31: &[(u8, TouchAction)] = &[
    (1, TouchAction::PreviousTrack),
    (2, TouchAction::NextTrack),
    (3, TouchAction::VolumeUp),
    (4, TouchAction::VolumeDown),
    (6, TouchAction::GameMode),
    (7, TouchAction::VoiceAssistant),
];
const L32: &[(u8, TouchAction)] = &[
    (1, TouchAction::PlayPause),
    (2, TouchAction::PreviousTrack),
    (3, TouchAction::NextTrack),
    (4, TouchAction::Volume),
    (6, TouchAction::GameMode),
    (7, TouchAction::VoiceAssistant),
];
const L33: &[(u8, TouchAction)] = &[
    (1, TouchAction::PlayPause),
    (2, TouchAction::VolumeUp),
    (3, TouchAction::PreviousTrack),
    (4, TouchAction::VoiceAssistant),
    (5, TouchAction::GameMode),
];
const L34: &[(u8, TouchAction)] = &[
    (1, TouchAction::PlayPause),
    (2, TouchAction::VolumeDown),
    (3, TouchAction::NextTrack),
    (4, TouchAction::VoiceAssistant),
    (5, TouchAction::GameMode),
];
const L35: &[(u8, TouchAction)] = &[
    (1, TouchAction::PlayPause),
    (2, TouchAction::PreviousTrack),
    (3, TouchAction::NextTrack),
    (5, TouchAction::GameMode),
    (6, TouchAction::VoiceAssistant),
];
const L36: &[(u8, TouchAction)] = &[
    (1, TouchAction::Nothing),
    (2, TouchAction::PlayPause),
    (3, TouchAction::PreviousTrack),
    (4, TouchAction::NextTrack),
    (5, TouchAction::VolumeUp),
    (6, TouchAction::VolumeDown),
    (7, TouchAction::GameMode),
    (8, TouchAction::VoiceAssistant),
];
const L37: &[(u8, TouchAction)] = &[
    (1, TouchAction::Nothing),
    (2, TouchAction::PlayPause),
    (3, TouchAction::PreviousTrack),
    (4, TouchAction::NextTrack),
    (6, TouchAction::GameMode),
    (7, TouchAction::VoiceAssistant),
];
const L38: &[(u8, TouchAction)] = &[
    (1, TouchAction::PlayPause),
    (2, TouchAction::PreviousTrack),
    (3, TouchAction::NextTrack),
    (4, TouchAction::VolumeUp),
    (5, TouchAction::VolumeDown),
    (6, TouchAction::GameMode),
    (7, TouchAction::VoiceAssistant),
];
const L39: &[(u8, TouchAction)] = &[
    (2, TouchAction::GameMode),
    (3, TouchAction::VoiceAssistant),
    (4, TouchAction::EarTip),
];
const L40: &[(u8, TouchAction)] = &[
    (1, TouchAction::PlayPause),
    (2, TouchAction::PreviousTrack),
    (3, TouchAction::NextTrack),
    (4, TouchAction::VolumeUp),
    (5, TouchAction::VolumeDown),
    (6, TouchAction::VoiceAssistant),
    (7, TouchAction::GameMode),
];
const L41: &[(u8, TouchAction)] = &[
    (1, TouchAction::Nothing),
    (2, TouchAction::PlayPause),
    (3, TouchAction::PreviousTrack),
    (4, TouchAction::NextTrack),
    (5, TouchAction::NoiseMode),
    (6, TouchAction::GameSwitch),
    (7, TouchAction::VolumeUp),
    (8, TouchAction::VolumeDown),
    (9, TouchAction::VoiceAssistant),
];
const L42: &[(u8, TouchAction)] = &[
    (1, TouchAction::PlayPause),
    (2, TouchAction::PreviousTrack),
    (3, TouchAction::NextTrack),
    (4, TouchAction::VolumeUp),
    (5, TouchAction::VolumeDown),
    (7, TouchAction::GameMode),
    (8, TouchAction::VoiceAssistant),
];
const L43: &[(u8, TouchAction)] = &[
    (1, TouchAction::PlayPause),
    (2, TouchAction::PreviousTrack),
    (3, TouchAction::NextTrack),
    (4, TouchAction::VolumeUp),
    (5, TouchAction::VolumeDown),
    (7, TouchAction::SceneMode),
    (8, TouchAction::VoiceAssistant),
];
const L44: &[(u8, TouchAction)] = &[
    (1, TouchAction::Nothing),
    (2, TouchAction::PlayPause),
    (3, TouchAction::PreviousTrack),
    (4, TouchAction::NextTrack),
    (5, TouchAction::VolumeUp),
    (6, TouchAction::VolumeDown),
    (7, TouchAction::SceneMode),
    (8, TouchAction::VoiceAssistant),
];
const L45: &[(u8, TouchAction)] = &[
    (1, TouchAction::PreviousTrack),
    (2, TouchAction::NextTrack),
    (3, TouchAction::VolumeUp),
    (4, TouchAction::VolumeDown),
    (5, TouchAction::NoiseMode),
    (6, TouchAction::GameMode),
    (7, TouchAction::VoiceAssistant),
];
const L46: &[(u8, TouchAction)] = &[
    (1, TouchAction::Nothing),
    (2, TouchAction::PlayPause),
    (3, TouchAction::PreviousTrack),
    (4, TouchAction::NextTrack),
    (5, TouchAction::VolumeUp),
    (6, TouchAction::VolumeDown),
    (7, TouchAction::NoiseMode),
    (8, TouchAction::SceneMode),
    (9, TouchAction::VoiceAssistant),
];
const L47: &[(u8, TouchAction)] = &[(1, TouchAction::Nothing)];
const L48: &[(u8, TouchAction)] = &[
    (1, TouchAction::PreviousTrack),
    (2, TouchAction::NextTrack),
    (3, TouchAction::VolumeUp),
    (4, TouchAction::VolumeDown),
    (5, TouchAction::NoiseMode),
    (6, TouchAction::SceneMode),
    (7, TouchAction::VoiceAssistant),
];
const L49: &[(u8, TouchAction)] = &[
    (1, TouchAction::PlayPause),
    (2, TouchAction::ConnectionMode),
    (3, TouchAction::SceneMode),
];
const L50: &[(u8, TouchAction)] = &[
    (1, TouchAction::Translation),
    (2, TouchAction::PlayPause),
    (3, TouchAction::PreviousTrack),
    (4, TouchAction::NextTrack),
    (5, TouchAction::VolumeUp),
    (6, TouchAction::VolumeDown),
    (7, TouchAction::GameMode),
    (8, TouchAction::VoiceAssistant),
];
const L51: &[(u8, TouchAction)] = &[
    (1, TouchAction::Nothing),
    (2, TouchAction::Translation),
    (3, TouchAction::PlayPause),
    (4, TouchAction::PreviousTrack),
    (5, TouchAction::NextTrack),
    (6, TouchAction::VolumeUp),
    (7, TouchAction::VolumeDown),
    (8, TouchAction::GameMode),
    (9, TouchAction::VoiceAssistant),
];
const L52: &[(u8, TouchAction)] = &[
    (1, TouchAction::Nothing),
    (2, TouchAction::Translation),
    (3, TouchAction::PlayPause),
    (4, TouchAction::PreviousTrack),
    (5, TouchAction::NextTrack),
    (6, TouchAction::VolumeUp),
    (7, TouchAction::VolumeDown),
    (9, TouchAction::SceneMode),
    (10, TouchAction::VoiceAssistant),
];
const L53: &[(u8, TouchAction)] = &[
    (1, TouchAction::Nothing),
    (2, TouchAction::PlayPause),
    (3, TouchAction::PreviousTrack),
    (4, TouchAction::NextTrack),
    (6, TouchAction::VolumeUp),
    (7, TouchAction::VolumeDown),
    (8, TouchAction::VoiceAssistant),
];
const L54: &[(u8, TouchAction)] = &[
    (1, TouchAction::Nothing),
    (2, TouchAction::VoiceAssistant),
    (3, TouchAction::Photo),
];
const L55: &[(u8, TouchAction)] = &[
    (1, TouchAction::PlayPause),
    (2, TouchAction::SceneMode),
    (3, TouchAction::BluetoothMode),
];
const L56: &[(u8, TouchAction)] = &[
    (1, TouchAction::Nothing),
    (2, TouchAction::PlayPause),
    (3, TouchAction::PreviousTrack),
    (4, TouchAction::NextTrack),
    (5, TouchAction::GameMode),
    (6, TouchAction::VolumeUp),
    (7, TouchAction::VolumeDown),
    (8, TouchAction::VoiceAssistant),
    (9, TouchAction::Photo),
];
const L57: &[(u8, TouchAction)] = &[
    (1, TouchAction::Nothing),
    (2, TouchAction::AiAssistant),
    (3, TouchAction::PlayPause),
    (4, TouchAction::PreviousTrack),
    (5, TouchAction::NextTrack),
    (6, TouchAction::Volume),
    (7, TouchAction::NoiseMode),
    (8, TouchAction::SceneMode),
    (9, TouchAction::VoiceAssistant),
];
const L58: &[(u8, TouchAction)] = &[
    (1, TouchAction::Nothing),
    (2, TouchAction::PlayPause),
    (3, TouchAction::PreviousTrack),
    (4, TouchAction::NextTrack),
    (5, TouchAction::GameMode),
    (6, TouchAction::VoiceAssistant),
    (7, TouchAction::VolumeUp),
    (8, TouchAction::VolumeDown),
    (9, TouchAction::Photo),
];
const L59: &[(u8, TouchAction)] = &[
    (1, TouchAction::Nothing),
    (2, TouchAction::PlayPause),
    (3, TouchAction::PreviousTrack),
    (4, TouchAction::NextTrack),
    (5, TouchAction::SceneMode),
    (6, TouchAction::NoiseMode),
    (7, TouchAction::VolumeUp),
    (8, TouchAction::VolumeDown),
    (9, TouchAction::AiAssistant),
];
const L60: &[(u8, TouchAction)] = &[
    (1, TouchAction::PlayPause),
    (2, TouchAction::PreviousTrack),
    (3, TouchAction::NextTrack),
    (4, TouchAction::VolumeUp),
    (5, TouchAction::VolumeDown),
    (6, TouchAction::SceneMode),
    (7, TouchAction::VoiceAssistant),
];
const L61: &[(u8, TouchAction)] = &[
    (1, TouchAction::PlayPause),
    (2, TouchAction::PreviousTrack),
    (3, TouchAction::NextTrack),
    (4, TouchAction::GameMode),
    (5, TouchAction::Photo),
];
const L62: &[(u8, TouchAction)] = &[
    (1, TouchAction::PlayPause),
    (2, TouchAction::ModeSelect),
    (3, TouchAction::SoundEffect),
];
const L63: &[(u8, TouchAction)] = &[
    (1, TouchAction::Nothing),
    (2, TouchAction::PreviousTrack),
    (3, TouchAction::NextTrack),
    (4, TouchAction::VolumeUp),
    (5, TouchAction::VolumeDown),
    (7, TouchAction::SceneMode),
    (8, TouchAction::VoiceAssistant),
];
const L64: &[(u8, TouchAction)] = &[
    (1, TouchAction::Nothing),
    (2, TouchAction::PlayPause),
    (3, TouchAction::PreviousTrack),
    (4, TouchAction::NextTrack),
    (5, TouchAction::SceneMode),
    (7, TouchAction::VolumeUp),
    (8, TouchAction::VolumeDown),
    (9, TouchAction::AiAssistant),
];
const L65: &[(u8, TouchAction)] = &[
    (1, TouchAction::Nothing),
    (2, TouchAction::PlayPause),
    (3, TouchAction::PreviousTrack),
    (4, TouchAction::NextTrack),
    (5, TouchAction::VolumeUp),
    (6, TouchAction::VolumeDown),
    (7, TouchAction::VoiceAssistant),
    (8, TouchAction::GameMode),
];
const L66: &[(u8, TouchAction)] = &[
    (1, TouchAction::PlayPause),
    (2, TouchAction::BluetoothMode),
    (3, TouchAction::SayBattery),
];
const L67: &[(u8, TouchAction)] = &[
    (1, TouchAction::Nothing),
    (2, TouchAction::PlayPause),
    (3, TouchAction::PreviousTrack),
    (4, TouchAction::NextTrack),
    (5, TouchAction::SceneMode),
    (6, TouchAction::VolumeUp),
    (7, TouchAction::VolumeDown),
    (8, TouchAction::AiAssistant),
];
const L68: &[(u8, TouchAction)] = &[
    (1, TouchAction::PlayPause),
    (2, TouchAction::Equalizer),
    (3, TouchAction::NextTrack),
];
const L69: &[(u8, TouchAction)] = &[
    (1, TouchAction::SceneMode),
    (2, TouchAction::ConnectionMode),
    (3, TouchAction::LightEffect),
];
const L70: &[(u8, TouchAction)] = &[
    (1, TouchAction::PlayPause),
    (2, TouchAction::Equalizer),
    (3, TouchAction::NoiseMode),
];
const L71: &[(u8, TouchAction)] = &[
    (1, TouchAction::Nothing),
    (2, TouchAction::PlayPause),
    (3, TouchAction::PreviousTrack),
    (4, TouchAction::NextTrack),
    (5, TouchAction::NoiseMode),
    (6, TouchAction::SceneMode),
    (7, TouchAction::VoiceAssistant),
];
const L72: &[(u8, TouchAction)] = &[
    (1, TouchAction::SlideVolumeOff),
    (2, TouchAction::SlideVolumeOn),
];
const L73: &[(u8, TouchAction)] = &[(1, TouchAction::NoiseMode), (2, TouchAction::SceneMode)];
const L74: &[(u8, TouchAction)] = &[
    (1, TouchAction::SceneMode),
    (2, TouchAction::VoiceAssistant),
    (3, TouchAction::Transparency),
];
const L75: &[(u8, TouchAction)] = &[
    (1, TouchAction::Nothing),
    (2, TouchAction::PlayPause),
    (3, TouchAction::PreviousTrack),
    (4, TouchAction::NextTrack),
    (5, TouchAction::VolumeUp),
    (6, TouchAction::VolumeDown),
    (8, TouchAction::SceneMode),
    (9, TouchAction::AiAssistant),
];
const L76: &[(u8, TouchAction)] = &[(2, TouchAction::MusicGameDolby)];
const L77: &[(u8, TouchAction)] = &[(1, TouchAction::Nothing), (3, TouchAction::SceneMode)];
const L78: &[(u8, TouchAction)] = &[
    (1, TouchAction::Nothing),
    (2, TouchAction::PlayPause),
    (3, TouchAction::PreviousTrack),
    (4, TouchAction::NextTrack),
    (5, TouchAction::VolumeUp),
    (6, TouchAction::VolumeDown),
    (7, TouchAction::GameSwitch),
    (8, TouchAction::AiAssistant),
];
const L79: &[(u8, TouchAction)] = &[
    (1, TouchAction::Nothing),
    (2, TouchAction::PlayPause),
    (3, TouchAction::PreviousTrack),
    (4, TouchAction::NextTrack),
    (5, TouchAction::VolumeUp),
    (6, TouchAction::VolumeDown),
    (7, TouchAction::SceneMode),
    (9, TouchAction::AiAssistant),
];
const L80: &[(u8, TouchAction)] = &[
    (1, TouchAction::SceneMode),
    (2, TouchAction::VoiceAssistant),
];
const L81: &[(u8, TouchAction)] = &[
    (1, TouchAction::Nothing),
    (2, TouchAction::PlayPause),
    (3, TouchAction::PreviousTrack),
    (4, TouchAction::NextTrack),
    (5, TouchAction::VolumeUp),
    (6, TouchAction::VolumeDown),
    (8, TouchAction::GameMode),
    (9, TouchAction::AiAssistant),
];
const L82: &[(u8, TouchAction)] = &[
    (1, TouchAction::Nothing),
    (2, TouchAction::PlayPause),
    (3, TouchAction::PreviousTrack),
    (4, TouchAction::NextTrack),
    (6, TouchAction::VolumeUp),
    (7, TouchAction::VolumeDown),
    (8, TouchAction::AiAssistant),
];
const L83: &[(u8, TouchAction)] = &[
    (1, TouchAction::Nothing),
    (2, TouchAction::PlayPause),
    (3, TouchAction::PreviousTrack),
    (4, TouchAction::NextTrack),
    (6, TouchAction::SceneMode),
    (7, TouchAction::AiAssistant),
];
const L84: &[(u8, TouchAction)] = &[
    (1, TouchAction::Nothing),
    (2, TouchAction::PlayPause),
    (3, TouchAction::PreviousTrack),
    (4, TouchAction::NextTrack),
];

const fn row(gesture: Gesture, actions: &'static [(u8, TouchAction)]) -> TouchRow {
    TouchRow { gesture, actions }
}

/// The gestures of each group.
const GROUPS: &[(u8, &[TouchRow])] = &[
    (
        1,
        &[row(Gesture::LeftDouble, L0), row(Gesture::RightDouble, L1)],
    ),
    (
        2,
        &[row(Gesture::LeftDouble, L2), row(Gesture::RightDouble, L3)],
    ),
    (
        3,
        &[row(Gesture::LeftDouble, L4), row(Gesture::RightDouble, L5)],
    ),
    (
        4,
        &[row(Gesture::LeftDouble, L6), row(Gesture::RightDouble, L7)],
    ),
    (
        5,
        &[
            row(Gesture::LeftDouble, L8),
            row(Gesture::LeftTriple, L8),
            row(Gesture::RightDouble, L9),
            row(Gesture::RightTriple, L9),
        ],
    ),
    (
        6,
        &[
            row(Gesture::LeftDouble, L10),
            row(Gesture::LeftTriple, L10),
            row(Gesture::RightDouble, L11),
            row(Gesture::RightTriple, L11),
        ],
    ),
    (
        7,
        &[
            row(Gesture::LeftDouble, L12),
            row(Gesture::LeftTriple, L13),
            row(Gesture::RightDouble, L12),
            row(Gesture::RightTriple, L13),
        ],
    ),
    (
        8,
        &[
            row(Gesture::LeftDouble, L14),
            row(Gesture::LeftTriple, L14),
            row(Gesture::RightDouble, L15),
            row(Gesture::RightTriple, L15),
        ],
    ),
    (
        9,
        &[
            row(Gesture::LeftDouble, L16),
            row(Gesture::LeftTriple, L16),
            row(Gesture::RightDouble, L17),
            row(Gesture::RightTriple, L17),
        ],
    ),
    (10, &[row(Gesture::Double, L18), row(Gesture::Triple, L18)]),
    (
        11,
        &[
            row(Gesture::LeftDouble, L19),
            row(Gesture::LeftTriple, L19),
            row(Gesture::RightDouble, L20),
            row(Gesture::RightTriple, L20),
        ],
    ),
    (
        12,
        &[
            row(Gesture::Double, L21),
            row(Gesture::Triple, L21),
            row(Gesture::Long, L21),
            row(Gesture::CallOnlyDouble, L22),
            row(Gesture::CallOnlyTriple, L22),
            row(Gesture::CallOnlyLongS201, L22),
        ],
    ),
    (
        13,
        &[
            row(Gesture::LeftDouble, L23),
            row(Gesture::LeftTriple, L23),
            row(Gesture::LeftLong, L23),
            row(Gesture::RightDouble, L23),
            row(Gesture::RightTriple, L23),
            row(Gesture::RightLong, L23),
        ],
    ),
    (
        14,
        &[
            row(Gesture::LeftDouble, L24),
            row(Gesture::LeftTriple, L24),
            row(Gesture::RightDouble, L24),
            row(Gesture::RightTriple, L24),
        ],
    ),
    (15, &[row(Gesture::Single, L25)]),
    (
        16,
        &[
            row(Gesture::Single, L26),
            row(Gesture::Double, L27),
            row(Gesture::Long, L28),
        ],
    ),
    (
        18,
        &[
            row(Gesture::LeftDouble, L29),
            row(Gesture::LeftTriple, L29),
            row(Gesture::RightDouble, L30),
            row(Gesture::RightTriple, L30),
        ],
    ),
    (
        19,
        &[
            row(Gesture::LeftDouble, L31),
            row(Gesture::LeftTriple, L31),
            row(Gesture::LeftLong, L31),
            row(Gesture::RightDouble, L31),
            row(Gesture::RightTriple, L31),
            row(Gesture::RightLong, L31),
        ],
    ),
    (
        20,
        &[
            row(Gesture::LeftDouble, L32),
            row(Gesture::LeftTriple, L32),
            row(Gesture::LeftLong, L32),
            row(Gesture::RightDouble, L32),
            row(Gesture::RightTriple, L32),
            row(Gesture::RightLong, L32),
        ],
    ),
    (
        21,
        &[
            row(Gesture::LeftDouble, L29),
            row(Gesture::LeftTriple, L29),
            row(Gesture::RightDouble, L30),
            row(Gesture::RightTriple, L30),
        ],
    ),
    (
        22,
        &[
            row(Gesture::LeftDouble, L33),
            row(Gesture::LeftTriple, L33),
            row(Gesture::RightDouble, L34),
            row(Gesture::RightTriple, L34),
        ],
    ),
    (
        23,
        &[
            row(Gesture::LeftDouble, L35),
            row(Gesture::LeftTriple, L35),
            row(Gesture::RightDouble, L35),
            row(Gesture::RightTriple, L35),
        ],
    ),
    (
        24,
        &[
            row(Gesture::LeftDouble, L36),
            row(Gesture::LeftTriple, L36),
            row(Gesture::LeftLong, L36),
            row(Gesture::RightDouble, L36),
            row(Gesture::RightTriple, L36),
            row(Gesture::RightLong, L36),
        ],
    ),
    (
        25,
        &[
            row(Gesture::LeftDouble, L37),
            row(Gesture::LeftTriple, L37),
            row(Gesture::RightDouble, L37),
            row(Gesture::RightTriple, L37),
        ],
    ),
    (
        27,
        &[
            row(Gesture::LeftDouble, L38),
            row(Gesture::LeftTriple, L38),
            row(Gesture::RightDouble, L38),
            row(Gesture::RightTriple, L38),
        ],
    ),
    (28, &[row(Gesture::Double, L39), row(Gesture::Single, L39)]),
    (
        29,
        &[
            row(Gesture::LeftDouble, L40),
            row(Gesture::LeftTriple, L40),
            row(Gesture::LeftLong, L40),
            row(Gesture::RightDouble, L40),
            row(Gesture::RightTriple, L40),
            row(Gesture::RightLong, L40),
        ],
    ),
    (
        30,
        &[
            row(Gesture::LeftDouble, L41),
            row(Gesture::LeftTriple, L41),
            row(Gesture::LeftLong, L41),
            row(Gesture::RightDouble, L41),
            row(Gesture::RightTriple, L41),
            row(Gesture::RightLong, L41),
        ],
    ),
    (
        32,
        &[
            row(Gesture::LeftDouble, L42),
            row(Gesture::LeftTriple, L42),
            row(Gesture::LeftLong, L42),
            row(Gesture::RightDouble, L42),
            row(Gesture::RightTriple, L42),
            row(Gesture::RightLong, L42),
        ],
    ),
    (
        33,
        &[
            row(Gesture::LeftDouble, L42),
            row(Gesture::LeftTriple, L42),
            row(Gesture::RightDouble, L42),
            row(Gesture::RightTriple, L42),
        ],
    ),
    (
        34,
        &[
            row(Gesture::LeftDouble, L43),
            row(Gesture::LeftTriple, L43),
            row(Gesture::RightDouble, L43),
            row(Gesture::RightTriple, L43),
        ],
    ),
    (
        36,
        &[
            row(Gesture::LeftDouble, L31),
            row(Gesture::LeftTriple, L31),
            row(Gesture::LeftLong, L31),
            row(Gesture::RightDouble, L31),
            row(Gesture::RightTriple, L31),
            row(Gesture::RightLong, L31),
        ],
    ),
    (
        37,
        &[
            row(Gesture::LeftDouble, L37),
            row(Gesture::LeftTriple, L37),
            row(Gesture::LeftLong, L37),
            row(Gesture::RightDouble, L37),
            row(Gesture::RightTriple, L37),
            row(Gesture::RightLong, L37),
        ],
    ),
    (
        38,
        &[
            row(Gesture::LeftDouble, L44),
            row(Gesture::LeftTriple, L44),
            row(Gesture::LeftLong, L44),
            row(Gesture::RightDouble, L44),
            row(Gesture::RightTriple, L44),
            row(Gesture::RightLong, L44),
        ],
    ),
    (
        40,
        &[
            row(Gesture::LeftDouble, L45),
            row(Gesture::LeftTriple, L45),
            row(Gesture::RightDouble, L45),
            row(Gesture::RightTriple, L45),
        ],
    ),
    (
        41,
        &[
            row(Gesture::LeftDouble, L46),
            row(Gesture::LeftTriple, L46),
            row(Gesture::LeftLong, L46),
            row(Gesture::RightDouble, L46),
            row(Gesture::RightTriple, L46),
            row(Gesture::RightLong, L46),
        ],
    ),
    (43, &[row(Gesture::Single, L47)]),
    (
        44,
        &[
            row(Gesture::LeftDouble, L36),
            row(Gesture::LeftTriple, L36),
            row(Gesture::RightDouble, L36),
            row(Gesture::RightTriple, L36),
        ],
    ),
    (
        45,
        &[
            row(Gesture::LeftDouble, L48),
            row(Gesture::LeftTriple, L48),
            row(Gesture::LeftLong, L48),
            row(Gesture::RightDouble, L48),
            row(Gesture::RightTriple, L48),
            row(Gesture::RightLong, L48),
        ],
    ),
    (
        46,
        &[
            row(Gesture::LeftDouble, L46),
            row(Gesture::LeftTriple, L46),
            row(Gesture::RightDouble, L46),
            row(Gesture::RightTriple, L46),
        ],
    ),
    (
        47,
        &[
            row(Gesture::Double, L49),
            row(Gesture::Triple, L49),
            row(Gesture::Single, L49),
        ],
    ),
    (
        50,
        &[
            row(Gesture::LeftDouble, L50),
            row(Gesture::LeftTriple, L50),
            row(Gesture::RightDouble, L50),
            row(Gesture::RightTriple, L50),
        ],
    ),
    (
        51,
        &[
            row(Gesture::LeftDouble, L51),
            row(Gesture::LeftTriple, L51),
            row(Gesture::RightDouble, L51),
            row(Gesture::RightTriple, L51),
        ],
    ),
    (
        52,
        &[
            row(Gesture::LeftDouble, L52),
            row(Gesture::LeftTriple, L52),
            row(Gesture::LeftLong, L52),
            row(Gesture::RightDouble, L52),
            row(Gesture::RightTriple, L52),
            row(Gesture::RightLong, L52),
        ],
    ),
    (
        53,
        &[
            row(Gesture::LeftDouble, L53),
            row(Gesture::LeftTriple, L53),
            row(Gesture::LeftLong, L53),
            row(Gesture::RightDouble, L53),
            row(Gesture::RightTriple, L53),
            row(Gesture::RightLong, L53),
        ],
    ),
    (54, &[row(Gesture::Double, L54)]),
    (
        55,
        &[
            row(Gesture::Double, L55),
            row(Gesture::Triple, L55),
            row(Gesture::Single, L55),
        ],
    ),
    (
        56,
        &[
            row(Gesture::LeftDouble, L56),
            row(Gesture::LeftTriple, L56),
            row(Gesture::RightDouble, L56),
            row(Gesture::RightTriple, L56),
        ],
    ),
    (
        57,
        &[
            row(Gesture::LeftDouble, L57),
            row(Gesture::LeftTriple, L57),
            row(Gesture::RightDouble, L57),
            row(Gesture::RightTriple, L57),
        ],
    ),
    (
        58,
        &[
            row(Gesture::LeftDouble, L58),
            row(Gesture::LeftTriple, L58),
            row(Gesture::RightDouble, L58),
            row(Gesture::RightTriple, L58),
        ],
    ),
    (
        59,
        &[
            row(Gesture::LeftDouble, L59),
            row(Gesture::LeftTriple, L59),
            row(Gesture::RightDouble, L59),
            row(Gesture::RightTriple, L59),
        ],
    ),
    (
        60,
        &[
            row(Gesture::LeftDouble, L60),
            row(Gesture::LeftTriple, L60),
            row(Gesture::LeftLong, L60),
            row(Gesture::RightDouble, L60),
            row(Gesture::RightTriple, L60),
            row(Gesture::RightLong, L60),
        ],
    ),
    (
        61,
        &[
            row(Gesture::LeftDouble, L24),
            row(Gesture::LeftTriple, L24),
            row(Gesture::RightDouble, L61),
            row(Gesture::RightTriple, L24),
        ],
    ),
    (
        62,
        &[
            row(Gesture::Double, L62),
            row(Gesture::Triple, L62),
            row(Gesture::Single, L62),
        ],
    ),
    (
        63,
        &[
            row(Gesture::LeftDouble, L63),
            row(Gesture::LeftTriple, L63),
            row(Gesture::LeftLong, L63),
            row(Gesture::RightDouble, L63),
            row(Gesture::RightTriple, L63),
            row(Gesture::RightLong, L63),
        ],
    ),
    (
        65,
        &[
            row(Gesture::LeftSingle, L64),
            row(Gesture::LeftDouble, L64),
            row(Gesture::LeftTriple, L64),
            row(Gesture::LeftLong, L64),
            row(Gesture::RightSingle, L64),
            row(Gesture::RightDouble, L64),
            row(Gesture::RightTriple, L64),
            row(Gesture::RightLong, L64),
        ],
    ),
    (
        66,
        &[
            row(Gesture::LeftDouble, L65),
            row(Gesture::LeftTriple, L65),
            row(Gesture::LeftLong, L65),
            row(Gesture::RightDouble, L65),
            row(Gesture::RightTriple, L65),
            row(Gesture::RightLong, L65),
        ],
    ),
    (
        67,
        &[
            row(Gesture::Double, L66),
            row(Gesture::Triple, L66),
            row(Gesture::Single, L66),
        ],
    ),
    (
        68,
        &[
            row(Gesture::LeftDouble, L67),
            row(Gesture::LeftTriple, L67),
            row(Gesture::LeftLong, L67),
            row(Gesture::RightDouble, L67),
            row(Gesture::RightTriple, L67),
            row(Gesture::RightLong, L67),
        ],
    ),
    (
        69,
        &[
            row(Gesture::LeftDouble, L68),
            row(Gesture::LeftTriple, L68),
            row(Gesture::RightDouble, L68),
            row(Gesture::RightTriple, L68),
        ],
    ),
    (
        70,
        &[
            row(Gesture::Double, L69),
            row(Gesture::Triple, L69),
            row(Gesture::Single, L69),
        ],
    ),
    (
        73,
        &[
            row(Gesture::LeftDouble, L44),
            row(Gesture::LeftTriple, L44),
            row(Gesture::RightDouble, L44),
            row(Gesture::RightTriple, L44),
        ],
    ),
    (
        74,
        &[
            row(Gesture::LeftDouble, L70),
            row(Gesture::LeftTriple, L70),
            row(Gesture::RightDouble, L70),
            row(Gesture::RightTriple, L70),
        ],
    ),
    (
        75,
        &[
            row(Gesture::LeftDouble, L36),
            row(Gesture::LeftTriple, L36),
            row(Gesture::RightDouble, L36),
            row(Gesture::RightTriple, L36),
        ],
    ),
    (
        76,
        &[
            row(Gesture::LeftSingle, L46),
            row(Gesture::LeftDouble, L46),
            row(Gesture::LeftTriple, L46),
            row(Gesture::LeftLong, L46),
            row(Gesture::RightSingle, L46),
            row(Gesture::RightDouble, L46),
            row(Gesture::RightTriple, L46),
            row(Gesture::RightLong, L46),
        ],
    ),
    (77, &[row(Gesture::Single, L47), row(Gesture::Double, L47)]),
    (
        78,
        &[
            row(Gesture::LeftSingle, L71),
            row(Gesture::LeftDouble, L71),
            row(Gesture::LeftTriple, L71),
            row(Gesture::LeftLong, L71),
            row(Gesture::LeftSlide, L72),
            row(Gesture::RightSingle, L71),
            row(Gesture::RightDouble, L71),
            row(Gesture::RightTriple, L71),
            row(Gesture::RightLong, L71),
            row(Gesture::RightSlide, L72),
        ],
    ),
    (79, &[row(Gesture::Single, L73), row(Gesture::Double, L73)]),
    (80, &[row(Gesture::Double, L74), row(Gesture::Triple, L74)]),
    (
        81,
        &[
            row(Gesture::LeftDouble, L75),
            row(Gesture::LeftTriple, L75),
            row(Gesture::LeftLong, L75),
            row(Gesture::RightDouble, L75),
            row(Gesture::RightTriple, L75),
            row(Gesture::RightLong, L75),
        ],
    ),
    (82, &[row(Gesture::Single, L76), row(Gesture::Double, L76)]),
    (83, &[row(Gesture::Single, L77), row(Gesture::Double, L77)]),
    (
        84,
        &[
            row(Gesture::LeftDouble, L78),
            row(Gesture::LeftTriple, L78),
            row(Gesture::RightDouble, L78),
            row(Gesture::RightTriple, L78),
        ],
    ),
    (
        86,
        &[
            row(Gesture::LeftDouble, L79),
            row(Gesture::LeftTriple, L79),
            row(Gesture::LeftLong, L79),
            row(Gesture::RightDouble, L79),
            row(Gesture::RightTriple, L79),
            row(Gesture::RightLong, L79),
        ],
    ),
    (87, &[row(Gesture::Single, L47)]),
    (
        88,
        &[
            row(Gesture::LeftDouble, L78),
            row(Gesture::LeftTriple, L78),
            row(Gesture::LeftLong, L78),
            row(Gesture::RightDouble, L78),
            row(Gesture::RightTriple, L78),
            row(Gesture::RightLong, L78),
        ],
    ),
    (89, &[row(Gesture::Double, L80), row(Gesture::Triple, L80)]),
    (
        90,
        &[
            row(Gesture::Single, L81),
            row(Gesture::Double, L81),
            row(Gesture::Triple, L81),
            row(Gesture::Long, L81),
        ],
    ),
    (
        91,
        &[
            row(Gesture::LeftDouble, L82),
            row(Gesture::LeftTriple, L82),
            row(Gesture::LeftLong, L82),
            row(Gesture::RightDouble, L82),
            row(Gesture::RightTriple, L82),
            row(Gesture::RightLong, L82),
        ],
    ),
    (
        92,
        &[
            row(Gesture::LeftDouble, L81),
            row(Gesture::LeftTriple, L81),
            row(Gesture::LeftLong, L81),
            row(Gesture::RightDouble, L81),
            row(Gesture::RightTriple, L81),
            row(Gesture::RightLong, L81),
        ],
    ),
    (
        96,
        &[
            row(Gesture::LeftSingle, L83),
            row(Gesture::LeftDouble, L83),
            row(Gesture::LeftTriple, L83),
            row(Gesture::LeftLong, L83),
            row(Gesture::LeftSlide, L72),
            row(Gesture::RightSingle, L83),
            row(Gesture::RightDouble, L83),
            row(Gesture::RightTriple, L83),
            row(Gesture::RightLong, L83),
            row(Gesture::RightSlide, L72),
        ],
    ),
    (
        97,
        &[
            row(Gesture::LeftSingle, L84),
            row(Gesture::LeftDouble, L84),
            row(Gesture::LeftTriple, L84),
            row(Gesture::LeftLong, L84),
            row(Gesture::LeftSlide, L72),
            row(Gesture::RightSingle, L84),
            row(Gesture::RightDouble, L84),
            row(Gesture::RightTriple, L84),
            row(Gesture::RightLong, L84),
            row(Gesture::RightSlide, L72),
        ],
    ),
];

/// The gestures of group `group`, or `None` for one the app fills from a list of the model's own, and for a number we do not
/// know.
#[must_use]
pub fn group(group: u8) -> Option<&'static [TouchRow]> {
    GROUPS
        .iter()
        .find(|(id, _)| *id == group)
        .map(|(_, rows)| *rows)
}
