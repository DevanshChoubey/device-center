//! One colour on all mice and keyboards in the app's state: it is sent through the same requests as the pages of the
//! devices make. The rules and the order are `dc_api::one_colour`.

use crate::view::input::key_colours::ColourStep;
use std::time::Duration;

use dc_api::input_devices::InputState;
use dc_api::one_colour::{
    Do, Goal, Kept, MayBeSame, Plan, Run, Shows, Wish, changed_elsewhere, changes_elsewhere,
    has_light, may_be_same, plan,
};
use dc_api::scenes::Item;
use dc_core::DeviceId;

use super::AppCore;
use super::scenes::stands;
use crate::one_colour::{Look, OneIntent, Step};
use crate::route::Route;

/// How soon it is looked again whether a device has rested.
const RESTS: Duration = Duration::from_millis(100);
/// With one device its own page is enough (the coordinator, 2026-12-25).
const ENOUGH: usize = 2;

impl AppCore {
    /// Whether Home has the row: at least two connected devices have a light that can be set.
    #[must_use]
    pub fn has_lights(&self) -> bool {
        let lit = self.input_devices.each().iter().filter(|d| has_light(d));
        lit.count() >= ENOUGH
    }

    /// The page opens: it begins anew, but for a run that goes or that can be tried again.
    pub(super) fn open_lights(&mut self) {
        self.one_colour.start_over();
        let over = self.one_colour.run().is_some_and(|r| {
            let (here, away) = r.failed(self.input_devices.list());
            here.is_empty() && away.is_empty()
        });
        if over && matches!(self.one_colour.step, Step::Ended(_)) {
            self.one_colour.step = Step::Before;
        }
        self.look_at_lights();
    }

    /// The page is left: a put back that was only asked for does not go out. A run goes on.
    pub(super) fn leave_lights(&mut self) {
        self.one_colour.start_over();
    }

    /// The person chose something else for the devices, such as a scene: nothing more is sent for a colour.
    pub(super) fn cut_lights(&mut self) {
        self.one_colour.start_over();
        if let Some(run) = &mut self.one_colour.run {
            run.cut();
        }
    }

    /// The person set the lights of this device themselves: a run leaves them so.
    pub(super) fn leave_lights_of(&mut self, id: DeviceId) {
        self.live_lights.leave(id);
        if let Some(run) = &mut self.one_colour.run {
            run.leave_alone(id);
        }
    }

    /// The colours of single keys are a change by hand as well, once one goes to the keyboard.
    pub(crate) fn colours_by_hand(&mut self, id: DeviceId, step: &ColourStep) {
        match step {
            ColourStep::Save
            | ColourStep::Show
            | ColourStep::OldEffect
            | ColourStep::Brightness(_)
            | ColourStep::Zone(..)
            | ColourStep::Look(..)
            | ColourStep::ShowZones
            | ColourStep::ZonesBack => self.leave_lights_of(id),
            ColourStep::Pick(_) | ColourStep::Cancel => {}
        }
    }

    /// Reads what the lights show, and what can be put back. Not while something is sent.
    pub(super) fn look_at_lights(&mut self) {
        if self.one_colour.step == Step::Sending {
            return;
        }
        self.one_colour.load();
        self.one_colour.looks.clear();
        let here =
            |s: &&crate::view::input::Shown| s.way.is_none() && s.state != InputState::Unplugged;
        let ids: Vec<DeviceId> = self
            .input_devices
            .each()
            .iter()
            .filter(here)
            .map(|s| s.peripheral.id)
            .collect();
        for id in ids {
            self.input_devices.read_aside(id, false);
            self.one_colour.looks.insert(id, Look::Waits);
        }
    }

    /// Its part of a tick: the readings, the disk, and the next step of the run.
    pub(super) fn tick_one_colour(&mut self) -> bool {
        // One colour on all is a change by hand of each.
        if self.one_colour.step == Step::Sending {
            for id in self.followers().into_iter().map(|f| f.0) {
                self.live_lights.leave(id);
            }
        }
        let followed = self.tick_live_lights();
        let mut changed = self.one_colour.poll() | followed;
        // Both read devices aside, and a reading is told only once: a scene goes first. What is on its way is answered.
        if self.scenes.run.is_some() || self.closing.is_some() {
            if self.one_colour.step == Step::Sending {
                changed |= self.drive_lights(false);
            }
            return changed;
        }
        changed |= self.take_looks();
        if self.one_colour.back_wanted && self.one_colour.reading().is_none() {
            self.one_colour.back_wanted = false;
            changed = true;
            if self.elsewhere().is_empty() && self.may_be_same().is_empty() {
                self.put_lights_back();
            } else {
                self.one_colour.step = Step::AskBack;
            }
        }
        if self.one_colour.step == Step::Sending {
            changed |= self.drive_lights(true);
        }
        changed
    }

    fn take_looks(&mut self) -> bool {
        let waits = |(id, look): (&DeviceId, &Look)| (*look == Look::Waits).then_some(*id);
        let waiting: Vec<DeviceId> = self.one_colour.looks.iter().filter_map(waits).collect();
        let mut came = false;
        for id in waiting {
            if let Some(result) = self.read_of(id) {
                self.one_colour.looks.insert(id, Look::Ended(result));
                came = true;
            }
        }
        came
    }

    /// How the reading of a device ended. One that a scene took the answer of is asked for again.
    fn read_of(&mut self, id: DeviceId) -> Option<Result<(), dc_api::ApiError>> {
        let ended = self.input_devices.take_aside(id, false);
        if ended.is_none() && !self.input_devices.reads_aside(id) {
            self.input_devices.read_aside(id, false);
        }
        ended
    }

    /// Takes in the answers of the run and, when it is its turn (`goes`), does what is due.
    fn drive_lights(&mut self, goes: bool) -> bool {
        let Some(mut run) = self.one_colour.run.take() else {
            return false;
        };
        let goes = goes || run.is_cut();
        let now = self.clock.now();
        let mut changed = false;
        if let Some(result) = self.one_colour.written() {
            run.was_kept(result);
            changed = true;
        }
        match run.asked() {
            Some(Do::Read(id)) if goes => {
                if let Some(result) = self.read_of(id) {
                    run.was_read(id, &result, self.input_devices.list());
                    changed = true;
                }
            }
            Some(Do::Set(id, setting)) => {
                if let Some(answer) = stands(&self.input_devices.ask(id), &setting) {
                    run.answered(id, &answer, self.input_devices.list(), now);
                    changed = true;
                }
            }
            Some(Do::Tell(id, _)) => {
                if let Some(end) = self.input_devices.take_told(id) {
                    run.was_told(id, &end, self.input_devices.list());
                    changed = true;
                }
            }
            Some(Do::Read(_) | Do::Keep(_)) | None => {}
        }
        let busy = run.turn().is_some_and(|id| self.input_devices.busy(id));
        while goes
            && !busy
            && let Some(next) = run.due(self.input_devices.list(), now)
        {
            changed = true;
            match next {
                Do::Read(id) => self.input_devices.read_aside(id, false),
                Do::Set(id, setting) => self.input_devices.request(id, setting),
                Do::Tell(id, lights) => self.input_devices.tell_lights(id, lights),
                Do::Keep(edits) => self.one_colour.edit(edits),
            }
            // Without a disk that is done already.
            let Some(result) = self.one_colour.written() else {
                break;
            };
            run.was_kept(result);
        }
        let done = run.done();
        self.one_colour.run = Some(run);
        if done {
            self.one_colour.ended(now);
            changed = true;
        }
        changed
    }

    /// When the run has to be looked at again though nothing comes: while a device rests, or the disk answered at once.
    pub(super) fn one_colour_due(&self) -> Option<Duration> {
        let waits = self.one_colour.step == Step::Sending || self.one_colour.back_wanted;
        // The lights that follow are looked at from the same tick.
        waits.then_some(RESTS).or_else(|| self.live_lights_due())
    }

    /// What is kept, once it was read.
    fn kept_lights(&self) -> Option<Kept> {
        self.one_colour.kept()?.as_ref().ok().cloned()
    }

    /// The devices whose lights something else changed since they were kept, and what is said of that.
    #[must_use]
    pub fn elsewhere(&self) -> Vec<(DeviceId, String)> {
        let Some(kept) = self.kept_lights() else {
            return Vec::new();
        };
        let list = self.input_devices.list().iter();
        list.filter_map(|d| Some((d.peripheral.id, changed_elsewhere(d, &kept)?)))
            .collect()
    }

    /// What is kept under another port or connection and may be of a device that is here.
    #[must_use]
    pub fn may_be_same(&self) -> Vec<MayBeSame> {
        let kept = self.kept_lights();
        kept.map_or_else(Vec::new, |k| may_be_same(self.input_devices.list(), &k))
    }

    fn put_lights_back(&mut self) {
        let Some(kept) = self.kept_lights() else {
            return;
        };
        let said = self.may_be_same().into_iter();
        let said = said.filter(|s| self.one_colour.is_same(s.was, s.is));
        let said: Vec<_> = said.map(|s| s.edit).collect();
        let kept = kept.with(&said);
        let seen = self.input_devices.list().iter();
        let seen = seen.map(|d| (d.peripheral.id, changes_elsewhere(d, &kept)));
        let seen = seen.collect();
        let named = |(id, model): (DeviceId, &str)| {
            let shown = self.input_devices.get(id);
            let name = shown.map_or_else(|| model.to_owned(), |s| crate::view::input::name(s));
            (id, name)
        };
        let devices: Vec<_> = kept.devices().into_iter().map(named).collect();
        let run = Run::back(kept, &devices, &seen).after(said);
        self.start_lights(run);
        self.one_colour.wish = None;
    }

    fn start_lights(&mut self, run: Run) {
        self.one_colour.run = Some(run);
        self.one_colour.step = Step::Sending;
        // From here on the run reads each device itself.
        self.one_colour.looks.clear();
    }

    /// Does what the page asked for; the page to go to.
    pub(crate) fn apply_one_colour(&mut self, intent: OneIntent) -> Option<Route> {
        let page = &mut self.one_colour;
        // While it is sent, only the end of it can be asked for.
        if page.step == Step::Sending && intent != OneIntent::Stop {
            return None;
        }
        match intent {
            OneIntent::Choose(wish) => {
                page.start_over();
                page.wish = Some(wish);
                page.step = Step::Before;
            }
            OneIntent::Turn(id, on, loses) => {
                page.agreed.remove(&id);
                if on {
                    page.off.remove(&id);
                    if !loses.is_empty() {
                        page.agreed.insert(id, loses);
                    }
                } else {
                    page.off.insert(id);
                }
            }
            OneIntent::Look => {
                page.start_over();
                page.step = Step::Before;
                self.look_at_lights();
            }
            OneIntent::Send(devices) => {
                let (Some(wish), Some(kept)) = (self.one_colour.wish, self.kept_lights()) else {
                    return None;
                };
                let run = Run::new(wish, &devices, &self.one_colour.agreed, kept);
                self.start_lights(run);
            }
            OneIntent::Stop => {
                if let Some(run) = &mut page.run {
                    run.stop();
                }
            }
            OneIntent::Again => {
                if let Some(run) = &mut page.run {
                    run.again(self.input_devices.list());
                    page.step = Step::Sending;
                }
            }
            OneIntent::PutBack => {
                page.start_over();
                page.step = Step::Before;
                page.back_wanted = true;
                self.look_at_lights();
            }
            OneIntent::Same(was, is, yes) => {
                // What is kept of one goes to one, and one gets it of one.
                page.same.retain(|(w, i)| *w != was && *i != is);
                if yes {
                    page.same.insert((was, is));
                }
            }
            OneIntent::PutBackNow => self.put_lights_back(),
            OneIntent::Cancel => {
                page.start_over();
                page.step = Step::Before;
            }
            OneIntent::Forget => {
                page.start_over();
                page.step = Step::AskForget;
            }
            OneIntent::ForgetNow => {
                page.step = Step::Before;
                page.forget();
            }
            OneIntent::KeepScene => return self.keep_lights_as_scene(),
        }
        None
    }

    fn keep_lights_as_scene(&mut self) -> Option<Route> {
        let run = self.one_colour.run.as_ref()?;
        let well = |l: &&dc_api::one_colour::Line| l.is_well();
        let of = |l: &dc_api::one_colour::Line| {
            let items = l.targets.iter().cloned().map(Item::Input);
            items.map(|i| (l.id, i)).collect::<Vec<_>>()
        };
        let mut chosen: Vec<_> = run.lines().iter().filter(well).flat_map(of).collect();
        if let Goal::Set(wish) = run.goal() {
            // Those that had it already were not in the run.
            let others = self.input_devices.list().iter();
            for device in others.filter(|d| run.lines().iter().all(|l| l.id != d.peripheral.id)) {
                let id = device.peripheral.id;
                if let Plan::Nothing { shows, targets, .. } = plan(device, wish, run.kept())
                    && shows != Shows::Same
                {
                    chosen.extend(targets.into_iter().map(|t| (id, Item::Input(t))));
                }
            }
        }
        Some(self.new_scene_of(&chosen))
    }

    /// What the page calls the wish: "Blue", "Off".
    #[must_use]
    pub fn wish_name(wish: Wish) -> String {
        match wish {
            Wish::Colour(colour) => crate::view::input::colour_name(colour),
            Wish::Off => "Off".to_owned(),
        }
    }
}

/// What the page's buttons do, for a test without a window.
#[cfg(feature = "test-seams")]
impl AppCore {
    /// As if the page asked for this.
    pub fn one_colour_does(&mut self, intent: OneIntent) {
        self.apply_one_colour(intent);
    }

    /// Takes in what the disk did, and nothing else.
    pub fn one_colour_polls(&mut self) {
        self.one_colour.poll();
    }

    /// As if a program put this scene on.
    pub fn scene_by_program(&mut self, name: &str) -> bool {
        use dc_api::scenes::{By, Group};
        self.put_on(Group::Scenes, name, By::Program, false)
    }

    /// As if the person put this scene on.
    pub fn scene_by_hand(&mut self, name: &str) -> bool {
        use dc_api::scenes::{By, Group};
        self.put_on(Group::Scenes, name, By::Hand, false)
    }
}
