//! What the lights of each device were before the first colour, until it is put back or the person gives it up.
//!
//! What is kept first of a setting stays, whatever is sent later. What could not be kept has its entry too: else the
//! next colour would take ours for what the device had. The file is `disk`.

use dc_core::{DeviceId, Timestamp};
use serde::{Deserialize, Serialize};

use super::plan::{Change, OWN_LIGHTS, current, profile};
use crate::input_devices::{
    InputField, InputSetting, InputSettings, InputSnapshot, LightEffect, same_device,
};
use crate::peripherals::Kind;

/// How many of the values that were set here are remembered for one setting.
const MOST_OURS: usize = 8;
/// How many percent a device may say beside what it was told.
const ROUNDED: u8 = 2;

/// What a setting was before it was changed here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Before {
    /// It can be set again.
    Kept {
        /// What sets it again.
        sets: InputSetting,
        /// What it was: the same, or a brightness between two steps, of which `sets` is the nearest.
        was: InputSetting,
    },
    /// It cannot be set again, or the device did not say it (`None`).
    Lost(Option<InputSetting>),
    /// It was set here on a device of the same model, perhaps on this one at another port. So it is not what the device
    /// had.
    Moved(InputSetting),
}

impl Before {
    /// Whether it can be put back.
    #[must_use]
    pub const fn goes_back(&self) -> bool {
        match self {
            Self::Kept { .. } => true,
            Self::Lost(_) | Self::Moved(_) => false,
        }
    }

    /// What the device said.
    pub(super) const fn was(&self) -> Option<&InputSetting> {
        match self {
            Self::Kept { was, .. } | Self::Moved(was) => Some(was),
            Self::Lost(was) => was.as_ref(),
        }
    }

    /// Whether a device that says `now` is as it was, as far as that can be told.
    pub(super) fn is(&self, now: &InputSetting) -> bool {
        match self {
            Self::Kept { sets, was } => now == sets || now == was,
            // Two effects without a name are not the same one.
            Self::Lost(Some(was)) => {
                was == now
                    && !matches!(was, InputSetting::Light(_, l) if l.effect == LightEffect::Other)
            }
            Self::Lost(None) | Self::Moved(_) => false,
        }
    }

    fn settings(&self) -> impl Iterator<Item = &InputSetting> {
        let sets = match self {
            Self::Kept { sets, .. } => Some(sets),
            Self::Lost(_) | Self::Moved(_) => None,
        };
        self.was().into_iter().chain(sets)
    }
}

/// Whose lights: which device, at which port, and in which of its stored profiles.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Whose {
    pub(super) id: DeviceId,
    ids: (u16, u16),
    kind: Kind,
    model: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    profile: Option<u8>,
}

impl Whose {
    pub(super) fn of(device: &InputSnapshot) -> Self {
        Self {
            id: device.peripheral.id,
            ids: device.ids,
            kind: device.peripheral.kind,
            model: device.peripheral.name.clone().unwrap_or_default(),
            profile: device.settings.as_ref().and_then(profile),
        }
    }

    /// Another model can be at the port of one without a number of its own.
    fn same_model(&self, other: &Self) -> bool {
        self.ids == other.ids && self.model == other.model
    }

    /// Whether both can be one device: at another port, or by its cable and its receiver, which have different numbers
    /// and can have one id. Told as everywhere in the app, by name and kind.
    fn may_be(&self, other: &Self) -> bool {
        (self.id != other.id || self.ids != other.ids)
            && same_device((self.kind, &self.model), (other.kind, &other.model))
    }

    /// Whether both are this device, and only one of the two says which profile it is of.
    fn same_but_profile(&self, other: &Self) -> bool {
        self.id == other.id
            && self.same_model(other)
            && self.profile.is_some() != other.profile.is_some()
    }
}

/// Whether two values are the same. A brightness counts with what a device rounds.
fn same(a: &InputSetting, b: &InputSetting) -> bool {
    match (a, b) {
        (InputSetting::Brightness(x, a), InputSetting::Brightness(y, b)) => {
            x == y && a.abs_diff(*b) <= ROUNDED && (*a == 0) == (*b == 0)
        }
        _ => a == b,
    }
}

/// Whether a value looks like one that was set here: one colour, or dark. A full brightness does not.
fn tells(now: &InputSetting) -> bool {
    if let InputSetting::Light(_, light) = now {
        matches!(light.effect, LightEffect::Static | LightEffect::Off)
    } else {
        matches!(now, InputSetting::Brightness(_, 0))
    }
}

/// One setting of a light.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct One {
    pub(super) before: Before,
    /// What was set here since, the last one last; at least one.
    ours: Vec<InputSetting>,
    /// Another value it was seen to have since: something else set that, and the person is told so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    elsewhere: Option<InputSetting>,
}

impl One {
    fn is_of(&self, field: InputField) -> bool {
        self.ours.first().is_some_and(|o| o.field() == field)
    }

    pub(super) fn field(&self) -> Option<InputField> {
        self.ours.first().map(InputSetting::field)
    }

    /// Notes what is set here now. Whether that is news.
    fn add(&mut self, ours: &InputSetting) -> bool {
        if self.ours.last() == Some(ours) {
            return false;
        }
        self.ours.retain(|o| o != ours);
        self.ours.push(ours.clone());
        self.forget_ours(MOST_OURS);
        true
    }

    fn forget_ours(&mut self, most: usize) {
        let many = self.ours.len().saturating_sub(most.max(1));
        self.ours.drain(..many);
    }

    fn is_ours(&self, now: &InputSetting) -> bool {
        self.ours.iter().any(|o| same(o, now))
    }

    /// Whether `now` is what it had before or what was set here.
    fn knows(&self, now: &InputSetting) -> bool {
        self.before.settings().any(|b| same(b, now)) || self.is_ours(now)
    }
}

/// The lights of one device in one of its stored profiles.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Device {
    whose: Whose,
    read_at: Timestamp,
    lights: Vec<One>,
}

impl Device {
    /// Whether every entry is one that this version makes.
    pub(super) fn is_sound(&self) -> bool {
        let lights = |s: &InputSetting| {
            matches!(
                s,
                InputSetting::Light(..) | InputSetting::Brightness(..) | InputSetting::KeyLight(_)
            )
        };
        self.lights.iter().all(|l| {
            let all = l.before.settings().chain(&l.ours).chain(&l.elsewhere);
            l.field()
                .is_some_and(|f| all.into_iter().all(|s| lights(s) && s.field() == f))
        })
    }
}

/// What every device had before.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Kept(pub(super) Vec<Device>);

/// One change of what is kept. It is made to what the file has at that moment ([`Store::edit`](super::Store::edit)),
/// which another program may have changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edit(What);

#[derive(Debug, Clone, PartialEq, Eq)]
enum What {
    /// This change is sent next. What was kept earlier stays: a second colour does not become what there is to go
    /// back to.
    Note(Whose, Timestamp, Change),
    /// It was not sent after all.
    NotSent(Whose, InputField),
    /// The device confirmed a change and says this.
    Became(Whose, InputSetting),
    /// The device says that it has these again.
    Back(Whose, Vec<InputSetting>),
    /// The person says that the second is the first one, under another id now.
    Same(Whose, Whose),
    /// The person gives up what they were shown.
    Forget(Kept),
}

impl Edit {
    pub(super) const fn note(whose: Whose, read_at: Timestamp, change: Change) -> Self {
        Self(What::Note(whose, read_at, change))
    }

    pub(super) const fn not_sent(whose: Whose, field: InputField) -> Self {
        Self(What::NotSent(whose, field))
    }

    pub(super) const fn became(whose: Whose, now: InputSetting) -> Self {
        Self(What::Became(whose, now))
    }

    pub(super) const fn back(whose: Whose, again: Vec<InputSetting>) -> Self {
        Self(What::Back(whose, again))
    }

    /// Gives up all of `shown`, which the person saw. What was kept since stays.
    #[must_use]
    pub const fn forget(shown: Kept) -> Self {
        Self(What::Forget(shown))
    }
}

impl Kept {
    /// With `edits` made to it.
    ///
    #[must_use]
    pub fn with(mut self, edits: &[Edit]) -> Self {
        for Edit(what) in edits {
            match what {
                What::Note(whose, read_at, change) => self.note(whose, *read_at, change),
                What::NotSent(whose, field) => {
                    if let Some(lights) = self.lights_mut(whose) {
                        lights.retain(|l| !l.is_of(*field));
                    }
                }
                What::Became(whose, now) => {
                    let mut lights = self.lights_mut(whose).into_iter().flatten();
                    if let Some(light) = lights.find(|l| l.is_of(now.field())) {
                        light.add(now);
                    }
                }
                What::Back(whose, again) => {
                    if let Some(lights) = self.lights_mut(whose) {
                        lights.retain(|l| !again.iter().any(|a| l.before.is(a)));
                    }
                }
                What::Same(was, is) => self.same(was, is),
                What::Forget(shown) => {
                    for device in &shown.0 {
                        let gone = |l: &One| device.lights.iter().any(|s| s.before == l.before);
                        if let Some(lights) = self.lights_mut(&device.whose) {
                            lights.retain(|l| !gone(l));
                        }
                    }
                }
            }
        }
        self.0.retain(|d| !d.lights.is_empty());
        self
    }

    /// Remembers fewer of the values that were set here, so that the file stays small.
    pub(super) fn shorten(&mut self, most: usize) {
        for light in self.0.iter_mut().flat_map(|d| &mut d.lights) {
            light.forget_ours(most);
        }
    }

    /// Whether there is nothing to put back.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The devices there is something of, each once, with the name of its model.
    #[must_use]
    pub fn devices(&self) -> Vec<(DeviceId, &str)> {
        let mut all: Vec<(DeviceId, &str)> = Vec::new();
        for Device { whose, .. } in &self.0 {
            if !all.iter().any(|(id, _)| *id == whose.id) {
                all.push((whose.id, &whose.model));
            }
        }
        all
    }

    /// When what is kept was read: the first and the last of it.
    #[must_use]
    pub fn read_at(&self) -> Option<(Timestamp, Timestamp)> {
        let all = || self.0.iter().map(|d| d.read_at);
        all().min().zip(all().max())
    }

    fn lights_mut(&mut self, whose: &Whose) -> Option<&mut Vec<One>> {
        let device = self.0.iter_mut().find(|d| d.whose == *whose);
        device.map(|d| &mut d.lights)
    }

    /// Everything that is kept of the device in this profile.
    pub(super) fn lights(&self, whose: &Whose) -> &[One] {
        let device = self.0.iter().find(|d| d.whose == *whose);
        device.map_or(&[], |d| &d.lights)
    }

    /// What the device had, in all its profiles.
    pub(super) fn all_before(&self, id: DeviceId) -> Vec<&Before> {
        let own = self.0.iter().filter(|d| d.whose.id == id);
        own.flat_map(|d| &d.lights).map(|l| &l.before).collect()
    }

    /// Whether the device never says what its lights show, so that only its own can come back.
    pub(super) fn only_told(&self, id: DeviceId) -> bool {
        let own = |b: &&Before| b.was() == Some(&OWN_LIGHTS) && b.goes_back();
        let all = self.all_before(id);
        !all.is_empty() && all.iter().all(own)
    }

    /// Gives up what is kept of a device that has its own lights again without being told.
    pub(super) fn own_again(&self, id: DeviceId) -> Option<Edit> {
        let device = self.0.iter().find(|d| d.whose.id == id)?;
        self.only_told(id)
            .then(|| Edit::back(device.whose.clone(), vec![OWN_LIGHTS]))
    }

    /// The settings that have an entry.
    pub(super) fn fields(&self, whose: &Whose) -> Vec<InputField> {
        self.lights(whose).iter().filter_map(One::field).collect()
    }

    /// The model of another device that is kept for the same place.
    pub(super) fn other_model(&self, whose: &Whose) -> Option<&str> {
        let other = |d: &&Device| d.whose.id == whose.id && !d.whose.same_model(whose);
        self.0.iter().find(other).map(|d| d.whose.model.as_str())
    }

    /// Whether something is kept of the device in any profile.
    pub(super) fn has(&self, whose: &Whose) -> bool {
        let same = |d: &Device| d.whose.id == whose.id && d.whose.same_model(whose);
        self.0.iter().any(same)
    }

    /// Whether it is known in which profile the lights of a device are, if it has any: by what it offers, and by what is
    /// kept of it. Without that nothing can be told apart, so nothing is sent.
    pub(super) fn knows_profile(&self, settings: &InputSettings, whose: &Whose) -> bool {
        let same = |d: &Device| d.whose.id == whose.id && d.whose.same_model(whose);
        let mut own = self.0.iter().filter(|d| same(d));
        let offers = settings.offers.iter();
        whose.profile.is_some()
            || (offers.clone().all(|o| o.field != InputField::Profile)
                && own.all(|d| d.whose.profile.is_none()))
    }

    /// Whether what `field` was is noted and cannot be put back.
    pub(super) fn is_lost(&self, whose: &Whose, field: InputField) -> bool {
        let mut lights = self.lights(whose).iter();
        lights.any(|l| l.is_of(field) && !l.before.goes_back())
    }

    /// The ids under which `device` may have been changed before, with what makes that its own. It shows a colour that was
    /// set there, or did when it got its first one here.
    pub(super) fn same_as(&self, device: &InputSnapshot) -> Vec<(DeviceId, Edit)> {
        let (is, settings) = (Whose::of(device), device.settings.as_ref());
        let own = self.lights(&is);
        let shows = |light: &One| {
            let Some(field) = light.field() else {
                return false;
            };
            let first = own.iter().find(|l| l.is_of(field)).map(|l| &l.before);
            match first {
                Some(Before::Kept { .. } | Before::Lost(_)) => false,
                Some(Before::Moved(was)) => light.is_ours(was) && tells(was),
                None => settings
                    .and_then(|s| current(s, field))
                    .is_some_and(|now| light.is_ours(now) && !light.before.is(now) && tells(now)),
            }
        };
        let others = self.0.iter();
        let others = others.filter(|d| d.whose.may_be(&is) && d.whose.profile == is.profile);
        let others = others.filter(|d| d.lights.iter().any(shows));
        let edit = |d: &Device| Edit(What::Same(d.whose.clone(), is.clone()));
        others.map(|d| (d.whose.id, edit(d))).collect()
    }

    /// Moves what is kept from `was` to `is`. A light of which `is` has something of its own stays under `was`: nothing
    /// that was kept is lost by this.
    fn same(&mut self, was: &Whose, is: &Whose) {
        let Some(at) = self.0.iter().position(|d| d.whose == *was) else {
            return;
        };
        let mut first = self.0.remove(at);
        let own = self.lights(is);
        let taken = |l: &One| {
            let own = own.iter().find(|o| o.field() == l.field());
            own.is_some_and(|o| !matches!(o.before, Before::Moved(_)))
        };
        let (stay, go): (Vec<One>, Vec<One>) = first.lights.into_iter().partition(taken);
        if self.lights(is).is_empty() {
            self.0.push(Device {
                whose: is.clone(),
                read_at: first.read_at,
                lights: Vec::new(),
            });
        }
        if let Some(own) = self.0.iter_mut().find(|d| d.whose == *is) {
            own.read_at = own.read_at.min(first.read_at);
            for mut light in go {
                let here = own.lights.iter().position(|o| o.field() == light.field());
                if let Some(here) = here.map(|at| own.lights.remove(at)) {
                    // All that was set at either place is ours.
                    here.ours.iter().for_each(|o| {
                        light.add(o);
                    });
                    light.elsewhere = here.elsewhere.or(light.elsewhere);
                }
                own.lights.push(light);
            }
        }
        first.lights = stay;
        self.0.push(first);
    }

    /// What sets `field` as it was before.
    pub(super) fn before(&self, whose: &Whose, field: InputField) -> Option<&InputSetting> {
        let light = self.lights(whose).iter().find(|l| l.is_of(field))?;
        match &light.before {
            Before::Kept { sets, .. } => Some(sets),
            Before::Lost(_) | Before::Moved(_) => None,
        }
    }

    fn note(&mut self, whose: &Whose, read_at: Timestamp, change: &Change) {
        let Some(before) = &change.before else {
            return;
        };
        if self.lights(whose).is_empty() {
            self.0.push(Device {
                whose: whose.clone(),
                read_at,
                lights: Vec::new(),
            });
        }
        let Some(lights) = self.lights_mut(whose) else {
            return;
        };
        let field = change.becomes.field();
        if let Some(light) = lights.iter_mut().find(|l| l.is_of(field)) {
            if let Some(now) = before.was().filter(|n| !light.knows(n)) {
                light.elsewhere = Some(now.clone());
            }
            light.add(&change.becomes);
        } else {
            lights.push(One {
                before: before.clone(),
                ours: vec![change.becomes.clone()],
                elsewhere: None,
            });
        }
    }

    /// What something else set on `device` since its lights were kept, of what would be put back.
    pub(super) fn elsewhere(&self, device: &InputSnapshot) -> Vec<InputSetting> {
        let settings = device.settings.as_ref();
        let of = |light: &One| {
            if !light.before.goes_back() {
                return None;
            }
            let now = settings.and_then(|s| current(s, light.field()?));
            if now.is_some_and(|n| light.before.is(n)) {
                return None;
            }
            let foreign = now.filter(|n| !light.knows(n));
            foreign.or(light.elsewhere.as_ref()).cloned()
        };
        let lights = self.lights(&Whose::of(device));
        lights.iter().filter_map(of).collect()
    }

    /// The settings of `device` that show what was set here on a device of the same model at another port. That can be
    /// this one, so it is not taken for what it had.
    pub(super) fn moved(&self, device: &InputSnapshot) -> Vec<InputField> {
        let (whose, settings) = (Whose::of(device), device.settings.as_ref());
        let own = self.fields(&whose);
        let ours = |d: &Device| -> Vec<(InputField, bool)> {
            let of = |light: &One| {
                let field = light.field().filter(|f| !own.contains(f))?;
                let now = settings.and_then(|s| current(s, field))?;
                let shows = light.is_ours(now) && !light.before.is(now);
                shows.then(|| (field, tells(now)))
            };
            d.lights.iter().filter_map(of).collect()
        };
        let others = self.0.iter();
        let others = others.filter(|d| d.whose.may_be(&whose) || d.whose.same_but_profile(&whose));
        let telling = others
            .map(ours)
            .filter(|all| all.iter().any(|(_, tells)| *tells));
        telling.flatten().map(|(field, _)| field).collect()
    }
}
