//! The part of a device snapshot for earbuds and headphones whose settings are a list: see [`Maker`].
//!
//! What a model has comes from its table (`docs/earbuds-id-audit.md`), so a front end draws and names every setting from
//! the list alone. This module is the only place a front end imports these types from.

use dc_core::{Brand, DeviceClass, Part, PartReading, ReadError, Reading, Timestamp, WriteState};

pub use dc_protocol::earbuds::eq::Curve;
pub use dc_protocol::earbuds::models::{Body, Maker, Model, model_by_name};
pub use dc_protocol::earbuds::{Choice, Key, Offer, Preset, Press, Side, What};

use dc_protocol::earbuds::models::{Reach, all, reach, reach_of};
use dc_protocol::earbuds::{Protocol, eq, readable};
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
    /// A curve whose sending the link cut off: only part of it may have been taken. It stays until a curve goes out whole, also
    /// over a new link, because the earbuds cannot say what they hold.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cut_short: Option<Curve>,
}

/// The equalizer of the person's own: what its sliders are, and either what the earbuds say it is or, where they cannot, what
/// was sent on this link. What was sent is never shown as how the earbuds are set.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct OwnCurve {
    /// Each slider's frequency, in tenths of a hertz. Empty until earbuds that tell their own frequencies have.
    pub frequencies: Vec<u32>,
    /// The lowest gain a slider goes to, in tenths of a dB.
    pub lowest: i8,
    /// The highest.
    pub highest: i8,
    /// How far a slider moves at a time, in tenths of a dB.
    pub stride: u8,
    /// What the earbuds say the curve is, as `Choice::Curve`; `None` for earbuds that cannot say.
    pub reading: Option<Reading<WriteState<Choice>>>,
    /// The curve the earbuds first told on this link, so it can be put back.
    pub before: Option<Curve>,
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
    if let Some(form) = readable::form(model) {
        let (lowest, highest, stride) = form.range();
        return Some(OwnCurve {
            frequencies: Vec::new(),
            lowest,
            highest,
            stride: stride.unsigned_abs(),
            // The maker's app writing it to a real AeroSound6 Pro is recorded; on no other model.
            untried: model.name != "TOZO AeroSound6 Pro",
            sent: None,
            reading: Some(Reading::Error(ReadError::NotReadYet)),
            before: None,
        });
    }
    let spec = eq::spec(model, code)?;
    let (lowest, highest) = spec.range();
    Some(OwnCurve {
        frequencies: spec.frequencies().collect(),
        lowest: lowest.saturating_mul(10),
        highest: highest.saturating_mul(10),
        stride: 10,
        untried: eq::untried(code),
        sent: None,
        reading: None,
        before: None,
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
            cut_short: None,
        }
    }

    /// The reading of `what`, if the model has it.
    #[must_use]
    pub fn get(&self, what: What) -> Option<&Reading<WriteState<Choice>>> {
        if what == What::Curve {
            return self.curve.as_ref()?.reading.as_ref();
        }
        self.settings
            .iter()
            .find(|s| s.what == what)
            .map(|s| &s.reading)
    }

    pub(crate) fn get_mut(&mut self, what: What) -> Option<&mut Reading<WriteState<Choice>>> {
        if what == What::Curve {
            return self.curve.as_mut()?.reading.as_mut();
        }
        self.settings
            .iter_mut()
            .find(|s| s.what == what)
            .map(|s| &mut s.reading)
    }

    /// Every value turns stale as of `since`. With `end_writes` a pending write is not confirmed.
    pub(crate) fn make_stale(&mut self, since: Timestamp, end_writes: bool) {
        let curve = self.curve.as_mut().and_then(|c| c.reading.as_mut());
        let readings = self
            .settings
            .iter_mut()
            .map(|s| &mut s.reading)
            .chain(curve);
        for reading in readings {
            update(reading, |old| {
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

/// The curve that `value` names: the gain in dB of each slider, such as `2,0,-3.5`.
fn curve_of(value: &str) -> Result<Curve, String> {
    let gains: Option<Vec<i8>> = value.split(',').map(|s| tenths(s.trim())).collect();
    gains.as_deref().and_then(Curve::new).ok_or_else(|| {
        format!("`{value}` is not a curve; give the gain in dB for each slider, such as 2,0,-3.5")
    })
}

/// A number of dB with at most one decimal, in tenths.
fn tenths(text: &str) -> Option<i8> {
    let (negative, size) = match text.strip_prefix('-') {
        Some(size) => (true, size),
        None => (false, text.strip_prefix('+').unwrap_or(text)),
    };
    let (whole, part) = size.split_once('.').unwrap_or((size, "0"));
    let digits = |t: &str| !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit());
    if !(digits(whole) && part.len() == 1 && digits(part)) {
        return None;
    }
    let tenths = whole.parse::<i8>().ok()?.checked_mul(10)?;
    let tenths = tenths.checked_add(part.parse().ok()?)?;
    if negative {
        tenths.checked_neg()
    } else {
        Some(tenths)
    }
}

/// Whether the model has an equalizer of the person's own, before the earbuds told anything.
fn has_own_curve(model: &Model) -> bool {
    let codes = model.codes.iter().map(|c| Some(*c));
    readable::form(model).is_some()
        || codes
            .chain(model.codes.is_empty().then_some(None))
            .any(|code| eq::spec(model, code).is_some())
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
            | What::CallNoise
            | What::Mistouch
            | What::HoldVolume
            | What::SwapSides
            | What::DropAlert
            | What::OneEarStereo
            | What::ButtonSounds
            | What::BusyLight
            | What::RefuseCalls
            | What::MuteReminder
            | What::LiftToMute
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
        Maker::Shokz => Brand::Shokz,
        Maker::Skullcandy => Brand::Skullcandy,
        Maker::Qcy => Brand::Qcy,
        Maker::Tozo => Brand::Tozo,
        Maker::Google => Brand::Google,
        Maker::Beats => Brand::Apple,
        Maker::Jbl => Brand::Jbl,
    }
}

/// How a model's control channel is opened.
pub(crate) fn earbuds_profile(model: &Model) -> LinkProfile {
    match reach_of(model) {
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
        // Baseus' report names no side, and no source says which models tell a case's battery (`dc_protocol::earbuds`, its battery answer).
        Body::Earbuds if matches!(model.protocol, Protocol::Baseus | Protocol::BaseusWrapped) => {
            &[Part::FirstEarbud, Part::SecondEarbud]
        }
        Body::Earbuds => &[Part::Left, Part::Right, Part::Case],
        Body::EarbudsOnly => &[Part::Left, Part::Right],
        Body::Headphones | Body::OneLevel => &[Part::Single],
    }
}

/// Fills the snapshot of a model that no session is reading: what it reports is `why`.
pub(crate) fn earbuds_unreadable(s: &mut DeviceSnapshot, model: &Model, why: &ReadError) {
    fill_sony_fields(s);
    s.settings = if model.offers().next().is_some() || has_own_curve(model) {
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
    let cut_short = s.earbuds.as_ref().and_then(|e| e.cut_short);
    let mut readings = EarbudsReadings::new(model, &Reading::Error(why.clone()));
    readings.cut_short = cut_short;
    s.earbuds = Some(readings);
}

/// The settings of `s` are not read, for `reason`; the batteries stay.
pub(crate) fn settings_unsupported(s: &mut DeviceSnapshot, model: &Model, reason: &str) {
    s.settings = SettingsSupport::ReadingsOnly;
    let cut_short = s.earbuds.as_ref().and_then(|e| e.cut_short);
    let mut readings = EarbudsReadings::new(model, &no(reason));
    readings.cut_short = cut_short;
    s.earbuds = Some(readings);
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
