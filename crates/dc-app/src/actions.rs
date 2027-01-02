//! Actions as the app holds them (design/mock/actions.js): what is kept, what the pages show, and the one that is being done.
//!
//! What an action is, its file and its rules are `dc_api::actions`. This keeps the library in memory and has a thread of
//! its own read and write it, so the window never waits for the disk. A file that could not be read is never written over:
//! then nothing can be kept, and the page says so. The devices and the system are asked by `core::actions`.
//!
//! Nothing here has a `Debug` that shows what a person wrote.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use dc_api::Repaint;
use dc_api::actions::{
    self, Action, ActionKey, ClickButton, Does, Ended, FARTHEST, FileError, Installed, Leave,
    Library, Limit, MAX_KEYS, MAX_NAME, MAX_WAIT_MS, NoList, Now, Open, Places, Playing,
    PointerWork, Private, Seen, Sequence, Step, StoreError, TypeError, Use, WheelWay,
};
use dc_api::input_devices::{KeyAction, KeyPosition, KeyStroke};
use dc_core::DeviceId;

use crate::core::actions::Place;

/// How long "Try it" waits before it types: the person clicks where it should go.
pub const SOON: Duration = Duration::from_secs(3);
/// The wait after a key that nobody recorded a longer one for.
const WAIT_MS: u32 = 50;

/// The page of the actions that is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ActionsPage {
    /// All of them.
    List,
    /// The one that was clicked.
    One,
    /// A new one, or one that is edited.
    Edit,
    /// Taking some from a file.
    Import,
}

/// Whether the actions are there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kept {
    /// They are being read.
    Reading,
    /// They are.
    Ready,
    /// They could not be read. The file is left as it is.
    Failed,
}

/// What became of a file or a change of the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Note {
    /// The file is in the Downloads folder under this name.
    Exported(String),
    /// It could not be written there.
    NotExported,
    /// So many were taken from a file.
    Imported(usize),
    /// The list could not be written: it is only in memory.
    NotSaved,
}

/// What an action that is being made does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    /// It opens one of the installed programs.
    Installed,
    /// It opens a program by its name or path.
    Program,
    /// It opens a file.
    File,
    /// It opens a web address.
    Web,
    /// It types a text.
    Text,
    /// It presses keys.
    Keys,
    /// It puts a scene on.
    Scene,
    /// It clicks.
    Click,
    /// It turns the wheel.
    Wheel,
    /// It moves the pointer.
    Move,
}

/// Keys are being recorded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Recording {
    /// When the last one came.
    pub last: Option<Instant>,
}

/// An action that is being made. What was written for one kind stays while another is looked at.
#[derive(Clone, PartialEq, Eq)]
pub struct Draft {
    /// The action it changes.
    pub old: Option<String>,
    /// Its name so far.
    pub name: String,
    /// The person wrote the name: a program that is chosen does not change it any more.
    pub named: bool,
    /// What it does.
    pub kind: Kind,
    /// The installed program that was chosen.
    pub installed: Option<Installed>,
    /// What is looked for in the list of the installed programs.
    pub search: String,
    /// The program.
    pub program: String,
    /// What it is started with.
    pub args: Vec<String>,
    /// The file.
    pub file: String,
    /// The address.
    pub web: String,
    /// The text.
    pub text: String,
    /// The keys.
    pub keys: Sequence,
    /// The scene.
    pub scene: Option<String>,
    /// The button that is clicked, and how often.
    pub click: (ClickButton, u8),
    /// The way the wheel turns, and by how many steps.
    pub wheel: (WheelWay, u8),
    /// How far the pointer goes to the right and down.
    pub way: (i16, i16),
    /// Whether its keys are being recorded.
    pub recording: Option<Recording>,
    /// The program that was looked for, and whether it is there.
    pub(crate) found: Option<(String, bool)>,
}

impl Default for Draft {
    fn default() -> Self {
        Self {
            old: None,
            name: String::new(),
            named: false,
            kind: Kind::Installed,
            installed: None,
            search: String::new(),
            program: String::new(),
            args: Vec::new(),
            file: String::new(),
            web: String::new(),
            text: String::new(),
            keys: Sequence {
                steps: Vec::new(),
                times: 1,
            },
            scene: None,
            click: (ClickButton::Left, 1),
            wheel: (WheelWay::Down, 1),
            way: (0, 0),
            recording: None,
            found: None,
        }
    }
}

impl Draft {
    /// The draft of an action as it is.
    #[must_use]
    pub fn of(action: &Action) -> Self {
        let text = |t: &Private| t.reveal().to_owned();
        let mut draft = Self {
            old: Some(action.name.clone()),
            name: action.name.clone(),
            named: true,
            ..Self::default()
        };
        match &action.does {
            Does::Open(Open::Installed { id, name }) => {
                let (id, name) = (text(id), text(name));
                draft.installed = Some(Installed { name, id });
            }
            Does::Open(Open::Program { program, args }) => {
                draft.kind = Kind::Program;
                draft.program = text(program);
                draft.args = args.iter().map(text).collect();
            }
            Does::Open(Open::File(path)) => (draft.kind, draft.file) = (Kind::File, text(path)),
            Does::Open(Open::Web(web)) => (draft.kind, draft.web) = (Kind::Web, text(web)),
            Does::Text(t) => (draft.kind, draft.text) = (Kind::Text, text(t)),
            Does::Keys(keys) => (draft.kind, draft.keys) = (Kind::Keys, keys.clone()),
            Does::Scene(name) => (draft.kind, draft.scene) = (Kind::Scene, Some(name.clone())),
            Does::Mouse(PointerWork::Click(button, times)) => {
                (draft.kind, draft.click) = (Kind::Click, (*button, *times));
            }
            Does::Mouse(PointerWork::Wheel(way, times)) => {
                (draft.kind, draft.wheel) = (Kind::Wheel, (*way, *times));
            }
            Does::Mouse(PointerWork::Move { right, down }) => {
                (draft.kind, draft.way) = (Kind::Move, (*right, *down));
            }
        }
        draft
    }

    /// What it does so far.
    #[must_use]
    pub fn does(&self) -> Does {
        let private = |t: &str| Private::new(t.to_owned());
        match self.kind {
            Kind::Installed => {
                let chosen = self.installed.as_ref();
                Does::Open(Open::Installed {
                    id: private(chosen.map_or("", |p| &p.id)),
                    name: private(chosen.map_or("", |p| &p.name)),
                })
            }
            Kind::Program => Does::Open(Open::Program {
                program: private(self.program.trim()),
                args: self.args.iter().map(|a| private(a)).collect(),
            }),
            Kind::File => Does::Open(Open::File(private(self.file.trim()))),
            Kind::Web => Does::Open(Open::Web(private(self.web.trim()))),
            Kind::Text => Does::Text(private(&self.text.replace("\r\n", "\n"))),
            Kind::Keys => Does::Keys(self.keys.clone()),
            Kind::Scene => Does::Scene(self.scene.clone().unwrap_or_default()),
            Kind::Click => Does::Mouse(PointerWork::Click(self.click.0, self.click.1)),
            Kind::Wheel => Does::Mouse(PointerWork::Wheel(self.wheel.0, self.wheel.1)),
            Kind::Move => Does::Mouse(PointerWork::Move {
                right: self.way.0,
                down: self.way.1,
            }),
        }
    }

    /// Why it cannot be kept beside the others of `library`.
    #[must_use]
    pub fn limit(&self, library: &Library) -> Option<Limit> {
        let mut copy = library.clone();
        let kept = copy.keep(self.old.as_deref(), self.name.trim(), self.does());
        kept.err()
    }

    /// Whether the program was looked for and is not there.
    #[must_use]
    pub fn is_missing(&self) -> bool {
        let sought = self
            .found
            .as_ref()
            .filter(|(p, _)| *p == self.program.trim());
        self.kind == Kind::Program && sought.is_some_and(|(_, there)| !there)
    }

    /// A key was pressed in this window while it records. The wait before it belongs to the key before.
    pub fn record(&mut self, key: KeyStroke, now: Instant) {
        let Some(Recording { last }) = &mut self.recording else {
            return;
        };
        if self.keys.steps.len() >= MAX_KEYS {
            self.recording = None;
            return;
        }
        if let (Some(before), Some(at)) = (self.keys.steps.last_mut(), *last) {
            let waited = now.saturating_duration_since(at).as_millis();
            // In steps of 10 ms: nobody means a wait to the millisecond.
            let waited = u32::try_from(waited).unwrap_or(MAX_WAIT_MS);
            let waited = waited.saturating_sub(waited.rem_euclid(10));
            before.wait_ms = waited.clamp(WAIT_MS, MAX_WAIT_MS);
        }
        *last = Some(now);
        self.keys.steps.push(Step {
            key,
            wait_ms: WAIT_MS,
        });
    }
}

/// Taking actions from a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Import {
    /// The files in the Downloads folder are being looked for.
    Looking,
    /// These are there; none is chosen yet.
    Choose(Vec<String>),
    /// One is being read.
    Reading,
    /// What is in it, and the places of those the person takes.
    Shown(Box<Library>, BTreeSet<usize>),
    /// It was refused.
    Refused(StoreError),
}

/// What a page about actions asks for.
#[derive(Clone, PartialEq, Eq)]
pub enum ActionIntent {
    /// Open the page of this one.
    Open(String),
    /// Turn it on or off.
    Switch(String, bool),
    /// Make a new one.
    New,
    /// Edit the open one.
    Edit,
    /// A change of the one that is being made.
    Draft(DraftChange),
    /// Keep it.
    Save,
    /// Ask whether to delete the open one, or stop asking.
    AskDelete(bool),
    /// Delete the open one. Its buttons stay as they are.
    Delete,
    /// Put the originals of its buttons back, and delete it when the devices confirmed that.
    PutBackAndDelete,
    /// Ask the desktop again for the key of the open one, which it took away.
    AskKeyAgain,
    /// Show the text of the open one, or hide it.
    ShowText(bool),
    /// Do this one now.
    Try(String),
    /// Open the page of this one and do it now, from the page of its button.
    TryHere(String),
    /// Stop the one that is being done.
    Stop,
    /// Have the system ask the person for leave to type, or to use the mouse.
    Leave(Use),
    /// Forget the leave to type.
    TakeLeaveBack,
    /// Have the person choose the file of the one that is being made.
    ChooseFile,
    /// Something about a file with actions.
    File(FileIntent),
    /// Give this action to a button.
    Give(DeviceId, KeyPosition, String),
    /// Do not give it: what waits for that is forgotten.
    CancelGive,
    /// Make a new one for a button, and come back to it.
    NewFor(DeviceId, KeyPosition),
}

/// What the pages ask about files with actions.
#[derive(Clone, PartialEq, Eq)]
pub enum FileIntent {
    /// Write the file.
    Export,
    /// Open the page that takes one.
    Import,
    /// Read this one from the Downloads folder.
    Take(String),
    /// Read this one, which was dropped on the page.
    TakePath(PathBuf),
    /// Take this action of the file, by its place, or leave it out.
    Toggle(usize),
    /// Take the chosen ones.
    TakeShown,
}

/// It never says what a person wrote.
impl std::fmt::Debug for ActionIntent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("<of an action>")
    }
}

/// Deleting the action whose page is open.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Deleting {
    /// Nobody asked for it.
    #[default]
    No,
    /// "Delete …?" is asked.
    Asked,
    /// The originals of its buttons are being put back, first the first of these.
    PutsBack(Vec<Place>),
    /// This device did not confirm the original of this button, so the action was not deleted.
    NotBack(Place),
    /// This device does what its original does and did not say that it stored it, so the action was not deleted.
    NotStored(Place),
}

/// The installed programs, for the page that opens one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Programs {
    /// Nobody has asked for them.
    #[default]
    Unknown,
    /// They are being read.
    Reading,
    /// These, by name.
    There(Vec<Installed>),
    /// The system gives no list.
    None(NoList),
}

/// One change of an action that is being made.
#[derive(Clone, PartialEq, Eq)]
pub enum DraftChange {
    /// Its name.
    Name(String),
    /// What it does.
    Kind(Kind),
    /// One of the installed programs. The name is made from it, unless the person wrote one.
    Installed(Installed),
    /// The program.
    Program(String),
    /// What it is started with, in this place.
    Arg(usize, String),
    /// One more thing to start it with.
    AddArg,
    /// One less.
    RemoveArg(usize),
    /// The file.
    File(String),
    /// The address.
    Web(String),
    /// The text.
    Text(String),
    /// Start recording keys in the place of those there are, or stop.
    Record(bool),
    /// The keys that were pressed in this window while it records, and when.
    Heard(Vec<KeyStroke>, Instant),
    /// The wait after the key in this place.
    Wait(usize, u32),
    /// Leave out the key in this place.
    RemoveKey(usize),
    /// How often the keys are pressed.
    Times(u8),
    /// The scene.
    Scene(String),
    /// The button that is clicked, and how often.
    Click(ClickButton, u8),
    /// The way the wheel turns, and by how many steps.
    Wheel(WheelWay, u8),
    /// How far the pointer goes to the right and down.
    Way(i16, i16),
    /// What is looked for among the installed programs.
    Search(String),
}

impl DraftChange {
    /// Makes the change.
    pub fn apply(self, draft: &mut Draft) {
        match self {
            Self::Name(name) => {
                draft.named = !name.trim().is_empty();
                draft.name = name;
            }
            Self::Kind(kind) => {
                draft.recording = None;
                draft.kind = kind;
            }
            Self::Installed(program) => {
                if !draft.named {
                    draft.name = format!("Open {}", program.name)
                        .chars()
                        .take(MAX_NAME)
                        .collect();
                }
                draft.installed = Some(program);
            }
            Self::Program(program) => draft.program = program,
            Self::Arg(at, text) => {
                if let Some(arg) = draft.args.get_mut(at) {
                    *arg = text;
                }
            }
            Self::AddArg => draft.args.push(String::new()),
            Self::RemoveArg(at) => {
                if at < draft.args.len() {
                    draft.args.remove(at);
                }
            }
            Self::File(file) => draft.file = file,
            Self::Web(web) => draft.web = web,
            Self::Text(text) => draft.text = text,
            Self::Record(true) => {
                draft.keys.steps.clear();
                draft.recording = Some(Recording::default());
            }
            Self::Record(false) => draft.recording = None,
            Self::Heard(keys, now) => {
                for key in keys {
                    draft.record(key, now);
                }
            }
            Self::Wait(at, wait_ms) => {
                if let Some(step) = draft.keys.steps.get_mut(at) {
                    step.wait_ms = wait_ms.min(MAX_WAIT_MS);
                }
            }
            Self::RemoveKey(at) => {
                if at < draft.keys.steps.len() {
                    draft.keys.steps.remove(at);
                }
            }
            Self::Times(times) => draft.keys.times = times.clamp(1, actions::MAX_TIMES),
            Self::Scene(name) => draft.scene = Some(name),
            Self::Click(button, times) => {
                draft.click = (button, times.clamp(1, actions::MOST_TIMES));
            }
            Self::Wheel(way, times) => draft.wheel = (way, times.clamp(1, actions::MOST_TIMES)),
            Self::Way(right, down) => {
                let near = |n: i16| n.clamp(-FARTHEST, FARTHEST);
                draft.way = (near(right), near(down));
            }
            Self::Search(text) => draft.search = text,
        }
    }
}

/// How giving an action to a button stands, before the device is asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GiveStage {
    /// The devices are read, and what is kept of others, for the keys that are in use.
    Looking,
    /// The system is asked for this key, as soon as it has answered what was asked before.
    System(ActionKey),
    /// The action has this key, and that is being written to the disk. A button never gets a key that is forgotten.
    Saving(ActionKey),
    /// The device gets this key, as soon as it has taken another change.
    Device(ActionKey),
    /// The actions could not be written. Nothing was changed on the device.
    NotSaved,
    /// It gave none, or its window was closed. Nothing was changed on the device.
    Refused,
    /// Every key an action can have is in use.
    NoneLeft,
}

/// Another program has the key an action had, so the action got the next one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Moved {
    /// The action.
    pub name: String,
    /// The key it had. Its other buttons still send it.
    pub from: ActionKey,
    /// The key it has.
    pub to: ActionKey,
}

/// How the actions are on the disk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Saved {
    /// They are being written.
    Waits,
    /// As they are here.
    Yes,
    /// They could not be written.
    No,
}

/// An action that is being given to a button.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Giving {
    /// The device.
    pub device: DeviceId,
    /// The button or key.
    pub position: KeyPosition,
    /// The action.
    pub name: String,
    /// How it stands.
    pub stage: GiveStage,
}

/// The action that is being done.
pub struct Done {
    /// Its name.
    pub name: String,
    /// What it does.
    pub does: Does,
    /// Its button started it: nobody may look at the window, so a notification tells what went wrong.
    pub by_key: bool,
    pub(crate) playing: Playing,
}

impl Done {
    /// This action, which stays where `now` says and does nothing (tests).
    #[cfg(feature = "test-seams")]
    #[must_use]
    pub fn held_at(action: &Action, now: Now) -> Self {
        Self {
            name: action.name.clone(),
            does: action.does.clone(),
            by_key: false,
            playing: Playing::held_at(now),
        }
    }

    /// Where it is.
    #[must_use]
    pub fn now(&self) -> Now {
        self.playing.now()
    }

    /// Whether it uses the mouse, and types nothing.
    #[must_use]
    pub fn uses_mouse(&self) -> bool {
        self.does.uses() == Some(Use::Pointer)
    }
}

/// How the last one ended that was tried on its page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tried {
    /// Its name.
    pub name: String,
    /// What it did.
    pub does: Does,
    /// How it ended.
    pub ended: Ended,
}

/// Where files go and come from.
type Downloads = fn() -> Option<PathBuf>;

enum Job {
    Load,
    Save(Box<Library>),
    Export(String, Box<Library>),
    Look,
    /// A name in the Downloads folder.
    Take(String),
    /// A file that was dropped on the window.
    TakePath(PathBuf),
    /// Whether there is such a program.
    Find(String),
    /// Whether the system lets the app type.
    Leave,
    /// The installed programs.
    Programs,
    /// Where the actions were before.
    Places,
    SavePlaces(Box<Places>),
    /// The keys in the copies of what buttons did at first.
    Copies,
    /// Which of these files the person may run.
    Runs(Vec<String>),
}

enum Answer {
    Loaded(Result<Library, StoreError>),
    Saved(bool),
    Exported(Option<String>),
    Found(Vec<String>),
    Taken(Result<Library, StoreError>),
    Program(String, bool),
    /// For typing, and for the mouse.
    Leave(Leave, Leave),
    Programs(Programs),
    Places(Places),
    PlacesSaved,
    Copies(BTreeSet<ActionKey>),
    Runs(Vec<String>),
}

/// The thread that reads and writes. Dropping it writes what waits and ends it.
struct Disk {
    dir: PathBuf,
    repaint: Repaint,
    jobs: Option<Sender<Job>>,
    answers: Receiver<Answer>,
    thread: Option<JoinHandle<()>>,
}

/// Taking back the leave to type, on a thread. Dropping it ends the wait of that.
struct TakingBack {
    enough: Arc<AtomicBool>,
    done: Receiver<()>,
}

impl Drop for TakingBack {
    fn drop(&mut self) {
        self.enough.store(true, Ordering::Relaxed);
    }
}

/// The actions of this person.
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent facts, each asked by itself"
)]
pub struct ActionHub {
    disk: Option<Disk>,
    kept: Kept,
    library: Library,
    /// The action whose page is open.
    pub(crate) open: Option<String>,
    /// How deleting it stands.
    pub(crate) deleting: Deleting,
    /// Its text is shown.
    pub(crate) text_shown: bool,
    pub(crate) draft: Option<Draft>,
    pub(crate) import: Option<Import>,
    pub(crate) note: Option<Note>,
    pub(crate) done: Option<Done>,
    pub(crate) tried: Option<Tried>,
    pub(crate) giving: Option<Giving>,
    /// The keys the desktop took back, so that each is told once. `None` until it has said what it has after the start: one that
    /// was gone before is not told again.
    pub(crate) lost: Option<BTreeSet<ActionKey>>,
    /// The keys the system did not give since the app started.
    pub(crate) taken: BTreeSet<ActionKey>,
    leave: Option<Leave>,
    /// The same for the mouse.
    mouse_leave: Option<Leave>,
    /// The person is being asked for leave to type.
    asking: Option<Receiver<Result<(), TypeError>>>,
    /// They did not give it.
    denied: bool,
    /// What they were asked for last.
    asked_use: Use,
    /// The leave is being taken back.
    taking_back: Option<TakingBack>,
    pub(crate) programs: Programs,
    /// The person is choosing a file in the system's window.
    choosing: Option<Receiver<Option<PathBuf>>>,
    /// The button a new action is made for.
    pub(crate) made_for: Option<(DeviceId, KeyPosition)>,
    /// The action that was just made for this button. It is offered there, and given only on a click.
    pub(crate) offered: Option<(DeviceId, KeyPosition, String)>,
    /// The desktop is being asked again for a key it took away.
    pub(crate) asks_key: bool,
    /// The system is to be asked for the keys as they are now, when it has answered what was asked before.
    pub(crate) keys_due: bool,
    /// The key for a button that was in the last request.
    pub(crate) asked_for: Option<ActionKey>,
    /// Which buttons sent the keys of actions, as last read.
    pub(crate) places: Places,
    /// The keys in the copies, once they were looked at for the button that gets an action.
    pub(crate) copies: Option<BTreeSet<ActionKey>>,
    /// The devices that are read for it, and until when that is waited for.
    pub(crate) looks_at: Option<(Vec<DeviceId>, Instant)>,
    /// What the button did, and how often it was asked to do something else, when giving began.
    pub(crate) given_from: Option<(Option<KeyAction>, usize)>,
    /// The original of the first button was asked for, while deleting.
    pub(crate) back_sent: bool,
    pub(crate) moved: Option<Moved>,
    /// The files here that the person may run, although their names do not say so.
    runs: BTreeSet<String>,
    /// How many times the actions are being written.
    saving: usize,
    /// The last time did not work.
    unsaved: bool,
}

impl Default for ActionHub {
    /// Without a disk: a replay, and the tests that give none. What is made is kept while the app runs.
    fn default() -> Self {
        Self {
            disk: None,
            kept: Kept::Ready,
            library: Library::default(),
            open: None,
            deleting: Deleting::No,
            text_shown: false,
            draft: None,
            import: None,
            note: None,
            done: None,
            tried: None,
            giving: None,
            lost: None,
            taken: BTreeSet::new(),
            leave: None,
            mouse_leave: None,
            asking: None,
            denied: false,
            asked_use: Use::Keys,
            taking_back: None,
            programs: Programs::Unknown,
            choosing: None,
            made_for: None,
            offered: None,
            asks_key: false,
            keys_due: false,
            asked_for: None,
            places: Places::default(),
            copies: None,
            looks_at: None,
            given_from: None,
            back_sent: false,
            moved: None,
            runs: BTreeSet::new(),
            saving: 0,
            unsaved: false,
        }
    }
}

fn work(dir: &std::path::Path, downloads: Downloads, job: Job) -> Answer {
    let kind = |e: &StoreError| match e {
        StoreError::Io(kind) => tracing::warn!(?kind, "the actions were not read or written"),
        StoreError::File(_) => tracing::warn!("a file of actions was not taken"),
    };
    match job {
        Job::Load => Answer::Loaded(actions::load(dir).inspect_err(kind)),
        Job::Save(library) => Answer::Saved(actions::save(dir, &library).inspect_err(kind).is_ok()),
        Job::Export(day, library) => Answer::Exported(downloads().and_then(|to| {
            let written = actions::export_into(&to, &day, &library);
            written.inspect_err(kind).ok()
        })),
        Job::Look => Answer::Found(downloads().map_or_else(Vec::new, |d| {
            crate::scenes::files_in(&d, "device-center-actions")
        })),
        Job::Take(name) => {
            let gone = StoreError::Io(std::io::ErrorKind::NotFound);
            let file = downloads().map(|d| d.join(name));
            Answer::Taken(file.map_or(Err(gone), |f| actions::import(&f)))
        }
        Job::TakePath(path) => Answer::Taken(actions::import(&path)),
        Job::Find(program) => {
            let there = actions::is_there(&program);
            Answer::Program(program, there)
        }
        Job::Leave => {
            let of = |of| actions::leave(dir, of);
            Answer::Leave(of(Use::Keys), of(Use::Pointer))
        }
        Job::Programs => {
            Answer::Programs(actions::installed().map_or_else(Programs::None, Programs::There))
        }
        Job::Places => Answer::Places(Places::load(dir)),
        Job::SavePlaces(places) => {
            if let Err(kind) = places.save(dir) {
                tracing::warn!(?kind, "where the actions are was not written");
            }
            Answer::PlacesSaved
        }
        Job::Copies => Answer::Copies(actions::keys_in_copies(dir)),
        Job::Runs(files) => {
            Answer::Runs(files.into_iter().filter(|f| actions::may_run(f)).collect())
        }
    }
}

impl ActionHub {
    /// The actions kept in `dir`, read at once on a thread of their own. `downloads` finds the folder files go to and come
    /// from.
    #[must_use]
    pub fn start(dir: PathBuf, downloads: Downloads, repaint: Repaint) -> Self {
        let (jobs, inbox) = channel::<Job>();
        let (tx, answers) = channel();
        let (theirs, wake) = (dir.clone(), repaint.clone());
        let thread = std::thread::Builder::new()
            .name("dc-actions".to_owned())
            .spawn(move || {
                for job in inbox {
                    // The app is gone when this fails; what waits is still written.
                    let _ = tx.send(work(&theirs, downloads, job));
                    wake();
                }
            });
        let Ok(thread) = thread else {
            return Self {
                kept: Kept::Failed,
                ..Self::default()
            };
        };
        let _ = jobs.send(Job::Load);
        let _ = jobs.send(Job::Places);
        Self {
            disk: Some(Disk {
                dir,
                repaint,
                jobs: Some(jobs),
                answers,
                thread: Some(thread),
            }),
            kept: Kept::Reading,
            ..Self::default()
        }
    }

    /// The hub with these actions and no disk (tests).
    #[cfg(any(test, feature = "test-seams"))]
    #[must_use]
    pub fn with(library: Library) -> Self {
        Self {
            library,
            ..Self::default()
        }
    }

    /// Shows this state of the hub (tests).
    #[cfg(feature = "test-seams")]
    pub fn show(&mut self, set: impl FnOnce(&mut Shown<'_>)) {
        set(&mut Shown {
            kept: &mut self.kept,
            leave: &mut self.leave,
            mouse_leave: &mut self.mouse_leave,
            denied: &mut self.denied,
            draft: &mut self.draft,
            import: &mut self.import,
            note: &mut self.note,
            tried: &mut self.tried,
            giving: &mut self.giving,
            deleting: &mut self.deleting,
            programs: &mut self.programs,
            offered: &mut self.offered,
            asks_key: &mut self.asks_key,
            done: &mut self.done,
            library: &mut self.library,
            places: &mut self.places,
            moved: &mut self.moved,
        });
    }

    fn ask(&self, job: Job) -> bool {
        let jobs = self.disk.as_ref().and_then(|d| d.jobs.as_ref());
        jobs.is_some_and(|j| j.send(job).is_ok())
    }

    /// Whether the actions are there.
    #[must_use]
    pub fn kept(&self) -> &Kept {
        &self.kept
    }

    /// The actions.
    #[must_use]
    pub fn library(&self) -> &Library {
        &self.library
    }

    /// The action whose page is open.
    #[must_use]
    pub fn opened(&self) -> Option<&Action> {
        self.library.get(self.open.as_deref()?)
    }

    /// The action that is being done.
    #[must_use]
    pub fn done(&self) -> Option<&Done> {
        self.done.as_ref()
    }

    /// The button a new action is made for.
    #[must_use]
    pub fn made_for(&self) -> Option<(DeviceId, KeyPosition)> {
        self.made_for
    }

    /// How deleting the open one stands.
    #[must_use]
    pub fn deleting(&self) -> &Deleting {
        &self.deleting
    }

    /// Whether the desktop is being asked again for a key it took away.
    #[must_use]
    pub fn asks_key(&self) -> bool {
        self.asks_key
    }

    /// Whether the text of the open one is shown.
    #[must_use]
    pub fn text_is_shown(&self) -> bool {
        self.text_shown
    }

    /// How the last one ended that was tried on its page.
    #[must_use]
    pub fn tried(&self) -> Option<&Tried> {
        self.tried.as_ref()
    }

    /// The one that is being made.
    #[must_use]
    pub fn draft(&self) -> Option<&Draft> {
        self.draft.as_ref()
    }

    /// Taking some from a file.
    #[must_use]
    pub fn importing(&self) -> Option<&Import> {
        self.import.as_ref()
    }

    /// What became of a file or a change of the list.
    #[must_use]
    pub fn note(&self) -> Option<&Note> {
        self.note.as_ref()
    }

    /// The installed programs.
    #[must_use]
    pub fn programs(&self) -> &Programs {
        &self.programs
    }

    /// The action that was just made for this button.
    #[must_use]
    pub fn offered(&self, device: DeviceId, position: KeyPosition) -> Option<&str> {
        let (d, p, name) = self.offered.as_ref()?;
        ((*d, *p) == (device, position)).then_some(name)
    }

    /// The action that is being given to a button, or that no key was given for.
    #[must_use]
    pub fn giving(&self) -> Option<&Giving> {
        self.giving.as_ref()
    }

    /// How typing, or using the mouse, stands on this system; `None` before it was looked at.
    #[must_use]
    pub fn leave_of(&self, of: Use) -> Option<Leave> {
        match of {
            Use::Keys => self.leave,
            Use::Pointer => self.mouse_leave,
        }
    }

    /// Whether the person is being asked for this leave.
    #[must_use]
    pub fn asks_for_leave(&self, of: Use) -> bool {
        self.asking.is_some() && self.asked_use == of
    }

    /// Whether they were asked for it and did not give it.
    #[must_use]
    pub fn was_denied(&self, of: Use) -> bool {
        self.denied && self.asked_use == of
    }

    /// Changes the library, when it can be kept, and has it written.
    pub(crate) fn change<T>(&mut self, change: impl FnOnce(&mut Library) -> T) -> Option<T> {
        if self.kept != Kept::Ready {
            return None;
        }
        let before = self.library.clone();
        let out = change(&mut self.library);
        if self.library != before {
            self.save();
        }
        Some(out)
    }

    /// Has the library written. Without a disk there is nothing to wait for.
    pub(crate) fn save(&mut self) {
        if self.ask(Job::Save(Box::new(self.library.clone()))) {
            self.saving = self.saving.saturating_add(1);
        } else if self.disk.is_some() {
            self.unsaved = true;
            self.note = Some(Note::NotSaved);
        }
    }

    /// Whether what is here is on the disk.
    pub(crate) fn is_saved(&self) -> Saved {
        match (self.saving, self.unsaved) {
            (0, false) => Saved::Yes,
            (0, true) => Saved::No,
            (_, true | false) => Saved::Waits,
        }
    }

    /// Notes what a device does with its buttons now.
    pub(crate) fn see(&mut self, seen: Seen) {
        if self.places.see(seen) {
            self.ask(Job::SavePlaces(Box::new(self.places.clone())));
        }
    }

    /// Looks for the keys in the copies.
    pub(crate) fn look_at_copies(&mut self) {
        self.copies = (!self.ask(Job::Copies)).then(BTreeSet::new);
    }

    /// The action whose key another program had, once it got another.
    #[must_use]
    pub fn moved(&self, name: &str) -> Option<&Moved> {
        self.moved.as_ref().filter(|m| m.name == name)
    }

    /// Writes the file for others into the Downloads folder.
    pub(crate) fn export(&mut self, day: String) {
        self.note = None;
        if !self.ask(Job::Export(day, Box::new(self.library.clone()))) {
            self.note = Some(Note::NotExported);
        }
    }

    /// Looks for files to take, for the page that opens.
    pub(crate) fn look(&mut self) {
        self.import = Some(if self.ask(Job::Look) {
            Import::Looking
        } else {
            Import::Choose(Vec::new())
        });
    }

    /// Reads one of them.
    pub(crate) fn take(&mut self, name: String) {
        if self.ask(Job::Take(name)) {
            self.import = Some(Import::Reading);
        }
    }

    /// Reads a file that was dropped on the page.
    pub(crate) fn take_path(&mut self, path: PathBuf) {
        if self.ask(Job::TakePath(path)) {
            self.import = Some(Import::Reading);
        }
    }

    /// Takes an action of the file that is shown, or leaves it out.
    pub(crate) fn toggle(&mut self, at: usize) {
        if let Some(Import::Shown(_, wanted)) = &mut self.import
            && !wanted.remove(&at)
        {
            wanted.insert(at);
        }
    }

    /// Takes what the person chose of the file. Whether the page is done.
    pub(crate) fn take_shown(&mut self) -> bool {
        let Some(Import::Shown(incoming, wanted)) = self.import.take() else {
            return false;
        };
        match self.change(|mine| mine.take_in(&incoming, &|at| wanted.contains(&at))) {
            Some(Ok(taken)) => {
                self.note = Some(Note::Imported(taken));
                true
            }
            Some(Err(why)) => {
                let number = incoming.actions.len();
                let refused = FileError::Action { number, why };
                self.import = Some(Import::Refused(refused.into()));
                false
            }
            None => true,
        }
    }

    /// Looks which files that are opened are programs. One on another computer is not looked at.
    pub(crate) fn look_at_files<'a>(&self, all: impl Iterator<Item = &'a Does>) {
        let file = |does: &Does| match does {
            Does::Open(Open::File(path)) => Some(path.reveal().to_owned()),
            Does::Open(Open::Installed { .. } | Open::Program { .. } | Open::Web(_))
            | Does::Text(_)
            | Does::Keys(_)
            | Does::Mouse(_)
            | Does::Scene(_) => None,
        };
        let files: Vec<String> = all.filter_map(file).collect();
        if !files.is_empty() {
            self.ask(Job::Runs(files));
        }
    }

    /// Whether opening this file runs it, as far as it was looked at.
    #[must_use]
    pub fn runs(&self, file: &str) -> bool {
        actions::is_a_program(file) || self.runs.contains(file)
    }

    /// Looks whether the program of the draft is there. Not on another computer: that would sign in there, and the action can be
    /// one from a file.
    pub(crate) fn seek_program(&mut self) {
        let Some(draft) = &self.draft else { return };
        let program = draft.program.trim();
        if actions::is_on_a_network(program) {
            return;
        }
        let known = draft.found.as_ref().is_some_and(|(p, _)| p == program);
        if draft.kind == Kind::Program && !program.is_empty() && !known {
            self.ask(Job::Find(program.to_owned()));
        }
    }

    /// Reads the installed programs, for a page that lists them. Each time it is opened: one can have been added since.
    pub(crate) fn look_for_programs(&mut self) {
        if self.programs == Programs::Reading {
            return;
        }
        if matches!(self.programs, Programs::There(_)) {
            self.ask(Job::Programs);
        } else if self.ask(Job::Programs) {
            self.programs = Programs::Reading;
        } else {
            self.programs = Programs::None(NoList::Nothing);
        }
    }

    /// Has the person choose a file in the system's window. That takes as long as they do, so it has a thread of its own.
    pub(crate) fn choose_file(&mut self) {
        let Some(disk) = self.disk.as_ref().filter(|_| self.choosing.is_none()) else {
            return;
        };
        let wake = disk.repaint.clone();
        let (tx, answer) = channel();
        let thread = std::thread::Builder::new().name("dc-choose".to_owned());
        let spawned = thread.spawn(move || {
            let _ = tx.send(actions::choose_file().ok().flatten());
            wake();
        });
        self.choosing = spawned.is_ok().then_some(answer);
    }

    /// Whether the person is choosing a file.
    #[must_use]
    pub fn chooses_file(&self) -> bool {
        self.choosing.is_some()
    }

    /// Forgets the leave to type.
    pub(crate) fn take_leave_back(&mut self) {
        // One that is starting would keep a new leave.
        if let Some(done) = &self.done {
            done.playing.stop();
        }
        self.denied = false;
        let Some(disk) = self.disk.as_ref().filter(|_| self.taking_back.is_none()) else {
            return;
        };
        let (dir, wake) = (disk.dir.clone(), disk.repaint.clone());
        let enough = Arc::new(AtomicBool::new(false));
        let theirs = Arc::clone(&enough);
        let (tx, done) = channel();
        // It can wait for `dcx`, so it has a thread of its own: nothing else waits for that, also not the end of the app.
        let thread = std::thread::Builder::new().name("dc-take-back".to_owned());
        let spawned = thread.spawn(move || {
            actions::forget(&dir, &theirs);
            let _ = tx.send(());
            wake();
        });
        if let Err(error) = spawned {
            tracing::warn!(kind = ?error.kind(), "the leave to type was not taken back");
        }
        self.taking_back = Some(TakingBack { enough, done });
        self.look_at_leave();
    }

    /// Looks how typing stands, for a page that shows it. While the person is being asked it is left alone.
    pub(crate) fn look_at_leave(&mut self) {
        if self.asking.is_none() {
            self.ask(Job::Leave);
        }
    }

    /// Has the system ask the person for leave to type. That takes as long as they do, so it has a thread of its own.
    pub(crate) fn ask_leave(&mut self, of: Use) {
        let Some(disk) = self.disk.as_ref().filter(|_| self.asking.is_none()) else {
            return;
        };
        let (dir, wake) = (disk.dir.clone(), disk.repaint.clone());
        // The new leave is not to be taken back.
        self.taking_back = None;
        self.asked_use = of;
        let (tx, answer) = channel();
        let thread = std::thread::Builder::new().name("dc-leave".to_owned());
        let spawned = thread.spawn(move || {
            let _ = tx.send(actions::ask(&dir, of));
            wake();
        });
        self.denied = spawned.is_err();
        self.asking = spawned.is_ok().then_some(answer);
    }

    /// Starts an action that does not put a scene on. Whether it was started: one at a time.
    pub(crate) fn play(&mut self, name: &str, by_key: bool) -> bool {
        let (Some(disk), None) = (&self.disk, &self.done) else {
            return false;
        };
        let Some(action) = self.library.get(name) else {
            return false;
        };
        // This window is in front when "Try it" is clicked.
        let delay = if by_key || action.does.uses().is_none() {
            Duration::ZERO
        } else {
            SOON
        };
        let repaint = disk.repaint.clone();
        let playing = Playing::start(disk.dir.clone(), &action.does, delay, repaint);
        self.tried = None;
        self.done = playing.map(|playing| Done {
            name: action.name.clone(),
            does: action.does.clone(),
            by_key,
            playing,
        });
        self.done.is_some()
    }

    /// The pages were left: nothing of what they showed is kept.
    pub(crate) fn leave_pages(&mut self) {
        self.open = None;
        self.deleting = Deleting::No;
        self.made_for = None;
        self.text_shown = false;
        self.draft = None;
        self.import = None;
        self.note = None;
        self.tried = None;
    }

    /// Takes in what the threads did. Whether there is anything new to draw.
    pub(crate) fn poll(&mut self) -> bool {
        let mut changed = false;
        while let Some(answer) = self.disk.as_ref().map(|d| d.answers.try_recv()) {
            match answer {
                Ok(answer) => self.answered(answer),
                Err(TryRecvError::Empty | TryRecvError::Disconnected) => break,
            }
            changed = true;
        }
        match self.choosing.as_ref().map(Receiver::try_recv) {
            None | Some(Err(TryRecvError::Empty)) => {}
            Some(answer) => {
                self.choosing = None;
                let path = answer.ok().flatten();
                let path = path.and_then(|p| p.into_os_string().into_string().ok());
                if let (Some(path), Some(draft)) = (path, &mut self.draft) {
                    draft.file = path;
                }
                changed = true;
            }
        }
        let done = |t: &TakingBack| t.done.try_recv() != Err(TryRecvError::Empty);
        if self.taking_back.as_ref().is_some_and(done) {
            self.taking_back = None;
            self.look_at_leave();
        }
        let asked = self.asking.as_ref().map(Receiver::try_recv);
        match asked {
            None | Some(Err(TryRecvError::Empty)) => {}
            Some(answer) => {
                self.asking = None;
                self.denied = !matches!(answer, Ok(Ok(())));
                self.look_at_leave();
                changed = true;
            }
        }
        changed
    }

    fn answered(&mut self, answer: Answer) {
        match answer {
            Answer::Loaded(Ok(library)) => {
                self.library = library;
                self.kept = Kept::Ready;
            }
            Answer::Loaded(Err(_)) => self.kept = Kept::Failed,
            Answer::Saved(true) => {
                self.saving = self.saving.saturating_sub(1);
                self.unsaved = false;
                if self.note == Some(Note::NotSaved) {
                    self.note = None;
                }
            }
            Answer::Saved(false) => {
                self.saving = self.saving.saturating_sub(1);
                self.unsaved = true;
                self.note = Some(Note::NotSaved);
            }
            Answer::Places(older) => self.places.add_older(older),
            Answer::PlacesSaved => {}
            Answer::Copies(keys) => self.copies = Some(keys),
            Answer::Runs(files) => self.runs.extend(files),
            Answer::Exported(name) => {
                self.note = Some(name.map_or(Note::NotExported, Note::Exported));
            }
            // The page may have been left since.
            Answer::Found(files) => {
                if self.import == Some(Import::Looking) {
                    self.import = Some(Import::Choose(files));
                }
            }
            Answer::Taken(result) => {
                if self.import == Some(Import::Reading) {
                    if let Ok(library) = &result {
                        self.look_at_files(library.actions.iter().map(|a| &a.does));
                    }
                    self.import = Some(match result {
                        // The person reads each before taking it: none is chosen in advance.
                        Ok(library) => Import::Shown(Box::new(library), BTreeSet::new()),
                        Err(error) => Import::Refused(error),
                    });
                }
            }
            Answer::Program(program, there) => {
                if let Some(draft) = &mut self.draft {
                    draft.found = Some((program, there));
                }
            }
            Answer::Programs(programs) => self.programs = programs,
            Answer::Leave(leave, mouse) => {
                (self.leave, self.mouse_leave) = (Some(leave), Some(mouse));
                if self.leave_of(self.asked_use) == Some(Leave::Given) {
                    self.denied = false;
                }
            }
        }
    }
}

/// The parts of the hub a test sets.
#[cfg(feature = "test-seams")]
#[expect(missing_docs, reason = "the fields of the hub")]
pub struct Shown<'a> {
    pub kept: &'a mut Kept,
    pub leave: &'a mut Option<Leave>,
    pub mouse_leave: &'a mut Option<Leave>,
    pub denied: &'a mut bool,
    pub draft: &'a mut Option<Draft>,
    pub import: &'a mut Option<Import>,
    pub note: &'a mut Option<Note>,
    pub tried: &'a mut Option<Tried>,
    pub giving: &'a mut Option<Giving>,
    pub deleting: &'a mut Deleting,
    pub programs: &'a mut Programs,
    pub offered: &'a mut Option<(DeviceId, KeyPosition, String)>,
    pub asks_key: &'a mut bool,
    pub done: &'a mut Option<Done>,
    pub library: &'a mut Library,
    pub places: &'a mut Places,
    pub moved: &'a mut Option<Moved>,
}

impl Drop for Disk {
    fn drop(&mut self) {
        self.jobs = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stroke(usage: u8) -> KeyStroke {
        KeyStroke::new(0, usage).unwrap()
    }

    #[test]
    fn keys_are_recorded_only_while_it_records_and_with_their_waits() {
        let began = Instant::now();
        let at = |ms| began.checked_add(Duration::from_millis(ms)).unwrap();
        let mut draft = Draft::default();
        draft.record(stroke(4), at(0));
        assert_eq!(draft.keys.steps, []);
        draft.recording = Some(Recording::default());
        for (usage, ms) in [(4, 0), (5, 10), (6, 247), (7, 60_000)] {
            draft.record(stroke(usage), at(ms));
        }
        let waits: Vec<u32> = draft.keys.steps.iter().map(|s| s.wait_ms).collect();
        assert_eq!(waits, [50, 230, MAX_WAIT_MS, 50]);
        draft.recording = None;
        draft.record(stroke(8), at(60_100));
        assert_eq!(draft.keys.steps.len(), 4);
    }

    #[test]
    fn recording_ends_at_the_most_keys() {
        let mut draft = Draft {
            recording: Some(Recording::default()),
            ..Draft::default()
        };
        for _ in 0..MAX_KEYS + 5 {
            draft.record(stroke(4), Instant::now());
        }
        assert_eq!((draft.keys.steps.len(), draft.recording), (MAX_KEYS, None));
    }

    #[test]
    fn a_draft_of_an_action_does_the_same() {
        let keys = Sequence {
            steps: vec![Step {
                key: stroke(4),
                wait_ms: 70,
            }],
            times: 3,
        };
        let private = |t: &str| Private::new(t.to_owned());
        for does in [
            Does::Open(Open::Program {
                program: private("nautilus"),
                args: vec![private("a b")],
            }),
            Does::Open(Open::File(private("/a"))),
            Does::Open(Open::Web(private("https://example.org"))),
            Does::Text(private(" a\n")),
            Does::Keys(keys),
            Does::Scene("Office".to_owned()),
            Does::Mouse(PointerWork::Click(ClickButton::Right, 2)),
            Does::Mouse(PointerWork::Wheel(WheelWay::Left, 20)),
            Does::Mouse(PointerWork::Move {
                right: -120,
                down: 7,
            }),
        ] {
            let mut library = Library::default();
            library.keep(None, "A", does.clone()).unwrap();
            let draft = Draft::of(library.get("A").unwrap());
            assert_eq!(draft.does(), does);
            assert_eq!(draft.limit(&library), None);
        }
    }

    /// The action that is edited can come from a file, and Windows signs in at a computer whose path is looked at.
    #[test]
    fn a_program_on_another_computer_is_not_looked_for() {
        let dir = tempfile::tempdir().unwrap();
        let looked_for = |program: &str| {
            let repaint: Repaint = std::sync::Arc::new(|| {});
            let mut hub = ActionHub::start(dir.path().into(), || None, repaint);
            hub.draft = Some(Draft {
                kind: Kind::Program,
                program: program.to_owned(),
                ..Draft::default()
            });
            hub.seek_program();
            // The thread does one after the other, so this is answered last.
            hub.look_at_copies();
            let began = Instant::now();
            while hub.copies.is_none() && began.elapsed() < Duration::from_mins(2) {
                hub.poll();
                std::thread::sleep(Duration::from_millis(2));
            }
            assert!(hub.copies.is_some());
            hub.draft.unwrap().found.is_some()
        };
        assert!(looked_for("/no/such/program"));
        assert!(!looked_for("\\\\server\\tool.exe") && !looked_for("//server/tool"));
    }

    /// `dcx` types something long while the person clicks "Take back", changes an action and quits.
    #[test]
    fn taking_the_leave_back_holds_up_neither_a_change_nor_the_end() {
        let dir = tempfile::tempdir().unwrap();
        actions::save(dir.path(), &Library::default()).unwrap();
        let lock = std::fs::File::create(dir.path().join("actions.lock")).unwrap();
        lock.lock().unwrap();
        let repaint: Repaint = std::sync::Arc::new(|| {});
        let (done, ended) = channel();
        let folder = dir.path().to_path_buf();
        std::thread::spawn(move || {
            let mut hub = ActionHub::start(folder, || None, repaint);
            while *hub.kept() == Kept::Reading {
                hub.poll();
                std::thread::yield_now();
            }
            hub.take_leave_back();
            let does = Does::Text(Private::new("Hello".to_owned()));
            hub.change(|l| l.keep(None, "A", does));
            drop(hub);
            let _ = done.send(());
        });
        // The lock is held all the time: waiting for it would never end.
        let ended = ended.recv_timeout(Duration::from_secs(60));
        assert_eq!(ended, Ok(()));
        assert_eq!(actions::load(dir.path()).unwrap().actions.len(), 1);
        drop(lock);
    }

    /// Reading, a change, and reading it again, through the thread.
    #[test]
    fn what_is_kept_is_there_at_the_next_start() {
        let dir = tempfile::tempdir().unwrap();
        let start = || {
            let repaint: Repaint = std::sync::Arc::new(|| {});
            let mut hub = ActionHub::start(dir.path().into(), || None, repaint);
            let began = Instant::now();
            while *hub.kept() == Kept::Reading && began.elapsed() < Duration::from_mins(2) {
                hub.poll();
                std::thread::sleep(Duration::from_millis(2));
            }
            hub
        };
        let mut hub = start();
        let does = Does::Text(Private::new("Hello".to_owned()));
        assert_eq!(hub.change(|l| l.keep(None, "A", does)), Some(Ok(())));
        drop(hub);
        assert_eq!(start().library().actions.len(), 1);
        // One that cannot be read is never written over.
        let file = dir.path().join(actions::FILE);
        std::fs::write(&file, "{").unwrap();
        let mut hub = start();
        assert_eq!(*hub.kept(), Kept::Failed);
        assert_eq!(hub.change(|l| l.remove("A")), None);
        drop(hub);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "{");
    }
}
