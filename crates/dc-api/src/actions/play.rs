//! Doing an action: on a thread of its own, one at a time on this computer, with a way to stop it.
//!
//! A scene is put on by the front end, with the changes it makes for every scene. Everything else is done here.

use std::fs::{File, TryLockError};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, TryRecvError, channel};
use std::time::{Duration, Instant};

use dc_core::pointer::PointerWork;
use dc_desktop::open::{self, OpenError, Target};
use dc_desktop::typing::{self, Job, Played, Stage, Stop, TypeError};

use super::library::{Does, Open};
use crate::Repaint;

/// While an action is done, this file in the data folder is locked, so that the app and `dcx` do not type at once.
const LOCK: &str = "actions.lock";
/// How long the end of the app waits until every key is let go.
const LET_GO: Duration = Duration::from_secs(2);

/// Where an action is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Now {
    /// It starts at this time.
    Soon(Instant),
    /// It is starting.
    Starting,
    /// The person holds Shift, Ctrl, Alt or the logo key, and it waits.
    LetGo,
    /// It types.
    Typing,
}

/// How an action ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ended {
    /// The program was started, or the system took the file or address.
    Opened,
    /// Everything was handed to the system.
    Typed(Played),
    /// It was stopped, or took too long, after this much.
    Stopped(Played),
    /// Nothing was opened.
    NotOpened(OpenError),
    /// Nothing, or not everything, was typed.
    NotTyped(TypeError),
    /// Another action is being done.
    Busy,
}

impl Ended {
    /// Whether all of it was done.
    #[must_use]
    pub fn worked(&self) -> bool {
        match self {
            Self::Opened | Self::Typed(_) => true,
            Self::Stopped(_) | Self::NotOpened(_) | Self::NotTyped(_) | Self::Busy => false,
        }
    }

    /// What to tell the person: a few words, and more. It never says what the action holds.
    #[must_use]
    pub fn words(&self, does: &Does) -> (&'static str, String) {
        let (unit, done) = units(does);
        let of = |played: &Played| match played.of {
            0 => String::new(),
            all => format!("{} of {all} {unit} were {done}.", played.done),
        };
        match self {
            Self::Opened => ("Started.", String::new()),
            // Its page says how much it is.
            Self::Typed(_) if matches!(does, Does::Mouse(_)) => {
                ("Done.", "It was handed to your system.".to_owned())
            }
            Self::Typed(played) => (
                "Typed.",
                format!("All {} {unit} were handed to your system.", played.of),
            ),
            Self::Stopped(played) => ("Stopped.", of(played)),
            Self::NotOpened(error) => ("Not started.", not_opened(*error).to_owned()),
            Self::NotTyped(error) => not_typed(error, does),
            Self::Busy => ("Not started.", "Another action is being done.".to_owned()),
        }
    }
}

/// What is counted of an action, and what was done with that.
fn units(does: &Does) -> (&'static str, &'static str) {
    match does {
        Does::Text(_) => ("letters", "typed"),
        Does::Keys(_) | Does::Open(_) | Does::Scene(_) => ("keys", "typed"),
        Does::Mouse(PointerWork::Click(..)) => ("clicks", "done"),
        Does::Mouse(PointerWork::Wheel(..)) => ("steps of the wheel", "done"),
        Does::Mouse(PointerWork::Move { .. }) => ("moves", "done"),
    }
}

fn not_opened(error: OpenError) -> &'static str {
    match error {
        OpenError::NotFound => "There is no such program or file on this computer.",
        OpenError::NotAllowed => "The system does not allow it.",
        OpenError::CommandLine => {
            "It is a batch file, which a command line would read. Choose the program itself."
        }
        OpenError::Sandbox => {
            "Installed as a Flatpak, Device Center cannot start the programs of this computer."
        }
        OpenError::Failed => "The system could not open it.",
    }
}

fn not_typed(error: &TypeError, does: &Does) -> (&'static str, String) {
    let mouse = matches!(does, Does::Mouse(_));
    let (none, some) = if mouse {
        ("Nothing was done.", "Not all of it was done.")
    } else {
        ("Nothing was typed.", "Not all of it was typed.")
    };
    let why = match error {
        TypeError::NotOffered if mouse => "This desktop does not let apps use the mouse.",
        TypeError::NotAllowed if mouse => "Your system has not allowed using the mouse yet.",
        TypeError::NotOffered => "This desktop does not let apps type.",
        TypeError::NotAllowed => "Your system has not allowed typing yet.",
        TypeError::Layout if matches!(does, Does::Text(_)) => {
            "The keyboard layout in use does not have every letter of this text. Change the text or the layout."
        }
        TypeError::Layout => "This system does not have every key of it.",
        TypeError::Asked => {
            "Your desktop asked you first or was slow to start, and another window may be in front now. Press the button again."
        }
        TypeError::TooLong => "It takes longer than 30 seconds.",
        TypeError::CapsLock => {
            "Caps Lock is on, and this text has a letter that may come out wrong with it. Turn Caps Lock off."
        }
        TypeError::Held => "Shift, Ctrl, Alt or the Windows or Command key was held down.",
        TypeError::Hung(played) => {
            let (unit, done) = units(does);
            let much = format!("{} of {} {unit} were {done}.", played.done, played.of);
            return (
                some,
                format!("{much} This computer took much too long, so the rest was left out."),
            );
        }
        // Some keys may have been typed before the system failed.
        TypeError::Desktop(_) => {
            let what = if mouse { "it" } else { "the keys" };
            return (some, format!("The system did not take {what}."));
        }
    };
    (none, why.to_owned())
}

enum Said {
    Now(Now),
    Ended(Ended),
}

/// An action that is being done. Dropping it stops it, and waits a moment until every key is let go.
pub struct Playing {
    stop: Stop,
    said: Receiver<Said>,
    now: Now,
    over: bool,
}

/// What an action does here; `None` for a scene.
enum Work {
    Open(Target),
    Type(Job),
}

fn work(does: &Does) -> Option<Work> {
    let text = |t: &super::Private| t.reveal().to_owned();
    Some(match does {
        Does::Open(Open::Installed { id, .. }) => Work::Open(Target::Installed(text(id))),
        Does::Open(Open::Program { program, args }) => Work::Open(Target::Program(
            text(program),
            args.iter().map(text).collect(),
        )),
        Does::Open(Open::File(path)) => Work::Open(Target::File(text(path))),
        Does::Open(Open::Web(address)) => Work::Open(Target::Address(text(address))),
        Does::Text(t) => Work::Type(Job::Text(text(t))),
        Does::Keys(keys) => {
            let steps = keys.steps.iter();
            let steps = steps.map(|s| (s.key, Duration::from_millis(s.wait_ms.into())));
            Work::Type(Job::Keys(steps.collect(), keys.times))
        }
        Does::Mouse(work) => Work::Type(Job::Pointer(*work)),
        Does::Scene(_) => return None,
    })
}

impl Playing {
    /// Starts an action after `delay`. `dir` is the app's data folder; `repaint` is called whenever there is something new.
    ///
    /// `None` for one that puts a scene on: that is the front end's to do.
    #[must_use]
    pub fn start(dir: PathBuf, does: &Does, delay: Duration, repaint: Repaint) -> Option<Self> {
        let work = work(does)?;
        let (tell, said) = channel();
        let stop = Stop::default();
        let theirs = stop.clone();
        let now = Instant::now();
        let at = now.checked_add(delay).unwrap_or(now);
        let thread = std::thread::Builder::new().name("dc-action".to_owned());
        let spawned = thread.spawn(move || {
            let ended = one_at_a_time(&dir, || run(&dir, &work, at, &theirs, &tell, &repaint));
            // The app is gone when this fails.
            let _sent = tell.send(Said::Ended(ended));
            repaint();
        });
        // Without a thread `said` is closed, and the first look says that it did not work.
        drop(spawned);
        Some(Self {
            stop,
            said,
            now: if delay.is_zero() {
                Now::Starting
            } else {
                Now::Soon(at)
            },
            over: false,
        })
    }

    /// One that stays at `now` and does nothing (tests).
    #[cfg(any(test, feature = "testing"))]
    #[must_use]
    pub fn held_at(now: Now) -> Self {
        let (tell, said) = channel();
        // It must not look ended.
        std::mem::forget(tell);
        Self {
            stop: Stop::default(),
            said,
            now,
            over: false,
        }
    }

    /// Asks it to stop. How far it came is told as for any end.
    pub fn stop(&self) {
        self.stop.stop();
    }

    /// Where it is.
    #[must_use]
    pub fn now(&self) -> Now {
        self.now
    }

    /// Takes in what is new; how it ended, once.
    pub fn poll(&mut self) -> Option<Ended> {
        loop {
            match self.said.try_recv() {
                Ok(Said::Now(now)) => self.now = now,
                Ok(Said::Ended(ended)) => {
                    self.over = true;
                    return Some(ended);
                }
                Err(TryRecvError::Empty) => return None,
                Err(TryRecvError::Disconnected) if self.over => return None,
                Err(TryRecvError::Disconnected) => {
                    self.over = true;
                    return Some(Ended::NotOpened(OpenError::Failed));
                }
            }
        }
    }

    /// Waits for the end, at most `limit`.
    fn wait(&mut self, limit: Duration) {
        let began = Instant::now();
        while !self.over {
            let left = limit.saturating_sub(began.elapsed());
            match self.said.recv_timeout(left) {
                Ok(Said::Now(_)) => {}
                Ok(Said::Ended(_)) => self.over = true,
                Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => return,
            }
        }
    }
}

impl Drop for Playing {
    fn drop(&mut self) {
        self.stop.stop();
        self.wait(LET_GO);
    }
}

/// Forgets the leave to type: only the file this app keeps. That is done at once, and once more when no action is being done here
/// any more, since one that is starting writes it anew. For that it waits, on a thread of its own; `enough` ends it, when the
/// person gives a new leave or the app ends.
pub fn forget(dir: &Path, enough: &AtomicBool) {
    crate::ui_guard::may_block("actions::forget");
    typing::forget(dir);
    let file = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join(LOCK));
    while let Ok(file) = &file
        && matches!(file.try_lock(), Err(TryLockError::WouldBlock))
    {
        if enough.load(Ordering::Relaxed) {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    if !enough.load(Ordering::Relaxed) {
        typing::forget(dir);
    }
    drop(file);
}

/// Does `work` while no other action is being done on this computer by this person.
fn one_at_a_time(dir: &Path, work: impl FnOnce() -> Ended) -> Ended {
    // Without the file, as in a folder that cannot be written, only this app itself keeps to one at a time.
    let _made = std::fs::create_dir_all(dir);
    let file = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join(LOCK));
    if let Ok(file) = &file
        && matches!(file.try_lock(), Err(TryLockError::WouldBlock))
    {
        return Ended::Busy;
    }
    // The lock goes with the file at the end of this function.
    let ended = work();
    drop(file);
    ended
}

fn run(
    dir: &Path,
    work: &Work,
    at: Instant,
    stop: &Stop,
    tell: &Sender<Said>,
    repaint: &Repaint,
) -> Ended {
    let say = |now| {
        let _sent = tell.send(Said::Now(now));
        repaint();
    };
    while Instant::now() < at {
        if stop.is_asked() {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    if stop.is_asked() {
        return Ended::Stopped(Played { done: 0, of: 0 });
    }
    say(Now::Starting);
    match work {
        Work::Open(target) => match open::open(target) {
            Ok(()) => Ended::Opened,
            Err(error) => Ended::NotOpened(error),
        },
        Work::Type(job) => {
            let tell = |stage| {
                say(match stage {
                    Stage::LetGo => Now::LetGo,
                    Stage::Typing => Now::Typing,
                });
            };
            match typing::run(dir, job, stop, &tell) {
                Ok(played) if played.done == played.of => Ended::Typed(played),
                Ok(played) => Ended::Stopped(played),
                Err(error) => Ended::NotTyped(error),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::super::Private;
    use super::*;

    /// Waits for what another thread does. Only a hang takes so long.
    #[cfg(target_os = "linux")]
    fn until(done: impl Fn() -> bool) {
        let began = Instant::now();
        while !done() {
            assert!(began.elapsed() < Duration::from_mins(2), "it hangs");
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// "Take back" while an action is starting: that one keeps a new leave after the old one was deleted.
    #[cfg(target_os = "linux")]
    #[test]
    fn the_leave_is_taken_back_at_once_and_after_the_action_that_plays() {
        for enough in [false, true] {
            let dir = tempfile::tempdir().unwrap();
            let leave = dir.path().join("typing-leave");
            std::fs::write(&leave, "old").unwrap();
            // An action is being done.
            let lock = File::create(dir.path().join(LOCK)).unwrap();
            lock.lock().unwrap();
            let said = Arc::new(AtomicBool::new(false));
            let (theirs, folder) = (Arc::clone(&said), dir.path().to_path_buf());
            let thread = std::thread::spawn(move || forget(&folder, &theirs));
            until(|| !leave.exists());
            std::fs::write(&leave, "new").unwrap();
            if enough {
                // The person gave a new leave, or the app ends: it does not wait any more, and leaves that alone.
                said.store(true, Ordering::Relaxed);
                thread.join().unwrap();
                assert!(leave.exists());
            } else {
                drop(lock);
                thread.join().unwrap();
                assert!(!leave.exists());
            }
        }
    }

    fn quiet() -> Repaint {
        Arc::new(|| {})
    }

    fn end(playing: &mut Playing) -> Ended {
        let mut ended = None;
        let began = Instant::now();
        while ended.is_none() {
            assert!(began.elapsed() < Duration::from_mins(2), "it hangs");
            std::thread::sleep(Duration::from_millis(2));
            ended = playing.poll();
        }
        ended.unwrap()
    }

    fn missing() -> Does {
        Does::Open(Open::Program {
            program: Private::new("no-such-program-of-device-center".to_owned()),
            args: Vec::new(),
        })
    }

    #[test]
    fn one_that_is_stopped_before_it_starts_does_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let delay = Duration::from_hours(1);
        let start = || Playing::start(dir.path().into(), &missing(), delay, quiet()).unwrap();
        let mut playing = start();
        assert!(matches!(playing.now(), Now::Soon(_)));
        playing.stop();
        assert_eq!(end(&mut playing), Ended::Stopped(Played { done: 0, of: 0 }));
        assert_eq!(playing.poll(), None);
        // The end of the app does not wait for it either: that would take an hour.
        drop(start());
    }

    #[test]
    fn only_one_is_done_at_a_time_also_by_another_program() {
        let dir = tempfile::tempdir().unwrap();
        let start = |delay| Playing::start(dir.path().into(), &missing(), delay, quiet()).unwrap();
        // What `dcx` or the app does while it plays one.
        let lock = File::create(dir.path().join(LOCK)).unwrap();
        lock.lock().unwrap();
        assert_eq!(end(&mut start(Duration::ZERO)), Ended::Busy);
        drop(lock);
        let ended = end(&mut start(Duration::ZERO));
        assert_eq!(ended, Ended::NotOpened(OpenError::NotFound));
        assert!(!ended.worked());
        assert_eq!(ended.words(&missing()).0, "Not started.");
    }

    #[test]
    fn a_scene_is_left_to_the_front_end() {
        let scene = Does::Scene("Office".to_owned());
        let dir = PathBuf::new();
        assert!(Playing::start(dir, &scene, Duration::ZERO, quiet()).is_none());
    }
}
