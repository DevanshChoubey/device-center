//! What one device does for a colour or for Off, from what it said of itself a moment ago.

use std::fmt::Write as _;

use dc_core::{Freshness, Reading};
use dc_protocol::input::settings::nearest_hue;

use super::kept::{Before, Kept, Whose};
use super::words;
use crate::headsets::SpecialMode;
use crate::input_devices::{
    Colour, InputField, InputSetting, InputSettings, InputSnapshot, InputState, KeyLight, Light,
    LightEffect, LightZone, Limits, Offer, ToldLights,
};

/// What every light is to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wish {
    /// Show this colour.
    Colour(Colour),
    /// Be dark.
    Off,
}

impl Wish {
    /// A colour. Black is [`Wish::Off`]: no light can show it.
    #[must_use]
    pub fn of(colour: Colour) -> Self {
        if (colour.r, colour.g, colour.b) == (0, 0, 0) {
            Self::Off
        } else {
            Self::Colour(colour)
        }
    }
}

/// One change of one setting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    /// What is sent.
    pub sends: InputSetting,
    /// What the device then says: it can only keep the nearest colour it has.
    pub becomes: InputSetting,
    /// What there is to go back to; `None` when this change is itself the way back.
    pub before: Option<Before>,
    /// What the device said when this was worked out. It is sent only while that is so.
    pub saw: Option<InputSetting>,
}

/// What would be lost on a device: the settings that cannot be put back, with what each shows now. The person agrees to
/// this and nothing else.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Losses(Vec<(InputField, Option<InputSetting>)>);

impl Losses {
    fn of(changes: &[Change]) -> Self {
        let lost = |c: &Change| {
            let before = c.before.as_ref().filter(|b| !b.goes_back())?;
            Some((c.becomes.field(), before.was().cloned()))
        };
        Self(changes.iter().filter_map(lost).collect())
    }

    /// Whether nothing is lost.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Whether who agreed to this agreed to `other`.
    #[must_use]
    pub fn cover(&self, other: &Self) -> bool {
        other.0.iter().all(|l| self.0.contains(l))
    }

    /// `field` was changed: what it shows later is not what was agreed to.
    pub(super) fn done(&mut self, field: InputField) {
        self.0.retain(|(f, _)| *f != field);
    }
}

/// What the lights show afterwards.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shows {
    /// This colour.
    Colour(Colour),
    /// Nothing.
    Off,
    /// What they show now.
    Same,
}

/// What is sent to one device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Deed {
    /// The changes, in order; at least one.
    pub changes: Vec<Change>,
    /// Every setting the colour stands for, also those that are so already.
    pub targets: Vec<InputSetting>,
    /// What will happen, as a sentence without its full stop.
    pub line: String,
    /// What its lights show then.
    pub shows: Shows,
    /// Why this could not be put back; `None` when it can. Without anything in `loses` it was so before this change.
    pub no_way_back: Option<String>,
    /// The same, to agree to.
    pub loses: Losses,
}

/// What one device does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Plan {
    /// Its settings have to be read first.
    NotRead,
    /// It gets nothing, for this reason.
    LeftOut(String),
    /// It is so already, or has nothing to change for this: nothing is sent.
    Nothing {
        /// Why, as a sentence without its full stop.
        line: String,
        /// What its lights show.
        shows: Shows,
        /// See [`Deed::targets`].
        targets: Vec<InputSetting>,
    },
    /// It is changed.
    Does(Deed),
    /// It is told what to show, and never says whether it does: it has no more than one change, and that counts as sent.
    Tells(Deed),
}

/// What a light, or the light of an office keyboard, does for the wish.
enum Part {
    /// It shows the colour; the brightness it is given when it was at 0.
    Colour(Colour, Option<u8>),
    /// It has no colour to choose, and goes on.
    On(String),
    /// It has no colour to choose, and shines as it is.
    Stays,
    /// It goes off, by the effect or by its brightness.
    Off { by_brightness: bool },
    /// It is off.
    IsOff,
    /// Which byte is one colour is not known for certain.
    Uncertain,
    /// It can only be read, for this reason.
    ReadOnly(String),
    /// It cannot be switched off.
    AlwaysOn,
}

/// Works out one device.
struct Desk<'a> {
    settings: &'a InputSettings,
    kept: &'a Kept,
    whose: Whose,
    /// What was set here on this model at another port.
    moved: Vec<InputField>,
    changes: Vec<Change>,
    targets: Vec<InputSetting>,
}

/// The lights of a device, in a fixed order, and the settings of each.
fn zones(settings: &InputSettings) -> Vec<LightZone> {
    let of = |o: &Offer| match o.field {
        InputField::Light(zone) | InputField::Brightness(zone) => Some(zone),
        InputField::Dpi
        | InputField::DpiStages
        | InputField::StageColours
        | InputField::DpiShift
        | InputField::DpiStart
        | InputField::LiftOff
        | InputField::PollingRate
        | InputField::LitFor(_)
        | InputField::SleepAfter
        | InputField::Sleep(_)
        | InputField::Debounce
        | InputField::Wheel
        | InputField::WheelAcceleration
        | InputField::SmartReel
        | InputField::StraightLines
        | InputField::MotionSync
        | InputField::RippleControl
        | InputField::WheelRelease
        | InputField::Haptics
        | InputField::WheelForce
        | InputField::KeysLit
        | InputField::KeyOff(_)
        | InputField::PerformanceMode
        | InputField::WheelStage
        | InputField::KeyLight
        | InputField::ScrollReversed
        | InputField::ThumbWheelReversed
        | InputField::Rotation
        | InputField::DynamicSensitivity
        | InputField::SensitivityCurve
        | InputField::ReceiverLamp
        | InputField::ReceiverLamps
        | InputField::ScreenBrightness
        | InputField::More(_)
        | InputField::CrownSmooth
        | InputField::PointerSpeed
        | InputField::RapidAllTheWay
        | InputField::FnKeysFirst
        | InputField::Profile
        | InputField::OnboardProfiles
        | InputField::ArrowSwap
        | InputField::Layers
        | InputField::KeySystem
        | InputField::LayoutOptions => None,
    };
    let mut all: Vec<_> = settings.offers.iter().filter_map(of).collect();
    all.sort_unstable();
    all.dedup();
    all
}

/// What the device said of `field` on this link.
pub(super) fn current(settings: &InputSettings, field: InputField) -> Option<&InputSetting> {
    match settings.values.get(&field)? {
        Reading::Value {
            value,
            freshness: Freshness::Live { .. } | Freshness::Snapshot { .. },
        } => Some(value.shown()),
        Reading::Value {
            freshness: Freshness::Stale { .. },
            ..
        }
        | Reading::Unsupported { .. }
        | Reading::Error(_) => None,
    }
}

/// The stored profile in use, for a device that says it.
pub(super) fn profile(settings: &InputSettings) -> Option<u8> {
    match current(settings, InputField::Profile) {
        Some(InputSetting::Profile(n)) => Some(*n),
        _ => None,
    }
}

/// Whether the device does not say all of this effect, such as its speed.
pub(super) fn partly_read(settings: &InputSettings, setting: &InputSetting) -> bool {
    matches!(setting, InputSetting::Light(_, l) if settings.light_traits.partly_read.contains(&l.effect))
}

/// The levels a brightness takes, from the lowest to the highest.
fn ends(limits: &Limits) -> Option<(u16, u16)> {
    match limits {
        Limits::Range { min, max, .. } => Some((*min, *max)),
        Limits::Choices(all) => Some((*all.iter().min()?, *all.iter().max()?)),
        Limits::Fixed | Limits::Dpi { .. } | Limits::Light { .. } => None,
    }
}

const fn light(effect: LightEffect, colour: Option<Colour>) -> Light {
    Light {
        effect,
        colour,
        second: None,
        speed: None,
    }
}

impl Desk<'_> {
    fn offer(&self, field: InputField) -> Option<&Offer> {
        self.settings.offers.iter().find(|o| o.field == field)
    }

    fn can(&self, field: InputField) -> Option<&Offer> {
        self.offer(field).filter(|o| o.read_only.is_none())
    }

    fn now(&self, field: InputField) -> Option<&InputSetting> {
        current(self.settings, field)
    }

    /// Whether what the device has can be set again after another value was.
    fn can_go_back(&self, now: &InputSetting) -> bool {
        let InputSetting::Light(_, light) = now else {
            return self.offer(now.field()).is_some_and(|o| o.takes(now));
        };
        let needs_colour = match light.effect {
            LightEffect::Static
            | LightEffect::Breathing
            | LightEffect::BreathingTwo
            | LightEffect::Ripple
            | LightEffect::Reactive => true,
            LightEffect::Off
            | LightEffect::Spectrum
            | LightEffect::BreathingRandom
            | LightEffect::WaveBack
            | LightEffect::Starlight
            | LightEffect::Wave => false,
            // A number is offered only while the light has it.
            LightEffect::Other | LightEffect::Unknown(_) => return false,
        };
        let offer = self.offer(now.field());
        let colours =
            offer.is_some_and(|o| matches!(o.limits, Limits::Light { colours: true, .. }));
        offer.is_some_and(|o| o.takes(now)) && !(needs_colour && colours && light.colour.is_none())
    }

    /// What sets again what the device has now. A brightness between two steps, which its own keys or its rounding
    /// make, goes back to the nearest step; one that is on never to 0.
    fn way_back(&self, now: InputSetting) -> Option<InputSetting> {
        if self.can_go_back(&now) {
            return Some(now);
        }
        let InputSetting::Brightness(zone, percent) = now else {
            return None;
        };
        let offer = self.offer(InputField::Brightness(zone))?;
        // Of two that are as near, the brighter one: devices round down.
        let takes = |p: &u8| offer.takes(&InputSetting::Brightness(zone, *p));
        let near = (1..=100_u8).filter(takes);
        near.min_by_key(|p| (p.abs_diff(percent), *p < percent))
            .map(|p| InputSetting::Brightness(zone, p))
    }

    /// Notes that `sends` is to be sent, unless it is so already.
    fn want(&mut self, sends: InputSetting, becomes: InputSetting) {
        let now = self.now(becomes.field()).cloned();
        self.targets.push(becomes.clone());
        if now.as_ref() == Some(&becomes) {
            return;
        }
        let saw = now.clone();
        let before = match now {
            None => Before::Lost(None),
            Some(now) if self.moved.contains(&becomes.field()) => Before::Moved(now),
            Some(now) => match self.way_back(now.clone()) {
                Some(sets) => Before::Kept { sets, was: now },
                None => Before::Lost(Some(now)),
            },
        };
        self.changes.push(Change {
            sends,
            becomes,
            before: Some(before),
            saw,
        });
    }

    fn brightness(&self, zone: LightZone) -> Option<u8> {
        match self.now(InputField::Brightness(zone)) {
            Some(InputSetting::Brightness(_, percent)) => Some(*percent),
            _ => None,
        }
    }

    fn light_now(&self, zone: LightZone) -> Option<Light> {
        match self.now(InputField::Light(zone)) {
            Some(InputSetting::Light(_, light)) => Some(*light),
            _ => None,
        }
    }

    /// Gives a light that is at 0 the brightness it had before it was switched off here, or else the highest.
    fn brighten(&mut self, zone: LightZone) -> Option<u8> {
        let field = InputField::Brightness(zone);
        if self.brightness(zone) != Some(0) {
            return None;
        }
        let offer = self.can(field)?;
        let highest = ends(&offer.limits).and_then(|(_, most)| u8::try_from(most).ok())?;
        let percent = match self.kept.before(&self.whose, field) {
            Some(before @ InputSetting::Brightness(_, had @ 1..)) if offer.takes(before) => *had,
            Some(_) | None => highest,
        };
        let on = InputSetting::Brightness(zone, percent);
        self.want(on.clone(), on);
        Some(percent)
    }

    fn colour(&mut self, zone: LightZone, wanted: Colour) -> Part {
        let field = InputField::Light(zone);
        let hue_only = self.settings.light_traits.hue_only;
        let offer = self.offer(field);
        if let Some(why) = offer.and_then(|o| o.read_only.clone()) {
            return Part::ReadOnly(why);
        }
        let limits = offer.map(|o| &o.limits);
        if let Some(Limits::Light {
            effects,
            colours: true,
            ..
        }) = limits
            && effects.contains(&LightEffect::Static)
        {
            let shown = if hue_only {
                nearest_hue(wanted).unwrap_or(wanted)
            } else {
                wanted
            };
            let of = |c| InputSetting::Light(zone, light(LightEffect::Static, Some(c)));
            self.want(of(wanted), of(shown));
            return Part::Colour(shown, self.brighten(zone));
        }
        // A keyboard that keeps a hue and offers no colour has a light of one colour.
        if limits.is_some() && !hue_only {
            return Part::Uncertain;
        }
        if let Some(why) = self
            .offer(InputField::Brightness(zone))
            .and_then(|o| o.read_only.clone())
        {
            return Part::ReadOnly(why);
        }
        match self.brighten(zone) {
            Some(percent) => Part::On(format!("brightness {percent}%")),
            None => Part::Stays,
        }
    }

    fn off(&mut self, zone: LightZone) -> Part {
        let now = self.light_now(zone);
        if now.is_some_and(|l| l.effect == LightEffect::Off) || self.brightness(zone) == Some(0) {
            return Part::IsOff;
        }
        let dark = InputSetting::Brightness(zone, 0);
        let dims = self
            .can(InputField::Brightness(zone))
            .is_some_and(|o| o.takes(&dark));
        let off = InputSetting::Light(zone, light(LightEffect::Off, None));
        let has_off = self
            .can(InputField::Light(zone))
            .is_some_and(|o| o.takes(&off));
        let goes_back = self
            .now(InputField::Light(zone))
            .is_some_and(|n| self.can_go_back(n));
        // An effect that cannot be set again stays below a brightness of 0.
        if has_off && (goes_back || !dims) {
            self.want(off.clone(), off);
            return Part::Off {
                by_brightness: false,
            };
        }
        if dims {
            self.want(dark.clone(), dark);
            return Part::Off {
                by_brightness: true,
            };
        }
        let why = |field| self.offer(field).and_then(|o| o.read_only.clone());
        why(InputField::Light(zone))
            .or_else(|| why(InputField::Brightness(zone)))
            .map_or(Part::AlwaysOn, Part::ReadOnly)
    }

    /// The light of an office keyboard: it has levels and no colour.
    fn key_light(&mut self, wish: Wish) -> Option<Part> {
        let offer = self.offer(InputField::KeyLight)?;
        if let Some(why) = &offer.read_only {
            return Some(Part::ReadOnly(why.clone()));
        }
        let dark = self.now(InputField::KeyLight).is_some_and(|n| {
            matches!(
                n,
                InputSetting::KeyLight(KeyLight::Level(0) | KeyLight::ByHand(0))
            )
        });
        Some(match (wish, dark) {
            (Wish::Off, true) => Part::IsOff,
            (Wish::Colour(_), false) => Part::Stays,
            (Wish::Off, false) => {
                let off = InputSetting::KeyLight(KeyLight::Level(0));
                self.want(off.clone(), off);
                Part::Off {
                    by_brightness: true,
                }
            }
            (Wish::Colour(_), true) => {
                let automatic = InputSetting::KeyLight(KeyLight::Automatic);
                let (_, most) = ends(&offer.limits)?;
                let highest = InputSetting::KeyLight(KeyLight::of_number(most)?);
                let kept = self.kept.before(&self.whose, InputField::KeyLight).cloned();
                let kept = kept.filter(|k| *k != InputSetting::KeyLight(KeyLight::Level(0)));
                let on = [kept, Some(automatic), Some(highest)]
                    .into_iter()
                    .flatten()
                    .find(|s| offer.takes(s))?;
                let words = crate::scenes::value(&crate::scenes::Item::Input(on.clone()));
                self.want(on.clone(), on);
                Part::On(words.to_lowercase())
            }
        })
    }
}

/// Why nothing can be asked of a device in this state.
pub(super) fn away(state: &InputState) -> Option<&'static str> {
    match state {
        InputState::On => None,
        InputState::NotReadYet => Some("Has not been read yet"),
        InputState::Off => Some("Asleep, off or out of reach. Move it, then look again"),
        InputState::NoAnswer => Some("Gives no answer. It may be asleep"),
        InputState::NoAccess => Some("Cannot be opened on this computer. Its own page says why"),
        InputState::Unplugged => Some("Is not plugged in"),
        InputState::Failed(_) => Some("Could not be read: the system reported an error"),
    }
}

/// Whether `device` is on and has a light that can be set: by its settings once they were read, and else by its model.
#[must_use]
pub fn has_light(device: &InputSnapshot) -> bool {
    let of = |o: &Offer| {
        let light = matches!(
            o.field,
            InputField::Light(_) | InputField::Brightness(_) | InputField::KeyLight
        );
        light && o.read_only.is_none()
    };
    let told = match device.told_lights {
        ToldLights::NotLooked | ToldLights::Can { .. } => return device.state == InputState::On,
        ToldLights::Cannot(_) => false,
        ToldLights::No => true,
    };
    // One that takes a change only in a special mode is changed by hand only.
    device.special == SpecialMode::Never
        && told
        && device.state == InputState::On
        && match &device.settings {
            Some(settings) if !settings.offers.is_empty() => settings.offers.iter().any(of),
            Some(_) | None => device.known_lit,
        }
}

/// The lights that a keyboard shows by itself, which is all that is known of them.
pub(super) const OWN_LIGHTS: InputSetting =
    InputSetting::Light(LightZone::Keys, light(LightEffect::Other, None));

/// What a keyboard does that never says which colours it has; `None` for every other device.
fn told(device: &InputSnapshot, wish: Wish) -> Option<Plan> {
    let own_tried = match device.told_lights {
        ToldLights::No => return None,
        ToldLights::NotLooked => return Some(Plan::NotRead),
        ToldLights::Cannot(why) => return Some(Plan::LeftOut(words::capitalised(why))),
        ToldLights::Can { own_tried } => own_tried,
    };
    let (shows, light, line) = match wish {
        Wish::Colour(c) => (
            Shows::Colour(c),
            light(LightEffect::Static, Some(c)),
            words::TOLD,
        ),
        Wish::Off => (Shows::Off, light(LightEffect::Off, None), words::TOLD_OFF),
    };
    let becomes = InputSetting::Light(LightZone::Keys, light);
    let line = if own_tried {
        line.to_owned()
    } else {
        format!("{line}{}", words::OWN_NOT_TRIED)
    };
    Some(Plan::Tells(Deed {
        changes: vec![Change {
            sends: becomes.clone(),
            becomes,
            before: Some(Before::Kept {
                sets: OWN_LIGHTS,
                was: OWN_LIGHTS,
            }),
            saw: None,
        }],
        targets: Vec::new(),
        line,
        shows,
        no_way_back: None,
        loses: Losses::default(),
    }))
}

/// What `device` does for `wish`. `kept`: what devices had before, so that a light that was switched off here gets its
/// own brightness again.
#[must_use]
pub fn plan(device: &InputSnapshot, wish: Wish, kept: &Kept) -> Plan {
    if let Some(why) = away(&device.state) {
        return Plan::LeftOut(why.to_owned());
    }
    if device.special != SpecialMode::Never {
        return Plan::LeftOut(words::BY_HAND.to_owned());
    }
    if let Some(told) = told(device, wish) {
        return told;
    }
    let Some(settings) = &device.settings else {
        return Plan::NotRead;
    };
    let whose = Whose::of(device);
    if !kept.knows_profile(settings, &whose) {
        return Plan::LeftOut(words::NO_PROFILE.to_owned());
    }
    let zones = zones(settings);
    let has = |field| settings.offers.iter().any(|o| o.field == field);
    if zones.is_empty() && !has(InputField::KeyLight) {
        return Plan::LeftOut(words::NO_LIGHT.to_owned());
    }
    let mut desk = Desk {
        settings,
        kept,
        whose: whose.clone(),
        moved: kept.moved(device),
        changes: Vec::new(),
        targets: Vec::new(),
    };
    let mut parts = Vec::new();
    for zone in zones {
        let part = match wish {
            Wish::Colour(colour) => desk.colour(zone, colour),
            Wish::Off => desk.off(zone),
        };
        parts.push((Some(zone), part));
    }
    if let Some(part) = desk.key_light(wish) {
        parts.push((None, part));
    }
    let Desk {
        changes, targets, ..
    } = desk;
    // Old values: the device was away in between.
    let stale = |r: &Reading<_>| {
        matches!(
            r,
            Reading::Value {
                freshness: Freshness::Stale { .. },
                ..
            }
        )
    };
    if settings.values.values().any(stale) {
        return Plan::NotRead;
    }
    let mut told = match wish {
        Wish::Colour(colour) => for_colour(settings, colour, &parts, changes, targets),
        Wish::Off => for_off(settings, &parts, changes, targets),
    };
    if let Plan::Does(deed) = &mut told
        && deed.no_way_back.is_none()
        && deed
            .changes
            .iter()
            .any(|c| kept.is_lost(&whose, c.becomes.field()))
    {
        deed.no_way_back = Some(words::LOST_BEFORE.to_owned());
    }
    told
}

type Parts = [(Option<LightZone>, Part)];

fn named(parts: &Parts, which: impl Fn(&Part) -> bool) -> String {
    let zones = parts.iter().filter(|(_, p)| which(p)).map(|(z, _)| *z);
    words::zones(&zones.collect::<Vec<_>>())
}

fn read_only(parts: &Parts) -> Option<String> {
    parts.iter().find_map(|(_, p)| match p {
        Part::ReadOnly(why) => Some(why.trim_end_matches('.').to_owned()),
        Part::Colour(..)
        | Part::On(_)
        | Part::Stays
        | Part::Off { .. }
        | Part::IsOff
        | Part::Uncertain
        | Part::AlwaysOn => None,
    })
}

fn for_colour(
    settings: &InputSettings,
    wanted: Colour,
    parts: &Parts,
    changes: Vec<Change>,
    targets: Vec<InputSetting>,
) -> Plan {
    let coloured = || {
        parts.iter().filter_map(|(_, p)| {
            if let Part::Colour(shown, raised) = p {
                Some((*shown, *raised))
            } else {
                None
            }
        })
    };
    if let Some((shown, _)) = coloured().next() {
        let shows = Shows::Colour(shown);
        if changes.is_empty() {
            let line = words::HAS_IT.to_owned();
            return Plan::Nothing {
                line,
                shows,
                targets,
            };
        }
        let raised = coloured().find_map(|(_, raised)| raised);
        let zones = named(parts, |p| matches!(p, Part::Colour(..)));
        let mut line = if shown == wanted {
            format!("Gets this colour: {zones}")
        } else {
            format!("Gets the nearest colour it can show: {zones}")
        };
        let on = parts.iter().filter(|(_, p)| matches!(p, Part::On(_)));
        let on: Vec<_> = on.map(|(zone, _)| *zone).collect();
        if !on.is_empty() {
            let _ = write!(line, ". Goes on: {}", words::zones(&on));
        }
        if let Some(percent) = raised {
            line.push_str(&words::raised(percent));
        }
        let left = named(parts, |p| matches!(p, Part::ReadOnly(_) | Part::Uncertain));
        if !left.is_empty() {
            let _ = write!(line, ". Stays as it is: {left}");
        }
        return does(settings, line, shows, changes, targets);
    }
    let on = parts.iter().find_map(|(_, p)| {
        if let Part::On(how) = p {
            Some(how)
        } else {
            None
        }
    });
    if let Some(how) = on {
        let line = format!("{}. Goes on: {how}", words::NO_COLOUR);
        return does(settings, line, Shows::Same, changes, targets);
    }
    if parts.iter().any(|(_, p)| matches!(p, Part::Uncertain)) {
        let dims = |o: &Offer| matches!(o.field, InputField::Brightness(zone) if o.takes(&InputSetting::Brightness(zone, 0)));
        let off = if settings.offers.iter().any(dims) {
            words::OFF_WORKS
        } else {
            ""
        };
        return Plan::LeftOut(format!("{}{off}{}", words::UNCERTAIN, words::CAN_HELP));
    }
    if let Some(why) = read_only(parts) {
        return Plan::LeftOut(why);
    }
    Plan::Nothing {
        line: format!("{}. Stays lit as it is", words::NO_COLOUR),
        shows: Shows::Same,
        targets,
    }
}

fn for_off(
    settings: &InputSettings,
    parts: &Parts,
    changes: Vec<Change>,
    targets: Vec<InputSetting>,
) -> Plan {
    if changes.is_empty() {
        if parts.iter().any(|(_, p)| matches!(p, Part::IsOff)) {
            return Plan::Nothing {
                line: words::IS_DARK.to_owned(),
                shows: Shows::Off,
                targets,
            };
        }
        return Plan::LeftOut(read_only(parts).unwrap_or_else(|| words::ALWAYS_ON.to_owned()));
    }
    let by_effect = |p: &Part| {
        matches!(
            p,
            Part::Off {
                by_brightness: false
            }
        )
    };
    let mut line = if parts.iter().any(|(_, p)| by_effect(p)) {
        format!(
            "Goes off: {}",
            named(parts, |p| matches!(p, Part::Off { .. }))
        )
    } else {
        "Goes dark: brightness 0%".to_owned()
    };
    let left = named(parts, |p| matches!(p, Part::ReadOnly(_) | Part::AlwaysOn));
    if !left.is_empty() {
        let _ = write!(line, ". Stays on: {left}");
    }
    does(settings, line, Shows::Off, changes, targets)
}

fn does(
    settings: &InputSettings,
    mut line: String,
    shows: Shows,
    changes: Vec<Change>,
    targets: Vec<InputSetting>,
) -> Plan {
    let befores = || changes.iter().filter_map(|c| c.before.as_ref());
    let no_way_back = befores().find(|b| !b.goes_back()).map(words::no_way_back);
    let loses = Losses::of(&changes);
    if let Some(most) = settings.light_traits.most_a_day {
        let count = changes.len();
        let _ = write!(
            line,
            ". Stored in the device: {count} of its {most} changes a day"
        );
    }
    let partly = |c: &Change| {
        let before = c.before.as_ref().filter(|b| b.goes_back());
        before
            .and_then(Before::was)
            .is_some_and(|b| partly_read(settings, b))
    };
    if changes.iter().any(partly) {
        line.push_str(words::PARTLY);
    }
    if changes
        .iter()
        .any(|c| settings.not_tried.contains(&c.becomes.field()))
    {
        line.push_str(words::NOT_TRIED);
    }
    Plan::Does(Deed {
        changes,
        targets,
        line,
        shows,
        no_way_back,
        loses,
    })
}
