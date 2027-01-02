//! Switching scenes by the program in front: when the system is asked, and what its answers do. Which scene a program
//! asks for is `dc_api::scenes::Switcher`; which program is in front `dc_api::desktop::front`.
//!
//! The system is only asked while the person has turned it on, or while they add a program to a scene. A name is
//! compared and dropped: it is never logged, and only one the person adds is kept.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use dc_api::desktop::front::{Front, FrontState, NotPossible, not_possible_here};
use dc_api::scenes::{By, Group, Item, MAX_PROGRAMS, Memory, Run, Switcher, valid_program};
use dc_api::{ApiError, WriteOutcome};
use dc_core::{DeviceId, Timestamp};

use super::AppCore;
use crate::screens::scenes::programs::ProgramIntent;

/// How many milliseconds pass between two changes of a device's noise control by a program.
const REST_MS: i64 = 30_000;

/// The part of the state that follows the program in front.
#[derive(Default)]
pub(crate) struct Programs {
    /// How the system is asked; none in a replay.
    start: Option<Box<dyn Fn() -> Front>>,
    front: Option<Front>,
    switcher: Switcher,
    /// When a program last changed the noise control of a device.
    changed: BTreeMap<DeviceId, Timestamp>,
    /// The devices that did not take a change a program made, until the person puts a scene on.
    alone: BTreeSet<DeviceId>,
}

impl AppCore {
    /// Lets the app ask the system which program is in front, once the person wants that.
    pub fn watch_programs_with(&mut self, start: Box<dyn Fn() -> Front>) {
        self.programs.start = Some(start);
    }

    /// How the watch stands, for the pages: `None` while it is off.
    #[must_use]
    pub fn front_state(&self) -> Option<FrontState> {
        if let Some(why) = not_possible_here().filter(|_| self.programs.start.is_some()) {
            return Some(FrontState::NotPossible(why));
        }
        self.programs.front.as_ref().map(Front::state)
    }

    /// Whether this desktop is known never to say which program is in front.
    #[must_use]
    pub fn no_programs(&self) -> Option<NotPossible> {
        match self.front_state()? {
            FrontState::NotPossible(why) => Some(why),
            FrontState::Starting | FrontState::Watching | FrontState::Failed => None,
        }
    }

    /// The part of a tick for programs. Whether there is anything new to draw.
    pub(super) fn tick_programs(&mut self) -> bool {
        let on = self.scenes.library().follows_programs();
        if !on && self.scenes.adding.is_none() && !self.buttons.wants_programs() {
            self.buttons.forget_program();
            // Dropped: the system is not asked any more, and nothing it said is left.
            self.programs.front = None;
            self.programs.switcher = Switcher::default();
            self.drop_what_nobody_waits_for();
            return false;
        }
        if self.programs.front.is_none() && not_possible_here().is_none() {
            self.programs.front = self.programs.start.as_ref().map(|start| start());
        }
        let mut changed = false;
        let now = self.clock.now();
        while let Some(program) = self.programs.front.as_ref().and_then(Front::take) {
            // Looking at this app is no switch, and it is on its way to the program that is to be added.
            if ours(&program) || !valid_program(&program) {
                continue;
            }
            changed |= self.add_program(&program);
            let mice = self.button_mice();
            self.buttons.seen(&program, &mice);
            changed |= self.buttons.wants_programs();
            if on {
                let library = self.scenes.library();
                self.programs.switcher.seen(&program, library, now);
            }
        }
        self.drop_what_nobody_waits_for();
        // One that the person put on comes first, to its end.
        // While a game is on, what its devices do is the game's.
        if on
            && !self.games.is_on()
            && !self.dark.is_on()
            && self.scenes.running().is_none_or(|r| r.by() == By::Program)
        {
            let due = self.programs.switcher.due(now);
            changed |=
                due.is_some_and(|name| self.put_on(Group::Scenes, &name, By::Program, false));
        }
        changed
    }

    /// Does what the pages asked for.
    pub(super) fn apply_program(&mut self, intent: ProgramIntent) {
        match intent {
            ProgramIntent::Switch(on) => {
                let Some((group, name)) = self.scenes.open.clone() else {
                    return;
                };
                self.scenes.change(|l| {
                    if let Some(scene) = l.get_mut(group, &name) {
                        scene.by_program = on;
                    }
                });
            }
            ProgramIntent::Otherwise(name) => {
                self.scenes.change(|l| l.otherwise = name);
            }
            ProgramIntent::Add(on) => {
                let open = self.scenes.opened().map(|(_, s)| s.name.clone());
                self.scenes.adding = open.filter(|_| on);
            }
            ProgramIntent::Remove(program) => {
                let Some((group, name)) = self.scenes.open.clone() else {
                    return;
                };
                self.scenes.change(|l| {
                    if let Some(scene) = l.get_mut(group, &name) {
                        scene.programs.retain(|p| *p != program);
                    }
                });
            }
        }
    }

    /// The person put a scene on, which stays until the next switch.
    pub(super) fn put_on_by_hand(&mut self) {
        self.programs.switcher.by_hand();
        self.programs.alone.clear();
    }

    /// A scene that only waits for its turn on some headphones, and whose program is not in front any more, is not put
    /// on later: nothing queues up.
    fn drop_what_nobody_waits_for(&mut self) {
        let wish = self.programs.switcher.wish();
        let late = |r: &Run| r.only_waits() && wish != Some(r.name());
        if self.scenes.run.as_ref().is_some_and(late) {
            self.scenes.run = None;
            self.programs.switcher.gave_up();
        }
    }

    /// The devices that programs leave alone.
    pub(super) fn left_alone(&self) -> BTreeSet<DeviceId> {
        self.programs.alone.clone()
    }

    /// A device answered a change that a program made.
    pub(super) fn answered_program(
        &mut self,
        id: DeviceId,
        answer: &Result<WriteOutcome, ApiError>,
    ) {
        match answer {
            // It took the change; only whether it stays is not known.
            Ok(WriteOutcome::Confirmed | WriteOutcome::NotStored) => {}
            Ok(WriteOutcome::NotConfirmed) | Err(_) => {
                self.programs.alone.insert(id);
            }
        }
    }

    /// The devices whose noise control a program changed a short while ago.
    pub(super) fn resting(&mut self) -> BTreeSet<DeviceId> {
        let now = self.clock.now().as_millis();
        self.programs
            .changed
            .retain(|_, at| (0..REST_MS).contains(&now.saturating_sub(at.as_millis())));
        self.programs.changed.keys().copied().collect()
    }

    /// A program is changing `item` of the device.
    pub(super) fn sent_by_program(&mut self, id: DeviceId, item: &Item) {
        if item.memory(None) == Memory::Often {
            self.programs.changed.insert(id, self.clock.now());
        }
    }

    /// When a scene has to be put on, or the next change of one that waits, from now.
    pub(super) fn programs_due_in(&self) -> Option<Duration> {
        let waits =
            self.scenes.running().is_some_and(|r| r.by() == By::Program) || self.games.only_waits();
        let rested = self.programs.changed.values().filter(|_| waits);
        let rested = rested.map(|at| at.as_millis().saturating_add(REST_MS));
        let scene = self.programs.switcher.due_at().map(Timestamp::as_millis);
        let due = rested.chain(scene).min()?;
        let left = due.saturating_sub(self.clock.now().as_millis());
        Some(Duration::from_millis(u64::try_from(left).unwrap_or(0)))
    }

    /// Adds the program to the scene that waits for one. It leaves the list of another scene: a program can stand
    /// for one only.
    fn add_program(&mut self, program: &str) -> bool {
        let Some(name) = self.scenes.adding.take() else {
            return false;
        };
        let same = |p: &String| p.to_lowercase() == program.to_lowercase();
        self.scenes.change(|library| {
            for scene in &mut library.scenes {
                if scene.name != name {
                    scene.programs.retain(|p| !same(p));
                } else if !scene.programs.iter().any(same) && scene.programs.len() < MAX_PROGRAMS {
                    scene.programs.push(program.to_owned());
                }
            }
        });
        true
    }
}

/// Whether `program` is this app, by the names the systems give it: its id on Linux, its file on Windows, its bundle
/// on macOS.
fn ours(program: &str) -> bool {
    let name = program.to_lowercase().replace(' ', "-");
    name.strip_suffix(".exe").unwrap_or(&name) == "device-center"
}

#[cfg(test)]
mod tests {
    use super::ours;

    #[test]
    fn the_app_knows_itself() {
        for name in ["device-center", "device-center.exe", "Device Center"] {
            assert!(ours(name), "{name}");
        }
        assert!(!ours("device-center-helper"));
    }
}
