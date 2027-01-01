//! The buttons of a Logitech mouse that report to the app while it runs (`dc_protocol::input::logitech::divert`).
//!
//! A thread of its own takes them, listens and gives them back. What is taken is on the disk before it is asked of the
//! mouse, and is given back when the app ends, when the buttons are no longer wanted, and at the next start after a crash.
//! A small copy of the app that holds a pipe to it gives them back at once when the app dies
//! ([`InputDevices::guard_buttons_with`]). The mouse forgets the diversion by itself when it is switched off.
//!
//! Only mice are taken, never keyboards. Nothing is read of what is moved or typed, but while a button is held whose
//! moves are wanted, how far the mouse moved.

mod bus;
mod note;
mod session;

use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::Read as _;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, TrySendError, sync_channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use dc_core::DeviceId;
use dc_core::buttons::ButtonMove;
use dc_transport::input::{InputBus, Interface};

pub(super) use bus::{Gate, Gated};
use session::Session;

use super::InputDevices;

/// How many presses wait for the app.
const PRESSES: usize = 32;
/// How long the thread rests while there is nothing to listen to.
const IDLE: Duration = Duration::from_millis(500);

/// A button that was used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ButtonPressed {
    /// The mouse.
    pub device: DeviceId,
    /// The number of its button.
    pub button: u16,
    /// How it was used.
    pub way: ButtonMove,
}

/// A button that a mouse says can be given to the app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ButtonInfo {
    /// Its number.
    pub button: u16,
    /// What it is called; "Button" with the number where it has no name here.
    pub name: String,
    /// Whether it can be held and moved.
    pub movement: bool,
}

/// What the mouse confirmed, and what it did not.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ButtonsState {
    /// The buttons that can be given to the app; empty until the mouse said them.
    pub buttons: Vec<ButtonInfo>,
    /// The ones the mouse confirms as reporting to the app now.
    pub taken: BTreeSet<u16>,
    /// Why something is not as wanted.
    pub problem: Option<String>,
}

/// Which buttons are wanted of which mouse, each with its movement or without.
pub type Wanted = BTreeMap<DeviceId, BTreeMap<u16, bool>>;

/// Where a mouse is, as the worker knows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Place {
    pub(super) interface: Interface,
    pub(super) slot: u8,
}

/// What the two threads and the app share.
#[derive(Default)]
pub(super) struct Board {
    /// The mice that are on now.
    pub(super) places: Mutex<BTreeMap<DeviceId, Place>>,
    wanted: Mutex<Wanted>,
    /// The mice whose buttons are asked for a page.
    listing: Mutex<BTreeSet<DeviceId>>,
    states: Mutex<BTreeMap<DeviceId, ButtonsState>>,
    /// Where what has to be given back is noted, also after a crash. Only for the program that owns the buttons.
    note_in: Mutex<Option<PathBuf>>,
    /// Held while this program owns the buttons: one at a time takes them and gives them back.
    owner: Mutex<Option<File>>,
    /// The program that gives the buttons back if this one dies, with its arguments.
    guard: Mutex<Option<(PathBuf, Vec<String>)>>,
}

fn locked<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Board {
    /// Takes the buttons as this program's, if no other one has them. Whether it has them now.
    fn own(&self) -> bool {
        let Some(dir) = locked(&self.note_in).clone() else {
            return true;
        };
        let mut owner = locked(&self.owner);
        if owner.is_none() {
            *owner = lock_in(&dir);
        }
        owner.is_some()
    }
}

/// Its file in the data folder that is locked by the program that owns the buttons.
const LOCK: &str = "buttons.lock";

/// The lock on the buttons, when no other program holds it. The system lets go of it when the program ends.
fn lock_in(dir: &std::path::Path) -> Option<File> {
    std::fs::create_dir_all(dir).ok()?;
    let file = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join(LOCK))
        .ok()?;
    file.try_lock().ok()?;
    Some(file)
}

/// Whether a Device Center runs that owns the buttons of mice: then only it may change what they do.
#[must_use]
pub fn app_runs(data_dir: &std::path::Path) -> bool {
    lock_in(data_dir).is_none()
}

/// The listening thread.
pub(super) struct Watch {
    stop: Arc<AtomicBool>,
    wake: SyncSender<()>,
    presses: Receiver<ButtonPressed>,
    thread: Option<JoinHandle<()>>,
}

impl Drop for Watch {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        // Full means it is awake already.
        let _ = self.wake.try_send(());
        if let Some(thread) = self.thread.take() {
            // It gives every button back before it ends.
            let _ = thread.join();
        }
    }
}

struct Listener {
    bus: Box<dyn InputBus>,
    gate: Arc<Gate>,
    board: Arc<Board>,
    stop: Arc<AtomicBool>,
    presses: SyncSender<ButtonPressed>,
    repaint: crate::Repaint,
    sessions: BTreeMap<DeviceId, Session>,
    note: Wanted,
    /// Whether the note was read, which is once this program owns the buttons.
    owns: bool,
    /// The copy that gives back after a crash, and when it was last started.
    child: Option<Child>,
    started: Option<Instant>,
}

impl Listener {
    fn run(mut self, wake: &Receiver<()>) {
        loop {
            if self.stop.load(Ordering::Relaxed) {
                return self.finish();
            }
            self.own();
            self.watch_guard();
            self.match_sessions();
            let busy = self.step();
            let rest = if busy { Duration::ZERO } else { IDLE };
            match wake.recv_timeout(rest) {
                Ok(()) | Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return self.finish(),
            }
        }
    }

    /// Reads what an earlier run left, once this program owns the buttons.
    fn own(&mut self) {
        if self.owns || !self.board.own() {
            return;
        }
        self.owns = true;
        let dir = locked(&self.board.note_in).clone();
        self.note = dir.as_deref().map_or_else(BTreeMap::new, note::read);
    }

    /// Starts the guard while anything is noted, also what an earlier run left, and again when it died.
    fn watch_guard(&mut self) {
        if let Some(child) = &mut self.child
            && !matches!(child.try_wait(), Ok(None))
        {
            self.child = None;
        }
        let soon = self
            .started
            .is_some_and(|at| at.elapsed() < Duration::from_secs(1));
        if !self.note.is_empty() && self.child.is_none() && !soon {
            self.start_guard();
        }
    }

    /// A session for every mouse that is here and of which something is wanted or to be given back.
    fn match_sessions(&mut self) {
        let places = locked(&self.board.places).clone();
        let wanted = locked(&self.board.wanted).clone();
        let listing = locked(&self.board.listing).clone();
        // One that is gone, or at another place now, has lost what was diverted.
        self.sessions
            .retain(|id, s| places.get(id).is_some_and(|p| *p == s.place));
        for (id, place) in places {
            let needed = wanted.get(&id).is_some_and(|w| !w.is_empty())
                || self.note.contains_key(&id)
                || listing.contains(&id);
            if needed {
                self.sessions
                    .entry(id)
                    .or_insert_with(|| Session::new(place));
            }
        }
    }

    /// Does one thing for each mouse. Whether anything is being listened to.
    fn step(&mut self) -> bool {
        // Nothing is taken while another program has the buttons, such as the guard of a run that ended.
        let wanted = if self.owns {
            locked(&self.board.wanted).clone()
        } else {
            Wanted::new()
        };
        let listing = locked(&self.board.listing).clone();
        let mut listening = false;
        let mut done = Vec::new();
        let ids: Vec<DeviceId> = self.sessions.keys().copied().collect();
        for id in ids {
            let Some(mut session) = self.sessions.remove(&id) else {
                continue;
            };
            let desired = wanted.get(&id).cloned().unwrap_or_default();
            let had = self.note.get(&id).cloned().unwrap_or_default();
            let mut all = had.clone();
            all.extend(desired.clone());
            if !all.is_empty() && all != had {
                // What is to be given back is on the disk before it is asked of the mouse.
                self.remember(id, all);
            }
            let heard = session.step(&*self.bus, &self.gate, &desired, self.note.get(&id));
            for (button, way) in heard {
                let press = ButtonPressed {
                    device: id,
                    button,
                    way,
                };
                // A full queue drops the press: the app has not looked for a long while.
                if !matches!(self.presses.try_send(press), Err(TrySendError::Full(_))) {
                    (self.repaint)();
                }
            }
            if let Some(given) = session.take_given_back() {
                let mut left = self.note.get(&id).cloned().unwrap_or_default();
                left.retain(|cid, _| !given.contains(cid) || desired.contains_key(cid));
                self.remember(id, left);
            }
            self.publish(id, session.state());
            listening |= session.listens();
            let finished = desired.is_empty() && !self.note.contains_key(&id) && session.is_done();
            if finished && !listing.contains(&id) {
                done.push(id);
            } else {
                self.sessions.insert(id, session);
            }
        }
        for id in done {
            self.publish_gone(id);
        }
        listening
    }

    fn publish(&self, id: DeviceId, state: ButtonsState) {
        let mut states = locked(&self.board.states);
        let news = states.get(&id) != Some(&state);
        states.insert(id, state);
        drop(states);
        if news {
            (self.repaint)();
        }
    }

    fn publish_gone(&self, id: DeviceId) {
        if locked(&self.board.states).remove(&id).is_some() {
            (self.repaint)();
        }
    }

    /// Writes down what has to be given back, and starts the copy that does it after a crash.
    fn remember(&mut self, id: DeviceId, buttons: BTreeMap<u16, bool>) {
        if buttons.is_empty() {
            self.note.remove(&id);
        } else {
            self.note.insert(id, buttons);
        }
        let dir = locked(&self.board.note_in).clone();
        if let Some(dir) = dir {
            note::write(&dir, &self.note);
        }
        self.watch_guard();
    }

    fn start_guard(&mut self) {
        let Some((program, args)) = locked(&self.board.guard).clone() else {
            return;
        };
        let mut command = Command::new(program);
        command
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        // A group of its own, so that Ctrl-C does not end both. It asks for a session of its own as well.
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0000_0200);
        #[cfg(target_os = "macos")]
        std::os::unix::process::CommandExt::process_group(&mut command, 0);
        self.started = Some(Instant::now());
        match command.spawn() {
            // Its stdin ends when this program does, however that ends: it is kept, and never written.
            Ok(child) => self.child = Some(child),
            Err(e) => tracing::warn!(error = %e.kind(), "the button guard could not be started"),
        }
    }

    /// Gives every button back.
    fn finish(mut self) {
        let ids: Vec<DeviceId> = self.sessions.keys().copied().collect();
        for id in ids {
            let Some(mut session) = self.sessions.remove(&id) else {
                continue;
            };
            let had = self.note.get(&id).cloned().unwrap_or_default();
            if let Some(given) = session.give_all_back(&*self.bus, &self.gate, &had) {
                let mut left = had;
                left.retain(|cid, _| !given.contains(cid));
                self.remember(id, left);
            }
        }
        locked(&self.board.states).clear();
    }
}

impl InputDevices {
    /// What is wanted of the buttons of mice while the app runs. A mouse that is not named gives its buttons back.
    pub fn watch_buttons(&self, wanted: Wanted) {
        let mut now = locked(&self.shared.buttons.wanted);
        if *now == wanted {
            return;
        }
        *now = wanted;
        drop(now);
        self.start_watch();
    }

    /// Has the mouse `id` name its buttons, for a page. It changes nothing on it.
    pub fn list_buttons(&self, id: DeviceId) {
        let mut listing = locked(&self.shared.buttons.listing);
        if listing.insert(id) {
            drop(listing);
            self.start_watch();
        }
    }

    /// What every mouse said of its buttons.
    #[must_use]
    pub fn button_states(&self) -> BTreeMap<DeviceId, ButtonsState> {
        locked(&self.shared.buttons.states).clone()
    }

    /// The buttons that were used since this was last asked, in their order.
    #[must_use]
    pub fn take_button_presses(&self) -> Vec<ButtonPressed> {
        let watch = locked(&self.watch);
        watch.iter().flat_map(|w| w.presses.try_iter()).collect()
    }

    /// Starts this program again with `args` while buttons are taken, and that copy gives them back when this one
    /// dies ([`give_back_after`]).
    pub fn guard_buttons_with(&self, args: Vec<String>) {
        *locked(&self.shared.buttons.guard) = std::env::current_exe().ok().map(|p| (p, args));
    }

    /// Makes this program the one that takes buttons and gives them back, as the app is and `dcx` is not: what is
    /// taken is noted in `data_dir`, and what an earlier run left there is given back.
    pub fn own_buttons(&self, data_dir: &std::path::Path) {
        *locked(&self.shared.buttons.note_in) = Some(data_dir.to_owned());
        let own = self.shared.buttons.own();
        if !own || !note::read(data_dir).is_empty() {
            self.start_watch();
        }
    }

    /// Starts or wakes the thread.
    pub(super) fn start_watch(&self) {
        let mut watch = locked(&self.watch);
        if let Some(watch) = watch.as_ref() {
            let _ = watch.wake.try_send(());
            return;
        }
        let Some(bus) = locked(&self.listener_bus).take() else {
            return;
        };
        let stop = Arc::new(AtomicBool::new(false));
        let (wake, woken) = sync_channel(1);
        let (presses, heard) = sync_channel(PRESSES);
        let listener = Listener {
            bus,
            gate: Arc::clone(&self.gate),
            board: Arc::clone(&self.shared.buttons),
            stop: Arc::clone(&stop),
            presses,
            repaint: Arc::clone(&self.shared.repaint),
            sessions: BTreeMap::new(),
            note: BTreeMap::new(),
            owns: false,
            child: None,
            started: None,
        };
        let thread = std::thread::Builder::new()
            .name("mouse-buttons".to_owned())
            .spawn(move || listener.run(&woken));
        match thread {
            Ok(thread) => {
                *watch = Some(Watch {
                    stop,
                    wake,
                    presses: heard,
                    thread: Some(thread),
                });
            }
            Err(e) => tracing::warn!(error = %e.kind(), "the buttons cannot be listened to"),
        }
    }
}

/// Waits until `pipe` ends, which is when the program that wrote to it is gone, and gives back every button that it had
/// taken and did not give back: what is noted in `data_dir`. `key` is the id key of the app.
///
/// # Errors
/// [`crate::ApiError::NotSupported`] where mice are not talked to.
pub fn give_back_after(
    pipe: impl std::io::Read,
    key: [u8; 32],
    data_dir: &std::path::Path,
) -> Result<(), crate::ApiError> {
    let mut rest = Vec::new();
    // Whatever comes is not read for anything; only its end says something.
    let _ = pipe.take(1024).read_to_end(&mut rest);
    if note::read(data_dir).is_empty() {
        return Ok(());
    }
    // A Device Center that started meanwhile owns them now, and gives back itself.
    let until = Instant::now().checked_add(Duration::from_secs(5));
    let _owner = loop {
        if let Some(lock) = lock_in(data_dir) {
            break lock;
        }
        if until.is_none_or(|u| Instant::now() >= u) {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    let bus = super::system()?;
    give_back_noted(&*bus, key, data_dir);
    Ok(())
}

/// Gives back what is noted in `data_dir`, for the mice that are here.
fn give_back_noted(bus: &dyn InputBus, key: [u8; 32], data_dir: &std::path::Path) {
    let mut noted = note::read(data_dir);
    if noted.is_empty() {
        return;
    }
    let gate = Arc::new(Gate::default());
    let interfaces = bus.interfaces().unwrap_or_default();
    let ids: Vec<DeviceId> = noted.keys().copied().collect();
    let until = Instant::now().checked_add(Duration::from_secs(20));
    for id in ids {
        if until.is_some_and(|u| Instant::now() > u) {
            break;
        }
        let place = interfaces.iter().find_map(|interface| {
            let slot =
                (0..=6).find(|slot| super::known::device_of(&key, interface, *slot) == id)?;
            Some(Place {
                interface: interface.clone(),
                slot,
            })
        });
        let Some(place) = place else { continue };
        let had = noted.get(&id).cloned().unwrap_or_default();
        if let Some(given) = Session::new(place).give_all_back(bus, &gate, &had)
            && let Some(left) = noted.get_mut(&id)
        {
            left.retain(|cid, _| !given.contains(cid));
        }
    }
    noted.retain(|_, b| !b.is_empty());
    note::write(data_dir, &noted);
}

#[cfg(test)]
mod tests;
