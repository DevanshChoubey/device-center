//! What a thing in a scene is called, the same in the app, in `dcx` and before an import: worked out from the
//! setting itself, never read from a file.

use serde_json::Value;

use super::item::Item;
use crate::bose::BoseSetting;
use crate::cambridge::CambridgeSetting;
use crate::earbuds::What;
use crate::edifier::EdifierSetting;
use crate::headsets::HeadsetSetting;
use crate::huawei::HuaweiSetting;
use crate::input_devices::{
    Dpi, InputSetting, KeyAction, KeyChange, Light, LightEffect, LightZone, LitWhile, NEVER_FREED,
    SleepTimer, WheelMode, colour_word, curve_word, function_word, key_action_word,
    key_light_words, lamp_word, lift_word, lock_name, rotation_words, sensor_name, systems_words,
};
use crate::jabra::{JabraSetting, Switch as JabraSwitch};
use crate::jbl::{JblSetting, PowerOff};
use crate::json::Json;
use crate::nothing::NothingSetting;
use crate::oppo::{Feature, OppoSetting, Tone};
use crate::pixel::PixelSetting;
use crate::sennheiser::{SennheiserSetting, Switch};
use crate::soundcore::{Flag, SoundcoreSetting};
use crate::vivo::VivoSetting;
use crate::xiaomi::XiaomiSetting;
use crate::{GalaxySetting, GfpsSetting, ListeningMode, Setting};
use dc_protocol::headsets::guard::maxwell::PRESETS;
use dc_protocol::headsets::models::MODELS as HEADSETS;

pub(super) const NOISE: &str = "Noise control";
pub(super) const EQUALIZER: &str = "Equalizer";
pub(super) const BANDS: &str = "Equalizer bands";
pub(super) const LEVEL: &str = "Noise cancelling level";
const AMBIENT_LEVEL: &str = "Ambient level";
const CONVERSATIONS: &str = "Detect conversations";
const LOW_LATENCY: &str = "Low latency";
const SPATIAL: &str = "Spatial audio";
const TRANSPARENCY: &str = "Transparency";
const WIND: &str = "Wind noise reduction";
const GAME: &str = "Game mode";

/// What it is called. Two things of one device never have the same title.
#[must_use]
pub fn title(item: &Item) -> String {
    match item {
        Item::Bluetooth(setting) => bluetooth(setting).0,
        Item::Headset(HeadsetSetting::Sidetone(_)) => "Hear your own voice".to_owned(),
        Item::Headset(HeadsetSetting::PowerOff(_)) => "Switches itself off".to_owned(),
        Item::Headset(HeadsetSetting::Equalizer(_)) => EQUALIZER.to_owned(),
        Item::Headset(HeadsetSetting::Extra(what, _)) => what.title().to_owned(),
        Item::Input(setting) => input(setting).0,
        Item::Key { position, .. } => format!("Key {}", u32::from(position.0).saturating_add(1)),
    }
}

/// Its value in words.
#[must_use]
pub fn value(item: &Item) -> String {
    match item {
        Item::Bluetooth(setting) => bluetooth(setting).1,
        Item::Headset(HeadsetSetting::Sidetone(0)) => "Off".to_owned(),
        Item::Headset(HeadsetSetting::Sidetone(level)) => format!("Level {level}"),
        Item::Headset(HeadsetSetting::PowerOff(0)) => "Never".to_owned(),
        Item::Headset(HeadsetSetting::PowerOff(minutes)) => minutes_words(u32::from(*minutes)),
        Item::Headset(HeadsetSetting::Equalizer(number)) => PRESETS
            .get(usize::from(*number).wrapping_sub(1))
            .map_or_else(|| format!("Preset {number}"), |name| (*name).to_owned()),
        Item::Headset(HeadsetSetting::Extra(what, value)) => HEADSETS
            .iter()
            .filter_map(|m| m.extra(*what))
            .find(|offer| offer.takes(*value))
            .map_or_else(|| value.to_string(), |offer| offer.words(*value)),
        Item::Input(setting) => input(setting).1,
        Item::Key { does, .. } => key(*does),
    }
}

/// What a key is asked to do.
fn key(does: KeyChange) -> String {
    let word = match does {
        KeyChange::Key(stroke) => key_action_word(KeyAction::Key(stroke)),
        KeyChange::Mouse(button) => key_action_word(KeyAction::Mouse(button)),
        KeyChange::Media(media) => key_action_word(KeyAction::Media(media)),
        KeyChange::Function(function) => {
            return plain(&function_word(function)).replace("Dpi", "DPI");
        }
        KeyChange::Off => "nothing".to_owned(),
        KeyChange::Original => "original".to_owned(),
    };
    word.split('+').map(plain).collect::<Vec<_>>().join(" + ")
}

/// A word of the JSON output as a person reads it: `noise-cancelling-high` is "Noise cancelling high".
fn plain(word: &str) -> String {
    let special = match word {
        "hear-through" => "HearThrough",
        "r-and-b" => "R&B",
        "hip-hop" => "Hip-hop",
        _ => "",
    };
    if !special.is_empty() {
        return special.to_owned();
    }
    let text = word.replace(['-', '_'], " ");
    let mut letters = text.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

fn said(v: &impl Json) -> String {
    show(&v.json())
}

/// A value of the JSON output in words. Only values without a name of their own come here.
fn show(value: &Value) -> String {
    match value {
        Value::String(word) => plain(word),
        Value::Bool(on) => on_off(*on),
        Value::Number(n) => n.to_string(),
        Value::Array(all) => all.iter().map(show).collect::<Vec<_>>().join(" "),
        Value::Object(all) => all
            .iter()
            .map(|(k, v)| format!("{}: {}", plain(k), show(v)))
            .collect::<Vec<_>>()
            .join(", "),
        Value::Null => "\u{2014}".to_owned(),
    }
}

fn on_off(on: bool) -> String {
    if on { "On" } else { "Off" }.to_owned()
}

fn gains(all: impl IntoIterator<Item = i8>) -> String {
    let one = |g: i8| {
        if g > 0 {
            format!("+{g}")
        } else {
            g.to_string()
        }
    };
    all.into_iter().map(one).collect::<Vec<_>>().join(" ")
}

/// Decibels, from a gain in tenths.
fn tenths(gain: i8) -> String {
    let sign = match gain {
        ..0 => "-",
        0 => "",
        1.. => "+",
    };
    let all = gain.unsigned_abs();
    format!("{sign}{}.{}", all / 10, all % 10)
}

fn minutes_words(minutes: u32) -> String {
    if minutes == 1 {
        "After 1 minute".to_owned()
    } else if minutes >= 120 && minutes.is_multiple_of(60) {
        format!("After {} hours", minutes.div_euclid(60))
    } else {
        format!("After {minutes} minutes")
    }
}

/// Title and value.
type Words = (String, String);

fn of(title: &str, value: String) -> Words {
    (title.to_owned(), value)
}

fn airpods(setting: crate::airpods::AirpodsSetting) -> Words {
    use crate::airpods::{AirpodsSetting, OneWayKind, TuneKind};
    match setting {
        AirpodsSetting::NoiseControl(m) => of(NOISE, said(&m)),
        AirpodsSetting::Tune(t) => {
            let title = match t.kind() {
                TuneKind::ConversationalAwareness => "Conversational awareness",
                TuneKind::OneBudNoiseCancelling => "Noise cancelling with one earbud",
                TuneKind::PressSpeed => "Press speed",
                TuneKind::PersonalizedVolume => "Personalized volume",
                TuneKind::VolumeSwipe => "Volume swipe",
                TuneKind::VolumeSwipeLength => "Volume swipe length",
            };
            of(title, said(&t))
        }
        AirpodsSetting::Send(w) => {
            let title = match w.kind() {
                OneWayKind::PressAndHold => "Press and hold",
                OneWayKind::EarDetection => "Automatic ear detection",
            };
            of(title, said(&w))
        }
    }
}

fn edifier(setting: EdifierSetting) -> Words {
    const TIMER: &str = "Power-off timer";
    match setting {
        EdifierSetting::NoiseControl(m) => of(NOISE, said(&m)),
        EdifierSetting::SoundMode(m) => of("Sound mode", said(&m)),
        EdifierSetting::Equalizer(p) => of(EQUALIZER, said(&p)),
        EdifierSetting::Touch(g, a) => of(g.words(), a.words().to_owned()),
        EdifierSetting::PutBackTouch(g) => of(g.words(), "Put back".to_owned()),
        EdifierSetting::PowerOffTimer(0) => of(TIMER, "Off".to_owned()),
        EdifierSetting::PowerOffTimer(m) => of(TIMER, format!("{m} minutes")),
        EdifierSetting::PutBackPowerOffTimer => of(TIMER, "Put back".to_owned()),
    }
}

fn bluetooth(setting: &Setting) -> Words {
    match setting {
        Setting::Listening(s) => {
            let mode = match s.mode {
                ListeningMode::NoiseCancelling => "Noise cancelling".to_owned(),
                ListeningMode::Wind => WIND.to_owned(),
                ListeningMode::Off => "Off".to_owned(),
                ListeningMode::Ambient => format!(
                    "Ambient sound, level {}{}",
                    s.ambient_level,
                    if s.focus_on_voice {
                        ", focus on voice"
                    } else {
                        ""
                    }
                ),
            };
            of(NOISE, mode)
        }
        Setting::EqPreset(p) => of(EQUALIZER, said(p)),
        Setting::EqBands(b) => of(BANDS, gains(*b)),
        Setting::TenBandEqBands(b) => of(BANDS, gains(*b)),
        Setting::TenBandEqPreset(p) => of(EQUALIZER, said(p)),
        Setting::SpeakToChat(on) => of("Speak-to-chat", on_off(*on)),
        Setting::Dsee(on) => of("DSEE", on_off(*on)),
        Setting::PauseWhenTakenOff(on) => of("Pause when taken off", on_off(*on)),
        Setting::VoiceNotifications(on) => of("Voice notifications", on_off(*on)),
        Setting::AutoPowerOff(v) => of("Auto power off", said(v)),
        Setting::SpeakToChatConfig(v) => of("Speak-to-chat details", said(v)),
        Setting::TouchFunctions(v) => of("Touch controls", said(v)),
        Setting::NcCycle(v) => of("Noise control button", said(v)),
        Setting::Listed(setting, value) => of(
            crate::sony::listed_title(*setting),
            crate::sony::listed_word(*setting, *value)
                .map_or_else(|| value.to_string(), ToOwned::to_owned),
        ),
        Setting::Galaxy(s) => galaxy(*s),
        Setting::Pixel(s) => pixel(s),
        Setting::Nothing(s) => nothing(*s),
        Setting::Soundcore(s) => soundcore(s),
        Setting::Bose(s) => bose(*s),
        Setting::Gfps(GfpsSetting::NoiseControl(m)) => of(NOISE, said(m)),
        Setting::Oppo(s) => oppo(s),
        Setting::Cambridge(s) => cambridge(*s),
        Setting::Xiaomi(s) => match s {
            XiaomiSetting::NoiseControl(m) => of(NOISE, said(m)),
            XiaomiSetting::EqPreset(p) => of(EQUALIZER, said(p)),
            XiaomiSetting::LowLatency(on) => of(LOW_LATENCY, on_off(*on)),
            XiaomiSetting::Strength(level) => of(LEVEL, said(level)),
            XiaomiSetting::AutoNoise(on) => of("Automatic noise cancelling", on_off(*on)),
            XiaomiSetting::AutoAnswer(on) => of("Auto answer", on_off(*on)),
            XiaomiSetting::Gesture { action, .. } => of(TOUCH, said(action)),
        },
        Setting::Sennheiser(s) => sennheiser(*s),
        Setting::Airpods(s) => airpods(*s),
        Setting::Edifier(s) => edifier(*s),
        Setting::Vivo(s) => match s {
            VivoSetting::NoiseControl(m) => of(NOISE, said(m)),
            VivoSetting::NoiseLevel(l) => of(LEVEL, said(l)),
            VivoSetting::Transparency(t) => of(TRANSPARENCY, said(t)),
            VivoSetting::Equalizer(p) => of(EQUALIZER, said(p)),
            VivoSetting::GameMode(on) => of(GAME, on_off(*on)),
            VivoSetting::WearDetection(on) => of("In-ear detection", on_off(*on)),
        },
        Setting::Earbuds(s) => of(earbuds(s.what), s.choice.label()),
        Setting::Jbl(s) => jbl(*s),
        Setting::Huawei(s) => huawei(*s),
        Setting::Jabra(s) => jabra(*s),
    }
}

fn cambridge(setting: CambridgeSetting) -> Words {
    match setting {
        CambridgeSetting::Mono(on) => of("Mono", on_off(on)),
        CambridgeSetting::NoiseControl(m) => of(NOISE, said(&m)),
        CambridgeSetting::AmbientMode(m) => of(NOISE, m.to_string()),
        CambridgeSetting::GameMode(on) => of("Game mode", on_off(on)),
        CambridgeSetting::WearDetect(on) => of("Wear detection", on_off(on)),
        CambridgeSetting::SleepMode(on) => of("Sleep mode", on_off(on)),
        CambridgeSetting::Loudness(on) => of("Dynamic equalizer", on_off(on)),
        CambridgeSetting::SideTone(on) => of("Side tone", on_off(on)),
        CambridgeSetting::AutoPowerOff(seconds) => {
            of("Automatic power off", format!("{seconds} seconds"))
        }
    }
}

fn huawei(setting: HuaweiSetting) -> Words {
    match setting {
        HuaweiSetting::NoiseControl(m) => of(NOISE, said(&m)),
        HuaweiSetting::CancellingLevel(l) => of(LEVEL, said(&l)),
        HuaweiSetting::LowLatency(on) => of(LOW_LATENCY, on_off(on)),
        HuaweiSetting::Equalizer(p) => of(EQUALIZER, said(&p)),
        HuaweiSetting::WearDetection(on) => of("Wearing detection", on_off(on)),
        HuaweiSetting::TouchControls(on) => of("Touch controls", on_off(on)),
        HuaweiSetting::AiAwareness(on) => of("AI awareness", on_off(on)),
        HuaweiSetting::AwarenessTime(time) => of("Goes back after", said(&time)),
        HuaweiSetting::DoubleTap(side, tap) => of(
            match side {
                crate::huawei::Side::Left => "Double tap, left",
                crate::huawei::Side::Right => "Double tap, right",
            },
            said(&tap),
        ),
        HuaweiSetting::Hold(action) => of("Press and hold", said(&action)),
        HuaweiSetting::HoldModes(modes) => of("Noise modes to step through", said(&modes)),
        HuaweiSetting::Gesture(slot, action) => of(
            crate::huawei::gesture_title(slot),
            crate::huawei::gesture_words(action),
        ),
    }
}

fn jbl(setting: JblSetting) -> Words {
    match setting {
        JblSetting::NoiseControl(m) => of(NOISE, said(&m)),
        JblSetting::NoiseCancellingLevel(l) => of(LEVEL, l.to_string()),
        JblSetting::Equalizer(p) => of(EQUALIZER, said(&p)),
        JblSetting::SpatialSound(v) => of("Spatial sound", said(&v)),
        JblSetting::LowVolumeEqualizer(on) => of("Low-volume equalizer", on_off(on)),
        JblSetting::VoicePrompts(on) => of("Voice prompts", on_off(on)),
        JblSetting::VoiceAware(v) => of("VoiceAware", said(&v)),
        JblSetting::Balance(v) => of("Balance", crate::jbl::balance_words(v)),
        JblSetting::PowerOff(PowerOff::Never) => of("Automatic power off", "Never".to_owned()),
        JblSetting::PowerOff(PowerOff::After(m)) => {
            of("Automatic power off", minutes_words(m.into()))
        }
        JblSetting::AdaptiveNoiseCancelling(on) => of("Adaptive noise cancelling", on_off(on)),
        JblSetting::AutoCompensation(on) => of("Automatic compensation", on_off(on)),
        JblSetting::AutoPlay(on) => of("Pause when taken off", on_off(on)),
        JblSetting::LeftTouch(set) => of("Touch controls, left", said(&set)),
        JblSetting::RightTouch(set) => of("Touch controls, right", said(&set)),
    }
}

fn jabra(setting: JabraSetting) -> Words {
    match setting {
        JabraSetting::NoiseMode(m) => of(NOISE, said(&m)),
        JabraSetting::HearThroughLevel(l) => of("HearThrough level", l.get().to_string()),
        JabraSetting::Equalizer(p) => of(EQUALIZER, said(&p)),
        JabraSetting::Curve(gains) => {
            let words = gains.map(|g| crate::jabra::gain_words(g.into()));
            of(EQUALIZER, words.join(", "))
        }
        JabraSetting::Switch(JabraSwitch::InEarDetection, on) => of("In-ear detection", on_off(on)),
        JabraSetting::Switch(JabraSwitch::AutoPause, on) => of("Pause when taken out", on_off(on)),
        JabraSetting::Switch(JabraSwitch::ReduceWind, on) => of("Reduce wind", on_off(on)),
        JabraSetting::Extra(extra, place) => of(
            crate::jabra::extra_title(extra),
            crate::jabra::extra_choices(extra)
                .get(usize::from(place))
                .map_or_else(|| place.to_string(), |word| (*word).to_owned()),
        ),
    }
}

/// Of a setting that no scene holds.
const TOUCH: &str = "Touch controls";

fn galaxy(setting: GalaxySetting) -> Words {
    match setting {
        GalaxySetting::NoiseControl(m) => of(NOISE, said(&m)),
        GalaxySetting::AmbientLevel(l) => of(AMBIENT_LEVEL, l.to_string()),
        GalaxySetting::AncLevel(l) => of(LEVEL, l.to_string()),
        GalaxySetting::DetectConversations(on) => of(CONVERSATIONS, on_off(on)),
        GalaxySetting::Eq(p) => of(EQUALIZER, said(&p)),
        GalaxySetting::LowLatency(on) => of(GAME, on_off(on)),
        GalaxySetting::ConversationTimeout(t) => of("Conversation time", said(&t)),
        GalaxySetting::StereoBalance(b) => of("Balance", b.to_string()),
        GalaxySetting::NoiseCycle(_)
        | GalaxySetting::TouchLock(_)
        | GalaxySetting::TouchAndHold { .. }
        | GalaxySetting::OutsideDoubleTap(_)
        | GalaxySetting::Sidetone(_)
        | GalaxySetting::OneEarbud(_)
        | GalaxySetting::AmbientCustom(_)
        | GalaxySetting::Switch(..)
        | GalaxySetting::Curve(_)
        | GalaxySetting::Find(_) => other(),
    }
}

/// The words of what no scene holds: nobody sees them, as [`Item::allowed`] is asked first.
fn other() -> Words {
    of("Another setting", "\u{2014}".to_owned())
}

fn pixel(setting: &PixelSetting) -> Words {
    match setting {
        PixelSetting::NoiseControl(m) => of(NOISE, said(m)),
        PixelSetting::VolumeEq(on) => of("Volume EQ", on_off(*on)),
        PixelSetting::EqBands(b) => {
            let whole = b.tenths().map(|t| {
                let sign = if t > 0 { "+" } else { "" };
                match t.checked_rem(10) {
                    Some(0) => format!("{sign}{}", t.checked_div(10).unwrap_or(0)),
                    _ => format!("{sign}{t}/10"),
                }
            });
            of(BANDS, whole.join(" "))
        }
        PixelSetting::EqPreset(p) => of(EQUALIZER, p.label().to_owned()),
        PixelSetting::Switch(_, on) => of(CONVERSATIONS, on_off(*on)),
        PixelSetting::HoldAction(..) | PixelSetting::HoldModes(_) | PixelSetting::Balance(_) => {
            other()
        }
    }
}

fn nothing(setting: NothingSetting) -> Words {
    match setting {
        NothingSetting::NoiseControl(m) => of(NOISE, said(&m)),
        NothingSetting::EqPreset(p) => of(EQUALIZER, said(&p)),
        NothingSetting::CustomEq(c) => of(BANDS, show(&c.json())),
        NothingSetting::EnhancedBass(b) => {
            let value = match (b.enabled, b.level) {
                (true, Some(level)) => format!("Level {level}"),
                (on, _) => on_off(on),
            };
            of("Enhanced bass", value)
        }
        NothingSetting::LowLatency(on) => of(LOW_LATENCY, on_off(on)),
        NothingSetting::SpatialAudio(on) => of(SPATIAL, on_off(on)),
        NothingSetting::PersonalizedAnc(_)
        | NothingSetting::InEarDetection(_)
        | NothingSetting::Multipoint(_)
        | NothingSetting::Gesture(_)
        | NothingSetting::PowerOffTime(_)
        | NothingSetting::PutBackPowerOffTime => other(),
    }
}

fn soundcore(setting: &SoundcoreSetting) -> Words {
    match setting {
        SoundcoreSetting::Ambient(m) => of(NOISE, said(m)),
        SoundcoreSetting::NcMode(m) => of("Noise cancelling by", said(m)),
        SoundcoreSetting::ManualLevel(l) => of(LEVEL, l.to_string()),
        SoundcoreSetting::Transparency(t) => of(TRANSPARENCY, said(t)),
        SoundcoreSetting::Transport(t) => of("Kind of place", said(t)),
        SoundcoreSetting::WindNoise(on) => of(WIND, on_off(*on)),
        SoundcoreSetting::EqPreset(p) => of(EQUALIZER, said(p)),
        SoundcoreSetting::EqCustom(b) => of(BANDS, gains(*b)),
        SoundcoreSetting::Flag(Flag::GamingMode, on) => of("Gaming mode", on_off(*on)),
        SoundcoreSetting::Flag(Flag::SurroundSound, on) => of("Surround sound", on_off(*on)),
        SoundcoreSetting::Flag(
            Flag::SoundLeakCompensation
            | Flag::TouchTone
            | Flag::AutoPlayPause
            | Flag::WearingTone
            | Flag::TouchLock
            | Flag::LowBatteryPrompt,
            _,
        )
        | SoundcoreSetting::EnvironmentDetection(_)
        | SoundcoreSetting::Gesture { .. }
        | SoundcoreSetting::NoiseCycle(_)
        | SoundcoreSetting::AutoPowerOff(_)
        | SoundcoreSetting::Immersive(_) => other(),
    }
}

fn bose(setting: BoseSetting) -> Words {
    match setting {
        BoseSetting::Anr(m) => of("Noise cancelling", said(&m)),
        BoseSetting::NoiseCancelling { level, enabled } => {
            let value = match (enabled, level) {
                (Some(false), _) => "Off".to_owned(),
                (_, Some(level)) => level.to_string(),
                (Some(true), None) => "On".to_owned(),
                (None, None) => "\u{2014}".to_owned(),
            };
            of(LEVEL, value)
        }
        BoseSetting::AudioMode(index) => of("Mode", {
            format!("Number {}", u32::from(index).saturating_add(1))
        }),
        BoseSetting::Eq(b) => of(EQUALIZER, gains(b.iter().map(|g| g.unwrap_or_default()))),
        BoseSetting::Spatial(m) => of(SPATIAL, said(&m)),
        BoseSetting::Multipoint(_)
        | BoseSetting::Sidetone(_)
        | BoseSetting::AutoAnswer(_)
        | BoseSetting::AutoPause(_)
        | BoseSetting::AutoTransparency(_)
        | BoseSetting::VoicePrompts { .. }
        | BoseSetting::AutoPowerOff(_)
        | BoseSetting::Own(..)
        | BoseSetting::Shortcut(..) => other(),
    }
}

fn oppo(setting: &OppoSetting) -> Words {
    match setting {
        OppoSetting::NoiseControl(m) => of(NOISE, said(m)),
        OppoSetting::EqPreset(p) => of(EQUALIZER, said(p)),
        OppoSetting::BassLevel(l) => of("Bass level", gains([*l])),
        OppoSetting::BassTone(tone, l) => of(self::tone(*tone), gains([*l])),
        OppoSetting::Switch(feature, on) => {
            let title = match feature {
                Feature::GameMode => GAME,
                Feature::WindNoise => WIND,
                Feature::VocalEnhancement => "Vocal enhancement",
                Feature::SpatialAudio => SPATIAL,
                Feature::DynamicBass => "Dynamic bass",
                Feature::InEarDetection
                | Feature::DualConnection
                | Feature::HighRes
                | Feature::AutoAnswer
                | Feature::HearingProfile => return other(),
            };
            of(title, on_off(*on))
        }
        OppoSetting::Gesture(..) | OppoSetting::CustomEq(_) | OppoSetting::Find(_) => other(),
    }
}

/// The title of one of the three bass levels.
pub(super) const fn tone(tone: Tone) -> &'static str {
    match tone {
        Tone::Low => "Low tones",
        Tone::Middle => "Middle tones",
        Tone::High => "High tones",
    }
}

/// The title of one band of a Sennheiser equalizer, from 0.
pub(super) fn sennheiser_band(band: u8) -> String {
    format!("Equalizer band {}", u32::from(band).saturating_add(1))
}

/// The name of a setting of [`crate::earbuds`]; the ones every brand has are called the same.
pub(super) const fn earbuds(what: What) -> &'static str {
    match what {
        What::Noise => NOISE,
        What::Cancelling => "Noise cancelling",
        What::Ambient => TRANSPARENCY,
        What::GameMode => GAME,
        What::Equalizer | What::Curve => EQUALIZER,
        What::Connection => "Connection",
        What::AdaptiveCancelling => "Adaptive noise cancelling",
        What::Delay => "Audio delay",
        What::WindNoise => "Wind noise reduction",
        What::AdaptiveSound => "Adaptive Sound",
        What::Loudness => "Loudness compensation",
        What::BassLevel => "Bass",
        What::Sharing => "Sharing detection",
        What::Alerts => "Attention alerts",
        What::AlertBaby => "Alert for a crying baby",
        What::AlertDog => "Alert for a barking dog",
        What::AlertSiren => "Alert for sirens",
        What::OneEarbud => "Noise cancelling with one earbud",
        What::CaseTones => "Case sounds",
        What::VoiceAware => "VoiceAware",
        What::Prompts => "Voice prompts",
        What::CallNoise => "Microphone noise reduction in calls",
        What::Mistouch => "Ignore touches while fitting",
        What::HoldVolume => "Hold to change the volume",
        What::SwapSides => "Wear either earbud in either ear",
        What::DropAlert => "Alert when an earbud drops",
        What::OneEarStereo => "Both channels in one earbud",
        What::ButtonSounds => "Button sounds",
        What::BusyLight => "Busy light",
        What::RefuseCalls => "Refuse calls",
        What::MuteReminder => "Reminder while muted",
        What::LiftToMute => "Lift the microphone to mute",
        What::TakenOut => "When an earbud is taken out",
        What::MovieMode => "Movie mode",
        What::SpatialAudio => "Spatial audio",
        What::DynamicEq => "Dynamic equalizer",
        What::Bass => "Bass boost",
        What::TwoDevices => "Two devices at once",
        What::InEar => "In-ear detection",
        What::Touch | What::Key(_) => TOUCH,
        What::Microphone => "Microphone",
        What::AutoOff => "Automatic power off",
    }
}

fn sennheiser(setting: SennheiserSetting) -> Words {
    match setting {
        SennheiserSetting::NoiseCancelling(on) => of("Noise cancelling", on_off(on)),
        SennheiserSetting::Adaptive(on) => of("Adaptive noise cancelling", on_off(on)),
        SennheiserSetting::AntiWind(w) => of("Anti-wind", said(&w)),
        SennheiserSetting::Switch(Switch::Transparency, on) => of(TRANSPARENCY, on_off(on)),
        SennheiserSetting::Switch(Switch::BassBoost, on) => of("Bass boost", on_off(on)),
        SennheiserSetting::TransparencyLevel(l) => of("Transparency level", l.to_string()),
        SennheiserSetting::EqualizerBand { band, gain } => (sennheiser_band(band), tenths(gain)),
        SennheiserSetting::Switch(
            Switch::PauseInTransparency
            | Switch::OnHead
            | Switch::SmartPause
            | Switch::AutoAnswer
            | Switch::ComfortCall
            | Switch::Touch
            | Switch::BatteryProtection
            | Switch::LowLatency
            | Switch::Immersive
            | Switch::HeadTracking,
            _,
        )
        | SennheiserSetting::AutoPowerOff(_)
        | SennheiserSetting::Sidetone(_)
        | SennheiserSetting::Prompts(_)
        | SennheiserSetting::TapSensitivity(_)
        | SennheiserSetting::Tap(..)
        | SennheiserSetting::Pick(..)
        | SennheiserSetting::SoundMode(_) => other(),
    }
}

fn zone(zone: LightZone) -> &'static str {
    match zone {
        LightZone::Whole => "all",
        LightZone::Logo => "logo",
        LightZone::Wheel => "wheel",
        LightZone::Strip => "strip",
        LightZone::Keys => "keys",
        LightZone::Sides => "sides",
        LightZone::Below => "below the keys",
        LightZone::Stages => "DPI stages",
    }
}

fn dpi(d: Dpi) -> String {
    if d.x == d.y {
        d.x.to_string()
    } else {
        format!("{} \u{d7} {}", d.x, d.y)
    }
}

fn light(l: Light) -> String {
    let effect = match l.effect {
        LightEffect::Off => "Off",
        LightEffect::Static => "One colour",
        LightEffect::Breathing => "Breathing",
        LightEffect::Spectrum => "All colours",
        LightEffect::Wave => "Wave",
        LightEffect::Reactive => "When pressed",
        LightEffect::BreathingTwo => "Breathing, two colours",
        LightEffect::BreathingRandom => "Breathing, all colours",
        LightEffect::WaveBack => "Wave, the other way",
        LightEffect::Starlight => "Stars",
        LightEffect::Ripple => "Ring when pressed",
        LightEffect::Other | LightEffect::Unknown(_) => "Its own",
    };
    let colours = [l.colour, l.second].into_iter().flatten();
    let colours = colours.filter(|_| l.effect != LightEffect::Off);
    let colours = colours.map(|c| format!(", #{:02X}{:02X}{:02X}", c.r, c.g, c.b));
    format!("{effect}{}", colours.collect::<String>())
}

fn seconds(after: u16) -> String {
    match (after, after.checked_div(60), after.checked_rem(60)) {
        (0, _, _) => "Never".to_owned(),
        (_, Some(minutes), Some(0)) => minutes_words(minutes.into()),
        _ => format!("After {after} seconds"),
    }
}

fn stage_words(stage: u8) -> String {
    format!("Stage {}", u32::from(stage).saturating_add(1))
}

const fn timer_title(timer: SleepTimer) -> &'static str {
    match timer {
        SleepTimer::LightsReceiver => "Lights off, by receiver",
        SleepTimer::LightsBluetooth => "Lights off, by Bluetooth",
        SleepTimer::DeepReceiver => "Sleeps, by receiver",
        SleepTimer::DeepBluetooth => "Sleeps, by Bluetooth",
    }
}

const fn lit_title(state: LitWhile) -> &'static str {
    match state {
        LitWhile::HandsAway => "Light stays on, hands away",
        LitWhile::HandsNear => "Light stays on, hands near",
        LitWhile::Charging => "Light stays on, on the cable",
    }
}

fn input(setting: &InputSetting) -> Words {
    match setting {
        InputSetting::Dpi(d) => of("DPI now", dpi(*d)),
        InputSetting::DpiStages(s) => {
            let all: Vec<String> = s.stages.iter().map(|d| dpi(*d)).collect();
            of("DPI stages", all.join(", "))
        }
        InputSetting::StageColours(all) => {
            let all: Vec<String> = all
                .iter()
                .map(|c| format!("#{}", colour_word(*c)))
                .collect();
            of("Colours of the stages", all.join(", "))
        }
        InputSetting::PollingRate(hz) => of("Polling rate", format!("{hz} Hz")),
        InputSetting::SleepAfter(s) => of("Sleeps", seconds(*s)),
        InputSetting::Sleep(timer, s) => of(timer_title(*timer), seconds(*s)),
        InputSetting::Debounce(ms) => of("Debounce", format!("{ms} ms")),
        InputSetting::Wheel(WheelMode::Steps) => of("Wheel", "In steps".to_owned()),
        InputSetting::Wheel(WheelMode::Free) => of("Wheel", "Free".to_owned()),
        InputSetting::Wheel(WheelMode::FineSteps) => of("Wheel", "In fine steps".to_owned()),
        InputSetting::Rotation(degrees) => of("Rotation of the sensor", rotation_words(*degrees)),
        InputSetting::DynamicSensitivity(on) => of("Dynamic sensitivity", on_off(*on)),
        InputSetting::SensitivityCurve(curve) => {
            of("Curve of dynamic sensitivity", plain(curve_word(*curve)))
        }
        InputSetting::ReceiverLamp(shows) => of("Lamp of the receiver", plain(lamp_word(*shows))),
        InputSetting::ReceiverLamps(all) => of(
            "Lamps of the receiver",
            plain(&all.map(lamp_word).join(", ")),
        ),
        InputSetting::ScreenBrightness(percent) => {
            of("Brightness of the screen", format!("{percent}%"))
        }
        InputSetting::More(more, v) => (more.title().to_owned(), more.value_name(*v)),
        InputSetting::CrownSmooth(on) => of("Crown turns smoothly", on_off(*on)),
        InputSetting::WheelAcceleration(on) => of("Wheel acceleration", on_off(*on)),
        InputSetting::SmartReel(on) => of("Smart reel", on_off(*on)),
        InputSetting::DpiShift(stage) => of("Shift DPI", stage_words(*stage)),
        InputSetting::DpiStart(stage) => of("DPI at the start", stage_words(*stage)),
        InputSetting::DpiActive(stage) => of("Profile 1 DPI stage", stage_words(*stage)),
        InputSetting::LiftOff(l) => of("Lift-off distance", plain(&lift_word(*l))),
        InputSetting::StraightLines(on) => of("Straight lines", on_off(*on)),
        InputSetting::MotionSync(on) => of("Motion sync", on_off(*on)),
        InputSetting::RippleControl(on) => of("Ripple control", on_off(*on)),
        InputSetting::SensorMode(mode) => of("Performance mode", sensor_name(*mode).to_owned()),
        InputSetting::WheelRelease(speed) => {
            let value = if *speed == NEVER_FREED {
                "Never".to_owned()
            } else {
                format!("{speed} quarter turns a second")
            };
            of("A fast turn frees the wheel", value)
        }
        InputSetting::WheelForce(percent) => of("Wheel force", format!("{percent}%")),
        InputSetting::KeysLit(on) => of("Light of the keys", on_off(*on)),
        InputSetting::PerformanceMode(on) => of("Performance mode", on_off(*on)),
        InputSetting::WheelStage(stage) => of("Wheel stage", stage.to_string()),
        InputSetting::KeyLight(light) => of("Light of the keys", plain(&key_light_words(*light))),
        InputSetting::ScrollReversed(on) => of("Scroll the other way", on_off(*on)),
        InputSetting::ThumbWheelReversed(on) => of("Thumb wheel the other way", on_off(*on)),
        InputSetting::PointerSpeed(percent) => of("Pointer speed", format!("{percent}%")),
        InputSetting::FnKeysFirst(on) => of("F1 to F12 without Fn", on_off(*on)),
        InputSetting::KeyOff(key, on) => (format!("Switch off {}", lock_name(*key)), on_off(*on)),
        InputSetting::KeySystem(systems) => of("Keys are for", systems_words(*systems)),
        InputSetting::LitFor(state, s) => of(lit_title(*state), seconds(*s)),
        InputSetting::Haptics(percent) => of("Vibration", format!("{percent}%")),
        InputSetting::RapidAllTheWay(on) => of("Rapid trigger all the way", on_off(*on)),
        InputSetting::Profile(n) => of(
            "Profile in use",
            u32::from(*n).saturating_add(1).to_string(),
        ),
        InputSetting::OnboardProfiles(on) => of("Onboard profiles", on_off(*on)),
        InputSetting::ArrowSwap(on) => of("Arrow keys and WASD swapped", on_off(*on)),
        InputSetting::Light(z, l) => (format!("Light: {}", zone(*z)), light(*l)),
        InputSetting::Brightness(z, p) => (format!("Brightness: {}", zone(*z)), format!("{p}%")),
        InputSetting::Layers(_) | InputSetting::LayoutOptions(_) => other(),
    }
}
