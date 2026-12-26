//! One colour on all mice and keyboards, as the app holds it (design/mock/one-colour.js): what is chosen, what is being
//! read, and the run that sends it. The rules are `dc_api::one_colour`; the devices are asked by `core::one_colour`.
//!
//! What the lights showed before is on disk before anything is sent. A thread of its own reads and writes that file, so
//! the window never waits for it.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;

use dc_api::one_colour::{Edit, Kept, KeptError, Losses, Run, Store, Wish};
use dc_api::{ApiError, Repaint};
use dc_core::{DeviceId, Timestamp};

/// What the page asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OneIntent {
    /// This colour, or Off.
    Choose(Wish),
    /// Whether this device is changed, and what the page said would be lost then.
    Turn(DeviceId, bool, Losses),
    /// Read the devices again.
    Look,
    /// Send it to these.
    Send(Vec<(DeviceId, String)>),
    /// The devices after the one whose turn it is get nothing.
    Stop,
    /// Try the failed ones again.
    Again,
    /// Put back what the lights showed before: asks first when something else changed one of them.
    PutBack,
    /// Whether the second is the first one, whose lights were kept under another id: only the person can tell.
    Same(DeviceId, DeviceId, bool),
    /// Put it back now.
    PutBackNow,
    /// Do not.
    Cancel,
    /// Give up what the lights showed before: asks first.
    Forget,
    /// Give it up now.
    ForgetNow,
    /// Open the page of a new scene with what was set.
    KeepScene,
}

/// Where the page is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// What would happen.
    Before,
    /// Something else changed a light since, or what is kept may be of another device that is here: put it back?
    AskBack,
    /// Give up what is kept?
    AskForget,
    /// It is being sent.
    Sending,
    /// It ended then.
    Ended(Timestamp),
}

/// How the reading of one device stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Look {
    /// It is being read.
    Waits,
    /// It ended so.
    Ended(Result<(), ApiError>),
}

enum Job {
    Load,
    Edit(Vec<Edit>),
    /// The run is over.
    End,
    /// Give up what the page showed.
    Forget(Edit),
}

enum Done {
    Loaded(Result<Kept, KeptError>),
    Edited(Result<Kept, KeptError>),
    Nothing,
}

/// The thread that reads and writes. Dropping it writes what waits and ends it.
struct Disk {
    jobs: Option<Sender<Job>>,
    done: Receiver<Done>,
    thread: Option<JoinHandle<()>>,
    /// How many of its jobs have no answer yet.
    waits: std::cell::Cell<usize>,
}

impl Drop for Disk {
    fn drop(&mut self) {
        self.jobs = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// The page and its run.
pub struct OneColour {
    disk: Option<Disk>,
    /// What can be put back; `None` while it is read.
    kept: Option<Result<Kept, KeptError>>,
    pub(crate) wish: Option<Wish>,
    /// The devices the person turned off.
    pub(crate) off: BTreeSet<DeviceId>,
    /// Those turned on though what they show cannot be put back: what the page said is lost. Only while it says so.
    pub(crate) agreed: BTreeMap<DeviceId, Losses>,
    /// Which entries the person said are of a device that is here: its id then, and its id now.
    pub(crate) same: BTreeSet<(DeviceId, DeviceId)>,
    pub(crate) looks: BTreeMap<DeviceId, Look>,
    pub(crate) step: Step,
    pub(crate) run: Option<Run>,
    /// "Put back" was clicked, and the devices are read first.
    pub(crate) back_wanted: bool,
    /// The run waits for the disk; the answer, once it is there.
    pub(crate) writing: bool,
    written: Option<Result<Kept, KeptError>>,
}

impl Default for OneColour {
    /// Without a disk: a replay, and the tests that give none. What was before is kept while the app runs.
    fn default() -> Self {
        Self {
            disk: None,
            kept: Some(Ok(Kept::default())),
            wish: None,
            off: BTreeSet::new(),
            agreed: BTreeMap::new(),
            same: BTreeSet::new(),
            looks: BTreeMap::new(),
            step: Step::Before,
            run: None,
            back_wanted: false,
            writing: false,
            written: None,
        }
    }
}

impl OneColour {
    /// The page, with the file in `dir`. It is read when the page opens.
    #[must_use]
    pub fn start(dir: PathBuf, repaint: Repaint) -> Self {
        let (jobs, inbox) = channel::<Job>();
        let (tx, done) = channel();
        let thread = std::thread::Builder::new()
            .name("dc-one-colour".to_owned())
            .spawn(move || {
                let mut store = Store::new(dir);
                for job in inbox {
                    let done = match job {
                        Job::Load => Done::Loaded(store.load()),
                        Job::Edit(edits) => Done::Edited(store.edit(&edits)),
                        Job::End => {
                            store.end();
                            Done::Nothing
                        }
                        Job::Forget(edit) => {
                            let left = store.edit(&[edit]);
                            store.end();
                            Done::Loaded(left)
                        }
                    };
                    // The app is gone when this fails; what waits is still written.
                    let _ = tx.send(done);
                    repaint();
                }
            });
        let Ok(thread) = thread else {
            return Self {
                kept: Some(Err(KeptError::Io(std::io::ErrorKind::Other))),
                ..Self::default()
            };
        };
        Self {
            disk: Some(Disk {
                jobs: Some(jobs),
                done,
                thread: Some(thread),
                waits: std::cell::Cell::default(),
            }),
            kept: None,
            ..Self::default()
        }
    }

    /// The page with this to put back, and no disk (tests).
    #[cfg(any(test, feature = "test-seams"))]
    #[must_use]
    pub fn with(kept: Result<Kept, KeptError>) -> Self {
        Self {
            kept: Some(kept),
            ..Self::default()
        }
    }

    /// Whether the thread that has the file has something to do (tests).
    #[cfg(feature = "test-seams")]
    #[must_use]
    pub fn waits_for_disk(&self) -> bool {
        self.disk.as_ref().is_some_and(|d| d.waits.get() != 0)
    }

    fn ask(&self, job: Job) -> bool {
        let Some(disk) = &self.disk else { return false };
        disk.waits.update(|n| n.saturating_add(1));
        disk.jobs.as_ref().is_some_and(|j| j.send(job).is_ok())
    }

    /// Reads the file again: `dcx` may have put something back, or set a colour itself.
    pub(crate) fn load(&mut self) {
        if self.ask(Job::Load) {
            self.kept = None;
        }
    }

    /// Has these changes written; [`Self::written`] tells how that ended.
    pub(crate) fn edit(&mut self, edits: Vec<Edit>) {
        self.writing = true;
        if self.disk.is_none() {
            let kept = self.kept.clone().unwrap_or_else(|| Ok(Kept::default()));
            let written = kept.map(|k| k.with(&edits));
            if let Ok(kept) = &written {
                self.kept = Some(Ok(kept.clone()));
            }
            self.written = Some(written);
        } else if !self.ask(Job::Edit(edits)) {
            self.written = Some(Err(KeptError::Io(std::io::ErrorKind::Other)));
        }
    }

    /// Gives up what the page showed.
    pub(crate) fn forget(&mut self) {
        let Some(Ok(shown)) = self.kept.clone() else {
            return;
        };
        let edit = Edit::forget(shown.clone());
        if self.disk.is_none() {
            self.kept = Some(Ok(shown.with(&[edit])));
        } else if self.ask(Job::Forget(edit)) {
            self.kept = None;
        } else {
            self.kept = Some(Err(KeptError::Io(std::io::ErrorKind::Other)));
        }
    }

    /// What was only said yes to for the page as it was is asked for again.
    pub(crate) fn start_over(&mut self) {
        self.back_wanted = false;
        self.agreed.clear();
        self.same.clear();
        if matches!(self.step, Step::AskBack | Step::AskForget) {
            self.step = Step::Before;
        }
    }

    /// How the last writing ended, once.
    pub(crate) fn written(&mut self) -> Option<Result<Kept, KeptError>> {
        let written = self.written.take()?;
        self.writing = false;
        Some(written)
    }

    /// Takes in what the disk did. Whether there was something.
    pub(crate) fn poll(&mut self) -> bool {
        let Some(disk) = &self.disk else { return false };
        let mut came = false;
        while let Ok(done) = disk.done.try_recv() {
            came = true;
            disk.waits.update(|n| n.saturating_sub(1));
            match done {
                Done::Loaded(kept) => self.kept = Some(kept),
                Done::Edited(result) => self.written = Some(result),
                Done::Nothing => {}
            }
        }
        came
    }

    /// The run is over: what is left of it is what can be put back now.
    pub(crate) fn ended(&mut self, at: Timestamp) {
        self.ask(Job::End);
        if let Some(run) = &self.run {
            self.kept = Some(Ok(run.kept().clone()));
        }
        self.agreed.clear();
        self.step = Step::Ended(at);
    }

    /// Where the page is.
    #[must_use]
    pub fn step(&self) -> Step {
        self.step
    }

    /// The colour, or Off, that is chosen.
    #[must_use]
    pub fn wish(&self) -> Option<Wish> {
        self.wish
    }

    /// The last run, also while it goes.
    #[must_use]
    pub fn run(&self) -> Option<&Run> {
        self.run.as_ref()
    }

    /// What can be put back; `None` while it is read.
    #[must_use]
    pub fn kept(&self) -> Option<&Result<Kept, KeptError>> {
        self.kept.as_ref()
    }

    /// How the reading of a device ended, when it did not end well.
    #[must_use]
    pub fn look_failed(&self, id: DeviceId) -> Option<&ApiError> {
        match self.looks.get(&id)? {
            Look::Ended(Err(error)) => Some(error),
            Look::Ended(Ok(())) | Look::Waits => None,
        }
    }

    /// How many devices were read, and of how many; `None` when nothing is read now.
    #[must_use]
    pub fn reading(&self) -> Option<(usize, usize)> {
        let all = self.looks.len();
        let read = self.looks.values().filter(|l| **l != Look::Waits).count();
        (read < all || self.kept.is_none()).then_some((read, all))
    }

    /// Whether the person said that what is kept of `was` is of `is`.
    #[must_use]
    pub fn is_same(&self, was: DeviceId, is: DeviceId) -> bool {
        self.same.contains(&(was, is))
    }

    /// Whether this device is changed: not when the person turned it off, and one that `loses` something only when they
    /// said yes to that.
    #[must_use]
    pub fn is_on(&self, id: DeviceId, loses: &Losses) -> bool {
        let agreed = || self.agreed.get(&id).is_some_and(|a| a.cover(loses));
        !self.off.contains(&id) && (loses.is_empty() || agreed())
    }
}
