//! One colour on all mice and keyboards in the app's state: it is sent through the same requests as the pages of the
//! devices make. The rules and the order are `dc_api::one_colour`.

use std::time::Duration;

use dc_api::input_devices::InputState;
use dc_api::one_colour::{Do, Kept, Run, Wish, changed_elsewhere, has_light};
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
        let over = self.one_colour.run().is_some_and(|r| {
            let (here, away) = r.failed(self.input_devices.list());
            here.is_empty() && away.is_empty()
        });
        if over && matches!(self.one_colour.step, Step::Ended(_)) {
            self.one_colour.step = Step::Before;
        }
        self.look_at_lights();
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
        let mut changed = self.one_colour.poll();
        // Both read devices aside, and a reading is told only once: a scene goes first.
        if self.scenes.run.is_some() || self.closing.is_some() {
            return changed;
        }
        changed |= self.take_looks();
        if self.one_colour.back_wanted && self.one_colour.reading().is_none() {
            self.one_colour.back_wanted = false;
            changed = true;
            if self.elsewhere().is_empty() {
                self.put_lights_back();
            } else {
                self.one_colour.step = Step::AskBack;
            }
        }
        if self.one_colour.step == Step::Sending {
            changed |= self.drive_lights();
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

    /// Takes in the answers of the run and does what is due.
    fn drive_lights(&mut self) -> bool {
        let Some(mut run) = self.one_colour.run.take() else {
            return false;
        };
        let now = self.clock.now();
        let mut changed = false;
        if let Some(result) = self.one_colour.written() {
            run.was_kept(&result);
            changed = true;
        }
        match run.asked() {
            Some(Do::Read(id)) => {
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
            Some(Do::Keep(_)) | None => {}
        }
        let busy = run.turn().is_some_and(|id| self.input_devices.busy(id));
        if !busy && let Some(next) = run.due(self.input_devices.list(), now) {
            changed = true;
            match next {
                Do::Read(id) => self.input_devices.read_aside(id, false),
                Do::Set(id, setting) => self.input_devices.request(id, setting),
                Do::Keep(kept) => self.one_colour.save(kept),
            }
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
        waits.then_some(RESTS)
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

    fn put_lights_back(&mut self) {
        let Some(kept) = self.kept_lights() else {
            return;
        };
        let run = Run::back(kept, &|id| {
            let shown = self.input_devices.get(id);
            shown.map(|s| crate::view::input::name(s))
        });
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
        match intent {
            OneIntent::Choose(wish) => {
                page.wish = Some(wish);
                page.step = Step::Before;
            }
            OneIntent::Turn(id, on) => {
                if on {
                    page.off.remove(&id);
                    page.anyway.insert(id);
                } else {
                    page.anyway.remove(&id);
                    page.off.insert(id);
                }
            }
            OneIntent::Look => {
                page.step = Step::Before;
                self.look_at_lights();
            }
            OneIntent::Send(devices) => {
                let (Some(wish), Some(kept)) = (self.one_colour.wish, self.kept_lights()) else {
                    return None;
                };
                let run = Run::new(wish, &devices, &self.one_colour.anyway, kept);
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
                page.step = Step::Before;
                page.back_wanted = true;
                self.look_at_lights();
            }
            OneIntent::PutBackNow => self.put_lights_back(),
            OneIntent::Cancel => page.step = Step::Before,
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
        let chosen: Vec<_> = run.lines().iter().filter(well).flat_map(of).collect();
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
