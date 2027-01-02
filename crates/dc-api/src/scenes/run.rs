//! Putting a scene on: which change goes out next, and how each ended. It sends nothing itself: the app and `dcx`
//! ask it what is due and tell it the answers.
//!
//! - One change at a time for each device, in the scene's order; the devices do not wait for each other.
//! - A setting that already has its value counts as set, and nothing is sent.
//! - Nothing is ever sent twice. What fails is named, and the rest goes on.
//! - A switch by program leaves out what may be stored in the device ([`Memory`](super::item::Memory)).
//! - A setting the person changes meanwhile is left as they made it.

use std::collections::BTreeSet;

use dc_core::DeviceId;

use super::item::{Item, Memory, Reach};
use super::library::{Part, Scene};
use super::place::{Meant, Place, meant};
use super::play::HeldItem;
use super::words;
use crate::input_devices::{InputSetting, NOT_STORED};
use crate::{ApiError, WriteOutcome};

/// Who puts it on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum By {
    /// A person: a button, the tray, a shortcut or `dcx`.
    Hand,
    /// The program in front.
    Program,
    /// A game that started or ended ([`Play`](super::Play)).
    Game,
}

impl By {
    /// Whether no person asks for it: then what a device may store stays as it is, and so does what the person changed.
    #[must_use]
    pub const fn itself(self) -> bool {
        match self {
            Self::Hand => false,
            Self::Program | Self::Game => true,
        }
    }
}

/// What to do next.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Do {
    /// Read the settings of this mouse or keyboard, then call [`Run::was_read`].
    Read(DeviceId),
    /// Ask this device for this change, then call [`Run::answered`].
    Set(DeviceId, Item),
}

/// Why something was not set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Why {
    /// The device cannot be asked now; the words follow its name.
    Away(&'static str),
    /// No device of this computer is meant.
    NotHere,
    /// Several devices of the model are here.
    Several,
    /// It may be stored in the device, so a switch by program leaves it.
    ByHandOnly,
    /// The device did not take the last change a program made.
    LeftAlone,
    /// The person changed it meanwhile.
    Changed,
    /// The device did not confirm it.
    NotConfirmed,
    /// The device does it, and did not say that it stored it.
    NotStored,
    /// The device does not tell which DPI stage is in use, so none is chosen on it.
    StageUnknown,
    /// Its settings are changed by hand only.
    NotByScenes,
    /// It was refused, with this reason.
    Refused(String),
}

/// How one setting stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    /// Its turn has not come.
    Waiting,
    /// It was sent, and the device has not answered.
    Sent,
    /// The device confirmed it, or had it already.
    Set,
    /// It was not set.
    Not(Why),
}

/// One setting on its way.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    /// The device it goes to, if one is meant.
    pub id: Option<DeviceId>,
    /// What that device is called, or the model.
    pub device: String,
    /// What the setting is called.
    pub title: String,
    /// What is asked for.
    pub item: Item,
    /// What the device said of it when the run began, or after the last change of the run.
    pub before: Option<Item>,
    /// How it stands.
    pub state: State,
}

/// One time a scene is put on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    name: String,
    by: By,
    /// See [`Run::back`].
    back: bool,
    steps: Vec<Step>,
    /// Mice and keyboards to read before their next change.
    to_read: BTreeSet<DeviceId>,
    /// Those being read.
    reading: BTreeSet<DeviceId>,
    /// See [`Run::rest`].
    resting: BTreeSet<DeviceId>,
    /// See [`Run::leave_alone`].
    alone: BTreeSet<DeviceId>,
}

/// What an item is called on `place`.
fn title_on(item: &Item, place: Option<&Place>) -> String {
    let name = match item {
        Item::Key { position, .. } => place.and_then(|p| p.key_names.get(position)),
        Item::Bluetooth(_) | Item::Headset(_) | Item::Input(_) => None,
    };
    name.cloned().unwrap_or_else(|| words::title(item))
}

/// What the device says now of the setting that `item` sets.
fn says(place: &Place, item: &Item) -> Option<Item> {
    let title = words::title(item);
    let found = place.found.iter().find(|f| f.title == title);
    found.and_then(|f| f.now.clone().ok())
}

impl Run {
    /// Starts putting `scene` on the devices as they are now.
    #[must_use]
    pub fn new(scene: &Scene, places: &[Place], by: By) -> Self {
        let mut run = Self {
            name: scene.name.clone(),
            by,
            back: false,
            steps: Vec::new(),
            to_read: BTreeSet::new(),
            reading: BTreeSet::new(),
            resting: BTreeSet::new(),
            alone: BTreeSet::new(),
        };
        for part in &scene.parts {
            run.add(part, places);
        }
        run
    }

    /// Starts putting back what a game changed: each value goes back only where the device still has the one of the game.
    pub(super) fn back(name: &str, held: &[HeldItem], places: &[Place]) -> Self {
        let mut run = Self::new(&Scene::new(name.to_owned()), &[], By::Game);
        run.back = true;
        // The last one first: what was set before it may have decided where it went.
        for one in held.iter().rev() {
            let place = places.iter().find(|p| p.id == one.id);
            let away = place.map_or(Some("is not here"), |p| p.away);
            run.steps.push(Step {
                id: Some(one.id),
                device: place.map_or_else(|| one.device.clone(), |p| p.name.clone()),
                title: words::title(&one.before),
                item: one.before.clone(),
                before: Some(one.now.clone()),
                state: away.map_or(State::Waiting, |why| State::Not(Why::Away(why))),
            });
            if away.is_none() && matches!(one.before, Item::Input(_)) {
                run.to_read.insert(one.id);
            }
        }
        run
    }

    /// Starts giving a device the values of a game again that it forgot: only where it says the ones from before.
    pub(super) fn again(name: &str, held: &[&HeldItem], places: &[Place]) -> Self {
        let turned = |i: &&HeldItem| HeldItem {
            before: i.now.clone(),
            now: i.before.clone(),
            ..(*i).clone()
        };
        let turned: Vec<HeldItem> = held.iter().rev().map(turned).collect();
        Self::back(name, &turned, places)
    }

    /// Nothing more is sent: what waits was not set, with this reason.
    pub(super) fn give_up(&mut self, error: &ApiError) {
        for step in self.steps.iter_mut().filter(|s| s.state == State::Waiting) {
            step.state = State::Not(Why::Refused(error.to_string()));
        }
    }

    fn add(&mut self, part: &Part, places: &[Place]) {
        let place = meant(part, places);
        let (one, why) = match place {
            Meant::One(place) => (Some(place), place.away.map(Why::Away)),
            Meant::None => (None, Some(Why::NotHere)),
            Meant::Several => (None, Some(Why::Several)),
        };
        let device = one.map_or_else(
            || part.model.clone().unwrap_or_else(|| "A device".to_owned()),
            |p| p.name.clone(),
        );
        let mut items: Vec<&Item> = part.items.iter().collect();
        items.sort_by_key(|item| item.turn());
        for item in items {
            self.steps.push(Step {
                id: one.map(|p| p.id),
                device: device.clone(),
                title: title_on(item, one),
                item: item.clone(),
                before: one.and_then(|p| says(p, item)),
                state: why.clone().map_or(State::Waiting, State::Not),
            });
        }
        // What a mouse says of itself can be a minute old, and only a reading says what it stores.
        let settings = part.items.iter().any(|i| matches!(i, Item::Input(_)));
        if let (Some(place), None, true) = (one, &why, settings) {
            self.to_read.insert(place.id);
        }
    }

    /// Its scene.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Who puts it on.
    #[must_use]
    pub fn by(&self) -> By {
        self.by
    }

    /// Every setting and how it stands.
    #[must_use]
    pub fn steps(&self) -> &[Step] {
        &self.steps
    }

    /// The devices whose noise control a program changed a short while ago: a switch by program waits with the next
    /// change of it until they are not in here any more. What a person puts on does not wait.
    pub fn rest(&mut self, devices: BTreeSet<DeviceId>) {
        self.resting = devices;
    }

    /// The devices that did not take the last change a program made. A switch by program changes nothing there until the
    /// person has put a scene on.
    pub fn leave_alone(&mut self, devices: BTreeSet<DeviceId>) {
        self.alone = devices;
    }

    /// Whether all that is left to do waits for [`Run::rest`]: when another program comes, it is not done any more.
    #[must_use]
    pub fn only_waits(&self) -> bool {
        let sent = self.steps.iter().any(|s| s.state == State::Sent);
        let mut waiting = self.steps.iter().filter(|s| s.state == State::Waiting);
        self.by.itself()
            && !sent
            && self.reading.is_empty()
            && waiting.all(|s| s.id.is_some_and(|id| self.resting.contains(&id)))
    }

    /// What to do now, given the devices as they are. Each is to be done once: what comes back from here counts as
    /// sent. `busy`: whether another change of the device still waits, so that this one has to.
    pub fn due(&mut self, places: &[Place], busy: &dyn Fn(DeviceId) -> bool) -> Vec<Do> {
        let mut out = Vec::new();
        let ids: BTreeSet<DeviceId> = self
            .steps
            .iter()
            .filter(|s| s.state == State::Waiting)
            .filter_map(|s| s.id)
            .collect();
        for id in ids {
            let sent = |s: &Step| s.id == Some(id) && s.state == State::Sent;
            if self.reading.contains(&id) || self.steps.iter().any(sent) || busy(id) {
                continue;
            }
            if self.to_read.remove(&id) {
                self.reading.insert(id);
                out.push(Do::Read(id));
                continue;
            }
            let place = places.iter().find(|p| p.id == id);
            if let Some(place) = place.filter(|p| p.stage_unknown) {
                self.leave_out_stages(place);
            }
            if let Some(item) = self.next_of(id, place) {
                out.push(Do::Set(id, item));
            }
        }
        out
    }

    /// A mouse that does not tell which stage is in use gets the values of its stages and keeps its stage. Where the
    /// scene holds another one than the mouse last named, that is a step of its own that was not set.
    fn leave_out_stages(&mut self, place: &Place) {
        let mut found = place.found.iter().filter_map(|f| f.now.as_ref().ok());
        let now = found.find_map(|item| match item {
            Item::Input(InputSetting::DpiStages(now)) => Some(now.active),
            Item::Input(_) | Item::Bluetooth(_) | Item::Headset(_) | Item::Key { .. } => None,
        });
        let Some(now) = now else {
            return;
        };
        let mut left = Vec::new();
        for step in &mut self.steps {
            if step.id != Some(place.id) || step.state != State::Waiting {
                continue;
            }
            let Item::Input(InputSetting::DpiStages(wanted)) = &mut step.item else {
                continue;
            };
            if wanted.active != now {
                wanted.active = now;
                left.push(Step {
                    title: "the DPI stage".to_owned(),
                    state: State::Not(Why::StageUnknown),
                    ..step.clone()
                });
            }
        }
        self.steps.append(&mut left);
    }

    /// The next change of one device; passes over what is set already and what must not be sent.
    fn next_of(&mut self, id: DeviceId, place: Option<&Place>) -> Option<Item> {
        let by = self.by;
        let resting = self.resting.contains(&id);
        for step in &mut self.steps {
            if step.id != Some(id) || step.state != State::Waiting {
                continue;
            }
            let away = place.map_or(Some("is not here any more"), |p| p.away);
            if let Some(away) = away {
                step.state = State::Not(Why::Away(away));
                continue;
            }
            if matches!(step.item, Item::Input(_)) && place.is_some_and(|p| p.by_hand_only) {
                step.state = State::Not(Why::NotByScenes);
                continue;
            }
            let all = place.map_or(&[][..], |p| &p.found);
            let now = all.iter().find(|f| f.title == words::title(&step.item));
            if now.is_some_and(|f| f.now.as_ref() == Ok(&step.item)) {
                step.state = State::Set;
                continue;
            }
            let memory = step.item.memory(now.and_then(|f| f.kept(&step.item)));
            if by.itself() && !memory.by_program() {
                step.state = State::Not(Why::ByHandOnly);
                continue;
            }
            if by.itself() && self.alone.contains(&id) {
                step.state = State::Not(Why::LeftAlone);
                continue;
            }
            if by == By::Game || by == By::Program && memory == Memory::Often {
                let Some(is) = now.and_then(|f| f.now.as_ref().ok()) else {
                    step.state = State::Not(Why::Away("does not say what it is set to"));
                    continue;
                };
                if step.before.get_or_insert_with(|| is.clone()) != is {
                    // The button of the headphones, or their own app.
                    step.state = State::Not(Why::Changed);
                    continue;
                }
                if resting && memory == Memory::Often {
                    continue;
                }
            }
            step.state = State::Sent;
            return Some(step.item.clone());
        }
        None
    }

    /// The reading of [`Do::Read`] ended.
    pub fn was_read(&mut self, id: DeviceId, result: &Result<(), ApiError>) {
        if !self.reading.remove(&id) {
            return;
        }
        if let Err(error) = result {
            for step in self.steps.iter_mut().filter(|s| s.id == Some(id)) {
                if step.state == State::Waiting {
                    step.state = State::Not(Why::Refused(error.to_string()));
                }
            }
        }
    }

    /// The device answered the change that was sent to it.
    pub fn answered(&mut self, id: DeviceId, result: &Result<WriteOutcome, ApiError>) {
        let sent = |s: &&mut Step| s.id == Some(id) && s.state == State::Sent;
        let Some(step) = self.steps.iter_mut().find(sent) else {
            return;
        };
        let profile = matches!(
            step.item,
            Item::Input(InputSetting::Profile(_) | InputSetting::OnboardProfiles(_))
        );
        step.state = match result {
            Ok(WriteOutcome::Confirmed) => State::Set,
            Ok(WriteOutcome::NotStored) => State::Not(Why::NotStored),
            Ok(WriteOutcome::NotConfirmed) => State::Not(Why::NotConfirmed),
            Err(error) => State::Not(Why::Refused(error.to_string())),
        };
        // One mode can switch another: that is not the person's doing. On the way back it is told by what the game had set.
        let back = self.back;
        for step in self.steps.iter_mut().filter(|s| s.id == Some(id) && !back) {
            step.before = None;
        }
        // Another profile has other values for the rest.
        if profile {
            self.to_read.insert(id);
        }
    }

    /// The person changed this setting of the device themselves: it is not touched any more.
    pub fn changed_by_hand(&mut self, id: DeviceId, item: &Item) {
        let title = words::title(item);
        for step in &mut self.steps {
            let same = step.id == Some(id) && words::title(&step.item) == title;
            if same && step.state == State::Waiting {
                step.state = State::Not(Why::Changed);
            }
        }
    }

    /// Whether nothing is left to do or to wait for.
    #[must_use]
    pub fn done(&self) -> bool {
        self.steps
            .iter()
            .all(|s| matches!(s.state, State::Set | State::Not(_)))
    }

    /// How many are set, and of how many. What a switch by program leaves out on purpose is not counted.
    #[must_use]
    pub fn count(&self) -> (usize, usize) {
        let set = self.steps.iter().filter(|s| s.state == State::Set).count();
        let left = |s: &&Step| s.state != State::Not(Why::ByHandOnly);
        (set, self.steps.iter().filter(left).count())
    }

    /// Whether every one that was to be set is.
    #[must_use]
    pub fn all_set(&self) -> bool {
        let (set, of) = self.count();
        set == of
    }

    /// Whether the program that asked for it could change nothing: all of it is for the person to put on.
    #[must_use]
    pub fn nothing_to_do(&self) -> bool {
        self.by.itself() && self.count().1 == 0
    }

    /// "4 of 5 set".
    #[must_use]
    pub fn line(&self) -> String {
        let (set, of) = self.count();
        format!("{set} of {of} set")
    }

    /// What the person changed meanwhile, as "A and B on the device" each; `None` when something else was not set too.
    #[must_use]
    pub fn only_changed(&self) -> Option<Vec<String>> {
        let mut all: Vec<(&str, Vec<&str>)> = Vec::new();
        for step in &self.steps {
            match &step.state {
                State::Not(Why::Changed) => {}
                State::Not(_) => return None,
                State::Waiting | State::Sent | State::Set => continue,
            }
            match all.iter_mut().find(|(device, _)| *device == step.device) {
                Some((_, titles)) => titles.push(&step.title),
                None => all.push((&step.device, vec![&step.title])),
            }
        }
        let each = all.iter();
        let each = each.map(|(device, titles)| format!("{} on {device}", listed(titles)));
        Some(each.collect())
    }

    /// What was not set and why, a sentence for each device and reason.
    #[must_use]
    pub fn failures(&self) -> Vec<String> {
        let mut groups: Vec<(&str, &Why, Vec<&str>)> = Vec::new();
        for step in &self.steps {
            let State::Not(why) = &step.state else {
                continue;
            };
            let at = groups
                .iter_mut()
                .find(|(device, w, _)| *device == step.device && *w == why);
            match at {
                Some((_, _, titles)) => titles.push(&step.title),
                None => groups.push((&step.device, why, vec![&step.title])),
            }
        }
        groups
            .iter()
            .map(|(device, why, titles)| sentence(device, why, titles))
            .collect()
    }
}

/// "A, B and C".
fn listed(titles: &[&str]) -> String {
    match titles {
        [] => String::new(),
        [one] => (*one).to_owned(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    }
}

fn sentence(device: &str, why: &Why, titles: &[&str]) -> String {
    let all = listed(titles);
    let was = if titles.len() == 1 { "was" } else { "were" };
    match why {
        Why::Away(words) => format!("{device} {words}, so {all} {was} not changed."),
        Why::NotHere => format!("{device} is not on this computer, so {all} {was} not changed."),
        Why::Several => format!(
            "There are several devices of the model {device}, so {all} {was} not changed. Make the scene again here."
        ),
        Why::ByHandOnly => format!(
            "{device}: {all} {} only set by hand, because the device may store it.",
            if titles.len() == 1 { "is" } else { "are" }
        ),
        Why::LeftAlone => format!(
            "{device} did not take the last change, so programs leave it alone until you put a scene on yourself."
        ),
        Why::Changed => format!("{device}: you changed {all} yourself meanwhile."),
        Why::NotConfirmed => format!("{device} did not confirm: {all}."),
        Why::NotStored => format!("{device}: {all}. {NOT_STORED}"),
        Why::NotByScenes => format!(
            "{device}: {all} {was} not set, because the settings of this mouse are not set by scenes or game profiles."
        ),
        Why::StageUnknown => format!(
            "{device}: {all} {was} left as it is, because this mouse does not tell which stage is in use."
        ),
        Why::Refused(reason) => {
            let end = if reason.ends_with(['.', '!', '?']) {
                ""
            } else {
                "."
            };
            format!("{device}: {all} {was} refused: {reason}{end}")
        }
    }
}

/// Whether `reach` needs its settings read before a scene can be made or put on.
#[must_use]
pub fn read_first(reach: Reach) -> bool {
    match reach {
        Reach::Input => true,
        Reach::Bluetooth | Reach::Headset => false,
    }
}
