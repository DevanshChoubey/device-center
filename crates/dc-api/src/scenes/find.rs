//! What a device says now that a scene can hold.
//!
//! Only a value the device confirmed, read on this link, is taken: never an old one, one that waits for the
//! device, or one it did not confirm (rules A1, A2, A5). A setting that this app does not change on the model is not
//! listed at all, by the same checks the pages and the sessions use.

use dc_core::{Freshness, LinkState, Reading, WriteState};
use dc_protocol::sony::v2::TEN_BAND_PRESETS;

use super::item::{Item, scene_setting};
use super::words::{self, BANDS, EQUALIZER, LEVEL, NOISE, sennheiser_band};
use crate::bose::{BoseReadings, BoseSetting};
use crate::earbuds::EarbudsSetting;
use crate::edifier::EdifierSetting;
use crate::headsets::{Base, HeadsetSetting, HeadsetSnapshot, HeadsetState};
use crate::huawei::{HuaweiSetting, settable_modes as huawei_modes};
use crate::input_devices::{
    InputKeys, InputSettings, InputSnapshot, InputState, KeyAction, KeyChange,
};
use crate::jabra::{Equalizer as JabraEqualizer, JabraSetting, Switch as JabraSwitch};
use crate::jbl::JblSetting;
use crate::nothing::{NothingEq, NothingFeature, NothingReadings, NothingSetting};
use crate::oppo::{Feature, OppoSetting, Tone};
use crate::pixel::{AncState, PixelSetting, PixelSwitch};
use crate::sennheiser::{SennheiserReadings, SennheiserSetting, Switch};
use crate::soundcore::{EqState, SoundcoreOffer, SoundcoreReadings, SoundcoreSetting, whole_db};
use crate::vivo::VivoSetting;
use crate::xiaomi::{XiaomiFeature, XiaomiSetting};
use crate::{
    DeviceSnapshot, GalaxyReadings, GalaxySetting, GfpsSetting, Setting, Silence, galaxy_can_set,
    gfps_can_set,
};

/// Why a setting cannot be in a scene now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gap {
    /// It was not read on this link, or could not be.
    NotRead,
    /// Its value is from before the link was lost, or the device stopped answering.
    Old,
    /// A change of it waits for the device.
    Waiting,
    /// The device did not confirm the last change of it.
    NotConfirmed,
    /// The device reports a value this app cannot set.
    CannotSet,
}

impl Gap {
    /// The gap as a sentence without its full stop.
    #[must_use]
    pub const fn words(self) -> &'static str {
        match self {
            Self::NotRead => "Not read, so it cannot be in the scene",
            Self::Old => "Only an old value is known, so it cannot be in the scene",
            Self::Waiting => "A change of it still waits for the device",
            Self::NotConfirmed => "The device did not confirm its last change",
            Self::CannotSet => "Device Center cannot set the value it has now",
        }
    }
}

/// A setting of a device that a scene can hold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// What it is called.
    pub title: String,
    /// What the device says now.
    pub now: Result<Item, Gap>,
    /// Whether it can be changed without the device storing it.
    pub for_now: ForNow,
    /// Whether somebody is known to have changed it so on this model.
    pub tried_for_now: bool,
}

/// Which values a setting can be given without the device storing them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ForNow {
    /// None: it stores them, or nobody knows.
    No,
    /// Every one it takes.
    Any,
    /// Only these, which it has stored already.
    OneOf(Vec<Item>),
}

impl Found {
    /// Whether the device may store `item`, another value of this setting ([`Item::memory`]).
    #[must_use]
    pub fn kept(&self, item: &Item) -> Option<bool> {
        Some(match &self.for_now {
            ForNow::No => true,
            ForNow::Any => false,
            ForNow::OneOf(all) => !all.contains(item),
        })
    }
}

/// The value the device confirmed, if it is current.
fn current<T>(reading: &Reading<WriteState<T>>) -> Result<&T, Gap> {
    match reading {
        Reading::Value { value, freshness } => match freshness {
            Freshness::Stale { .. } => Err(Gap::Old),
            Freshness::Live { .. } | Freshness::Snapshot { .. } => match value {
                WriteState::Confirmed(v) => Ok(v),
                WriteState::Pending { .. } => Err(Gap::Waiting),
                WriteState::NotConfirmed { .. } => Err(Gap::NotConfirmed),
            },
        },
        Reading::Error(_) | Reading::Unsupported { .. } => Err(Gap::NotRead),
    }
}

/// Whether the value has a number this version does not know anywhere in it: those are never sent.
pub(super) fn has_unknown(setting: &impl serde::Serialize) -> bool {
    fn inside(v: &serde_json::Value) -> bool {
        match v {
            serde_json::Value::String(s) => s == "Unknown",
            serde_json::Value::Array(all) => all.iter().any(inside),
            serde_json::Value::Object(all) => all.iter().any(|(k, v)| k == "Unknown" || inside(v)),
            serde_json::Value::Null | serde_json::Value::Bool(_) | serde_json::Value::Number(_) => {
                false
            }
        }
    }
    serde_json::to_value(setting).map_or(true, |v| inside(&v))
}

/// Collects the settings of one Bluetooth device.
struct Finder<'a> {
    /// Whether this app changes the setting on this model.
    changes: &'a dyn Fn(&Setting) -> bool,
    list: Vec<Found>,
}

impl Finder<'_> {
    /// Lists the setting `to` makes of the reading's value; `None` from it is a value that cannot be set.
    fn take<T>(
        &mut self,
        title: &str,
        reading: &Reading<WriteState<T>>,
        to: impl Fn(&T) -> Option<Setting>,
    ) {
        if matches!(reading, Reading::Unsupported { .. }) {
            return;
        }
        let now = match current(reading) {
            Err(gap) => Err(gap),
            Ok(value) => match to(value).filter(|s| !has_unknown(s)) {
                None => Err(Gap::CannotSet),
                // The model does not take it, or not now: not something a scene could do.
                Some(setting) if !(self.changes)(&setting) => return,
                Some(setting) => Ok(Item::Bluetooth(setting)),
            },
        };
        self.list.push(Found {
            title: title.to_owned(),
            now,
            for_now: ForNow::No,
            tried_for_now: false,
        });
    }
}

/// Whether the device is connected and answers.
fn answers(s: &DeviceSnapshot) -> bool {
    matches!(s.link, LinkState::Connected { .. })
        && match s.silence {
            Silence::Answering => true,
            Silence::Silent { .. } => false,
        }
}

/// What a Bluetooth device says now, in the order it is set in. Empty when it is not connected, does not answer, or
/// has nothing a scene can hold.
#[must_use]
pub(super) fn of_device(s: &DeviceSnapshot) -> Vec<Found> {
    if !answers(s) {
        return Vec::new();
    }
    let changes = |setting: &Setting| changes(s, setting);
    let mut f = Finder {
        changes: &changes,
        list: Vec::new(),
    };
    if let Some(g) = &s.galaxy {
        galaxy(&mut f, g);
    } else if let Some(p) = &s.pixel {
        f.take(NOISE, &p.noise_control, |m| match m {
            AncState::Known(mode) => Some(Setting::Pixel(PixelSetting::NoiseControl(*mode))),
            AncState::Unavailable | AncState::Unknown(_) => None,
        });
        f.take("Volume EQ", &p.volume_eq, |on| {
            Some(Setting::Pixel(PixelSetting::VolumeEq(*on)))
        });
        f.take(BANDS, &p.eq, |b| {
            Some(Setting::Pixel(PixelSetting::EqBands(*b)))
        });
        f.take("Detect conversations", &p.conversation_detection, |on| {
            let switch = PixelSwitch::ConversationDetection;
            Some(Setting::Pixel(PixelSetting::Switch(switch, *on)))
        });
    } else if let Some(g) = &s.gfps {
        f.take(NOISE, &g.noise_control, |m| {
            Some(Setting::Gfps(GfpsSetting::NoiseControl(*m)))
        });
    } else if let Some(b) = &s.bose {
        bose(&mut f, b);
    } else if let Some(n) = &s.nothing {
        nothing(&mut f, n);
    } else if let Some(c) = &s.soundcore {
        soundcore(&mut f, c);
    } else if s.oppo.is_some() {
        oppo(&mut f, s);
    } else if let Some(c) = &s.cambridge {
        f.take("Mono", &c.mono, |on| {
            Some(Setting::Cambridge(
                crate::cambridge::CambridgeSetting::Mono(*on),
            ))
        });
    } else if let Some(h) = &s.sennheiser {
        sennheiser(&mut f, h);
    } else {
        others(&mut f, s);
    }
    f.list
}

/// The families with a few settings each, and Sony.
fn others(f: &mut Finder<'_>, s: &DeviceSnapshot) {
    if let Some(x) = &s.xiaomi {
        let to = |x| Some(Setting::Xiaomi(x));
        f.take(NOISE, &x.noise_control, |m| {
            to(XiaomiSetting::NoiseControl(*m))
        });
        f.take(EQUALIZER, &x.eq_preset, |p| to(XiaomiSetting::EqPreset(*p)));
        f.take("Low latency", &x.low_latency, |on| {
            to(XiaomiSetting::LowLatency(*on))
        });
    } else if let Some(a) = &s.airpods {
        f.take(NOISE, &a.noise_control, |m| {
            let mode = crate::airpods::AirpodsSetting::NoiseControl(*m);
            Some(Setting::Airpods(mode))
        });
    } else if let Some(e) = &s.edifier {
        let to = |x| Some(Setting::Edifier(x));
        f.take(NOISE, &e.noise_control, |m| {
            to(EdifierSetting::NoiseControl(*m))
        });
        f.take("Sound mode", &e.sound_mode, |m| {
            to(EdifierSetting::SoundMode(*m))
        });
        f.take(EQUALIZER, &e.equalizer, |p| {
            to(EdifierSetting::Equalizer(*p))
        });
    } else if let Some(v) = &s.vivo {
        let to = |x| Some(Setting::Vivo(x));
        f.take(NOISE, &v.noise_control, |m| {
            to(VivoSetting::NoiseControl(*m))
        });
        f.take(LEVEL, &v.noise_level, |l| to(VivoSetting::NoiseLevel(*l)));
        f.take("Transparency", &v.transparency, |t| {
            to(VivoSetting::Transparency(*t))
        });
        f.take(EQUALIZER, &v.equalizer, |p| to(VivoSetting::Equalizer(*p)));
        f.take("Game mode", &v.game_mode, |on| {
            to(VivoSetting::GameMode(*on))
        });
    } else if let Some(e) = &s.earbuds {
        for setting in &e.settings {
            let what = setting.what;
            if scene_setting(what) {
                f.take(words::earbuds(what), &setting.reading, |c| {
                    Some(Setting::Earbuds(EarbudsSetting { what, choice: *c }))
                });
            }
        }
    } else if let Some(j) = &s.jbl {
        jbl(f, j);
    } else if let Some(h) = &s.huawei {
        let to = |x| Some(Setting::Huawei(x));
        f.take(NOISE, &h.noise_control, |m| {
            to(HuaweiSetting::NoiseControl(*m))
        });
        f.take(LEVEL, &h.cancelling_level, |l| {
            to(HuaweiSetting::CancellingLevel(*l))
        });
        f.take(EQUALIZER, &h.eq_preset, |p| {
            to(HuaweiSetting::Equalizer(*p))
        });
        f.take("Low latency", &h.low_latency, |on| {
            to(HuaweiSetting::LowLatency(*on))
        });
    } else if let Some(j) = &s.jabra {
        jabra(f, j);
    } else {
        sony(f, s);
    }
}

fn jbl(f: &mut Finder<'_>, j: &crate::jbl::JblReadings) {
    let to = |x| Some(Setting::Jbl(x));
    f.take(NOISE, &j.noise_control, |m| {
        to(JblSetting::NoiseControl(*m))
    });
    f.take(LEVEL, &j.noise_cancelling_level, |l| {
        to(JblSetting::NoiseCancellingLevel(*l))
    });
    f.take(EQUALIZER, &j.equalizer, |p| to(JblSetting::Equalizer(*p)));
    f.take("Spatial sound", &j.spatial_sound, |v| {
        to(JblSetting::SpatialSound(*v))
    });
    f.take("Low-volume equalizer", &j.low_volume_equalizer, |on| {
        to(JblSetting::LowVolumeEqualizer(*on))
    });
    f.take("Balance", &j.balance, |v| to(JblSetting::Balance(*v)));
    f.take("Voice prompts", &j.voice_prompts, |on| {
        to(JblSetting::VoicePrompts(*on))
    });
    f.take("VoiceAware", &j.voice_aware, |v| {
        to(JblSetting::VoiceAware(*v))
    });
    f.take("Automatic power off", &j.power_off, |v| {
        to(JblSetting::PowerOff(*v))
    });
    f.take(
        "Adaptive noise cancelling",
        &j.adaptive_noise_cancelling,
        |on| to(JblSetting::AdaptiveNoiseCancelling(*on)),
    );
    f.take("Automatic compensation", &j.auto_compensation, |on| {
        to(JblSetting::AutoCompensation(*on))
    });
    f.take("Pause when taken off", &j.auto_play, |on| {
        to(JblSetting::AutoPlay(*on))
    });
}

fn jabra(f: &mut Finder<'_>, j: &crate::jabra::JabraReadings) {
    let to = |x| Some(Setting::Jabra(x));
    f.take(NOISE, &j.noise_mode, |m| to(JabraSetting::NoiseMode(*m)));
    f.take("HearThrough level", &j.hear_through_level, |l| {
        to(JabraSetting::HearThroughLevel(*l))
    });
    f.take(EQUALIZER, &j.equalizer, |e| match e {
        JabraEqualizer::Preset(p) => to(JabraSetting::Equalizer(*p)),
        // Own gains can be set on one model only.
        JabraEqualizer::Custom(_) => None,
    });
    for (title, switch) in [
        ("In-ear detection", JabraSwitch::InEarDetection),
        ("Pause when taken out", JabraSwitch::AutoPause),
        ("Reduce wind", JabraSwitch::ReduceWind),
    ] {
        f.take(title, j.switch(switch), |on| {
            to(JabraSetting::Switch(switch, *on))
        });
    }
}

fn sony(f: &mut Finder<'_>, s: &DeviceSnapshot) {
    f.take(NOISE, &s.listening, |v| Some(Setting::Listening(*v)));
    f.take(EQUALIZER, &s.equalizer, |e| {
        Some(Setting::EqPreset(e.preset))
    });
    f.take(BANDS, &s.equalizer, |e| Some(Setting::EqBands(e.bands)));
    if let Some(ten) = &s.ten_band_equalizer {
        f.take(EQUALIZER, ten, |e| {
            TEN_BAND_PRESETS
                .contains(&e.preset)
                .then_some(Setting::TenBandEqPreset(e.preset))
        });
        f.take(BANDS, ten, |e| {
            // A write makes them the user's own preset, so only that one can be brought back.
            (e.preset == crate::TenBandPreset::Custom).then_some(Setting::TenBandEqBands(e.bands))
        });
    }
    f.take("Speak-to-chat", &s.speak_to_chat, |on| {
        Some(Setting::SpeakToChat(*on))
    });
    f.take("DSEE", &s.dsee, |on| Some(Setting::Dsee(*on)));
}

fn galaxy(f: &mut Finder<'_>, g: &GalaxyReadings) {
    let to = |x| Some(Setting::Galaxy(x));
    f.take(NOISE, &g.noise_control, |m| {
        to(GalaxySetting::NoiseControl(*m))
    });
    f.take("Ambient level", &g.ambient_level, |l| {
        to(GalaxySetting::AmbientLevel(*l))
    });
    f.take(LEVEL, &g.anc_level, |l| to(GalaxySetting::AncLevel(*l)));
    f.take("Detect conversations", &g.detect_conversations, |on| {
        to(GalaxySetting::DetectConversations(*on))
    });
    f.take(EQUALIZER, &g.eq, |p| to(GalaxySetting::Eq(*p)));
    f.take("Game mode", &g.low_latency, |on| {
        to(GalaxySetting::LowLatency(*on))
    });
}

fn bose(f: &mut Finder<'_>, b: &BoseReadings) {
    let to = |x| Some(Setting::Bose(x));
    f.take("Noise cancelling", &b.anr, |m| to(BoseSetting::Anr(*m)));
    f.take("Mode", &b.audio_mode, |m| {
        (m.index != crate::bose::AudioMode::NONE_ACTIVE)
            .then_some(Setting::Bose(BoseSetting::AudioMode(m.index)))
    });
    f.take(LEVEL, &b.noise_cancelling, |c| {
        // Switching it on or off ignores the level (`docs/bose-id-audit.md`), so one of the two is asked.
        to(BoseSetting::NoiseCancelling {
            level: c.enabled.then_some(c.level),
            enabled: (!c.enabled).then_some(false),
        })
    });
    f.take(EQUALIZER, &b.eq, |bands| match bands.as_slice() {
        [bass, mid, treble] => to(BoseSetting::Eq([
            Some(bass.gain),
            Some(mid.gain),
            Some(treble.gain),
        ])),
        _ => None,
    });
    f.take("Spatial audio", &b.spatial, |m| {
        to(BoseSetting::Spatial(*m))
    });
}

fn nothing(f: &mut Finder<'_>, n: &NothingReadings) {
    let to = |x| Some(Setting::Nothing(x));
    f.take(NOISE, &n.noise_control, |m| {
        to(NothingSetting::NoiseControl(*m))
    });
    f.take(EQUALIZER, &n.eq_preset, |p| {
        // The earbuds choose "advanced" themselves.
        n.choices
            .eq
            .contains(p)
            .then_some(Setting::Nothing(NothingSetting::EqPreset(*p)))
    });
    if matches!(current(&n.eq_preset), Ok(NothingEq::Custom)) {
        f.take(BANDS, &n.custom_eq, |c| to(NothingSetting::CustomEq(*c)));
    }
    f.take("Enhanced bass", &n.enhanced_bass, |b| {
        // On without its level is not enough to bring it back.
        (!b.enabled || b.level.is_some())
            .then_some(Setting::Nothing(NothingSetting::EnhancedBass(*b)))
    });
    f.take("Spatial audio", &n.spatial_audio, |on| {
        to(NothingSetting::SpatialAudio(*on))
    });
    f.take("Low latency", &n.low_latency, |on| {
        to(NothingSetting::LowLatency(*on))
    });
}

fn soundcore(f: &mut Finder<'_>, c: &SoundcoreReadings) {
    let to = |x| Some(Setting::Soundcore(x));
    f.take(NOISE, &c.ambient, |m| to(SoundcoreSetting::Ambient(*m)));
    f.take("Noise cancelling by", &c.nc_mode, |m| {
        to(SoundcoreSetting::NcMode(*m))
    });
    f.take(LEVEL, &c.manual_level, |l| {
        to(SoundcoreSetting::ManualLevel(*l))
    });
    f.take("Transparency", &c.transparency, |t| {
        to(SoundcoreSetting::Transparency(*t))
    });
    f.take("Kind of place", &c.transport, |t| {
        to(SoundcoreSetting::Transport(*t))
    });
    f.take("Wind noise reduction", &c.wind_noise, |on| {
        to(SoundcoreSetting::WindNoise(*on))
    });
    let custom = matches!(current(&c.equalizer), Ok(EqState::Custom(_)));
    f.take(
        if custom { BANDS } else { EQUALIZER },
        &c.equalizer,
        |e| match e {
            EqState::Preset(p) => to(SoundcoreSetting::EqPreset(*p)),
            EqState::Custom(tenths) => {
                let mut whole = [0; 8];
                for (slot, t) in whole.iter_mut().zip(tenths) {
                    *slot = whole_db(*t)?;
                }
                to(SoundcoreSetting::EqCustom(whole))
            }
            // The result of a hearing test is left alone.
            EqState::HearId { .. } => None,
        },
    );
    for flag in &c.flags {
        let item = Item::Bluetooth(Setting::Soundcore(SoundcoreSetting::Flag(flag.flag, true)));
        if item.allowed() {
            f.take(&words::title(&item), &flag.reading, |on| {
                to(SoundcoreSetting::Flag(flag.flag, *on))
            });
        }
    }
}

fn oppo(f: &mut Finder<'_>, s: &DeviceSnapshot) {
    let Some(o) = &s.oppo else { return };
    let to = |x| Some(Setting::Oppo(x));
    f.take(NOISE, &o.noise_control, |m| {
        to(OppoSetting::NoiseControl(*m))
    });
    f.take(EQUALIZER, &o.eq_preset, |p| to(OppoSetting::EqPreset(*p)));
    for feature in Feature::ALL {
        let switch = OppoSetting::Switch(feature, true);
        let item = Item::Bluetooth(Setting::Oppo(switch));
        if item.allowed() {
            f.take(&words::title(&item), o.switch(feature), |on| {
                to(OppoSetting::Switch(feature, *on))
            });
        }
    }
    // After dynamic bass, which it needs.
    if matches!(current(&o.dynamic_bass), Ok(true)) {
        f.take("Bass level", &o.bass_level, |l| {
            to(OppoSetting::BassLevel(*l))
        });
        for tone in Tone::ALL {
            f.take(words::tone(tone), &o.bass_tones, |tones| {
                to(OppoSetting::BassTone(tone, tones.of(tone)))
            });
        }
    }
}

fn sennheiser(f: &mut Finder<'_>, h: &SennheiserReadings) {
    let to = |x| Some(Setting::Sennheiser(x));
    f.take("Noise cancelling", &h.noise_cancelling, |on| {
        to(SennheiserSetting::NoiseCancelling(*on))
    });
    f.take("Adaptive noise cancelling", &h.adaptive, |on| {
        to(SennheiserSetting::Adaptive(*on))
    });
    f.take("Anti-wind", &h.anti_wind, |w| {
        to(SennheiserSetting::AntiWind(*w))
    });
    f.take("Transparency", &h.transparency, |on| {
        to(SennheiserSetting::Switch(Switch::Transparency, *on))
    });
    if !crate::sennheiser::transparency_level_ignored(h) {
        f.take("Transparency level", &h.transparency_level, |l| {
            to(SennheiserSetting::TransparencyLevel(*l))
        });
    }
    f.take("Bass boost", &h.bass_boost, |on| {
        to(SennheiserSetting::Switch(Switch::BassBoost, *on))
    });
    let bands = h.equalizer.value().map_or(0, |g| g.shown().len());
    for index in 0..bands {
        let Ok(band) = u8::try_from(index) else { break };
        f.take(&sennheiser_band(band), &h.equalizer, |gains| {
            let gain = *gains.get(index)?;
            to(SennheiserSetting::EqualizerBand { band, gain })
        });
    }
}

/// Whether the Sony model of `s` has no reason of its own against a change.
fn sony_takes(s: &DeviceSnapshot, refuses: fn(&str) -> Option<&'static str>) -> bool {
    s.model.and_then(refuses).is_none() && !sony_reads_only(s)
}

/// Whether this app changes `setting` on this device, by the check its brand's session makes.
#[must_use]
pub fn changes(s: &DeviceSnapshot, setting: &Setting) -> bool {
    match setting {
        Setting::Listening(v) => {
            s.listening_modes.contains(&v.mode)
                && crate::sony::refuses_listening(s).is_none()
                && !sony_reads_only(s)
        }
        Setting::TenBandEqBands(_) => sony_takes(s, crate::sony::refuses_ten_bands),
        Setting::TenBandEqPreset(_) => sony_takes(s, crate::sony::refuses_ten_band_presets),
        Setting::PauseWhenTakenOff(_) => sony_takes(s, crate::sony::refuses_pause),
        Setting::EqPreset(_)
        | Setting::EqBands(_)
        | Setting::SpeakToChat(_)
        | Setting::SpeakToChatConfig(_)
        | Setting::Dsee(_)
        | Setting::AutoPowerOff(_)
        | Setting::VoiceNotifications(_)
        | Setting::TouchFunctions(_)
        | Setting::NcCycle(_) => !sony_reads_only(s),
        Setting::Listed(setting, _) => s.listed.contains_key(setting) && !sony_reads_only(s),
        Setting::Galaxy(x) => galaxy_can_set(s, x).is_ok(),
        Setting::Pixel(x) => crate::pixel::refusal(s, *x).is_none(),
        Setting::Gfps(x) => gfps_can_set(s, *x).is_ok(),
        Setting::Nothing(x) => {
            let on = |f| {
                let n = s.nothing.as_ref();
                n.is_some_and(|n| n.change_refusal(f).is_none())
            };
            nothing_feature(*x).is_some_and(on)
        }
        Setting::Soundcore(x) => SoundcoreOffer::of(s).is_some_and(|o| {
            o.read_only().is_none() && o.refusal(*x).is_none() && o.off_in_this_mode(*x).is_none()
        }),
        Setting::Bose(x) => s
            .model
            .is_some_and(|m| crate::bose::bose_change_off(m, *x).is_none()),
        Setting::Oppo(x) => oppo_changes(s, x),
        Setting::Cambridge(_) => true,
        Setting::Xiaomi(x) => xiaomi_changes(s, *x),
        Setting::Sennheiser(x) => crate::sennheiser::model_of(s)
            .is_some_and(|m| crate::sennheiser::refused(m, *x).is_none()),
        Setting::Airpods(crate::airpods::AirpodsSetting::NoiseControl(m)) => {
            crate::airpods::model_of(s)
                .is_some_and(|a| crate::airpods::settable_modes(a).contains(m))
        }
        // Reading it back closes and opens the accessory link: not something a scene does. And what
        // is only sent is never part of one.
        Setting::Airpods(
            crate::airpods::AirpodsSetting::Tune(_) | crate::airpods::AirpodsSetting::Send(_),
        ) => false,
        Setting::Edifier(x) => edifier_changes(s, *x),
        Setting::Vivo(x) => vivo_changes(s, *x),
        Setting::Earbuds(x) => crate::earbuds::model_of(s)
            .and_then(|m| m.offer(x.what))
            .is_some_and(|o| o.only_shown.is_none() && o.byte(x.choice).is_some()),
        Setting::Jbl(x) => {
            s.jbl.as_ref().is_some_and(|j| j.link_refused.is_none())
                && match x {
                    JblSetting::NoiseControl(m) => crate::jbl::settable_modes(s).contains(m),
                    JblSetting::NoiseCancellingLevel(_)
                    | JblSetting::Equalizer(_)
                    | JblSetting::SpatialSound(_)
                    | JblSetting::LowVolumeEqualizer(_)
                    | JblSetting::VoicePrompts(_)
                    | JblSetting::VoiceAware(_)
                    | JblSetting::Balance(_)
                    | JblSetting::PowerOff(_)
                    | JblSetting::AdaptiveNoiseCancelling(_)
                    | JblSetting::AutoCompensation(_)
                    | JblSetting::AutoPlay(_)
                    | JblSetting::LeftTouch(_)
                    | JblSetting::RightTouch(_) => true,
                }
        }
        Setting::Huawei(x) => huawei_changes(s, *x),
        Setting::Jabra(x) => crate::jabra::model_of(s)
            .is_some_and(|m| crate::jabra::change_refused(m, x.feature()).is_none()),
    }
}

fn edifier_changes(s: &DeviceSnapshot, setting: EdifierSetting) -> bool {
    s.edifier.as_ref().is_some_and(|e| match setting {
        EdifierSetting::NoiseControl(m) => e.noise_modes.contains(&m),
        EdifierSetting::SoundMode(m) => e.sound_modes.contains(&m),
        EdifierSetting::Equalizer(p) => e.eq_presets.contains(&p),
        EdifierSetting::Touch(g, a) => e
            .touch
            .iter()
            .any(|t| t.gesture == g && t.choices.contains(&a)),
        // A scene sets values; putting an old one back is not one.
        EdifierSetting::PutBackTouch(_) | EdifierSetting::PutBackPowerOffTimer => false,
        EdifierSetting::PowerOffTimer(m) => e.power_off_choices.contains(&m),
    })
}

fn huawei_changes(s: &DeviceSnapshot, setting: HuaweiSetting) -> bool {
    crate::huawei::model_of(s).is_some_and(|m| {
        let mode = match setting {
            HuaweiSetting::NoiseControl(mode) => huawei_modes(m).contains(&mode),
            HuaweiSetting::CancellingLevel(_)
            | HuaweiSetting::WearDetection(_)
            | HuaweiSetting::LowLatency(_)
            | HuaweiSetting::TouchControls(_)
            | HuaweiSetting::Equalizer(_)
            | HuaweiSetting::AiAwareness(_)
            | HuaweiSetting::AwarenessTime(_)
            | HuaweiSetting::DoubleTap(..)
            | HuaweiSetting::Hold(_)
            | HuaweiSetting::HoldModes(_)
            | HuaweiSetting::Gesture(..) => true,
        };
        mode && crate::huawei::refuses(m, setting.feature()).is_none()
    })
}

fn oppo_changes(s: &DeviceSnapshot, setting: &OppoSetting) -> bool {
    let model = crate::oppo::model(s).or_else(|| crate::oppo::changed_by_name(s));
    model.is_some_and(|m| match setting {
        OppoSetting::Switch(feature, _) => crate::oppo::switch_refusal(s, m, *feature).is_none(),
        OppoSetting::NoiseControl(_)
        | OppoSetting::EqPreset(_)
        | OppoSetting::BassLevel(_)
        | OppoSetting::BassTone(..)
        | OppoSetting::Gesture(..)
        | OppoSetting::CustomEq(_)
        | OppoSetting::Find(_) => crate::oppo::changes(m, *setting),
    })
}

fn xiaomi_changes(s: &DeviceSnapshot, setting: XiaomiSetting) -> bool {
    crate::xiaomi::model_of(s).is_some_and(|m| {
        let feature = match setting {
            XiaomiSetting::NoiseControl(_) => XiaomiFeature::NoiseControl,
            XiaomiSetting::EqPreset(p) => {
                if !crate::xiaomi::presets(m).contains(&p) {
                    return false;
                }
                XiaomiFeature::EqPreset
            }
            XiaomiSetting::LowLatency(_) => XiaomiFeature::LowLatency,
            XiaomiSetting::Strength(_) => XiaomiFeature::Strength,
            XiaomiSetting::AutoNoise(_) => XiaomiFeature::AutoNoise,
            XiaomiSetting::AutoAnswer(_) => XiaomiFeature::AutoAnswer,
            XiaomiSetting::Gesture { kind, .. } => XiaomiFeature::Gesture(kind),
        };
        crate::xiaomi::read_only_reason(m, feature).is_none()
    })
}

fn sony_reads_only(s: &DeviceSnapshot) -> bool {
    s.model.is_none() || s.settings == crate::SettingsSupport::ReadingsOnly
}

fn nothing_feature(setting: NothingSetting) -> Option<NothingFeature> {
    match setting {
        NothingSetting::NoiseControl(_) => Some(NothingFeature::Noise),
        NothingSetting::EqPreset(_) => Some(NothingFeature::Eq),
        NothingSetting::EnhancedBass(_) => Some(NothingFeature::Bass),
        NothingSetting::LowLatency(_) => Some(NothingFeature::Latency),
        NothingSetting::SpatialAudio(_) => Some(NothingFeature::Spatial),
        NothingSetting::CustomEq(_) => Some(NothingFeature::CustomEq),
        // No scene holds these.
        NothingSetting::PersonalizedAnc(_)
        | NothingSetting::InEarDetection(_)
        | NothingSetting::Multipoint(_)
        | NothingSetting::Gesture(_)
        | NothingSetting::PowerOffTime(_)
        | NothingSetting::PutBackPowerOffTime => None,
    }
}

fn vivo_changes(s: &DeviceSnapshot, setting: VivoSetting) -> bool {
    let Some(model) = crate::vivo::model_of(s) else {
        return false;
    };
    let mode = s.vivo.as_ref().and_then(|v| current(&v.noise_control).ok());
    match setting {
        VivoSetting::NoiseLevel(_) => {
            mode.is_some_and(|m| crate::vivo::noise_level_refused(*m).is_none())
        }
        VivoSetting::Transparency(_) => {
            mode.is_some_and(|m| crate::vivo::transparency_refused(*m).is_none())
        }
        VivoSetting::Equalizer(p) => crate::vivo::presets(model).contains(&p),
        VivoSetting::NoiseControl(_) | VivoSetting::GameMode(_) | VivoSetting::WearDetection(_) => {
            true
        }
    }
}

/// What a headset with a USB dongle says now.
#[must_use]
pub(super) fn of_headset(s: &HeadsetSnapshot) -> Vec<Found> {
    if s.state != HeadsetState::On {
        return Vec::new();
    }
    // The base of an A50 of the third or fourth generation has a live and a saved value of each, and only the command `61`, which we
    // never send, copies one to the other (docs/headset-id-audit.md, OA: a reading of Astro Command Center, official).
    let live = match s.base {
        Base::Forgets | Base::ForgetsAndCannotTell => ForNow::Any,
        Base::Plain | Base::CannotTell => ForNow::No,
    };
    let take = |reading: &Reading<WriteState<u8>>, to: &dyn Fn(u8) -> HeadsetSetting| {
        if matches!(reading, Reading::Unsupported { .. }) {
            return None;
        }
        Some(Found {
            title: words::title(&Item::Headset(to(0))),
            now: current(reading).map(|v| Item::Headset(to(*v))),
            for_now: match to(0) {
                HeadsetSetting::Sidetone(_) | HeadsetSetting::Equalizer(_) => live.clone(),
                HeadsetSetting::PowerOff(_) | HeadsetSetting::Extra(..) => ForNow::No,
            },
            // On real ones of both generations (HA, OA).
            tried_for_now: live == ForNow::Any,
        })
    };
    // One above the maker's limit, which another program set, would be refused when the scene is used.
    let is_offered = s
        .sidetone
        .value()
        .is_none_or(|v| *v.shown() <= s.sidetone_max);
    let all = [
        take(&s.sidetone, &HeadsetSetting::Sidetone).filter(|_| is_offered),
        take(&s.power_off, &HeadsetSetting::PowerOff),
        take(&s.equalizer, &HeadsetSetting::Equalizer),
    ];
    let extras = s
        .extras
        .iter()
        .filter(|e| e.only_shown.is_none() && !e.opened && !e.offer.what.game_buds_button())
        .map(|e| take(&e.reading, &|v| HeadsetSetting::Extra(e.offer.what, v)));
    all.into_iter().chain(extras).flatten().collect()
}

/// What a mouse or keyboard says now, in the order it is set in. Its settings are only there once they were asked for
/// ([`crate::input_devices::InputDevices::read_settings`]).
#[must_use]
pub(super) fn of_input(s: &InputSnapshot) -> Vec<Found> {
    // Switching the Ironclaw to software mode can interrupt clicks. The individual controls
    // warn before making the change and keep the recovery instructions on the device page.
    if s.state != InputState::On || s.is_wired_ironclaw() {
        return Vec::new();
    }
    let mut list = s.settings.as_ref().map_or_else(Vec::new, settings);
    list.sort_by_key(|f| f.now.as_ref().map_or(u8::MAX, Item::turn));
    list
}

fn settings(s: &InputSettings) -> Vec<Found> {
    let one = |offer: &crate::input_devices::Offer| {
        let reading = s.values.get(&offer.field)?;
        // A setting that is only shown is not something a scene could do.
        if offer.read_only.is_some() || matches!(reading, Reading::Unsupported { .. }) {
            return None;
        }
        let now = match current(reading) {
            Err(gap) => Err(gap),
            Ok(value) if offer.takes(value) && !has_unknown(value) => {
                Ok(Item::Input(value.clone()))
            }
            Ok(_) => Err(Gap::CannotSet),
        };
        if now.as_ref().is_ok_and(|item| !item.allowed()) {
            return None;
        }
        Some(Found {
            title: field_title(offer.field),
            now,
            for_now: for_now(s, offer.field),
            tried_for_now: s.unstored_tried.contains(&offer.field),
        })
    };
    s.offers.iter().filter_map(one).collect()
}

/// Which values of `field` it does not store, as the protocol knows it of the model or the device says itself.
fn for_now(s: &InputSettings, field: crate::input_devices::InputField) -> ForNow {
    use crate::input_devices::{InputField, InputSetting, Unstored};
    match s.unstored.iter().find(|(f, _)| *f == field) {
        None => ForNow::No,
        Some((_, Unstored::Any)) => ForNow::Any,
        Some((_, Unstored::Steps)) => {
            let steps = s.values.get(&InputField::DpiStages).map(current);
            let Some(Ok(InputSetting::DpiStages(steps))) = steps else {
                return ForNow::No;
            };
            let dpi = |d: &crate::input_devices::Dpi| Item::Input(InputSetting::Dpi(*d));
            ForNow::OneOf(steps.stages.iter().map(dpi).collect())
        }
    }
}

/// The title of a setting whose value is not known.
fn field_title(field: crate::input_devices::InputField) -> String {
    use crate::input_devices::{
        Dpi, DpiStages, InputField as F, InputSetting as I, KeyLight, KeySystems, LampShows,
        LiftOff, Light, LightEffect, SensitivityCurve, SensorMode, WheelMode,
    };
    let dpi = Dpi { x: 0, y: 0 };
    let light = Light {
        effect: LightEffect::Off,
        colour: None,
        second: None,
        speed: None,
    };
    let example = match field {
        F::Dpi => I::Dpi(dpi),
        F::DpiStages => I::DpiStages(DpiStages {
            stages: Vec::new(),
            active: 0,
        }),
        F::StageColours => I::StageColours(Vec::new()),
        F::DpiShift => I::DpiShift(0),
        F::DpiStart => I::DpiStart(0),
        F::DpiActive => I::DpiActive(0),
        F::LiftOff => I::LiftOff(LiftOff::Low),
        F::StraightLines => I::StraightLines(false),
        F::MotionSync => I::MotionSync(false),
        F::RippleControl => I::RippleControl(false),
        F::SensorMode => I::SensorMode(SensorMode::Performance),
        F::WheelRelease => I::WheelRelease(0),
        F::WheelForce => I::WheelForce(1),
        F::KeysLit => I::KeysLit(false),
        F::PerformanceMode => I::PerformanceMode(false),
        F::WheelStage => I::WheelStage(1),
        F::KeyLight => I::KeyLight(KeyLight::Automatic),
        F::ScrollReversed => I::ScrollReversed(false),
        F::ThumbWheelReversed => I::ThumbWheelReversed(false),
        F::PointerSpeed => I::PointerSpeed(0),
        F::FnKeysFirst => I::FnKeysFirst(false),
        F::KeyOff(key) => I::KeyOff(key, false),
        F::KeySystem => I::KeySystem(KeySystems(0)),
        F::LitFor(state) => I::LitFor(state, 0),
        F::Haptics => I::Haptics(0),
        F::RapidAllTheWay => I::RapidAllTheWay(false),
        F::PollingRate => I::PollingRate(0),
        F::SleepAfter => I::SleepAfter(0),
        F::Sleep(timer) => I::Sleep(timer, 0),
        F::Debounce => I::Debounce(0),
        F::Wheel => I::Wheel(WheelMode::Steps),
        F::WheelAcceleration => I::WheelAcceleration(false),
        F::SmartReel => I::SmartReel(false),
        F::Rotation => I::Rotation(0),
        F::DynamicSensitivity => I::DynamicSensitivity(false),
        F::SensitivityCurve => I::SensitivityCurve(SensitivityCurve::Classic),
        F::ReceiverLamp => I::ReceiverLamp(LampShows::Battery),
        F::ReceiverLamps => I::ReceiverLamps([LampShows::Nothing; 3]),
        F::ScreenBrightness => I::ScreenBrightness(0),
        F::More(more) => I::More(more, 0),
        F::CrownSmooth => I::CrownSmooth(false),
        F::Profile => I::Profile(0),
        F::OnboardProfiles => I::OnboardProfiles(false),
        F::ArrowSwap => I::ArrowSwap(false),
        F::Light(zone) => I::Light(zone, light),
        F::Brightness(zone) => I::Brightness(zone, 0),
        F::Layers => I::Layers(0),
        F::LayoutOptions => I::LayoutOptions(0),
    };
    words::title(&Item::Input(example))
}

/// What the keys of a mouse or keyboard do that is not as in the first copy: the person's own choices. Empty
/// without a copy, when the map is not current, and for keys that do something nobody can choose.
#[must_use]
pub(super) fn keys_of(s: &InputSnapshot) -> Vec<Found> {
    let Some(keys) = s.keys.as_ref().filter(|_| s.state == InputState::On) else {
        return Vec::new();
    };
    let Reading::Value {
        value: map,
        freshness,
    } = &keys.map
    else {
        return Vec::new();
    };
    if matches!(freshness, Freshness::Stale { .. }) {
        return Vec::new();
    }
    let one = |changed: &crate::input_devices::KeyBinding| {
        let position = changed.position;
        let does = match map.action(position)? {
            KeyAction::Key(key) => KeyChange::Key(key),
            KeyAction::Mouse(button) => KeyChange::Mouse(button),
            KeyAction::Media(key) => KeyChange::Media(key),
            KeyAction::Function(function) => KeyChange::Function(function),
            KeyAction::Off => KeyChange::Off,
            KeyAction::Other(_) => return None,
        };
        Some(Found {
            title: key_title(keys, position),
            now: Ok(Item::Key { position, does }),
            for_now: ForNow::No,
            tried_for_now: false,
        })
    };
    keys.changed.iter().filter_map(one).collect()
}

/// What a key is called on its device; its number where the device has no such key.
#[must_use]
pub fn key_title(keys: &InputKeys, position: crate::input_devices::KeyPosition) -> String {
    let offer = keys.offers.iter().find(|o| o.position == position);
    offer.map_or_else(
        || {
            words::title(&Item::Key {
                position,
                does: KeyChange::Off,
            })
        },
        |o| o.name.clone(),
    )
}
