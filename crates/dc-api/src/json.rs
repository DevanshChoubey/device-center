//! Devices as JSON, for `dcx --json`. The format is described in `docs/json.md`.
//!
//! Every reading says what it is: a value with how current it is, unsupported with the reason, or
//! an error (rules A1, A2). None is ever null or left out because it is unknown. No Bluetooth
//! address is in the output. The words are written out here, so a renamed type or a new sentence
//! elsewhere does not change the format; a change of what exists here needs a new [`FORMAT`].

use dc_core::{
    Battery, Brand, DeviceClass, DeviceId, Freshness, LinkState, Part, ReadError, Reading,
    Timestamp, WriteState,
};
use serde_json::{Map, Value, json};

use crate::airpods::{AirpodsReadings, NoiseMode as AirpodsNoiseMode, Placement};
use crate::bose::{AnrMode, AudioMode, BoseReadings, Cnc, EqBand, Language, SpatialMode};
use crate::cambridge::{CambridgeReadings, NoiseControl as CambridgeNoise};
use crate::edifier::{EdifierReadings, NoiseMode as EdifierNoiseMode};
use crate::huawei::{self, HuaweiReadings};
use crate::jabra::{
    EqPreset as JabraEqPreset, Equalizer as JabraEqualizer, HearThroughLevel, JabraReadings,
    NoiseMode as JabraNoiseMode,
};
use crate::nothing::{
    EnhancedBass, NothingAction, NothingControl, NothingCurve, NothingEq, NothingGesture,
    NothingHosts, NothingNoise, NothingPress, NothingReadings,
};
use crate::oppo::{AncLevel, OppoEqPreset, OppoReadings};
use crate::peripherals::{
    Charge, Kind, Level, Peripheral, PeripheralBattery, Source, SystemStatus,
};
use crate::pixel::{EqBands, NoiseMode, PixelEqPreset, PixelReadings};
use crate::sennheiser::{AntiWind, SennheiserReadings, SoundMode};
use crate::soundcore::{
    AmbientMode, EqState, Flag, Gesture, GestureAction, HearIdKind, NcMode, Press, RefreshRate,
    Side, SoundcoreAutoPowerOff, SoundcoreHost, SoundcoreReadings, TransparencyMode, TransportMode,
    VolumeLimit,
};
use crate::vivo::{
    EqPreset as VivoEqPreset, NoiseLevel as VivoLevel, NoiseMode as VivoNoise, Place,
    TransparencyKind, VivoReadings,
};
use crate::xiaomi::{
    EqPreset as XiaomiEqPreset, Gesture as XiaomiGesture, GestureAction as XiaomiAction,
    GestureKind as XiaomiGestureKind, NoiseControl as XiaomiNoise, XiaomiReadings,
};
use crate::{
    AmbientCustom, AutoPowerOff, ConversationTimeout, DeviceSnapshot, EqPreset, Equalizer,
    GalaxyEq, GalaxyReadings, GfpsReadings, ListeningMode, NcAsmSetting, NoiseControl, NoiseCycle,
    PairedHost, PowerOffTime, Silence, Speak2ChatSensitivity, Speak2ChatTimeout, SpeakToChatConfig,
    TenBandEqualizer, TenBandPreset, TouchAction, TouchHold, WearState,
};

/// The version of the format, in every object printed.
pub const FORMAT: u32 = 1;

/// Every device, without its readings.
pub fn devices(list: &[DeviceSnapshot]) -> String {
    let devices: Vec<Value> = list.iter().map(|s| Value::Object(identity(s))).collect();
    json!({ "format": FORMAT, "devices": devices }).to_string()
}

/// One device with all its readings.
pub fn device(s: &DeviceSnapshot) -> String {
    // A device that stopped answering has no live readings, whoever asks.
    let s = s.shown();
    let mut device = identity(&s);
    device.insert("readings".to_owned(), Value::Object(readings(&s)));
    json!({ "format": FORMAT, "device": device }).to_string()
}

/// A followed device that is no longer paired.
pub fn removed(id: DeviceId) -> String {
    json!({ "format": FORMAT, "removed": id.to_string() }).to_string()
}

/// The batteries of every wireless device: our own (`devices`), then the others (`dcx batteries
/// --json`), and whether the system's list could be read (`None` when it was not asked). On one line.
pub fn batteries(
    devices: &[DeviceSnapshot],
    peripherals: &[Peripheral],
    system: Option<SystemStatus>,
) -> String {
    all_batteries(devices, peripherals, system, true)
}

/// [`batteries`] while nothing reads our devices (`dcx batteries --passive` without the app): what
/// only the app can read of a connected one is the error `app-not-running`.
pub fn batteries_without_app(
    devices: &[DeviceSnapshot],
    peripherals: &[Peripheral],
    system: Option<SystemStatus>,
) -> String {
    all_batteries(devices, peripherals, system, false)
}

/// Why a reading of a connected device is missing while the app does not run.
pub const APP_NOT_RUNNING: &str = "only Device Center can read this, and it is not running";

/// Whether [`APP_NOT_RUNNING`] is why this reading of `s` failed, while nothing reads our devices.
/// Not for a device the app would not read either.
#[must_use]
pub fn needs_app<T>(s: &DeviceSnapshot, r: &Reading<T>) -> bool {
    let failed = match r {
        Reading::Error(e) => *e != ReadError::ModelNotRecognised,
        Reading::Value { .. } | Reading::Unsupported { .. } => false,
    };
    failed && s.model.is_some() && matches!(s.link, LinkState::Connected { .. })
}

fn all_batteries(
    devices: &[DeviceSnapshot],
    peripherals: &[Peripheral],
    system: Option<SystemStatus>,
    app: bool,
) -> String {
    let own = devices.iter().map(|s| own_batteries(s, app));
    let others = peripherals.iter().map(peripheral_batteries);
    let mut all = json!({ "format": FORMAT, "devices": own.chain(others).collect::<Vec<_>>() });
    if let (Some(system), Some(o)) = (system, all.as_object_mut()) {
        let mut status = json!({ "state": system.json() });
        if let (Some(message), Some(status)) = (system.message(), status.as_object_mut()) {
            status.insert("message".to_owned(), json!(message));
        }
        o.insert("system".to_owned(), status);
    }
    all.to_string()
}

fn own_batteries(s: &DeviceSnapshot, app: bool) -> Value {
    // A device that stopped answering has no live readings, whoever asks.
    let s = s.shown();
    let mut o = Map::new();
    o.insert("id".to_owned(), json!(s.id.to_string()));
    // The name the system has, else the model's; neither is a guess.
    if let Some(name) = s.name.as_deref().or(s.model) {
        o.insert("name".to_owned(), json!(name));
    }
    if let Some(class) = s.class {
        o.insert("kind".to_owned(), class.json());
    }
    o.insert("source".to_owned(), json!("bluetooth"));
    o.insert("link".to_owned(), link(&s));
    let parts: Vec<Value> = battery_readings(&s)
        .iter()
        .map(|(part, read)| json!({ "part": part.json(), "reading": beside_app(&s, read, app) }))
        .collect();
    o.insert("parts".to_owned(), Value::Array(parts));
    if let Some(noise) = crate::noise::noise(&s) {
        o.insert("noise".to_owned(), beside_app(&s, &noise, app));
    }
    Value::Object(o)
}

fn app_not_running() -> Value {
    json!({ "state": "error", "error": "app-not-running", "message": APP_NOT_RUNNING })
}

/// A reading of one of our devices, while the app reads them (`app`) or nobody does.
fn beside_app<T: Json>(s: &DeviceSnapshot, r: &Reading<T>, app: bool) -> Value {
    if !app && needs_app(s, r) {
        app_not_running()
    } else {
        reading(r, |v| (v.json(), None))
    }
}

pub(crate) fn peripheral_batteries(p: &Peripheral) -> Value {
    let mut o = Map::new();
    o.insert("id".to_owned(), json!(p.id.to_string()));
    if let Some(name) = &p.name {
        o.insert("name".to_owned(), json!(name));
    }
    o.insert("kind".to_owned(), p.kind.json());
    o.insert("source".to_owned(), p.source.json());
    o.insert("link".to_owned(), link_state(p.link));
    if p.may_be_off() {
        o.insert("may_be_off".to_owned(), json!(true));
    }
    let parts: Vec<Value> = p
        .batteries
        .iter()
        .map(|b| {
            // A headset whose dongle must not be opened (`headsets::Headsets::start_passive`).
            let needs_app =
                matches!(&b.reading, Reading::Unsupported { reason } if reason == APP_NOT_RUNNING);
            let read = if needs_app {
                app_not_running()
            } else {
                reading(&b.reading, |v| (v.json(), None))
            };
            json!({ "part": b.part.json(), "reading": read })
        })
        .collect();
    o.insert("parts".to_owned(), Value::Array(parts));
    Value::Object(o)
}

/// What a device is and its link. A name, model, maker or kind that is not known is left out;
/// `identified` is there, `false`, only while the system has not read what identifies the device.
fn identity(s: &DeviceSnapshot) -> Map<String, Value> {
    let mut o = Map::new();
    let mut add = |key: &str, value: Option<Value>| {
        if let Some(value) = value {
            o.insert(key.to_owned(), value);
        }
    };
    add("id", Some(json!(s.id.to_string())));
    add("name", s.name.as_ref().map(|n| json!(n)));
    add("model", s.model.map(|m| json!(m)));
    // Only while the system has not read what identifies the device (rule A1).
    add("identified", (!s.identified).then_some(Value::Bool(false)));
    add("maker", s.brand.map(|b| b.json()));
    add("kind", s.class.map(|c| c.json()));
    add("link", Some(link(s)));
    o
}

fn ms(t: Timestamp) -> i64 {
    t.as_millis()
}

fn link(s: &DeviceSnapshot) -> Value {
    match (s.link, s.silence) {
        (LinkState::Connected { .. }, Silence::Silent { last_frame }) => {
            json!({ "state": "not-responding", "at_ms": ms(last_frame) })
        }
        (link, _) => link_state(link),
    }
}

fn link_state(link: LinkState) -> Value {
    match link {
        LinkState::Connecting => json!({ "state": "connecting" }),
        LinkState::Connected { since } => json!({ "state": "connected", "at_ms": ms(since) }),
        LinkState::Reconnecting { lost_at } => {
            json!({ "state": "reconnecting", "at_ms": ms(lost_at) })
        }
        LinkState::Lost { at } => json!({ "state": "lost", "at_ms": ms(at) }),
        LinkState::NotConnected { last_seen: None } => json!({ "state": "not-connected" }),
        LinkState::NotConnected { last_seen: Some(t) } => {
            json!({ "state": "not-connected", "at_ms": ms(t) })
        }
    }
}

/// A value as JSON.
pub(crate) trait Json {
    fn json(&self) -> Value;
}

/// The JSON word of every variant. `unknown` is for a variant with a raw code this version does
/// not know: `{"unknown": code}`, never a guess.
macro_rules! words {
    ($($t:ty { $($v:ident: $word:literal),+ $(,)? } $($unknown:ident)?;)+) => {$(
        impl Json for $t {
            fn json(&self) -> Value {
                match self {
                    $(Self::$v => json!($word),)+
                    $(Self::$unknown(raw) => json!({ "unknown": raw }),)?
                }
            }
        }
    )+};
}

words! {
    Brand {
        Sony: "sony", Samsung: "samsung", Google: "google", Nothing: "nothing",
        Soundcore: "soundcore", Bose: "bose", OnePlus: "oneplus", Realme: "realme",
        CambridgeAudio: "cambridge-audio", Xiaomi: "xiaomi", Sennheiser: "sennheiser", Apple: "apple",
        Edifier: "edifier", Oppo: "oppo", Dizo: "dizo",
        Vivo: "vivo", Iqoo: "iqoo", Jbl: "jbl",
        Huawei: "huawei", Honor: "honor",
        Jabra: "jabra",
        Soundpeats: "soundpeats", Truefree: "truefree", Earfun: "earfun", OneMore: "1more", Technics: "technics", Moondrop: "moondrop",
        Motorola: "motorola", Baseus: "baseus", Haylou: "haylou", Qcy: "qcy", Tozo: "tozo",
        Shokz: "shokz", Skullcandy: "skullcandy",
    };
    DeviceClass {
        Headphones: "headphones", Earbuds: "earbuds", Watch: "watch", Band: "band", Ring: "ring",
        Mic: "mic", Other: "other",
    };
    crate::noise::Noise {
        NoiseCancelling: "noise-cancelling", Ambient: "ambient", Transparency: "transparency",
        Adaptive: "adaptive", Wind: "wind", Off: "off",
    };
    Part { Single: "single", Left: "left", Right: "right", Case: "case", FirstEarbud: "earbud_1", SecondEarbud: "earbud_2" };
    Kind {
        Mouse: "mouse", Keyboard: "keyboard", Headset: "headset",
        GameController: "game-controller", Tablet: "tablet", Stylus: "stylus",
        Speaker: "speaker", Phone: "phone", Other: "other",
    };
    SystemStatus {
        NotReadYet: "not-read-yet", Listed: "listed", WithoutService: "without-service",
        ServiceMissing: "service-missing", NotAnswering: "not-answering",
        NotOnThisSystem: "not-on-this-system",
    };
    Source { System: "system", HeadsetDongle: "headset-dongle", InputDevice: "input-device",
        GameController: "game-controller" };
    Level {
        Critical: "critical", Low: "low", Normal: "normal", High: "high", Full: "full",
    };
    crate::sennheiser::Prompts { Off: "off", Tones: "tones", Voice: "voice" };
    crate::sennheiser::TapAction {
        None: "none",
        PlayPause: "play-pause",
        Next: "next-track",
        Previous: "previous-track",
        VolumeUp: "volume-up",
        VolumeDown: "volume-down",
        Transparency: "transparency",
        Assistant: "voice-assistant",
        NoiseCancelling: "noise-cancelling",
        Lock: "lock",
        SoundMode: "sound-mode",
        NoiseMode: "noise-mode",
        BassBoost: "bass-boost"
    };
    crate::sennheiser::TapSensitivity { High: "high", Medium: "medium", Low: "low" };
    crate::sennheiser::NoiseMode {
        NoiseCancelling: "noise-cancelling", Transparency: "transparency", Off: "off",
    };
    ListeningMode {
        NoiseCancelling: "noise-cancelling", Ambient: "ambient", Wind: "wind", Off: "off",
    };
    EqPreset {
        Off: "off", Bright: "bright", Excited: "excited", Mellow: "mellow", Relaxed: "relaxed",
        Vocal: "vocal", TrebleBoost: "treble-boost", BassBoost: "bass-boost", Speech: "speech",
        Manual: "manual", Custom1: "custom-1", Custom2: "custom-2",
    } Unknown;
    TenBandPreset {
        Off: "off", Heavy: "heavy", Clear: "clear", Hard: "hard", Soft: "soft",
        Custom: "custom", User1: "user-1", User2: "user-2",
    } Unknown;
    Speak2ChatSensitivity { Auto: "auto", High: "high", Low: "low" } Unknown;
    Speak2ChatTimeout { Short: "short", Standard: "standard", Long: "long", Off: "off" } Unknown;
    crate::TouchFunction {
        NoiseControl: "noise-control", NoiseControlQuickAccess: "noise-control-quick-access",
        Volume: "volume", Playback: "playback", Nothing: "nothing", Tracks: "tracks",
        QuickAccess: "quick-access", ListeningModeQuickAccess: "listening-mode-quick-access",
        NoiseControlListeningMode: "noise-control-listening-mode",
    } Unknown;
    crate::NcCycle {
        NcAmbientOff: "noise-cancelling-ambient-off", NcAmbient: "noise-cancelling-ambient",
        NcOff: "noise-cancelling-off", AmbientOff: "ambient-off",
    } Unknown;
    PowerOffTime { Min5: "5-min", Min30: "30-min", Hour1: "1-h", Hour3: "3-h", Min15: "15-min" } Unknown;
    WearState {
        Disconnected: "not-connected", Wearing: "in-ear", Idle: "out-of-case", Case: "in-case",
        ClosedCase: "in-closed-case",
    } Unknown;
    NoiseControl {
        Off: "off", NoiseReduction: "noise-cancelling", Ambient: "ambient", Adaptive: "adaptive",
    } Unknown;
    ConversationTimeout { Seconds5: "5-s", Seconds10: "10-s", Seconds15: "15-s" } Unknown;
    GalaxyEq {
        Off: "off", BassBoost: "bass-boost", Soft: "soft", Dynamic: "dynamic", Clear: "clear",
        TrebleBoost: "treble-boost", Custom: "own-curve",
    } Unknown;
    TouchAction {
        VoiceAssistant: "voice-assistant", NoiseControl: "noise-control", Volume: "volume",
        SpotifySpotOn: "spotify", OtherLeft: "other", OtherRight: "other",
    } Unknown;
    crate::AncState {
        Off: "off", Transparency: "transparency", Adaptive: "adaptive",
        NoiseCancelling: "noise-cancelling",
    } Unknown;
    NoiseMode {
        Off: "off", Transparency: "transparency", NoiseCancelling: "noise-cancelling",
        Adaptive: "adaptive",
    };
    CambridgeNoise {
        Off: "off", NoiseCancelling: "noise-cancelling", Transparency: "transparency",
    };
    AntiWind { Off: "off", Max: "max", Auto: "auto" };
    SoundMode { Off: "off", Equalizer: "equalizer", SpeechClarity: "speech_clarity", Personal: "personal" };
    VivoNoise {
        NoiseCancelling: "noise-cancelling", Off: "off", Transparency: "transparency",
    };
    VivoLevel {
        Adaptive: "adaptive", Mild: "mild", Standard: "standard", Deep: "deep", Plane: "plane",
        Metro: "metro", Bus: "bus",
    } Unknown;
    TransparencyKind { Standard: "standard", Voice: "voice" } Unknown;
    VivoEqPreset {
        Standard: "standard", Vocal: "vocal", Bass: "bass", Treble: "treble",
        Audiobook: "audiobook", MasterHiFi: "master-hi-fi",
    } Unknown;
    Place { Worn: "worn", InCase: "in-case", Out: "out" };
    EdifierNoiseMode {
        NoiseCancelling: "noise-cancelling", Ambient: "ambient", Off: "off",
        Deep: "noise-cancelling-deep", Comfort: "noise-cancelling-comfort",
        Light: "noise-cancelling-light", Broadband: "noise-cancelling-broadband",
        Adaptive: "noise-cancelling-adaptive", Wind: "wind",
    };
    crate::edifier::SoundMode { Music: "music", Game: "game", Spatial: "spatial" };
    crate::edifier::EqPreset {
        Classic: "classic", Pop: "pop", Classical: "classical", Rock: "rock", Dynamic: "dynamic",
        Vocal: "vocal", Bass: "bass", Treble: "treble", Custom: "custom",
    };
    crate::edifier::Ldac { Off: "off", Khz48: "48-khz", Khz96: "96-khz" };
    crate::jbl::NoiseMode {
        NoiseCancelling: "noise-cancelling", AmbientAware: "ambient-aware", TalkThru: "talkthru",
        Off: "off",
    };
    crate::jbl::Equalizer {
        Off: "off", Jazz: "jazz", Vocal: "vocal", Bass: "bass", Club: "club", Studio: "studio",
        ExtremeBass: "extreme-bass", Custom: "custom",
    };
    crate::jbl::VoiceAware { Off: "off", Low: "low", Mid: "medium", High: "high" };
    crate::jbl::TouchSet {
        Playback: "playback", NoiseControl: "noise-control", Volume: "volume", Nothing: "nothing",
        Other: "other"
    };
    crate::jbl::SpatialSound { Off: "off", Music: "music", Movie: "movie", Game: "game" };
    huawei::NoiseMode {
        Off: "off", NoiseCancelling: "noise-cancelling", Awareness: "awareness",
    };
    huawei::CancellingLevel {
        Dynamic: "dynamic", Intelligent: "intelligent", Cozy: "cozy", General: "general",
        Moderate: "moderate", Ultra: "ultra",
    } Unknown;
    huawei::AwarenessTime {
        Seconds5: "5-seconds", Seconds10: "10-seconds", Seconds30: "30-seconds",
    } Unknown;
    huawei::TapAction {
        PlayPause: "play-pause", Next: "next-track", Previous: "previous-track",
        Assistant: "voice-assistant", Nothing: "none",
    } Unknown;
    huawei::HoldAction { NoiseControl: "noise-control", Nothing: "none" } Unknown;
    huawei::HoldModes {
        CancellingOff: "noise-cancelling-off", All: "all",
        CancellingAwareness: "noise-cancelling-awareness", OffAwareness: "off-awareness",
    } Unknown;
    huawei::EqPreset {
        Default: "default", Bass: "bass", Treble: "treble", Voice: "voice", Sport: "sport",
        Movie: "movie", Game: "game", Podcast: "podcast", Adaptive: "adaptive",
    } Unknown;
    JabraNoiseMode { Off: "off", HearThrough: "hear-through", Anc: "noise-cancelling" };
    JabraEqPreset {
        Neutral: "neutral", BassBoost: "bass-boost", Smooth: "smooth", Speech: "speech",
        TrebleBoost: "treble-boost", Energize: "energize",
    };
    AirpodsNoiseMode {
        Off: "off", NoiseCancelling: "noise-cancelling", Transparency: "transparency",
        Adaptive: "adaptive",
    };
    Placement {
        InEar: "in-ear", OutOfEar: "out-of-ear", InCase: "in-case", NotConnected: "not-connected",
    };
    XiaomiNoise {
        Off: "off", NoiseCancelling: "noise-cancelling", Transparency: "transparency",
    } Unknown;
    XiaomiEqPreset {
        Standard: "standard", Voice: "voice", Bass: "bass", Treble: "treble",
        BoostVolume: "boost-volume", Custom: "custom", Harman: "harman",
        HarmanMaster: "harman-master", Balanced: "balanced", Classic: "classic",
        Audiophile: "audiophile", LessBass: "less-bass",
    } Unknown;
    XiaomiAction {
        PlayPause: "play-pause", Previous: "previous-track", Next: "next-track",
        VolumeUp: "volume-up", VolumeDown: "volume-down", NoAction: "none",
        VoiceAssistant: "voice-assistant", NoiseControl: "noise-control",
    } Unknown;
    XiaomiGestureKind { Single: "single-tap", Double: "double-tap", Triple: "triple-tap", Hold: "touch-and-hold" };
    PixelEqPreset {
        Default: "default", BassBoost: "bass-boost", BassReducer: "bass-reducer",
        Balanced: "balanced", VocalBoost: "vocal-boost", Clarity: "clarity",
        LastSaved: "last-saved", Custom: "custom",
    };
    OppoEqPreset {
        Balanced: "balanced", DeepBass: "deep-bass", Vocal: "vocal", ClearBass: "clear-bass", Bold: "bold", UltimateSound: "ultimate-sound", HdClarity: "hd-clarity", ThunderingBass: "thundering-bass", Dynaudio: "dynaudio",
        Bass: "bass", BassBoost: "bass-boost", NaturalInspiration: "natural-inspiration", Classic: "classic", DynamicBass: "dynamic-bass", Clear: "clear",
        Vibrant: "vibrant", CrispHighs: "crisp-highs", DynaudioOriginal: "dynaudio-original", DynaudioHighRes: "dynaudio-high-res",
        Default: "default", DynaudioSimpleClear: "dynaudio-simple-clear", DynaudioWarmSoft: "dynaudio-warm-soft",
        Gentle: "gentle", RenoDawn: "reno-dawn", RenoSunriseGlow: "reno-sunrise-glow", RenoPurpleGalaxy: "reno-purple-galaxy", GalacticMonologue: "galactic-monologue",
    } Unknown;
    NothingNoise {
        Off: "off", Transparency: "transparency", NoiseCancelling: "noise-cancelling",
        AncLow: "noise-cancelling-low", AncMid: "noise-cancelling-mid",
        AncHigh: "noise-cancelling-high", AncAdaptive: "noise-cancelling-adaptive",
    };
    NothingEq {
        Balanced: "balanced", Voice: "voice", MoreTreble: "more-treble", MoreBass: "more-bass",
        Custom: "custom", Advanced: "advanced", Dirac: "dirac", Pop: "pop", Rock: "rock",
        Electronic: "electronic", EnhanceVocals: "enhance-vocals", Classical: "classical",
    };
    NothingControl {
        Left: "left", Right: "right", CaseDial: "case-dial",
        CaseDialInCall: "case-dial-in-call", Wheel: "wheel", Button: "button",
    };
    NothingPress {
        Single: "single", Double: "double", Triple: "triple", Hold: "hold",
        DoubleHold: "double-hold", Rotate: "rotate",
    };
    NothingAction {
        None: "none", PlayPause: "play-pause", Previous: "previous-track", Next: "next-track",
        NoiseCycle: "noise-control-cycle", NoiseAncOff: "noise-cancelling-off",
        NoiseTransparencyOff: "transparency-off",
        NoiseAncTransparency: "noise-cancelling-transparency", Assistant: "voice-assistant",
        LowLatency: "low-latency", VolumeUp: "volume-up", VolumeDown: "volume-down",
        Volume: "volume", MuteMic: "mute-microphone", HangUp: "hang-up",
        Spatial: "spatial-audio", MuteMicButton: "mute-microphone", News: "news",
        ChannelHop: "channel-hop", EssentialSpace: "essential-space",
        NextEqPreset: "next-equalizer-preset",
    } Unknown;
    AmbientMode {
        NoiseCancelling: "noise-cancelling", Transparency: "transparency", Normal: "normal",
    } Unknown;
    NcMode {
        Manual: "manual", Adaptive: "adaptive", Transportation: "transportation",
        MultiScene: "multi-scene", Outdoor: "outdoor", Indoor: "indoor",
    } Unknown;
    TransparencyMode { Fully: "full", Vocal: "vocal" } Unknown;
    TransportMode {
        Plane: "plane", Train: "train", Bus: "bus", Car: "car", Transport: "transport",
        Outdoor: "outdoor", Indoor: "indoor",
    } Unknown;
    crate::soundcore::EqPreset {
        SoundcoreSignature: "soundcore-signature", Acoustic: "acoustic",
        BassBooster: "bass-booster", BassReducer: "bass-reducer", Classical: "classical",
        Podcast: "podcast", Dance: "dance", Deep: "deep", Electronic: "electronic", Flat: "flat",
        HipHop: "hip-hop", Jazz: "jazz", Latin: "latin", Lounge: "lounge", Piano: "piano",
        Pop: "pop", RnB: "r-and-b", Rock: "rock", SmallSpeakers: "small-speakers",
        SpokenWord: "spoken-word", TrebleBooster: "treble-booster",
        TrebleReducer: "treble-reducer",
    } Unknown;
    HearIdKind { Initial: "test-result", Custom: "custom", Genre: "genre" } Unknown;
    GestureAction {
        VolumeUp: "volume-up", VolumeDown: "volume-down", Previous: "previous-track",
        Next: "next-track", NoiseControl: "noise-control", VoiceAssistant: "voice-assistant",
        PlayPause: "play-pause", GamingMode: "gaming-mode", NoAction: "none",
    } Unknown;
    crate::oppo::GestureAction {
        None: "none", PlayPause: "play-pause", VoiceAssistant: "voice-assistant",
        PreviousTrack: "previous-track", NextTrack: "next-track",
        NoiseControlCycle: "noise-control-cycle", VolumeUp: "volume-up", VolumeDown: "volume-down",
        GameMode: "game-mode",
    } Unknown;
    RefreshRate { RealTime: "real-time", Seconds10: "10-s", Minute1: "1-min" } Unknown;
    AnrMode { Off: "off", Low: "low", High: "high" } Unknown;
    SpatialMode { Off: "off", Still: "still", Motion: "motion" } Unknown;
    crate::bose::Sidetone { Off: "off", Low: "low", Medium: "medium", High: "high" } Unknown;
    Language {
        EnglishUk: "en-GB", EnglishUs: "en-US", French: "fr", Italian: "it", German: "de",
        SpanishEu: "es-ES", SpanishMx: "es-MX", Portuguese: "pt", Mandarin: "zh", Korean: "ko",
        Russian: "ru", Polish: "pl", Hebrew: "he", Turkish: "tr", Dutch: "nl", Japanese: "ja",
        Cantonese: "yue", Arabic: "ar", Swedish: "sv", Danish: "da", Norwegian: "no",
        Finnish: "fi", Hindi: "hi",
    } Unknown;
}

/// Types written as they are, or by an expression over `self`.
macro_rules! values {
    ($($t:ty: |$v:ident| $json:expr;)+) => {$(
        impl Json for $t {
            fn json(&self) -> Value {
                let $v = self;
                $json
            }
        }
    )+};
}

values! {
    bool: |v| json!(v);
    u8: |v| json!(v);
    i8: |v| json!(v);
    u32: |v| json!(v);
    String: |v| json!(v);
    Battery: |v| match v.charging {
        Some(charging) => json!({ "percent": v.percent.get(), "charging": charging }),
        None => json!({ "percent": v.percent.get() }),
    };
    PeripheralBattery: |v| {
        let mut value = match v.charge {
            Charge::Percent(percent) => json!({ "percent": percent.get() }),
            Charge::Level(level) => json!({ "level": level.json() }),
        };
        if let (Some(charging), Some(o)) = (v.charging, value.as_object_mut()) {
            o.insert("charging".to_owned(), json!(charging));
        }
        value
    };
    NcAsmSetting: |v| json!({
        "mode": v.mode.json(), "ambient_level": v.ambient_level,
        "focus_on_voice": v.focus_on_voice,
    });
    Equalizer: |v| json!({ "preset": v.preset.json(), "bands": v.bands });
    TenBandEqualizer: |v| json!({ "preset": v.preset.json(), "bands": v.bands });
    // 0 lets in the least sound, 4 the most.
    HearThroughLevel: |v| json!(v.get());
    // Gains low band to high, in sixtieths of a decibel; the device keeps no preset name.
    JabraEqualizer: |v| match v {
        JabraEqualizer::Preset(preset) => json!({ "preset": preset.json() }),
        JabraEqualizer::Custom(gains) => json!({ "preset": "custom", "gains": gains }),
    };
    SpeakToChatConfig: |v| json!({
        "sensitivity": v.sensitivity.json(), "duration": v.timeout.json(),
    });
    AutoPowerOff: |v| match v {
        AutoPowerOff::Off => json!("off"),
        AutoPowerOff::WhenTakenOff => json!("when-taken-off"),
        AutoPowerOff::After(time) => json!({ "after": time.json() }),
    };
    PairedHost: |v| json!({ "name": v.name, "connected": v.connected, "playing": v.playing });
    // Most models' cycles cannot hold adaptive, so the key is there only when it is in the cycle.
    crate::CycleSet: |v| {
        let mut set = json!({
            "off": v.off, "ambient": v.ambient, "noise_cancelling": v.anc,
        });
        if v.adaptive && let Some(set) = set.as_object_mut() {
            set.insert("adaptive".to_owned(), json!(true));
        }
        set
    };
    NoiseCycle: |v| json!({ "left": v.left.json(), "right": v.right.json() });
    crate::oppo::CustomPreset: |v| json!({
        "id": v.id, "name": v.name, "selected": v.selected, "min": v.min, "max": v.max,
        "bands": v.bands.iter().map(|b| json!({ "hz": b.hz, "gain": b.gain })).collect::<Vec<_>>(),
    });
    crate::oppo::Host: |v| json!({
        "name": v.name, "state": v.state.json(), "this_device": v.this_device,
        "main_audio": v.main_audio, "playing": v.playing,
    });
    crate::oppo::HostState: |v| match v {
        crate::oppo::HostState::Connected => json!("connected"),
        crate::oppo::HostState::NotConnected => json!("not-connected"),
        crate::oppo::HostState::Unknown(raw) => json!({ "unknown": raw }),
    };
    TouchHold: |v| json!({ "left": v.left.json(), "right": v.right.json() });
    crate::TouchFunctions: |v| json!({ "left": v.left.json(), "right": v.right.json() });
    AmbientCustom: |v| json!({
        "enabled": v.enabled, "left": v.left, "right": v.right, "tone": v.tone,
    });
    crate::pixel::GestureLoop: |v| json!({
        "off": v.off, "transparency": v.aware, "noise_cancelling": v.active,
        "adaptive": v.adaptive,
    });
    crate::pixel::HoldActions: |v| json!({ "left": v.left.json(), "right": v.right.json() });
    crate::pixel::HoldAction: |v| match v {
        crate::pixel::HoldAction::NoiseControl => json!("noise-control"),
        crate::pixel::HoldAction::VoiceAssistant => json!("voice-assistant"),
        crate::pixel::HoldAction::Unknown(raw) => json!({ "unknown": raw }),
    };
    crate::pixel::AncState: |v| match v {
        crate::pixel::AncState::Known(mode) => mode.json(),
        crate::pixel::AncState::Unavailable => json!("unavailable"),
        crate::pixel::AncState::Unknown(raw) => json!({ "unknown": raw }),
    };
    EqBands: |v| json!({ "tenths_of_db": v.tenths() });
    crate::oppo::NoiseMode: |v| match v {
        crate::oppo::NoiseMode::Off => json!("off"),
        crate::oppo::NoiseMode::Transparency => json!("transparency"),
        crate::oppo::NoiseMode::Adaptive => json!("adaptive"),
        crate::oppo::NoiseMode::NoiseCancelling { level } => json!(match level {
            None => "noise-cancelling",
            Some(AncLevel::Auto) => "noise-cancelling-auto",
            Some(AncLevel::Low) => "noise-cancelling-low",
            Some(AncLevel::Mid) => "noise-cancelling-mid",
            Some(AncLevel::High) => "noise-cancelling-high",
        }),
    };
    EnhancedBass: |v| match v.level {
        Some(level) => json!({ "enabled": v.enabled, "level": level }),
        None => json!({ "enabled": v.enabled }),
    };
    EqState: |v| match v {
        EqState::Preset(preset) => json!({ "preset": preset.json() }),
        EqState::Custom(bands) => json!({ "tenths_of_db": bands }),
        EqState::HearId { kind, .. } => json!({ "hear_id": kind.json() }),
    };
    Gesture: |v| v.action.json();
    XiaomiGesture: |v| json!({
        "gesture": v.kind.json(), "left": v.left.json(), "right": v.right.json(),
    });
    crate::soundcore::CycleSet: |v| json!({
        "noise_cancelling": v.noise_cancelling, "transparency": v.transparency,
        "normal": v.normal,
    });
    SoundcoreAutoPowerOff: |v| match v {
        SoundcoreAutoPowerOff::Off => json!("off"),
        SoundcoreAutoPowerOff::Minutes(minutes) => json!({ "after_minutes": minutes }),
        SoundcoreAutoPowerOff::Unknown { enabled, index } => {
            json!({ "unknown": [enabled, index] })
        }
    };
    VolumeLimit: |v| json!({ "enabled": v.enabled, "db": v.db, "refresh": v.refresh.json() });
    SoundcoreHost: |v| json!({ "name": v.name, "connected": v.connected });
    Cnc: |v| json!({ "level": v.level, "enabled": v.enabled });
    AudioMode: |v| match v.name {
        Some(name) => json!({ "index": v.index, "name": name }),
        None => json!({ "index": v.index }),
    };
    EqBand: |v| json!({ "gain": v.gain, "min": v.min, "max": v.max });
    crate::bose::VoicePrompts: |v| match v.battery_announce {
        Some(battery) => json!({
            "enabled": v.enabled, "language": v.language.json(), "battery_announce": battery,
        }),
        None => json!({ "enabled": v.enabled, "language": v.language.json() }),
    };
}

impl<T: Json> Json for [T; 2] {
    fn json(&self) -> Value {
        self.iter().map(Json::json).collect()
    }
}

impl<T: Json> Json for Vec<T> {
    fn json(&self) -> Value {
        self.iter().map(Json::json).collect()
    }
}

/// The last value the device confirmed, and the change that is not.
pub(crate) fn written<T>(w: &WriteState<T>, show: impl Fn(&T) -> Value) -> (Value, Option<Value>) {
    let (state, requested, last_confirmed) = match w {
        WriteState::Confirmed(v) => return (show(v), None),
        WriteState::Pending {
            requested,
            last_confirmed,
            ..
        } => ("pending", requested, last_confirmed),
        WriteState::NotConfirmed {
            requested,
            last_confirmed,
        } => ("not-confirmed", requested, last_confirmed),
    };
    let change = json!({ "state": state, "requested": show(requested) });
    (show(last_confirmed), Some(change))
}

fn error(e: &ReadError) -> Value {
    let code = match e {
        ReadError::NotConnected => "not-connected",
        ReadError::NotReadYet => "not-read-yet",
        ReadError::ModelNotRecognised => "model-not-recognised",
        ReadError::FeatureNotOnModel => "feature-not-on-model",
        ReadError::NoReply => "no-reply",
        ReadError::LinkDropped => "link-dropped",
        ReadError::ControlChannelBusy => "control-channel-busy",
        ReadError::HeldBySystem => "held-by-system",
        ReadError::ConnectionRefused => "connection-refused",
        ReadError::NotReported => "not-reported",
        ReadError::InvalidValue { .. } => "invalid-value",
    };
    json!({ "state": "error", "error": code, "message": e.to_string() })
}

pub(crate) fn reading<T>(r: &Reading<T>, show: impl Fn(&T) -> (Value, Option<Value>)) -> Value {
    match r {
        Reading::Value { value, freshness } => {
            let (state, at) = match freshness {
                Freshness::Live { received_at } => ("live", received_at),
                Freshness::Snapshot { read_at } => ("read", read_at),
                Freshness::Stale { since } => ("stale", since),
            };
            let (value, change) = show(value);
            match change {
                None => json!({ "state": state, "at_ms": ms(*at), "value": value }),
                Some(change) => {
                    json!({ "state": state, "at_ms": ms(*at), "value": value, "change": change })
                }
            }
        }
        Reading::Unsupported { reason } => json!({ "state": "unsupported", "reason": reason }),
        Reading::Error(e) => error(e),
    }
}

/// The readings of a device by name.
#[derive(Default)]
struct Readings(Map<String, Value>);

impl Readings {
    fn put(&mut self, key: impl Into<String>, value: Value) {
        self.0.insert(key.into(), value);
    }

    /// A reading that cannot be changed.
    fn value<T: Json>(&mut self, key: impl Into<String>, r: &Reading<T>) {
        self.put(key, reading(r, |v| (v.json(), None)));
    }

    /// A setting.
    fn setting<T: Json>(&mut self, key: impl Into<String>, r: &Reading<WriteState<T>>) {
        self.put(key, reading(r, |w| written(w, Json::json)));
    }
}

fn part_key(name: &str, part: Part) -> String {
    match part {
        Part::Single => name.to_owned(),
        Part::Left => format!("{name}_left"),
        Part::Right => format!("{name}_right"),
        Part::Case => format!("{name}_case"),
        Part::FirstEarbud => format!("{name}_earbud_1"),
        Part::SecondEarbud => format!("{name}_earbud_2"),
    }
}

fn readings(s: &DeviceSnapshot) -> Map<String, Value> {
    let mut r = Readings::default();
    battery(&mut r, s);
    r.value("firmware", &s.firmware);
    if let Some(g) = &s.galaxy {
        galaxy(&mut r, g);
    } else if let Some(p) = &s.pixel {
        pixel(&mut r, p);
    } else if let Some(g) = &s.gfps {
        gfps(&mut r, g);
        // A JBL device read over Fast Pair: why its own control link is not used.
        if let Some(reason) = s.jbl.as_ref().and_then(|j| j.link_refused.as_ref()) {
            r.put(
                "jbl_control_link",
                json!({ "state": "unsupported", "reason": reason }),
            );
        }
    } else if let Some(b) = &s.bose {
        bose(&mut r, b);
    } else if let Some(n) = &s.nothing {
        nothing(&mut r, n);
    } else if let Some(c) = &s.soundcore {
        soundcore(&mut r, c);
    } else if let Some(o) = &s.oppo {
        oppo(&mut r, o);
    } else if let Some(c) = &s.cambridge {
        cambridge(&mut r, c, s.model);
    } else if let Some(x) = &s.xiaomi {
        xiaomi(&mut r, x);
    } else if let Some(h) = &s.sennheiser {
        sennheiser(&mut r, s, h);
    } else if let Some(a) = &s.airpods {
        airpods(&mut r, a);
    } else if let Some(e) = &s.edifier {
        edifier(&mut r, e);
    } else if let Some(v) = &s.vivo {
        vivo(&mut r, v);
    } else if let Some(e) = &s.earbuds {
        for setting in &e.settings {
            r.setting(setting.what.key().replace('-', "_"), &setting.reading);
        }
    } else if let Some(j) = &s.jbl {
        jbl(&mut r, j);
    } else if let Some(h) = &s.huawei {
        huawei_earbuds(&mut r, h);
    } else if let Some(j) = &s.jabra {
        jabra(&mut r, j);
    } else {
        sony(&mut r, s);
    }
    r.0
}

fn battery(r: &mut Readings, s: &DeviceSnapshot) {
    for (part, reading) in battery_readings(s) {
        r.value(part_key("battery", part), &reading);
    }
}

/// Every battery part the model has, then any other the device reported; one not read says so.
pub fn battery_readings(s: &DeviceSnapshot) -> Vec<(Part, Reading<Battery>)> {
    let missing = match s.link {
        LinkState::Connected { .. } if !s.identified => ReadError::NotReadYet,
        LinkState::Connected { .. } if s.model.is_none() && s.parts.is_empty() => {
            ReadError::ModelNotRecognised
        }
        LinkState::Connected { .. } => ReadError::NotReadYet,
        LinkState::Connecting
        | LinkState::Reconnecting { .. }
        | LinkState::Lost { .. }
        | LinkState::NotConnected { .. } => ReadError::NotConnected,
    };
    if s.parts.is_empty() && s.battery.is_empty() {
        return vec![(Part::Single, Reading::Error(missing))];
    }
    let mut parts: Vec<(Part, Reading<Battery>)> = s
        .parts
        .iter()
        .map(|p| (*p, Reading::Error(missing.clone())))
        .collect();
    for b in &s.battery {
        let read = b.reading.clone();
        match parts.iter_mut().find(|(part, _)| *part == b.part) {
            Some((_, shown)) => *shown = read,
            None => parts.push((b.part, read)),
        }
    }
    parts
}

fn sony(r: &mut Readings, s: &DeviceSnapshot) {
    r.setting("listening", &s.listening);
    r.setting("equalizer", &s.equalizer);
    if let Some(reading) = &s.ten_band_equalizer {
        r.setting("ten_band_equalizer", reading);
    }
    r.setting("speak_to_chat", &s.speak_to_chat);
    r.setting("speak_to_chat_config", &s.speak_to_chat_config);
    r.setting("dsee", &s.dsee);
    r.setting("pause_when_taken_off", &s.pause_when_taken_off);
    r.setting("auto_power_off", &s.auto_power_off);
    r.setting("voice_notifications", &s.voice_notifications);
    r.value("paired_devices", &s.paired_hosts);
    r.setting("touch_functions", &s.touch_functions);
    r.setting("noise_control_cycle", &s.nc_cycle);
    for (setting, reading) in &s.listed {
        listed(r, *setting, reading);
    }
}

/// A setting the device lists itself: `true` or `false` for a switch, else a word.
fn listed(r: &mut Readings, setting: crate::Listed, reading: &Reading<WriteState<u8>>) {
    let key = crate::sony::listed_key(setting);
    let known = crate::sony::listed_choices(setting);
    let is_switch = matches!(known, [("Off", _), ..]);
    let value = |v: &u8| match crate::sony::listed_word(setting, *v) {
        Some(_) if is_switch => json!(*v == 1),
        Some(word) => json!(word.to_lowercase()),
        None => json!({ "unknown": v }),
    };
    r.put(key, self::reading(reading, |w| written(w, value)));
}

fn huawei_earbuds(r: &mut Readings, h: &HuaweiReadings) {
    r.setting("noise_control", &h.noise_control);
    r.setting("noise_cancelling_level", &h.cancelling_level);
    for ear in &h.in_ear {
        r.value(part_key("in_ear", ear.part), &ear.reading);
    }
    r.setting("wear_detection", &h.wear_detection);
    r.setting("low_latency", &h.low_latency);
    r.setting("touch_controls", &h.touch_controls);
    r.setting("equalizer", &h.eq_preset);
    r.setting("ai_awareness", &h.honor.ai_awareness);
    r.setting("ai_awareness_time", &h.honor.awareness_time);
    r.setting("double_tap_left", &h.honor.double_tap_left);
    r.setting("double_tap_right", &h.honor.double_tap_right);
    r.setting("press_and_hold", &h.honor.hold);
    r.setting("press_and_hold_modes", &h.honor.hold_modes);
    for one in &h.gestures {
        let key = format!("gesture_{}", gesture_key(one.slot));
        let word = |action: &huawei::GestureAction| gesture_word(one.slot, *action);
        r.put(key, reading(&one.reading, |w| written(w, word)));
    }
}

/// A gesture as `dcx set … huawei gesture` spells it, with `_` for `-`.
const fn gesture_key(slot: huawei::Slot) -> &'static str {
    use huawei::Slot as S;
    match slot {
        S::DoubleTap => "double_tap",
        S::DoubleTapLeft => "double_tap_left",
        S::DoubleTapRight => "double_tap_right",
        S::TripleTapLeft => "triple_tap_left",
        S::TripleTapRight => "triple_tap_right",
        S::Hold => "press_and_hold",
        S::HoldLeft => "press_and_hold_left",
        S::HoldRight => "press_and_hold_right",
        S::HoldCycle => "press_and_hold_cycle",
        S::Steps => "press_and_hold_modes",
        S::StepsLeft => "press_and_hold_modes_left",
        S::StepsRight => "press_and_hold_modes_right",
        S::Swipe => "swipe",
        S::SwipeLeft => "swipe_left",
        S::SwipeRight => "swipe_right",
        S::PinchOnce => "pinch_once",
        S::PinchTwice => "pinch_twice",
        S::PinchThreeTimes => "pinch_three_times",
        S::PinchHoldLeft => "pinch_hold_left",
        S::PinchHoldRight => "pinch_hold_right",
    }
}

/// What it does; two values of one setting are `left` and `right`.
fn gesture_word(slot: huawei::Slot, action: huawei::GestureAction) -> Value {
    use huawei::GestureAction as A;
    let word = match action {
        A::PlayPause => "play-pause",
        A::Next => "next-track",
        A::Previous => "previous-track",
        A::Assistant => "voice-assistant",
        A::NoiseControl => "noise-control",
        A::VolumeUp => "volume-up",
        A::VolumeDown => "volume-down",
        A::GameMode => "game-mode",
        A::Volume => "volume",
        A::Track => "track",
        A::CancellingOff => "noise-cancelling-off",
        A::AllModes => "all-modes",
        A::CancellingAwareness => "noise-cancelling-awareness",
        A::OffAwareness => "off-awareness",
        A::Nothing => "none",
        A::Differs(left, right) => {
            let of = |byte| gesture_word(slot, slot.meaning(byte));
            return json!({ "left": of(left), "right": of(right) });
        }
        A::Unknown(raw) => return json!({ "unknown": raw }),
    };
    json!(word)
}

fn galaxy(r: &mut Readings, g: &GalaxyReadings) {
    for wear in &g.wear {
        r.value(part_key("wear", wear.part), &wear.reading);
    }
    r.setting("noise_control", &g.noise_control);
    r.setting("ambient_level", &g.ambient_level);
    r.setting("noise_cancelling_level", &g.anc_level);
    r.setting("noise_control_cycle", &g.noise_cycle);
    r.setting("detect_conversations", &g.detect_conversations);
    r.setting("conversation_timeout", &g.conversation_timeout);
    r.setting("equalizer", &g.eq);
    r.setting("stereo_balance", &g.stereo_balance);
    r.setting("touch_lock", &g.touch_lock);
    r.setting("touch_and_hold", &g.touch_and_hold);
    r.setting("sidetone", &g.sidetone);
    r.setting("noise_control_with_one_earbud", &g.one_earbud);
    r.setting("double_tap_volume", &g.outside_double_tap);
    r.setting("ambient_customization", &g.ambient_custom);
    r.setting("low_latency", &g.low_latency);
    for (switch, reading) in &g.more.switches {
        r.setting(crate::galaxy_snapshot::galaxy_switch_key(*switch), reading);
    }
    if let Some(curve) = &g.more.curve {
        r.setting("equalizer_curve", curve);
    }
}

fn pixel(r: &mut Readings, p: &PixelReadings) {
    r.setting("noise_control", &p.noise_control);
    r.value("noise_control_modes", &p.noise_modes);
    r.setting("volume_eq", &p.volume_eq);
    r.setting("equalizer", &p.eq);
    r.value("equalizer_preset", &p.eq_preset);
    r.value("last_saved_equalizer", &p.last_saved_eq);
    r.setting("hold_modes", &p.hold_modes);
    r.setting("hold_actions", &p.hold_actions);
    r.setting("stereo_balance", &p.balance);
    r.setting("in_ear_detection", &p.in_ear_detection);
    r.setting("touch_controls", &p.touch_controls);
    r.setting("multipoint", &p.multipoint);
    r.setting("mono", &p.mono);
    r.setting("volume_notifications", &p.volume_notifications);
    r.setting("conversation_detection", &p.conversation_detection);
    r.setting("case_alerts", &p.case_alerts);
    r.setting("case_return_sound", &p.case_return_sound);
    r.setting("head_gestures", &p.head_gestures);
}

fn oppo(r: &mut Readings, o: &OppoReadings) {
    r.setting("noise_control", &o.noise_control);
    r.setting("equalizer", &o.eq_preset);
    r.setting("bass_level", &o.bass_level);
    r.setting("dynamic_bass_levels", &o.bass_tones);
    r.setting("dynamic_bass", &o.dynamic_bass);
    r.setting("vocal_enhancement", &o.vocal_enhancement);
    r.setting("wind_noise_reduction", &o.wind_noise);
    r.setting("spatial_audio", &o.spatial_audio);
    r.setting("high_res_audio", &o.high_res);
    r.setting("game_mode", &o.game_mode);
    r.setting("in_ear_detection", &o.in_ear_detection);
    r.setting("dual_connection", &o.dual_connection);
    r.setting("auto_answer", &o.auto_answer);
    r.setting("hearing_profile", &o.hearing_profile);
    r.value("custom_equalizer", &o.custom_eq);
    r.value("dual_connection_devices", &o.hosts);
    for (side, gesture, reading) in o.gestures.all() {
        let side = match side {
            crate::oppo::Side::Left => "left",
            crate::oppo::Side::Right => "right",
        };
        let gesture = match gesture {
            crate::oppo::Gesture::SingleTap => "single_tap",
            crate::oppo::Gesture::DoubleTap => "double_tap",
            crate::oppo::Gesture::TripleTap => "triple_tap",
            crate::oppo::Gesture::LongPress => "long_press",
        };
        r.setting(format!("gesture_{side}_{gesture}"), reading);
    }
}

fn cambridge(r: &mut Readings, c: &CambridgeReadings, model: Option<&str>) {
    r.value("noise_control", &c.noise_control);
    r.setting("mono", &c.mono);
    if model
        .and_then(dc_protocol::cambridge::models::connect_caps)
        .is_none()
    {
        return;
    }
    r.setting("ambient_mode", &c.ambient_mode);
    r.setting("game_mode", &c.game_mode);
    r.setting("wear_detect", &c.wear_detect);
    r.setting("sleep_mode", &c.sleep_mode);
    r.setting("loudness", &c.loudness);
    r.setting("side_tone", &c.side_tone);
    r.setting("auto_power_off", &c.auto_power_off);
}

fn xiaomi(r: &mut Readings, x: &XiaomiReadings) {
    r.setting("noise_control", &x.noise_control);
    r.setting("equalizer", &x.eq_preset);
    r.setting("noise_level", &x.noise_level);
    r.setting("automatic_noise_cancelling", &x.auto_noise);
    r.setting("auto_answer", &x.auto_answer);
    r.setting("low_latency", &x.low_latency);
    r.setting("gestures", &x.gestures);
}

fn sennheiser(r: &mut Readings, s: &DeviceSnapshot, h: &SennheiserReadings) {
    if let Some(mode) = crate::sennheiser::model_of(s).and_then(|m| h.noise_mode(m)) {
        r.value("noise_mode", &mode);
    }
    r.setting("noise_cancelling", &h.noise_cancelling);
    r.setting("adaptive", &h.adaptive);
    r.setting("anti_wind", &h.anti_wind);
    r.setting("transparency", &h.transparency);
    r.setting("pause_in_transparency", &h.pause_in_transparency);
    r.put(
        "transparency_level",
        reading(&h.transparency_level, |w| written(w, |v| json!(v))),
    );
    r.setting("on_head_detection", &h.on_head_detection);
    r.setting("smart_pause", &h.smart_pause);
    r.setting("auto_answer", &h.auto_answer);
    r.setting("comfort_call", &h.comfort_call);
    r.setting("bass_boost", &h.bass_boost);
    let power_off = |after: &crate::sennheiser::PowerOff| match after.minutes() {
        0 => json!("off"),
        minutes => json!({ "after_minutes": minutes }),
    };
    r.put(
        "auto_power_off",
        reading(&h.auto_power_off, |w| written(w, power_off)),
    );
    r.put(
        "sidetone",
        reading(&h.sidetone, |w| written(w, |v| json!(v))),
    );
    r.setting("sound_mode", &h.sound_mode);
    r.setting("touch_controls", &h.touch_controls);
    r.setting("battery_protection", &h.battery_protection);
    r.setting("low_latency", &h.low_latency);
    r.setting("immersive_audio", &h.immersive_audio);
    r.setting("head_tracking", &h.head_tracking);
    r.setting("voice_prompts", &h.voice_prompts);
    r.setting("tap_sensitivity", &h.tap_sensitivity);
    for (press, action) in &h.taps {
        r.setting(crate::sennheiser::tap_key(*press), action);
    }
    for (pick, reading) in &h.picks {
        let choices = crate::sennheiser::pick_choices(*pick);
        let value = |place: &u8| match choices.get(usize::from(*place)) {
            Some(_) if choices == ["Off", "On"] => json!(*place == 1),
            Some(word) => json!(word.to_lowercase()),
            None => json!({ "unknown": place }),
        };
        r.put(
            crate::sennheiser::pick_key(*pick),
            self::reading(reading, |w| written(w, value)),
        );
    }
    r.value("codec_in_use", &h.codec);
    // Tenths of a decibel. The paired devices are left out: their names are personal.
    r.put(
        "equalizer",
        reading(&h.equalizer, |w| written(w, |v| json!(v))),
    );
}

fn edifier(r: &mut Readings, e: &EdifierReadings) {
    r.setting("noise_control", &e.noise_control);
    // Only some models have these; the others do not list them.
    if !matches!(e.sound_mode, Reading::Unsupported { .. }) {
        r.setting("sound_mode", &e.sound_mode);
    }
    if !matches!(e.equalizer, Reading::Unsupported { .. }) {
        r.setting("equalizer", &e.equalizer);
    }
    if !matches!(e.ldac, Reading::Unsupported { .. }) {
        r.value("ldac", &e.ldac);
    }
    for one in &e.touch {
        r.setting(
            format!("touch_{}", one.gesture.name().replace('-', "_")),
            &one.reading,
        );
    }
}

fn vivo(r: &mut Readings, v: &VivoReadings) {
    r.setting("noise_control", &v.noise_control);
    r.setting("noise_cancelling_level", &v.noise_level);
    r.setting("transparency", &v.transparency);
    r.setting("equalizer", &v.equalizer);
    r.setting("game_mode", &v.game_mode);
    r.setting("wear_detection", &v.wear_detection);
    r.value("wear", &v.places);
}

impl Json for crate::sennheiser::Codec {
    fn json(&self) -> Value {
        json!(self.name())
    }
}

impl Json for crate::edifier::TouchAction {
    fn json(&self) -> Value {
        json!(self.name())
    }
}

impl Json for crate::earbuds::Choice {
    fn json(&self) -> Value {
        if let Self::Unknown(raw) = self {
            json!({ "unknown": raw })
        } else {
            json!(self.key())
        }
    }
}

impl Json for crate::xiaomi::NoiseLevel {
    fn json(&self) -> Value {
        match self {
            Self::Light => json!("light"),
            Self::Balanced => json!("balanced"),
            Self::Deep => json!("deep"),
            Self::Step { step, of } => json!({ "step": step, "of": of }),
            Self::Regular => json!("regular"),
            Self::Voices => json!("voices"),
            Self::Surroundings => json!("surroundings"),
            Self::Unknown(raw) => json!({ "unknown": raw }),
        }
    }
}

impl Json for crate::vivo::Places {
    fn json(&self) -> Value {
        json!({ "left": self.left.json(), "right": self.right.json() })
    }
}

impl Json for dc_protocol::oppo::bass::Tones {
    fn json(&self) -> Value {
        json!({ "low": self.low, "middle": self.middle, "high": self.high })
    }
}

fn airpods(r: &mut Readings, a: &AirpodsReadings) {
    r.setting("noise_control", &a.noise_control);
    r.setting("conversational_awareness", &a.conversational_awareness);
    r.setting("one_bud_noise_cancelling", &a.one_bud_noise_cancelling);
    r.setting("press_speed", &a.press_speed);
    r.value("ear_detection", &a.ear_detection);
    r.setting("personalized_volume", &a.personalized_volume);
    r.setting("volume_swipe", &a.volume_swipe);
    r.setting("volume_swipe_length", &a.volume_swipe_length);
    if let Some(link) = &a.link {
        r.put("own_link", link.json());
    }
}

impl Json for crate::airpods::AppleLink {
    fn json(&self) -> Value {
        match self {
            Self::Off => json!({ "state": "off" }),
            Self::On => json!({ "state": "on" }),
            Self::Stopped(why) => json!({ "state": "stopped", "reason": why }),
        }
    }
}

impl Json for crate::airpods::Tune {
    fn json(&self) -> Value {
        use crate::airpods::{PressSpeed, SwipeLength};
        match self {
            Self::ConversationalAwareness(on)
            | Self::OneBudNoiseCancelling(on)
            | Self::PersonalizedVolume(on)
            | Self::VolumeSwipe(on) => json!(on),
            Self::PressSpeed(speed) => json!(match speed {
                PressSpeed::Default => "default",
                PressSpeed::Slower => "slower",
                PressSpeed::Slowest => "slowest",
            }),
            Self::VolumeSwipeLength(length) => json!(match length {
                SwipeLength::Default => "default",
                SwipeLength::Longer => "longer",
                SwipeLength::Longest => "longest",
            }),
        }
    }
}

impl Json for crate::airpods::OneWay {
    fn json(&self) -> Value {
        match self {
            Self::PressAndHold(cycle) => {
                Value::Array(cycle.modes().iter().map(Json::json).collect())
            }
            Self::EarDetection(on) => json!(on),
        }
    }
}

impl Json for crate::jbl::PowerOff {
    fn json(&self) -> Value {
        match self {
            Self::Never => json!("off"),
            Self::After(minutes) => json!({ "after_minutes": minutes }),
        }
    }
}

fn jbl(r: &mut Readings, j: &crate::jbl::JblReadings) {
    r.setting("noise_control", &j.noise_control);
    r.setting("noise_cancelling_level", &j.noise_cancelling_level);
    r.setting("equalizer", &j.equalizer);
    r.setting("spatial_sound", &j.spatial_sound);
    r.setting("low_volume_equalizer", &j.low_volume_equalizer);
    r.setting("voice_prompts", &j.voice_prompts);
    r.setting("voice_aware", &j.voice_aware);
    r.setting("balance", &j.balance);
    r.setting("auto_power_off", &j.power_off);
    r.setting("adaptive_noise_cancelling", &j.adaptive_noise_cancelling);
    r.setting("auto_compensation", &j.auto_compensation);
    r.setting("auto_play_pause", &j.auto_play);
    r.setting("left_touch", &j.left_touch);
    r.setting("right_touch", &j.right_touch);
}

fn jabra(r: &mut Readings, j: &JabraReadings) {
    r.setting("noise_control", &j.noise_mode);
    r.setting("hear_through_level", &j.hear_through_level);
    r.setting("equalizer", &j.equalizer);
    if let Some(bands) = j.equalizer_bands {
        // As old or as new as the gains.
        r.put(
            "equalizer_bands",
            self::reading(&j.equalizer, |_| {
                let bands = json!({ "hertz": bands.hertz(), "highest_gains": bands.limits() });
                (bands, None)
            }),
        );
    }
    r.setting("in_ear_detection", &j.in_ear_detection);
    r.setting("auto_pause", &j.auto_pause);
    r.setting("reduce_wind", &j.reduce_wind);
    for (extra, reading) in &j.extras {
        let choices = crate::jabra::extra_choices(*extra);
        let value = |place: &u8| match choices.get(usize::from(*place)) {
            Some(_) if choices == ["Off", "On"] => json!(*place == 1),
            Some(word) => json!(word.to_lowercase()),
            None => json!({ "unknown": place }),
        };
        r.put(
            crate::jabra::extra_key(*extra),
            self::reading(reading, |w| written(w, value)),
        );
    }
}

fn gfps(r: &mut Readings, g: &GfpsReadings) {
    r.setting("noise_control", &g.noise_control);
    r.value("noise_control_modes", &g.noise_modes);
    r.value("fast_pair_model_id", &g.model_id);
}

fn bose(r: &mut Readings, b: &BoseReadings) {
    for ear in &b.in_ear {
        r.value(part_key("in_ear", ear.part), &ear.reading);
    }
    r.setting("noise_cancelling", &b.anr);
    r.setting("noise_cancelling_level", &b.noise_cancelling);
    r.setting("mode", &b.audio_mode);
    r.setting("equalizer", &b.eq);
    r.setting("spatial_audio", &b.spatial);
    r.setting("multipoint", &b.multipoint);
    r.setting("auto_answer", &b.auto_answer);
    r.setting("auto_pause", &b.auto_pause);
    r.setting("auto_transparency", &b.auto_transparency);
    r.setting("sidetone", &b.sidetone);
    r.setting("voice_prompts", &b.voice_prompts);
    let power_off = |minutes: &u8| match minutes {
        0 => json!("off"),
        _ => json!({ "after_minutes": minutes }),
    };
    r.put(
        "auto_power_off",
        reading(&b.auto_power_off, |w| written(w, power_off)),
    );
    for own in crate::bose::bose_own_shown(b) {
        if let Some(on) = b.own.get(&own) {
            r.setting(crate::bose::bose_own_key(own), on);
        }
    }
    let action = |action: &u8| match crate::bose::bose_action(*action) {
        Some(word) => json!(word.to_lowercase()),
        None => json!({ "unknown": action }),
    };
    for shortcut in &b.shortcuts {
        let key = match shortcut.button {
            3 => "shortcut_right",
            4 => "shortcut_left",
            _ => "shortcut",
        };
        r.put(key, reading(&shortcut.action, |w| written(w, action)));
    }
}

fn nothing(r: &mut Readings, n: &NothingReadings) {
    r.value("model_id", &n.model_id);
    r.setting("noise_control", &n.noise_control);
    r.setting("personalised_noise_cancelling", &n.personalized_anc);
    r.setting("equalizer", &n.eq_preset);
    if let Reading::Error(ReadError::InvalidValue { raw, .. }) = &n.eq_preset
        && !n.choices.eq_off.is_empty()
    {
        // Not the device's mistake: some preset numbers have no settled name here.
        let reason = format!("preset number {raw} has no confirmed name on this model yet");
        r.put(
            "equalizer",
            json!({ "state": "unsupported", "reason": reason }),
        );
    }
    r.setting("enhanced_bass", &n.enhanced_bass);
    r.setting("low_latency", &n.low_latency);
    r.setting("in_ear_detection", &n.in_ear_detection);
    r.setting("spatial_audio", &n.spatial_audio);
    r.setting("multipoint", &n.multipoint);
    // Only where they are supported: they are read on a few models so far.
    if !matches!(n.custom_eq, Reading::Unsupported { .. }) {
        r.setting("custom_equalizer", &n.custom_eq);
    }
    if !matches!(n.gestures, Reading::Unsupported { .. }) {
        let table = |g: &Vec<NothingGesture>| g.iter().map(Json::json).collect();
        r.put("gestures", reading(&n.gestures, |w| written(w, table)));
    }
    if !matches!(n.paired_devices, Reading::Unsupported { .. }) {
        r.value("paired_devices", &n.paired_devices);
    }
}

impl Json for crate::GalaxyCurve {
    fn json(&self) -> Value {
        json!(self.0)
    }
}

impl Json for NothingCurve {
    fn json(&self) -> Value {
        json!({ "bass": self.bass, "mid": self.mid, "treble": self.treble })
    }
}

impl Json for NothingGesture {
    fn json(&self) -> Value {
        json!({
            "control": self.control.json(),
            "press": self.press.json(),
            "action": self.action.json(),
        })
    }
}

impl Json for NothingHosts {
    fn json(&self) -> Value {
        let devices: Vec<Value> = self
            .list
            .iter()
            .map(|h| {
                json!({
                    "name": h.name,
                    "this_computer": h.this_computer,
                    // `null` when the device does not say.
                    "connected": h.connected,
                })
            })
            .collect();
        json!({ "devices": devices, "more": self.more })
    }
}

fn soundcore(r: &mut Readings, c: &SoundcoreReadings) {
    r.setting("noise_control", &c.ambient);
    r.setting("noise_cancelling_type", &c.nc_mode);
    r.setting("noise_cancelling_level", &c.manual_level);
    r.setting("adaptive_level", &c.adaptive_level);
    r.setting("transparency", &c.transparency);
    r.setting("transport", &c.transport);
    r.setting("wind_noise_reduction", &c.wind_noise);
    r.setting("environment_detection", &c.environment_detection);
    r.setting("equalizer", &c.equalizer);
    for g in &c.gestures {
        let press = match g.button.press {
            Press::Single => "single_press",
            Press::Double => "double_press",
            Press::Long => "long_press",
            Press::Triple => "triple_press",
        };
        let side = match g.button.side {
            Side::Left => "left",
            Side::Right => "right",
        };
        r.setting(format!("{press}_{side}"), &g.reading);
    }
    r.setting("noise_control_cycle", &c.cycle);
    for f in &c.flags {
        let key = match f.flag {
            Flag::SoundLeakCompensation => "sound_leak_compensation",
            Flag::GamingMode => "gaming_mode",
            Flag::TouchTone => "touch_tone",
            Flag::SurroundSound => "surround_sound",
            Flag::AutoPlayPause => "auto_play_pause",
            Flag::WearingTone => "wearing_tone",
            Flag::TouchLock => "touch_lock",
            Flag::LowBatteryPrompt => "low_battery_prompt",
        };
        r.setting(key, &f.reading);
    }
    r.setting("auto_power_off", &c.auto_power_off);
    r.value("volume_limit", &c.volume_limit);
    r.value("ldac", &c.ldac);
    r.value("multipoint", &c.multipoint);
    r.value("paired_devices", &c.hosts);
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    // Switch device's byte `0D` is disputed, so it has no word: it is the raw byte
    // (docs/json.md, `gesture_*` rows; docs/oppo-id-audit.md "Disputed bytes").
    #[test]
    fn a_disputed_gesture_byte_is_unknown_in_json() {
        assert_eq!(
            crate::oppo::GestureAction::Unknown(0x0D).json(),
            json!({ "unknown": 13 })
        );
    }

    // A device of the dual connection list as the earbuds reported it (layout derived-private:
    // PN-OPPO-415 to PN-OPPO-417; synthetic names): no address; a state the sources disagree on is
    // the raw byte (docs/json.md, `dual_connection_devices`).
    #[test]
    fn a_dual_connection_device_is_its_reported_fields() {
        use crate::oppo::{Host, HostState};
        let hosts = vec![
            Host {
                name: "Desk Laptop".to_owned(),
                state: HostState::Connected,
                this_device: true,
                main_audio: false,
                playing: true,
            },
            Host {
                name: "Pocket Phone".to_owned(),
                state: HostState::Unknown(1),
                this_device: false,
                main_audio: true,
                playing: false,
            },
        ];
        assert_eq!(
            hosts.json(),
            json!([
                { "name": "Desk Laptop", "state": "connected", "this_device": true,
                  "main_audio": false, "playing": true },
                { "name": "Pocket Phone", "state": { "unknown": 1 }, "this_device": false,
                  "main_audio": true, "playing": false },
            ])
        );
        assert_eq!(HostState::NotConnected.json(), json!("not-connected"));
    }

    // A custom preset as the earbuds reported it (the Custom1 list of derived-private: PN-OPPO-376,
    // first two bands): gains in the earbuds' own steps, with the preset's range (docs/json.md,
    // `custom_equalizer`).
    #[test]
    fn a_custom_preset_is_its_reported_fields() {
        use crate::oppo::{CustomBand, CustomPreset};
        let preset = CustomPreset {
            id: 4,
            name: "Custom1".to_owned(),
            selected: true,
            min: -6,
            max: 6,
            bands: vec![
                CustomBand { hz: 62, gain: -6 },
                CustomBand { hz: 250, gain: 0 },
            ],
        };
        assert_eq!(
            vec![preset].json(),
            json!([{
                "id": 4, "name": "Custom1", "selected": true, "min": -6, "max": 6,
                "bands": [{ "hz": 62, "gain": -6 }, { "hz": 250, "gain": 0 }],
            }])
        );
    }

    // derived-doc: docs/json.md ("Batteries"), written by hand from its tables. The devices are
    // made up (rule E8); one per state the format can show.
    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one table of made-up devices, one per state of the format"
    )]
    fn batteries_print_the_recorded_sample() {
        use dc_core::PartReading;
        let at = Timestamp::from_millis;
        let up = LinkState::Connected {
            since: at(1_797_900_000_000),
        };
        let live = Freshness::Live {
            received_at: at(1_797_900_060_000),
        };
        let read = Freshness::Snapshot {
            read_at: at(1_797_900_030_000),
        };
        let percent = |n| dc_core::Percent::new(n).unwrap();
        let mut buds = DeviceSnapshot::not_connected(
            DeviceId::from_bytes([0x11; 16]),
            Some("Studio Buds".to_owned()),
            Some("Galaxy Buds2 Pro"),
            Some(DeviceClass::Earbuds),
        );
        let model = dc_protocol::galaxy::models::GALAXY_MODELS
            .iter()
            .find(|m| m.name == "Galaxy Buds2 Pro")
            .unwrap();
        crate::galaxy_snapshot::galaxy_unreadable(&mut buds, model, &ReadError::NotReadYet);
        buds.galaxy.as_mut().unwrap().noise_control = Reading::Value {
            value: WriteState::Confirmed(NoiseControl::NoiseReduction),
            freshness: live,
        };
        buds.link = up;
        buds.parts = &[Part::Left, Part::Right, Part::Case];
        for (part, level) in [(Part::Left, 80), (Part::Right, 75)] {
            buds.battery.push(PartReading {
                part,
                reading: Reading::Value {
                    value: Battery {
                        percent: percent(level),
                        charging: Some(false),
                    },
                    freshness: live,
                },
            });
        }
        buds.battery.push(PartReading {
            part: Part::Case,
            reading: Reading::Error(ReadError::NotReported),
        });
        let other =
            |n: u8, name: &str, kind, source, charge: Option<Charge>, charging| Peripheral {
                presence: crate::peripherals::Presence::Told,
                id: DeviceId::from_bytes([n; 16]),
                name: Some(name.to_owned()),
                kind,
                source,
                link: up,
                batteries: vec![PartReading {
                    part: Part::Single,
                    reading: match charge {
                        Some(charge) => Reading::Value {
                            value: PeripheralBattery { charge, charging },
                            freshness: read,
                        },
                        None => Reading::Error(ReadError::NotReported),
                    },
                }],
            };
        let some = |n| Some(Charge::Percent(percent(n)));
        let peripherals = [
            other(
                0x21,
                "Desk Mouse",
                Kind::Mouse,
                Source::System,
                some(62),
                Some(false),
            ),
            other(
                0x22,
                "Desk Keyboard",
                Kind::Keyboard,
                Source::System,
                Some(Charge::Level(Level::Low)),
                None,
            ),
            other(
                0x23,
                "Sofa Controller",
                Kind::GameController,
                Source::System,
                some(35),
                Some(true),
            ),
            other(
                0x24,
                "Drawing Pen",
                Kind::Stylus,
                Source::System,
                None,
                None,
            ),
            other(
                0x25,
                "Travel Mouse",
                Kind::Mouse,
                Source::System,
                some(48),
                Some(false),
            )
            .gone(at(1_797_900_045_000)),
            other(
                0x26,
                "Game Headset",
                Kind::Headset,
                Source::HeadsetDongle,
                some(90),
                Some(false),
            ),
        ];
        let printed = batteries(&[buds], &peripherals, Some(SystemStatus::Listed));
        assert!(!printed.contains('\n'));
        let sample: Value =
            serde_json::from_str(include_str!("../tests/fixtures/batteries_sample.json")).unwrap();
        assert_eq!(serde_json::from_str::<Value>(&printed).unwrap(), sample);
    }

    // Rule A1: a paired device that is not recognised or not connected is listed with the reason,
    // and an empty list is an empty list.
    #[test]
    fn a_device_without_a_reading_says_why() {
        let s = DeviceSnapshot::not_connected(DeviceId::from_bytes([1; 16]), None, None, None);
        let v: Value = serde_json::from_str(&batteries(&[s], &[], None)).unwrap();
        assert_eq!(v["devices"][0]["parts"][0]["part"], "single");
        assert_eq!(
            v["devices"][0]["parts"][0]["reading"]["error"],
            "not-connected"
        );
        assert!(v["devices"][0].get("name").is_none());
        assert_eq!(batteries(&[], &[], None), r#"{"devices":[],"format":1}"#);
    }

    // An empty list and a list that cannot be read are told apart (rule A1).
    #[test]
    fn a_system_list_that_cannot_be_read_says_so() {
        let system = |status| -> Value {
            let text = batteries(&[], &[], Some(status));
            serde_json::from_str::<Value>(&text).unwrap()["system"].clone()
        };
        let state = |status| system(status)["state"].clone();
        assert_eq!(system(SystemStatus::Listed), json!({ "state": "listed" }));
        assert_eq!(state(SystemStatus::ServiceMissing), "service-missing");
        assert_eq!(state(SystemStatus::NotAnswering), "not-answering");
        assert_eq!(state(SystemStatus::NotOnThisSystem), "not-on-this-system");
        let partly = system(SystemStatus::WithoutService);
        assert_eq!(partly["state"], "without-service");
        assert!(partly["message"].as_str().unwrap().contains("UPower"));
    }
}
