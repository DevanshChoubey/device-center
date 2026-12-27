//! Which of the person's games run, for settings that last as long as a game (`dc_api::scenes`).
//!
//! Only while the person has turned it on: nothing is looked at before [`Running::start`] or after it is dropped. Every
//! [`EVERY`] the names of the running programs are compared with the person's games, one after the other, and forgotten at
//! once. What is held and told is only which of the games run. No name is logged, also not in [`Debug`].
//!
//! - Linux, whatever the desktop: the person's own processes in `/proc`, by `comm`. A game of Steam runs under a process
//!   called `reaper` that says its number in its command line; nothing else of any command line is read. No environment is.
//! - Windows and macOS: the system's list of programs. A game of Steam is known by its folder in Steam's library.
//!
//! A Flatpak has a `/proc` of its own, so it is not possible there.
//!
//! [`Started`] is the one exception, for "It is not in the list": while its page is open, it holds the names of the programs
//! that were started since, for the person to choose from.
// derived-doc: proc_pid_comm(5) and proc_pid_cmdline(5), <https://man7.org/linux/man-pages/man5/proc_pid_comm.5.html>.
// derived-upstream: ValveSoftware/gamescope 7b1e43e0, `src/Utils/Process.cpp` L735-L765 (Valve's own); lutris/lutris 45899dc9,
// `lutris/runners/steam.py` L62-L76: the process is there as long as the game.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::mpsc::{RecvTimeoutError, SyncSender, sync_channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::Duration;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(any(windows, target_os = "macos"))]
mod listed;

#[cfg(target_os = "linux")]
use linux::look;
#[cfg(any(windows, target_os = "macos"))]
use listed::look;

/// The time between two looks for games.
pub const EVERY: Duration = Duration::from_secs(5);
/// The same while the person adds a game and waits for it.
const EVERY_WHILE_ADDING: Duration = Duration::from_secs(2);
/// How many bytes Linux keeps of a program's name (`TASK_COMM_LEN` less the 0 at its end).
const COMM: usize = 15;
/// The most programs that are shown to choose from.
const MOST_STARTED: usize = 20;
/// The most names that are held for that. More processes than this are never new.
const MOST_HELD: usize = 10_000;

/// How a game is known when it runs.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Sign {
    /// A game of Steam.
    Steam {
        /// Its number.
        number: u32,
        /// The name of its folder in Steam's library, without the way there.
        folder: String,
    },
    /// Any other program, by the name the system gives it.
    Program(String),
}

/// One running program, while it is looked at.
struct Seen<'a> {
    name: &'a str,
    /// The number of the game that Steam runs under it.
    steam: Option<u32>,
    /// Where it is, on systems where a game of Steam is known by that.
    path: Option<&'a str>,
}

impl Sign {
    /// Whether `seen` is this game.
    fn is(&self, seen: &Seen<'_>) -> bool {
        match self {
            Self::Steam { number, folder } => {
                seen.steam == Some(*number) || seen.path.is_some_and(|p| is_in(p, folder))
            }
            Self::Program(name) => {
                let (name, seen) = (name.to_lowercase(), seen.name.to_lowercase());
                let cut = cfg!(target_os = "linux") && seen.len() == COMM;
                name == seen || cut && name.as_bytes().starts_with(seen.as_bytes())
            }
        }
    }
}

/// Whether the program at `path` belongs to the game in `folder` of a library of Steam.
fn is_in(path: &str, folder: &str) -> bool {
    let mut parts = path.split(['/', '\\']);
    let is = |part: Option<&str>, name: &str| part.is_some_and(|p| p.eq_ignore_ascii_case(name));
    while let Some(part) = parts.next() {
        if part.eq_ignore_ascii_case("steamapps") {
            // The last part is the program itself.
            return is(parts.next(), "common")
                && parts
                    .next()
                    .is_some_and(|p| p.to_lowercase() == folder.to_lowercase())
                && parts.next().is_some();
        }
    }
    false
}

/// How the watch stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunningState {
    /// It has not looked yet.
    Starting,
    /// It looks.
    Looking,
    /// It never will: the app is in a sandbox that shows no other program.
    Sandbox,
    /// The system did not show its programs.
    Failed,
}

/// Why this computer never says which programs run, where that is known without asking.
#[must_use]
pub fn in_sandbox() -> bool {
    use crate::sandbox::{FLATPAK_INFO, in_flatpak};
    cfg!(target_os = "linux") && in_flatpak(std::path::Path::new(FLATPAK_INFO))
}

/// A thread that looks again and again until it is dropped.
struct Looking {
    stop: Option<SyncSender<()>>,
    thread: Option<JoinHandle<()>>,
}

impl Looking {
    /// `once` is called at once and then every `every`, on a thread of its own.
    fn start(every: Duration, mut once: impl FnMut() + Send + 'static) -> Option<Self> {
        let (stop, stopped) = sync_channel::<()>(0);
        let thread = std::thread::Builder::new()
            .name("dc-running".to_owned())
            .spawn(move || {
                loop {
                    once();
                    match stopped.recv_timeout(every) {
                        Err(RecvTimeoutError::Timeout) => {}
                        Ok(()) | Err(RecvTimeoutError::Disconnected) => return,
                    }
                }
            })
            .ok()?;
        Some(Self {
            stop: Some(stop),
            thread: Some(thread),
        })
    }
}

impl Drop for Looking {
    fn drop(&mut self) {
        self.stop = None;
        if let Some(thread) = self.thread.take() {
            let _ended = thread.join();
        }
    }
}

struct Slot {
    state: RunningState,
    /// Which of the games run, by their places in the list; `None` once it was taken.
    news: Option<BTreeSet<usize>>,
}

/// Watches which of some games run, until it is dropped.
pub struct Running {
    slot: Arc<Mutex<Slot>>,
    _looking: Option<Looking>,
}

impl fmt::Debug for Running {
    // Not the games: this can end in a log.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Running")
            .field("state", &self.state())
            .finish_non_exhaustive()
    }
}

/// Which of `signs` run now; `None` when the system does not show its programs.
fn which(signs: &[Sign]) -> Option<BTreeSet<usize>> {
    let mut found = BTreeSet::new();
    let by_path = signs.iter().any(|s| matches!(s, Sign::Steam { .. }));
    look(by_path, &mut |seen| {
        let here = signs.iter().enumerate().filter(|(_, s)| s.is(seen));
        found.extend(here.map(|(at, _)| at));
    })
    .then_some(found)
}

impl Running {
    /// Starts looking for `signs`; `changed` is called on another thread whenever there is something to take. It must not
    /// block.
    #[must_use]
    pub fn start(signs: Vec<Sign>, changed: Arc<dyn Fn() + Send + Sync>) -> Self {
        let sandbox = in_sandbox();
        let slot = Arc::new(Mutex::new(Slot {
            state: if sandbox {
                RunningState::Sandbox
            } else {
                RunningState::Starting
            },
            news: None,
        }));
        if sandbox {
            return Self {
                slot,
                _looking: None,
            };
        }
        let mine = Arc::clone(&slot);
        let mut before = None;
        let looking = Looking::start(EVERY, move || {
            let now = which(&signs);
            if before.as_ref() == Some(&now) {
                return;
            }
            before = Some(now.clone());
            let mut slot = mine.lock().unwrap_or_else(PoisonError::into_inner);
            slot.state = if now.is_some() {
                RunningState::Looking
            } else {
                RunningState::Failed
            };
            if now.is_some() {
                slot.news = now;
            }
            drop(slot);
            changed();
        });
        if looking.is_none() {
            slot.lock().unwrap_or_else(PoisonError::into_inner).state = RunningState::Failed;
        }
        Self {
            slot,
            _looking: looking,
        }
    }

    /// How it stands.
    #[must_use]
    pub fn state(&self) -> RunningState {
        self.slot
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .state
    }

    /// Which of the games run, by their places in the list, when that changed since the last call.
    #[must_use]
    pub fn take(&self) -> Option<BTreeSet<usize>> {
        let mut slot = self.slot.lock().unwrap_or_else(PoisonError::into_inner);
        slot.news.take()
    }
}

/// What was started since a moment, by name: how often each was seen since, and whether it was there before.
#[derive(Default)]
struct Since {
    before: Option<BTreeSet<String>>,
    /// The names that are new, and whether they were there in the look before as well.
    new: BTreeMap<String, bool>,
}

impl Since {
    /// Takes in one look at all names. The names that are new and stayed for two looks.
    fn looked(&mut self, names: BTreeSet<String>) -> Vec<String> {
        let Some(before) = &self.before else {
            self.before = Some(names);
            return Vec::new();
        };
        let new = names.into_iter().filter(|n| !before.contains(n));
        let new: BTreeMap<String, bool> = new
            .map(|n| (n.clone(), self.new.contains_key(&n)))
            .collect();
        self.new = new;
        let stayed = self.new.iter().filter(|(_, stayed)| **stayed);
        stayed
            .map(|(name, _)| name.clone())
            .take(MOST_STARTED)
            .collect()
    }
}

/// The programs that were started since it was made, for the person to choose from. Dropping it forgets them.
pub struct Started {
    names: Arc<Mutex<Vec<String>>>,
    _looking: Option<Looking>,
}

impl fmt::Debug for Started {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Started").finish_non_exhaustive()
    }
}

impl Started {
    /// Starts looking. `changed` as in [`Running::start`].
    #[must_use]
    pub fn since_now(changed: Arc<dyn Fn() + Send + Sync>) -> Self {
        let names = Arc::new(Mutex::new(Vec::new()));
        let mine = Arc::clone(&names);
        let mut since = Since::default();
        let looking = (!in_sandbox()).then(|| {
            Looking::start(EVERY_WHILE_ADDING, move || {
                let mut all = BTreeSet::new();
                look(false, &mut |seen| {
                    // Steam's own helper is not a game: those of Steam are in the list.
                    if all.len() < MOST_HELD && seen.steam.is_none() && !seen.name.is_empty() {
                        all.insert(seen.name.to_owned());
                    }
                });
                let stayed = since.looked(all);
                let mut names = mine.lock().unwrap_or_else(PoisonError::into_inner);
                if *names != stayed {
                    *names = stayed;
                    drop(names);
                    changed();
                }
            })
        });
        Self {
            names,
            _looking: looking.flatten(),
        }
    }

    /// Their names, in order.
    #[must_use]
    pub fn names(&self) -> Vec<String> {
        self.names
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

/// What a test says that runs.
#[cfg(feature = "fake")]
#[derive(Clone)]
pub struct FakeRunning(Arc<Mutex<Slot>>);

#[cfg(feature = "fake")]
impl fmt::Debug for FakeRunning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FakeRunning").finish_non_exhaustive()
    }
}

#[cfg(feature = "fake")]
impl Default for FakeRunning {
    fn default() -> Self {
        Self(Arc::new(Mutex::new(Slot {
            state: RunningState::Starting,
            news: None,
        })))
    }
}

#[cfg(feature = "fake")]
impl FakeRunning {
    /// A watch that this feeds.
    #[must_use]
    pub fn watch(&self) -> Running {
        Running {
            slot: Arc::clone(&self.0),
            _looking: None,
        }
    }

    /// These of the games run now.
    pub fn runs(&self, places: &[usize]) {
        let mut slot = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        slot.state = RunningState::Looking;
        slot.news = Some(places.iter().copied().collect());
    }

    /// The watch stands like this now.
    pub fn state(&self, state: RunningState) {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).state = state;
    }
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
fn look(_: bool, _: &mut dyn FnMut(&Seen<'_>)) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn program(name: &str) -> Seen<'_> {
        Seen {
            name,
            steam: None,
            path: None,
        }
    }

    #[test]
    fn a_program_is_known_by_its_name_alone() {
        let kart = Sign::Program("supertuxkart".to_owned());
        assert!(kart.is(&program("supertuxkart")) && kart.is(&program("SuperTuxKart")));
        assert!(!kart.is(&program("supertuxkart2")) && !kart.is(&program("super")));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_long_name_is_known_by_what_linux_keeps_of_it() {
        let long = Sign::Program("a-very-long-name-of-a-game".to_owned());
        assert!(long.is(&program("a-very-long-nam")));
        assert!(!long.is(&program("a-very-long-na")));
    }

    #[test]
    fn a_game_of_steam_is_known_by_its_number_or_its_folder() {
        let portal = Sign::Steam {
            number: 620,
            folder: "Portal 2".to_owned(),
        };
        let runs = |steam, path| {
            portal.is(&Seen {
                name: "x",
                steam,
                path,
            })
        };
        assert!(runs(Some(620), None) && !runs(Some(62), None));
        assert!(runs(
            None,
            Some(r"D:\Games\SteamLibrary\steamapps\common\Portal 2\portal2.exe")
        ));
        assert!(runs(
            None,
            Some("/Users/a/Steam/steamapps/common/Portal 2/portal2.app")
        ));
        for other in [
            r"D:\steamapps\common\Portal\hl2.exe",
            r"D:\steamapps\common\Portal 2",
            r"D:\steamapps\Portal 2\portal2.exe",
            r"C:\Portal 2\portal2.exe",
            "",
        ] {
            assert!(!runs(None, Some(other)), "{other}");
        }
    }

    #[test]
    fn only_a_program_that_is_new_and_stays_is_shown_to_choose_from() {
        let names = |all: &[&str]| all.iter().map(|n| (*n).to_owned()).collect::<BTreeSet<_>>();
        let mut since = Since::default();
        assert_eq!(since.looked(names(&["bash"])), [""; 0]);
        assert_eq!(since.looked(names(&["bash", "quake", "sh"])), [""; 0]);
        assert_eq!(since.looked(names(&["bash", "quake", "new"])), ["quake"]);
        assert_eq!(since.looked(names(&["bash"])), [""; 0]);
    }

    #[test]
    fn dropping_it_ends_the_thread_at_once() {
        let begun = std::time::Instant::now();
        let running = Running::start(
            vec![Sign::Program("no-such-program-here".to_owned())],
            Arc::new(|| {}),
        );
        drop(running);
        assert!(begun.elapsed() < EVERY, "it waited for the next look");
    }

    #[test]
    fn a_game_is_never_in_what_is_logged() {
        let running = Running::start(vec![Sign::Program("quake".to_owned())], Arc::new(|| {}));
        assert!(!format!("{running:?}").contains("quake"));
    }
}
