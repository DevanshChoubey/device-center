//! The part of a device snapshot for earbuds and headphones whose settings are a list: see [`Maker`].
//!
//! What a model has comes from its table (`docs/earbuds-id-audit.md`), so a front end draws and names every setting from
//! the list alone. This module is the only place a front end imports these types from.

use dc_core::{Brand, DeviceClass, Part, PartReading, ReadError, Reading, Timestamp, WriteState};

pub use dc_protocol::earbuds::eq::Curve;
pub use dc_protocol::earbuds::models::{Body, Maker, Model, model_by_name};
pub use dc_protocol::earbuds::{Choice, Key, Offer, Preset, Press, Side, What};

use dc_protocol::earbuds::eq;
use dc_protocol::earbuds::models::{Reach, all, reach};
use dc_transport::LinkProfile;

use crate::DeviceSnapshot;
use crate::input_devices::NOT_TRIED_START;
use crate::session::reading::{time_out, update};
use crate::snapshot::SettingsSupport;

/// One setting and what the earbuds say about it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct EarbudsSettingReading {
    /// Which setting.
    pub what: What,
    /// Its value.
    pub reading: Reading<WriteState<Choice>>,
}

/// The readings only these devices have: the settings of the model, in the order of its table.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct EarbudsReadings {
    /// The settings.
    pub settings: Vec<EarbudsSettingReading>,
    /// The equalizer of the person's own, once the earbuds have told that they are a model which has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub curve: Option<OwnCurve>,
}

/// An equalizer that is sent and never read back: what its sliders are, and what was sent on this link. It is never shown as
/// how the earbuds are set.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct OwnCurve {
    /// Each slider's frequency, in tenths of a hertz.
    pub frequencies: Vec<u32>,
    /// The lowest step of a slider, in dB.
    pub lowest: i8,
    /// The highest.
    pub highest: i8,
    /// Nobody is known to have tried a curve on this model.
    pub untried: bool,
    /// What was sent last, and when.
    pub sent: Option<SentCurve>,
}

/// A curve that went out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SentCurve {
    /// The curve.
    pub curve: Curve,
    /// When the last band went out.
    pub at: Timestamp,
}

/// The equalizer of `model`, which told the firmware code `code`.
pub(crate) fn own_curve(model: &Model, code: Option<&str>) -> Option<OwnCurve> {
    let spec = eq::spec(model, code)?;
    let (lowest, highest) = spec.range();
    Some(OwnCurve {
        frequencies: spec.frequencies().collect(),
        lowest,
        highest,
        untried: eq::untried(code),
        sent: None,
    })
}

/// A change a front end can ask for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct EarbudsSetting {
    /// Which setting.
    pub what: What,
    /// To which value.
    pub choice: Choice,
}

impl EarbudsReadings {
    fn new(model: &Model, reading: &Reading<WriteState<Choice>>) -> Self {
        let settings = model
            .offers()
            .map(|offer| EarbudsSettingReading {
                what: offer.what,
                reading: reading.clone(),
            })
            .collect();
        Self {
            settings,
            curve: None,
        }
    }

    /// The reading of `what`, if the model has it.
    #[must_use]
    pub fn get(&self, what: What) -> Option<&Reading<WriteState<Choice>>> {
        self.settings
            .iter()
            .find(|s| s.what == what)
            .map(|s| &s.reading)
    }

    pub(crate) fn get_mut(&mut self, what: What) -> Option<&mut Reading<WriteState<Choice>>> {
        self.settings
            .iter_mut()
            .find(|s| s.what == what)
            .map(|s| &mut s.reading)
    }

    /// Every value turns stale as of `since`. With `end_writes` a pending write is not confirmed.
    pub(crate) fn make_stale(&mut self, since: Timestamp, end_writes: bool) {
        for setting in &mut self.settings {
            update(&mut setting.reading, |old| {
                if end_writes { time_out(old) } else { old }.make_stale(since)
            });
        }
    }
}

/// Every model.
pub fn models() -> impl Iterator<Item = &'static Model> {
    all()
}

/// The model the snapshot names, if it is one of these.
#[must_use]
pub fn model_of(s: &DeviceSnapshot) -> Option<&'static Model> {
    s.earbuds.as_ref()?;
    let name = s.model?;
    all().find(|m| m.name == name)
}

/// The setting whose key is `key`, such as `game-mode`, if `model` has it.
#[must_use]
pub fn setting_by_key(model: &Model, key: &str) -> Option<&'static Offer> {
    model.offers().find(|o| o.what.key() == key)
}

/// The change that `setting` and `value` name, by their keys, for any model. Whether a model takes it, its session decides.
///
/// # Errors
/// The names there are, for a person.
pub fn named_change(setting: &str, value: &str) -> Result<EarbudsSetting, String> {
    if setting == What::Curve.key() {
        return curve_of(value).map(|curve| EarbudsSetting {
            what: What::Curve,
            choice: Choice::Curve(curve),
        });
    }
    let named = || all().flat_map(Model::offers);
    let list = |mut names: Vec<String>| {
        names.sort();
        names.dedup();
        names.join(", ")
    };
    let Some(what) = named().map(|o| o.what).find(|w| w.key() == setting) else {
        return Err(format!(
            "`{setting}` is not a setting of these devices; they have: {}",
            list(named().map(|o| o.what.key()).collect())
        ));
    };
    let choices = || {
        named()
            .filter(|o| o.what == what)
            .flat_map(|o| o.values.iter().map(|(c, _)| *c))
    };
    choices().find(|c| c.key() == value).map_or_else(
        || {
            Err(format!(
                "`{value}` is not a value of {setting}; it takes: {}",
                list(choices().map(Choice::key).collect())
            ))
        },
        |choice| Ok(EarbudsSetting { what, choice }),
    )
}

/// The curve that `value` names: a step in dB for each slider, such as `2,0,-3`.
fn curve_of(value: &str) -> Result<Curve, String> {
    let steps: Result<Vec<i8>, _> = value.split(',').map(|s| s.trim().parse()).collect();
    steps.ok().as_deref().and_then(Curve::new).ok_or_else(|| {
        format!(
            "`{value}` is not a curve; give a whole number of dB for each slider, such as 2,0,-3"
        )
    })
}

/// Why `what` cannot be changed while the earbuds report `current`, or `None`.
#[must_use]
pub fn change_refused(offer: &Offer, current: Choice) -> Option<&'static str> {
    if let Some(why) = offer.only_shown {
        return Some(why);
    }
    matches!(current, Choice::Unknown(_)).then_some(
        "the earbuds use a value device-center could not set again, so it does not replace it",
    )
}

/// That nobody is known to have tried some changes on this model, and where they come from; `None` where each was tried.
#[must_use]
pub fn settings_not_tried(model: &Model) -> Option<String> {
    let mut names: Vec<String> = Vec::new();
    for offer in model.offers() {
        if offer.only_shown.is_some() || !model.untried(offer.what) {
            continue;
        }
        let name = match offer.what {
            What::Key(_) => "gestures".to_owned(),
            What::Noise
            | What::Cancelling
            | What::Ambient
            | What::GameMode
            | What::MovieMode
            | What::SpatialAudio
            | What::DynamicEq
            | What::Bass
            | What::TwoDevices
            | What::InEar
            | What::Touch
            | What::Microphone
            | What::AutoOff
            | What::Equalizer
            | What::Curve
            | What::Connection
            | What::AdaptiveCancelling
            | What::Delay
            | What::WindNoise
            | What::AdaptiveSound
            | What::Loudness
            | What::BassLevel
            | What::Sharing
            | What::Alerts
            | What::AlertBaby
            | What::AlertDog
            | What::AlertSiren
            | What::OneEarbud
            | What::CaseTones
            | What::Prompts
            | What::TakenOut => offer.what.label().to_lowercase(),
            // JBL's own word.
            What::VoiceAware => offer.what.label(),
        };
        if !names.contains(&name) {
            names.push(name);
        }
    }
    (!names.is_empty()).then(|| {
        format!(
            "{NOT_TRIED_START} these changes on this model yet: {}. They come from the maker's own app. A change counts \
             only when the earbuds confirm it.",
            names.join(", ")
        )
    })
}

/// The brand of a model.
#[must_use]
pub const fn brand(model: &Model) -> Brand {
    match model.maker {
        Maker::Soundpeats => Brand::Soundpeats,
        Maker::Truefree => Brand::Truefree,
        Maker::Earfun => Brand::Earfun,
        Maker::OneMore => Brand::OneMore,
        Maker::Technics => Brand::Technics,
        Maker::Moondrop => Brand::Moondrop,
        Maker::Motorola => Brand::Motorola,
        Maker::Baseus => Brand::Baseus,
        Maker::Haylou => Brand::Haylou,
        Maker::Qcy => Brand::Qcy,
        Maker::Tozo => Brand::Tozo,
        Maker::Google => Brand::Google,
        Maker::Beats => Brand::Apple,
        Maker::Jbl => Brand::Jbl,
    }
}

/// How a model's control channel is opened.
pub(crate) fn earbuds_profile(model: &Model) -> LinkProfile {
    match reach(model.protocol) {
        Reach::Serial(service) => LinkProfile::Rfcomm { service },
        Reach::LowEnergy(le) => LinkProfile::Gatt {
            claim: le.claim,
            service: le.service,
            notify: le.notify,
            write: le.write,
            asides: le.asides,
            discover: true,
        },
    }
}

/// Whether a model is reached over Bluetooth LE.
pub(crate) const fn on_low_energy(model: &Model) -> bool {
    match reach(model.protocol) {
        Reach::Serial(_) => false,
        Reach::LowEnergy(_) => true,
    }
}

/// The class of a model.
#[must_use]
pub const fn class(model: &Model) -> DeviceClass {
    match model.body {
        Body::Earbuds | Body::EarbudsOnly | Body::OneLevel => DeviceClass::Earbuds,
        Body::Headphones => DeviceClass::Headphones,
    }
}

const fn parts(model: &Model) -> &'static [Part] {
    match model.body {
        Body::Earbuds => &[Part::Left, Part::Right, Part::Case],
        Body::EarbudsOnly => &[Part::Left, Part::Right],
        Body::Headphones | Body::OneLevel => &[Part::Single],
    }
}

/// Fills the snapshot of a model that no session is reading: what it reports is `why`.
pub(crate) fn earbuds_unreadable(s: &mut DeviceSnapshot, model: &Model, why: &ReadError) {
    fill_sony_fields(s);
    s.settings = if model.offers().next().is_some() {
        SettingsSupport::CliOnly
    } else {
        SettingsSupport::ReadingsOnly
    };
    s.gfps = None;
    s.parts = parts(model);
    s.battery = s
        .parts
        .iter()
        .map(|part| PartReading {
            part: *part,
            reading: Reading::Error(why.clone()),
        })
        .collect();
    s.firmware = Reading::Error(why.clone());
    s.earbuds = Some(EarbudsReadings::new(model, &Reading::Error(why.clone())));
}

/// The settings of `s` are not read, for `reason`; the batteries stay.
pub(crate) fn settings_unsupported(s: &mut DeviceSnapshot, model: &Model, reason: &str) {
    s.settings = SettingsSupport::ReadingsOnly;
    s.earbuds = Some(EarbudsReadings::new(model, &no(reason)));
}

fn no<T>(reason: &str) -> Reading<T> {
    Reading::Unsupported {
        reason: reason.to_owned(),
    }
}

/// Every Sony-only field is `Unsupported`.
fn fill_sony_fields(s: &mut DeviceSnapshot) {
    const REASON: &str = "not available on these earbuds";
    s.listening = no(REASON);
    s.equalizer = no(REASON);
    s.speak_to_chat = no(REASON);
    s.speak_to_chat_config = no(REASON);
    s.touch_functions = no(REASON);
    s.nc_cycle = no(REASON);
    s.dsee = no(REASON);
    s.pause_when_taken_off = no(REASON);
    s.auto_power_off = no(REASON);
    s.voice_notifications = no(REASON);
    s.paired_hosts = no(REASON);
}
