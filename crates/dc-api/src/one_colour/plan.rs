//! What one device does for a colour or for Off, from what it said of itself a moment ago.

use std::fmt::Write as _;

use dc_core::{Freshness, Reading};
use dc_protocol::input::settings::nearest_hue;

use super::kept::Kept;
use super::words;
use crate::input_devices::{
    Colour, InputField, InputSetting, InputSettings, InputSnapshot, InputState, KeyLight, Light,
    LightEffect, LightZone, Limits, Offer,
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
    /// What it has now, when that can be set again.
    pub before: Option<InputSetting>,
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
    /// Why what it has now could not be put back; `None` when it can.
    pub no_way_back: Option<String>,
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
    kept: &'a dyn Fn(InputField) -> Option<InputSetting>,
    changes: Vec<Change>,
    targets: Vec<InputSetting>,
}

/// The lights of a device, in a fixed order, and the settings of each.
fn zones(settings: &InputSettings) -> Vec<LightZone> {
    let of = |o: &Offer| match o.field {
        InputField::Light(zone) | InputField::Brightness(zone) => Some(zone),
        InputField::Dpi
        | InputField::DpiStages
        | InputField::DpiShift
        | InputField::DpiStart
        | InputField::LiftOff
        | InputField::PollingRate
        | InputField::SleepAfter
        | InputField::Sleep(_)
        | InputField::Debounce
        | InputField::Wheel
        | InputField::WheelAcceleration
        | InputField::SmartReel
        | InputField::StraightLines
        | InputField::WheelRelease
        | InputField::WheelStage
        | InputField::KeyLight
        | InputField::ScrollReversed
        | InputField::ThumbWheelReversed
        | InputField::PointerSpeed
        | InputField::FnKeysFirst
        | InputField::Profile
        | InputField::OnboardProfiles
        | InputField::ArrowSwap
        | InputField::Layers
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
            LightEffect::Static | LightEffect::Breathing | LightEffect::Reactive => true,
            LightEffect::Off | LightEffect::Spectrum | LightEffect::Wave => false,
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
        let before = now.and_then(|n| self.way_back(n));
        self.changes.push(Change {
            sends,
            becomes,
            before,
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
        let percent = match (self.kept)(field) {
            Some(before @ InputSetting::Brightness(_, had @ 1..)) if offer.takes(&before) => had,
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
                let kept = (self.kept)(InputField::KeyLight)
                    .filter(|k| *k != InputSetting::KeyLight(KeyLight::Level(0)));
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
    device.state == InputState::On
        && match &device.settings {
            Some(settings) if !settings.offers.is_empty() => settings.offers.iter().any(of),
            Some(_) | None => device.known_lit,
        }
}

/// What `device` does for `wish`. `kept`: what devices had before, so that a light that was switched off here gets its
/// own brightness again.
#[must_use]
pub fn plan(device: &InputSnapshot, wish: Wish, kept: &Kept) -> Plan {
    if let Some(why) = away(&device.state) {
        return Plan::LeftOut(why.to_owned());
    }
    let Some(settings) = &device.settings else {
        return Plan::NotRead;
    };
    let zones = zones(settings);
    let has = |field| settings.offers.iter().any(|o| o.field == field);
    if zones.is_empty() && !has(InputField::KeyLight) {
        return Plan::LeftOut(words::NO_LIGHT.to_owned());
    }
    let id = device.peripheral.id;
    let before = |field| kept.before(id, profile(settings), field);
    let mut desk = Desk {
        settings,
        kept: &before,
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
    match wish {
        Wish::Colour(colour) => for_colour(settings, colour, &parts, changes, targets),
        Wish::Off => for_off(settings, &parts, changes, targets),
    }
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
        if let Some(percent) = raised {
            line.push_str(&words::raised(percent));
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
    let lost = changes.iter().find(|c| c.before.is_none());
    let no_way_back = lost.map(|c| {
        let now = current(settings, c.becomes.field());
        words::no_way_back(now)
    });
    if let Some(most) = settings.light_traits.most_a_day {
        let count = changes.len();
        let _ = write!(
            line,
            ". Stored in the device: {count} of its {most} changes a day"
        );
    }
    let partly = |c: &Change| {
        matches!(&c.before, Some(InputSetting::Light(_, l))
            if settings.light_traits.partly_read.contains(&l.effect))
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
    })
}

/// That something else changed the lights of `device` since they were kept; `None` when nothing did, or it cannot be
/// told. To be said before they are put back.
#[must_use]
pub fn changed_elsewhere(device: &InputSnapshot, kept: &Kept) -> Option<String> {
    let settings = device.settings.as_ref()?;
    let now = |field| current(settings, field).cloned();
    let found = kept.elsewhere(device.peripheral.id, profile(settings), &now);
    (!found.is_empty()).then(|| words::elsewhere(&found))
}

/// What `device` does to have again what is kept of it.
#[must_use]
pub fn plan_back(device: &InputSnapshot, kept: &Kept) -> Plan {
    if let Some(why) = away(&device.state) {
        return Plan::LeftOut(why.to_owned());
    }
    let Some(settings) = &device.settings else {
        return Plan::NotRead;
    };
    let id = device.peripheral.id;
    let mut had = kept.all_before(id, profile(settings));
    if had.is_empty() {
        return Plan::LeftOut(words::OTHER_PROFILE.to_owned());
    }
    // A light that is off may take nothing else, so it goes off last; one that is on comes on first.
    had.sort_by_key(|s| {
        if let InputSetting::Light(_, light) = s {
            if light.effect == LightEffect::Off {
                2
            } else {
                0
            }
        } else {
            1
        }
    });
    let line = words::as_before(&had);
    let mut changes = Vec::new();
    for before in &had {
        if current(settings, before.field()) == Some(before) {
            continue;
        }
        let offer = settings.offers.iter().find(|o| o.field == before.field());
        match offer {
            Some(o) if o.takes(before) => changes.push(Change {
                sends: before.clone(),
                becomes: before.clone(),
                before: None,
            }),
            Some(o) => {
                let why = o.read_only.as_deref().unwrap_or(words::NOT_TAKEN);
                return Plan::LeftOut(why.trim_end_matches('.').to_owned());
            }
            None => return Plan::LeftOut(words::NOT_TAKEN.to_owned()),
        }
    }
    if changes.is_empty() {
        return Plan::Nothing {
            line,
            shows: Shows::Same,
            targets: had,
        };
    }
    Plan::Does(Deed {
        changes,
        targets: had,
        line,
        shows: Shows::Same,
        no_way_back: None,
    })
}
