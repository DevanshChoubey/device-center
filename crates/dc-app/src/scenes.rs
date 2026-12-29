//! Scenes as the app holds them (design/mock/profiles.js): what is kept, what the pages show, and the scene that is
//! being put on.
//!
//! What a scene is, its file and its rules are `dc_api::scenes`. This keeps the library in memory and has a thread of
//! its own read and write it, so the window never waits for the disk. A file that could not be read is never written
//! over: then nothing can be kept, and the page says so. The devices are asked by `core::scenes`.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::thread::JoinHandle;

use dc_api::Repaint;
use dc_api::desktop::games::{InstalledGame, installed};
use dc_api::desktop::programs::NoList;
use dc_api::input_devices::InputSetting;
use dc_api::scenes::{
    self, FileError, Found, Group, Held, Item, Library, Part, Place, Run, Scene, Sign, StoreError,
};
use dc_core::{DeviceId, Timestamp};

/// The page of the scenes that is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ScenesPage {
    /// All of them.
    List,
    /// The one that was clicked.
    One,
    /// A new one, or one that is set again.
    New,
    /// Taking some from a file.
    Import,
    /// The games.
    Games,
    /// Adding a game: which one.
    PickGame,
    /// The same, by starting it once.
    StartGame,
    /// The game that was clicked.
    Game,
}

/// Whether the scenes are there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kept {
    /// They are being read.
    Reading,
    /// They are.
    Ready,
    /// They could not be read. The file is left as it is.
    Failed(StoreError),
}

/// What became of a scene, a file or a change of the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Note {
    /// The file is in the Downloads folder under this name; so many devices are not in it, for want of a model.
    Exported(String, usize),
    /// It could not be written there.
    NotExported,
    /// So many were taken from a file.
    Imported(usize),
    /// The list could not be written: it is only in memory.
    NotSaved,
}

/// How the last scene ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ended {
    /// How each setting ended.
    pub run: Run,
    /// When.
    pub at: Timestamp,
}

/// A scene that is being made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Draft {
    /// What kind it is.
    pub group: Group,
    /// Its name so far.
    pub name: String,
    /// What the person chose, by device and title.
    pub chosen: BTreeSet<(DeviceId, String)>,
    /// The scene it replaces, when one is set again.
    pub again: Option<String>,
    /// The game it is for, in [`Group::Games`].
    pub game: Option<Sign>,
    /// Why it was not kept.
    pub refused: Option<FileError>,
}

impl Draft {
    /// What `place` can give to it.
    pub fn offered<'a>(&self, place: &'a Place) -> Vec<&'a Found> {
        match self.group {
            Group::Scenes => place.found.iter().collect(),
            Group::Games => {
                // The steps would come and go with the one in use: where a device tells both, a game has the resolution.
                let dpi = place.found.iter().any(|f| f.now.as_ref().is_ok_and(is_dpi));
                let all = place.found.iter();
                all.filter(|f| !(dpi && f.now.as_ref().is_ok_and(is_stages)))
                    .collect()
            }
            Group::Keys => place.keys.iter().collect(),
            Group::Equalizers => {
                let all = place.found.iter();
                all.filter(|f| f.now.as_ref().is_ok_and(Item::is_equalizer))
                    .collect()
            }
        }
    }

    /// The scene of what was chosen, as the devices say it now: a value that is gone since is not in it.
    pub fn scene(&self, places: &[Place]) -> Scene {
        let mut scene = Scene::new(self.name.trim().to_owned());
        scene.game.clone_from(&self.game);
        for place in places {
            let chosen = |f: &&&Found| self.chosen.contains(&(place.id, f.title.clone()));
            let items: Vec<Item> = self
                .offered(place)
                .iter()
                .filter(chosen)
                .filter(|f| self.group != Group::Games || goes_by_itself(f))
                .filter_map(|f| f.now.as_ref().ok().cloned())
                .collect();
            if !items.is_empty() {
                scene.parts.push(Part {
                    reach: place.reach,
                    model: place.model.clone(),
                    id: Some(place.id),
                    items,
                });
            }
        }
        scene
    }
}

/// Whether a game, or the program in front, may change this: the device is known not to store it.
#[must_use]
pub fn goes_by_itself(found: &Found) -> bool {
    let now = found.now.as_ref();
    now.is_ok_and(|item| item.memory(found.kept(item)).by_program())
}

fn is_dpi(item: &Item) -> bool {
    matches!(item, Item::Input(InputSetting::Dpi(_)))
}

fn is_stages(item: &Item) -> bool {
    matches!(item, Item::Input(InputSetting::DpiStages(_)))
}

/// Whether it chooses a profile of the device, which brings its own values for the rest.
#[must_use]
pub fn is_profile(item: &Item) -> bool {
    matches!(item, Item::Input(InputSetting::Profile(_)))
}

/// Taking scenes from a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Import {
    /// The files in the Downloads folder are being looked for.
    Looking,
    /// These are there; none is chosen yet.
    Choose(Vec<String>),
    /// One is being read.
    Reading,
    /// What is in it, and which of it the person left out.
    Shown(Box<Library>, BTreeSet<(Group, String)>),
    /// It was refused.
    Refused(StoreError),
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
    /// The values from before a game.
    Hold(Option<Held>),
    /// The lights from before the screen went off.
    HoldDark(Option<Held>),
    Games,
}

enum Done {
    /// The scenes, and what is held of a game and of the lights.
    Loaded(Result<Library, StoreError>, [Option<Held>; 2]),
    Held(bool),
    HeldDark(bool),
    Games(Result<Vec<InstalledGame>, NoList>),
    Saved(bool),
    Exported(Option<String>),
    Found(Vec<String>),
    Taken(Result<Library, StoreError>),
}

/// The thread that reads and writes. Dropping it writes what waits and ends it.
struct Disk {
    jobs: Option<Sender<Job>>,
    done: Receiver<Done>,
    thread: Option<JoinHandle<()>>,
}

/// What the disk held of a game; nothing, when none was on.
#[derive(Debug)]
pub(crate) struct OnDisk(pub(crate) Option<Held>);

/// The scenes of this person.
pub struct SceneHub {
    disk: Option<Disk>,
    kept: Kept,
    library: Library,
    /// The set whose page is open.
    pub(crate) open: Option<(Group, String)>,
    /// "Delete …?" is asked on its page.
    pub(crate) deleting: bool,
    /// The scene that the next program in front is added to.
    pub(crate) adding: Option<String>,
    pub(crate) draft: Option<Draft>,
    /// A new game whose page was left, as to set a device the way it is to be in the game.
    pub(crate) waiting: Option<Draft>,
    pub(crate) import: Option<Import>,
    pub(crate) note: Option<Note>,
    pub(crate) run: Option<Run>,
    pub(crate) ended: Option<Ended>,
    /// What the disk held of a game when the app started, once.
    held: Option<OnDisk>,
    /// How the writings of what is held ended, in order.
    holds: Vec<bool>,
    /// The same two for the lights that go off with the screen.
    dark: Option<OnDisk>,
    dark_holds: Vec<bool>,
    /// The games that are installed, once they were looked for.
    games: Option<Result<Vec<InstalledGame>, NoList>>,
    /// The scene the tray's lines stand for, by number; a number is never given to another name.
    names: Vec<String>,
}

impl Default for SceneHub {
    /// Without a disk: a replay, and the tests that give none. What is made is kept while the app runs.
    fn default() -> Self {
        Self {
            disk: None,
            kept: Kept::Ready,
            library: Library::default(),
            open: None,
            deleting: false,
            adding: None,
            draft: None,
            waiting: None,
            import: None,
            note: None,
            run: None,
            ended: None,
            held: Some(OnDisk(None)),
            holds: Vec::new(),
            dark: Some(OnDisk(None)),
            dark_holds: Vec::new(),
            games: None,
            names: Vec::new(),
        }
    }
}

fn work(dir: &std::path::Path, downloads: Downloads, job: Job) -> Done {
    let kind = |e: &StoreError| match e {
        StoreError::Io(kind) => tracing::warn!(?kind, "the scenes were not read or written"),
        StoreError::File(_) => tracing::warn!("a file of scenes was not taken"),
    };
    match job {
        Job::Load => Done::Loaded(
            scenes::load(dir).inspect_err(kind),
            [scenes::HELD_FILE, scenes::DARK_FILE].map(|file| {
                scenes::load_held(dir, file)
                    .inspect_err(kind)
                    .ok()
                    .flatten()
            }),
        ),
        Job::Hold(held) => {
            let kept = scenes::save_held(dir, scenes::HELD_FILE, held.as_ref());
            Done::Held(kept.inspect_err(kind).is_ok())
        }
        Job::HoldDark(held) => {
            let kept = scenes::save_held(dir, scenes::DARK_FILE, held.as_ref());
            Done::HeldDark(kept.inspect_err(kind).is_ok())
        }
        Job::Games => Done::Games(installed()),
        Job::Save(library) => Done::Saved(scenes::save(dir, &library).inspect_err(kind).is_ok()),
        Job::Export(day, library) => Done::Exported(downloads().and_then(|to| {
            scenes::export_into(&to, &day, &library)
                .inspect_err(kind)
                .ok()
        })),
        Job::Look => {
            Done::Found(downloads().map_or_else(Vec::new, |d| files_in(&d, "device-center-scenes")))
        }
        Job::Take(name) => {
            let gone = StoreError::Io(std::io::ErrorKind::NotFound);
            let file = downloads().map(|d| d.join(name));
            Done::Taken(file.map_or(Err(gone), |f| scenes::import(&f)))
        }
        Job::TakePath(path) => Done::Taken(scenes::import(&path)),
    }
}

/// The files in `folder` whose name begins with `start`, the newest name first; at most ten.
pub(crate) fn files_in(folder: &std::path::Path, start: &str) -> Vec<String> {
    let ours = |name: &String| {
        let name = name.to_lowercase();
        let ends = std::path::Path::new(&name).extension();
        name.starts_with(start) && ends.is_some_and(|e| e == "json")
    };
    let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
    let names = entries.filter_map(|e| e.file_name().into_string().ok());
    let mut all: Vec<String> = names.filter(ours).collect();
    all.sort_unstable_by(|a, b| b.cmp(a));
    all.truncate(10);
    all
}

impl SceneHub {
    /// The scenes kept in `dir`, read at once on a thread of their own. `downloads` finds the folder files go to and
    /// come from.
    #[must_use]
    pub fn start(dir: PathBuf, downloads: Downloads, repaint: Repaint) -> Self {
        let (jobs, inbox) = channel::<Job>();
        let (tx, done) = channel();
        let thread = std::thread::Builder::new()
            .name("dc-scenes".to_owned())
            .spawn(move || {
                for job in inbox {
                    // The app is gone when this fails; what waits is still written.
                    let _ = tx.send(work(&dir, downloads, job));
                    repaint();
                }
            });
        let Ok(thread) = thread else {
            return Self {
                kept: Kept::Failed(StoreError::Io(std::io::ErrorKind::Other)),
                ..Self::default()
            };
        };
        let _ = jobs.send(Job::Load);
        Self {
            disk: Some(Disk {
                jobs: Some(jobs),
                done,
                thread: Some(thread),
            }),
            kept: Kept::Reading,
            held: None,
            dark: None,
            ..Self::default()
        }
    }

    /// The hub with these scenes and no disk (tests).
    #[cfg(any(test, feature = "test-seams"))]
    #[must_use]
    pub fn with(library: Library) -> Self {
        Self {
            library,
            ..Self::default()
        }
    }

    /// Shows this step of an import (tests).
    #[cfg(feature = "test-seams")]
    pub fn show_import(&mut self, import: Import) {
        self.import = Some(import);
    }

    fn ask(&self, job: Job) -> bool {
        let jobs = self.disk.as_ref().and_then(|d| d.jobs.as_ref());
        jobs.is_some_and(|j| j.send(job).is_ok())
    }

    /// Whether the scenes are there.
    #[must_use]
    pub fn kept(&self) -> &Kept {
        &self.kept
    }

    /// The scenes, sets of keys and equalizers.
    #[must_use]
    pub fn library(&self) -> &Library {
        &self.library
    }

    /// The scene that is being put on.
    #[must_use]
    pub fn running(&self) -> Option<&Run> {
        self.run.as_ref()
    }

    /// Whether the person puts one on now, so that another has to wait. One that a program puts on gives way.
    #[must_use]
    pub fn put_on_by_hand(&self) -> bool {
        self.run
            .as_ref()
            .is_some_and(|r| r.by() == scenes::By::Hand)
    }

    /// How the last one ended.
    #[must_use]
    pub fn ended(&self) -> Option<&Ended> {
        self.ended.as_ref()
    }

    /// What became of the last file.
    #[must_use]
    pub fn note(&self) -> Option<&Note> {
        self.note.as_ref()
    }

    /// The set whose page is open.
    #[must_use]
    pub fn opened(&self) -> Option<(Group, &Scene)> {
        let (group, name) = self.open.as_ref()?;
        self.library.get(*group, name).map(|s| (*group, s))
    }

    /// Whether its page asks "Delete?".
    #[must_use]
    pub fn asks_to_delete(&self) -> bool {
        self.deleting
    }

    /// Whether the next program in front is added to the open scene.
    #[must_use]
    pub fn adds_program(&self) -> bool {
        self.adding.is_some()
    }

    /// The scene that is being made.
    #[must_use]
    pub fn draft(&self) -> Option<&Draft> {
        self.draft.as_ref()
    }

    /// How far an import is.
    #[must_use]
    pub fn importing(&self) -> Option<&Import> {
        self.import.as_ref()
    }

    /// Changes the library, when it can be kept, and has it written.
    pub(crate) fn change<T>(&mut self, change: impl FnOnce(&mut Library) -> T) -> Option<T> {
        if self.kept != Kept::Ready {
            return None;
        }
        let before = self.library.clone();
        let out = change(&mut self.library);
        if self.library != before {
            self.ask(Job::Save(Box::new(self.library.clone())));
        }
        Some(out)
    }

    /// What the disk held of a game when the app started, once.
    pub(crate) fn take_held(&mut self) -> Option<OnDisk> {
        self.held.take()
    }

    /// Has the values from before a game written. How that ended is in [`Self::take_holds`].
    pub(crate) fn hold(&mut self, held: Option<Held>) {
        if self.disk.is_none() {
            // As the scenes then: kept while the app runs.
            self.holds.push(true);
        } else if !self.ask(Job::Hold(held)) {
            self.holds.push(false);
        }
    }

    pub(crate) fn take_holds(&mut self) -> Vec<bool> {
        std::mem::take(&mut self.holds)
    }

    /// What the disk held of the lights when the app started, once.
    pub(crate) fn take_dark(&mut self) -> Option<OnDisk> {
        self.dark.take()
    }

    /// Has the lights from before the screen went off written. How that ended is in [`Self::take_dark_holds`].
    pub(crate) fn hold_dark(&mut self, held: Option<Held>) {
        if self.disk.is_none() {
            self.dark_holds.push(true);
        } else if !self.ask(Job::HoldDark(held)) {
            self.dark_holds.push(false);
        }
    }

    pub(crate) fn take_dark_holds(&mut self) -> Vec<bool> {
        std::mem::take(&mut self.dark_holds)
    }

    /// Has the installed games looked for.
    pub(crate) fn find_games(&mut self) {
        self.games = None;
        if !self.ask(Job::Games) {
            self.games = Some(Err(NoList::Nothing));
        }
    }

    /// The installed games; `None` while they are looked for.
    #[must_use]
    pub fn found_games(&self) -> Option<&Result<Vec<InstalledGame>, NoList>> {
        self.games.as_ref()
    }

    /// Shows these as the installed games (tests).
    #[cfg(feature = "test-seams")]
    pub fn show_games(&mut self, games: Option<Result<Vec<InstalledGame>, NoList>>) {
        self.games = games;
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

    /// Takes what is shown, but for what the person left out. Whether the page is done.
    pub(crate) fn take_shown(&mut self) -> bool {
        let Some(Import::Shown(incoming, left)) = self.import.take() else {
            return false;
        };
        let wanted = |group, name: &str| !left.contains(&(group, name.to_owned()));
        match self.change(|mine| mine.take_in(&incoming, &wanted)) {
            Some(Ok(taken)) => {
                self.note = Some(Note::Imported(taken));
                true
            }
            Some(Err(error)) => {
                self.import = Some(Import::Refused(error.into()));
                false
            }
            None => true,
        }
    }

    /// Leaves out a set of the file that is shown, or takes it again.
    pub(crate) fn toggle(&mut self, group: Group, name: &str) {
        if let Some(Import::Shown(_, left)) = &mut self.import {
            let key = (group, name.to_owned());
            if !left.remove(&key) {
                left.insert(key);
            }
        }
    }

    /// The pages were left, the last one with a new scene or game when `new`: nothing of what they showed is kept but a new game.
    pub(crate) fn leave(&mut self, new: bool) {
        self.open = None;
        self.deleting = false;
        let game = |d: &Draft| new && d.group == Group::Games && d.again.is_none();
        let draft = self.draft.take().filter(game);
        self.waiting = draft.or(self.waiting.take());
        self.import = None;
        self.note = None;
    }

    /// The number the tray knows this scene by.
    pub(crate) fn number(&mut self, name: &str) -> u32 {
        let at = self.names.iter().position(|n| n == name);
        let at = at.unwrap_or_else(|| {
            self.names.push(name.to_owned());
            self.names.len().saturating_sub(1)
        });
        u32::try_from(at).unwrap_or(u32::MAX)
    }

    /// The scene with this number, if it is still there.
    pub(crate) fn numbered(&self, number: u32) -> Option<String> {
        let name = self.names.get(usize::try_from(number).ok()?)?;
        self.library
            .get(Group::Scenes, name)
            .map(|s| s.name.clone())
    }

    /// Takes in what the thread did. Whether there is anything new to draw.
    pub(crate) fn poll(&mut self) -> bool {
        let mut changed = false;
        while let Some(done) = self.disk.as_ref().map(|d| d.done.try_recv()) {
            match done {
                Ok(done) => self.done(done),
                Err(TryRecvError::Empty | TryRecvError::Disconnected) => break,
            }
            changed = true;
        }
        changed
    }

    fn done(&mut self, done: Done) {
        match done {
            Done::Loaded(library, held) => {
                let [game, dark] = held;
                self.held = Some(OnDisk(game));
                self.dark = Some(OnDisk(dark));
                match library {
                    Ok(library) => {
                        self.library = library;
                        self.kept = Kept::Ready;
                    }
                    Err(error) => self.kept = Kept::Failed(error),
                }
            }
            Done::Held(kept) => self.holds.push(kept),
            Done::HeldDark(kept) => self.dark_holds.push(kept),
            Done::Games(found) => self.games = Some(found),
            Done::Saved(true) => {
                if self.note == Some(Note::NotSaved) {
                    self.note = None;
                }
            }
            Done::Saved(false) => self.note = Some(Note::NotSaved),
            Done::Exported(name) => {
                let left = self.library.not_exported();
                self.note = Some(name.map_or(Note::NotExported, |n| Note::Exported(n, left)));
            }
            // The page may have been left since.
            Done::Found(files) => {
                if self.import == Some(Import::Looking) {
                    self.import = Some(Import::Choose(files));
                }
            }
            Done::Taken(result) => {
                if self.import == Some(Import::Reading) {
                    self.import = Some(match result {
                        Ok(library) => Import::Shown(Box::new(library), BTreeSet::new()),
                        Err(error) => Import::Refused(error),
                    });
                }
            }
        }
    }
}

impl Drop for Disk {
    fn drop(&mut self) {
        self.jobs = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
