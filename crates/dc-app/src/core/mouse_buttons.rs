//! The buttons of Logitech mice that do actions while the app runs (`dc_api::button_actions`): what is kept, which
//! buttons the app asks the mice for, and doing the action when one is used.
//!
//! What is chosen for a program is only here: switching program writes nothing to a mouse, the app only asks for other
//! buttons. The system is asked which program is in front only while some mouse has buttons for a program, or while one
//! is being added (`core::programs`).

use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};

use dc_api::button_actions::{ButtonActions, Set, Slot};
use dc_api::input_devices::{InputState, buttons::Wanted};
use dc_api::peripherals::Kind;
use dc_core::DeviceId;
use dc_core::buttons::ButtonMove;

use super::AppCore;
use crate::route::{InputSub, Route};
use crate::screens::mouse_buttons::ButtonsIntent;

/// Logitech's number: the only mice whose buttons can report to the app.
const LOGITECH: u16 = 0x046D;

/// A mouse whose buttons can be given to actions.
#[derive(Debug, Clone)]
pub struct Mouse {
    /// Its id.
    pub id: DeviceId,
    /// Its name.
    pub name: String,
}

/// The part of the state for them.
#[derive(Default)]
pub(crate) struct MouseButtons {
    kept: ButtonActions,
    loading: Option<Receiver<std::io::Result<ButtonActions>>>,
    /// Where it is written, on a thread of its own.
    writer: Option<Sender<ButtonActions>>,
    /// The file could not be read: it is left as it is, and nothing is kept.
    pub(crate) failed: bool,
    /// The program in front, while it is followed.
    program: Option<String>,
    /// The actions of the used button that are still to be done, one after the other.
    pub(crate) queue: VecDeque<String>,
    /// The mouse for which the next program in front is wanted.
    pub(crate) adding: Option<DeviceId>,
    /// The program whose buttons the page shows; `None` is "Always".
    pub(crate) shown: Option<String>,
}

impl MouseButtons {
    /// Reads the file of `dir` on a thread, and writes it there from now on.
    pub(crate) fn start(dir: PathBuf, repaint: dc_api::Repaint) -> Self {
        let (loaded, loading) = channel();
        let (writer, rest) = channel::<ButtonActions>();
        let from = dir.clone();
        let read = std::thread::Builder::new()
            .name("dc-mouse-buttons".to_owned())
            .spawn(move || {
                let _ = loaded.send(ButtonActions::load(&from));
                repaint();
                while let Ok(mut next) = rest.recv() {
                    // Only the newest is worth writing.
                    while let Ok(newer) = rest.try_recv() {
                        next = newer;
                    }
                    if let Err(e) = next.save(&dir) {
                        tracing::warn!(error = %e.kind(), "the buttons of mice could not be saved");
                    }
                }
            });
        if let Err(e) = read {
            tracing::warn!(error = %e.kind(), "the buttons of mice are not kept");
        }
        Self {
            loading: Some(loading),
            writer: Some(writer),
            ..Self::default()
        }
    }

    /// What is kept.
    pub(crate) fn kept(&self) -> &ButtonActions {
        &self.kept
    }

    fn poll(&mut self) -> bool {
        let Some(loading) = &self.loading else {
            return false;
        };
        match loading.try_recv() {
            Ok(Ok(kept)) => self.kept = kept,
            Err(std::sync::mpsc::TryRecvError::Empty) => return false,
            Ok(Err(_)) | Err(std::sync::mpsc::TryRecvError::Disconnected) => self.failed = true,
        }
        self.loading = None;
        true
    }

    /// Changes what is kept and has it written. Nothing while it cannot be read.
    fn change(&mut self, change: impl FnOnce(&mut ButtonActions)) {
        if self.failed || self.loading.is_some() {
            return;
        }
        let before = self.kept.clone();
        change(&mut self.kept);
        if self.kept != before
            && let Some(writer) = &self.writer
        {
            let _ = writer.send(self.kept.clone());
        }
    }

    /// Whether the system has to say which program is in front.
    pub(crate) fn wants_programs(&self) -> bool {
        self.adding.is_some() || self.kept.follows_programs()
    }

    /// A program is in front now.
    pub(crate) fn seen(&mut self, program: &str, mice: &[Mouse]) {
        self.program = Some(program.to_owned());
        if let Some(mouse) = self.adding.take()
            && let Some(mouse) = mice.iter().find(|m| m.id == mouse)
        {
            let (id, name) = (mouse.id, mouse.name.clone());
            self.change(|k| {
                let _ = k.add_program(id, &name, program);
            });
            self.shown = Some(program.to_owned());
        }
    }

    /// The system is not asked any more.
    pub(crate) fn forget_program(&mut self) {
        self.program = None;
    }
}

impl AppCore {
    /// The mice whose buttons can be given to actions: Logitech ones that are on now.
    #[must_use]
    pub fn button_mice(&self) -> Vec<Mouse> {
        let list = self.input_devices.list().iter().filter(|s| {
            s.ids.0 == LOGITECH && s.peripheral.kind == Kind::Mouse && s.state == InputState::On
        });
        list.map(|s| Mouse {
            id: s.peripheral.id,
            name: crate::view::input::name(s),
        })
        .collect()
    }

    /// The actions a button has for the program in front, those that are on.
    fn buttons_now(&self, mouse: DeviceId) -> Set {
        let program = self.buttons.program.as_deref();
        let library = self.actions.library();
        let mut set = self.buttons.kept.effective(mouse, program);
        for all in set.values_mut() {
            all.retain(|name| library.get(name).is_some_and(|a| a.on));
        }
        set.retain(|_, all| !all.is_empty());
        set
    }

    /// The part of a tick for them. Whether there is anything new to draw.
    pub(super) fn tick_mouse_buttons(&mut self) -> bool {
        let mut changed = self.buttons.poll();
        if self.closing.is_some() {
            // The service gives them back; so does its end.
            self.input_devices.watch_buttons(Wanted::new());
            return changed;
        }
        let mice = self.button_mice();
        let here: Vec<DeviceId> = mice.iter().map(|m| m.id).collect();
        for mouse in &mice {
            let (id, name) = (mouse.id, mouse.name.clone());
            self.buttons.change(|k| {
                k.adopt(id, &name, &here);
            });
        }
        let mut wanted = Wanted::new();
        for mouse in &mice {
            let mut of: BTreeMap<u16, bool> = BTreeMap::new();
            for (button, way) in self.buttons_now(mouse.id).keys() {
                *of.entry(*button).or_default() |= way.moves();
            }
            if !of.is_empty() {
                wanted.insert(mouse.id, of);
            }
        }
        self.input_devices.watch_buttons(wanted);
        if let Route::Input(id, InputSub::AppButtons | InputSub::AppButton(_)) = *self.route() {
            self.input_devices.list_buttons(id);
        }
        for press in self.input_devices.take_button_presses() {
            self.used_button(press.device, (press.button, press.way));
        }
        changed |= self.next_step();
        changed
    }

    /// A button was used: its actions are done. One that comes while others wait takes their place.
    fn used_button(&mut self, mouse: DeviceId, slot: Slot) {
        if let Some(all) = self.buttons_now(mouse).remove(&slot) {
            self.buttons.queue = all.into();
        }
    }

    /// Begins the next action, when none is being done.
    fn next_step(&mut self) -> bool {
        let mut changed = false;
        while self.actions.done().is_none()
            && let Some(name) = self.buttons.queue.pop_front()
        {
            let Some(does) = self.actions.library().get(&name).map(|a| a.does.clone()) else {
                continue;
            };
            changed = true;
            // A scene is put on at once; what types or opens goes on, and the next one waits.
            if !self.start(&name, &does, true) {
                self.buttons.queue.clear();
            }
        }
        changed
    }

    /// Does what the pages asked for.
    pub(crate) fn apply_mouse_buttons(&mut self, intent: ButtonsIntent) -> Option<Route> {
        match intent {
            ButtonsIntent::Choose {
                mouse,
                button,
                way,
                action,
            } => {
                let name = self.button_mice().into_iter().find(|m| m.id == mouse)?.name;
                let program = self.buttons.shown.clone();
                self.buttons.change(|k| {
                    let slot = (button, way);
                    // A click adds it after the others, or takes it away; "Nothing" takes all away.
                    let mut steps = k.chosen(mouse, program.as_deref(), slot).to_vec();
                    match action {
                        None => steps.clear(),
                        Some(a) if steps.contains(&a) => steps.retain(|s| *s != a),
                        Some(a) => steps.push(a),
                    }
                    let _ = k.set(mouse, &name, program.as_deref(), slot, &steps);
                });
            }
            ButtonsIntent::Program(program) => self.buttons.shown = program,
            ButtonsIntent::AddProgram(mouse) => {
                self.buttons.adding = mouse;
            }
            ButtonsIntent::RemoveProgram(mouse, program) => {
                self.buttons.change(|k| k.remove_program(mouse, &program));
                self.buttons.shown = None;
            }
            ButtonsIntent::Open(mouse, page) => return Some(Route::Input(mouse, page)),
        }
        None
    }

    /// An action was renamed or deleted: the buttons follow.
    pub(super) fn buttons_follow_action(&mut self, old: &str, new: Option<&str>) {
        self.buttons.change(|k| match new {
            Some(new) => k.renamed(old, new),
            None => k.forget(old),
        });
    }

    /// The chosen actions of one way of a button, on the page's program.
    #[must_use]
    pub fn button_choice(&self, mouse: DeviceId, button: u16, way: ButtonMove) -> &[String] {
        let program = self.buttons.shown.as_deref();
        self.buttons.kept.chosen(mouse, program, (button, way))
    }
}
