//! "Check my device" as the app holds it (design/mock/check.js): what is checked, the report once it is there,
//! and how saving or copying it went.
//!
//! The checks themselves are `dc_api::check`'s, on the app's own connection. A report is on this computer only:
//! it is copied or written to a file when the person asks for it, and gone when its page is left.

use std::ffi::OsString;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError, sync_channel};

use dc_api::check::{Report, file_name, without_bluetooth};
use dc_api::works::{Answer as Said, Group, Told};
use dc_api::{ApiError, DeviceManager, Repaint};
use dc_core::DeviceId;

use crate::browser::{self, Opener, Opening};
use crate::input_devices::{Answer, InputHub};

/// What is checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// A device.
    Device(DeviceId),
    /// This computer's Bluetooth alone: the device is not listed.
    Computer,
}

/// How far the check is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage<'a> {
    /// Nothing was chosen yet.
    Choose,
    /// It runs.
    Running,
    /// The report is there.
    Done(&'a Report),
    /// There is no report: the app is closing.
    Stopped,
}

/// What became of the report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Note {
    /// It was copied.
    Copied,
    /// It is in the Downloads folder under this name.
    Saved(String),
    /// It could not be written there.
    NotSaved,
}

/// A check that was asked for.
struct Asked {
    target: Target,
    /// What the page calls it.
    name: String,
    /// `None` until the devices are there to ask.
    answer: Option<Answer<Report>>,
    report: Option<Result<Report, ApiError>>,
}

/// What became of the text of "Report that it works" (design/mock/report.js).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormNote {
    /// The system was asked to open the browser and has not answered.
    Opening,
    /// It took the address. Whether a window came up is not known.
    Opened,
    /// It could not open one.
    NoBrowser,
    /// The text was copied.
    Copied,
}

/// "Report that it works", as the person has filled it in.
struct Form {
    told: Told,
    note: Option<FormNote>,
    opening: Option<Opening>,
}

/// What the page of a report shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reporting<'a> {
    /// The lines to answer, the text, and what became of it.
    Form(&'a Told, Option<FormNote>),
    /// The device is a recording, so nothing it does says anything of a real one.
    Recording,
}

/// The check of the open page.
pub struct Checks {
    asked: Option<Asked>,
    /// Kept while its check is there, also when the page shows the check again.
    form: Option<Form>,
    /// Whether the page shows the form, or will once the check is over.
    reporting: bool,
    /// Whether the app plays a recording.
    recording: bool,
    opener: Opener,
    note: Option<Note>,
    saving: Option<Receiver<Option<String>>>,
    downloads: Downloads,
    repaint: Repaint,
}

/// Finds the folder a report is saved in, on the thread that saves it.
type Downloads = fn() -> Option<PathBuf>;

impl Default for Checks {
    fn default() -> Self {
        Self {
            asked: None,
            form: None,
            reporting: false,
            recording: false,
            opener: std::sync::Arc::new(|_| Err(std::io::ErrorKind::Unsupported.into())),
            note: None,
            saving: None,
            downloads: || None,
            repaint: std::sync::Arc::new(|| {}),
        }
    }
}

impl Checks {
    /// Checks that save in this person's Downloads folder and open their browser; `repaint` wakes the window.
    /// `recording` when the devices are a recording.
    #[must_use]
    pub fn on_this_computer(repaint: Repaint, recording: bool) -> Self {
        Self {
            recording,
            opener: browser::system(),
            downloads: system_downloads,
            repaint,
            ..Self::default()
        }
    }

    /// Checks that save where `downloads` says (tests).
    #[cfg(feature = "test-seams")]
    #[must_use]
    pub fn saving_in(downloads: fn() -> Option<PathBuf>) -> Self {
        Self {
            downloads,
            ..Self::default()
        }
    }

    /// Checks that open the browser this way (tests).
    #[cfg(feature = "test-seams")]
    #[must_use]
    pub fn opening_with(self, opener: Opener) -> Self {
        Self { opener, ..self }
    }

    /// Checks of a recording (tests).
    #[cfg(feature = "test-seams")]
    #[must_use]
    pub fn of_a_recording() -> Self {
        Self {
            recording: true,
            ..Self::default()
        }
    }

    /// A check that is over, with this report and note (tests).
    #[cfg(feature = "test-seams")]
    #[must_use]
    pub fn showing(report: Report, note: Option<Note>) -> Self {
        Self {
            asked: Some(Asked {
                target: Target::Computer,
                name: String::new(),
                answer: None,
                report: Some(Ok(report)),
            }),
            note,
            ..Self::default()
        }
    }

    /// How far the check is.
    #[must_use]
    pub fn stage(&self) -> Stage<'_> {
        match self.asked.as_ref().map(|a| a.report.as_ref()) {
            None => Stage::Choose,
            Some(None) => Stage::Running,
            Some(Some(Ok(report))) => Stage::Done(report),
            Some(Some(Err(_))) => Stage::Stopped,
        }
    }

    /// What the page calls the thing that is checked.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.asked.as_ref().map(|a| a.name.as_str())
    }

    /// What became of the report.
    #[must_use]
    pub fn note(&self) -> Option<&Note> {
        self.note.as_ref()
    }

    /// What the page of a report shows; `None` while the page shows the check.
    #[must_use]
    pub fn reporting(&self) -> Option<Reporting<'_>> {
        if !self.reporting || !self.can_report() {
            return None;
        }
        if self.recording {
            return Some(Reporting::Recording);
        }
        let form = self.form.as_ref()?;
        Some(Reporting::Form(&form.told, form.note))
    }

    /// Whether the check found a device a person can speak for.
    #[must_use]
    pub fn can_report(&self) -> bool {
        matches!(self.stage(), Stage::Done(report) if report.subject.is_some())
    }

    /// Shows "Report that it works", now or once the check is over; or the check again.
    pub(crate) fn report(&mut self, on: bool) {
        self.reporting = on;
        self.fill_in();
    }

    /// Makes the form, with nothing answered, once there is a check it can be made from.
    fn fill_in(&mut self) {
        if self.reporting
            && self.form.is_none()
            && let Stage::Done(report) = self.stage()
            && let Some(subject) = report.subject.clone()
        {
            self.form = Some(Form {
                told: Told::about(subject),
                note: None,
                opening: None,
            });
        }
    }

    /// Takes in what the person says of a group.
    pub(crate) fn say(&mut self, group: Group, said: Said) {
        if let Some(form) = &mut self.form {
            form.told.say(group, said);
            // The note was of another text.
            form.note = None;
            form.opening = None;
        }
    }

    /// Has the browser open the form on GitHub with the text in it. Nothing is sent by that.
    pub(crate) fn open_form(&mut self) {
        let Some(form) = &mut self.form else {
            return;
        };
        if self.recording || !form.told.says_something() || form.opening.is_some() {
            return;
        }
        let repaint = self.repaint.clone();
        form.opening = Opening::start(&self.opener, form.told.link(), repaint);
        form.note = Some(match form.opening {
            Some(_) => FormNote::Opening,
            None => FormNote::NoBrowser,
        });
    }

    /// The text of the form, to be copied; the page then says that it was.
    pub(crate) fn copy_form(&mut self) -> Option<String> {
        let form = self.form.as_mut()?;
        if self.recording || !form.told.says_something() {
            return None;
        }
        form.note = Some(FormNote::Copied);
        form.opening = None;
        Some(form.told.text())
    }

    /// Asks for a check; [`Checks::tick`] starts it. One that runs ends.
    pub(crate) fn ask(&mut self, target: Target, name: String) {
        self.leave();
        self.asked = Some(Asked {
            target,
            name,
            answer: None,
            report: None,
        });
    }

    /// Checks the same thing again.
    pub(crate) fn again(&mut self) {
        if let Some(asked) = self.asked.take() {
            let reporting = self.reporting;
            self.ask(asked.target, asked.name);
            self.reporting = reporting;
        }
    }

    /// The page was left: a check that runs ends, and the report is gone.
    pub(crate) fn leave(&mut self) {
        self.asked = None;
        self.form = None;
        self.reporting = false;
        self.note = None;
        self.saving = None;
    }

    /// The text of the report, to be copied; the page then says that it was.
    pub(crate) fn copy(&mut self) -> Option<String> {
        let Stage::Done(report) = self.stage() else {
            return None;
        };
        let text = report.text.clone();
        self.note = Some(Note::Copied);
        Some(text)
    }

    /// Writes the report into the Downloads folder on a thread of its own. `day` is today, `2026-12-23`.
    pub(crate) fn save(&mut self, day: &str) {
        let Stage::Done(report) = self.stage() else {
            return;
        };
        self.save_text(report.text.clone(), file_name(day));
    }

    /// The page says that its report was copied.
    pub(crate) fn note_copied(&mut self) {
        self.note = Some(Note::Copied);
    }

    /// Writes the report of another page as [`Self::save`] does; [`Self::note`] says how that went.
    pub(crate) fn save_text(&mut self, text: String, name: String) {
        if self.saving.is_some() {
            return;
        }
        let (downloads, repaint) = (self.downloads, self.repaint.clone());
        let (tx, saving) = sync_channel(1);
        self.note = None;
        let thread = std::thread::Builder::new()
            .name("dc-save-report".to_owned())
            .spawn(move || {
                let saved = downloads().and_then(|dir| match write_new(&dir, &name, &text) {
                    Ok(name) => Some(name),
                    Err(error) => {
                        // The kind only: the text can hold the path.
                        tracing::warn!(kind = ?error.kind(), "a report was not saved");
                        None
                    }
                });
                let _ = tx.send(saved);
                repaint();
            });
        match thread {
            Ok(_) => self.saving = Some(saving),
            Err(_) => self.note = Some(Note::NotSaved),
        }
    }

    /// Starts what was asked for once there is somebody to ask, and takes in the answers. `booting` while the
    /// devices are not there yet; `failed` is why they never will be. Whether there is anything new to draw.
    pub(crate) fn tick(
        &mut self,
        manager: Option<&DeviceManager>,
        inputs: &InputHub,
        (booting, failed): (bool, Option<&str>),
    ) -> bool {
        let mut changed = false;
        if let Some(asked) = &mut self.asked
            && asked.report.is_none()
        {
            if asked.answer.is_none() {
                asked.answer = start(asked.target, manager, inputs, failed, &self.repaint);
            }
            asked.report = match &asked.answer {
                Some(answer) => answer(),
                None if booting => None,
                None => Some(Err(ApiError::Shutdown)),
            };
            changed |= asked.report.is_some();
        }
        self.fill_in();
        if let Some(form) = &mut self.form
            && let Some(opened) = form.opening.as_ref().and_then(Opening::poll)
        {
            form.opening = None;
            form.note = Some(if opened {
                FormNote::Opened
            } else {
                FormNote::NoBrowser
            });
            changed = true;
        }
        match self.saving.as_ref().map(Receiver::try_recv) {
            None | Some(Err(TryRecvError::Empty)) => {}
            Some(Ok(saved)) => {
                self.note = Some(saved.map_or(Note::NotSaved, Note::Saved));
                self.saving = None;
                changed = true;
            }
            Some(Err(TryRecvError::Disconnected)) => {
                self.note = Some(Note::NotSaved);
                self.saving = None;
                changed = true;
            }
        }
        changed
    }
}

/// `None` while there is nobody to ask.
fn start(
    target: Target,
    manager: Option<&DeviceManager>,
    inputs: &InputHub,
    failed: Option<&str>,
    repaint: &Repaint,
) -> Option<Answer<Report>> {
    if let Target::Device(id) = target
        && let Some(answer) = inputs.check(id)
    {
        return Some(answer);
    }
    if let Some(manager) = manager {
        let ticket = match target {
            Target::Device(id) => manager.check(&id),
            Target::Computer => manager.check_bluetooth(),
        };
        return Some(Box::new(move || ticket.poll()));
    }
    // It reads files, so not here.
    let (why, repaint) = (failed?.to_owned(), repaint.clone());
    let (tx, answer) = sync_channel(1);
    let thread = std::thread::Builder::new()
        .name("dc-check".to_owned())
        .spawn(move || {
            let _ = tx.send(without_bluetooth(&why));
            repaint();
        });
    thread.ok()?;
    Some(Box::new(move || match answer.try_recv() {
        Ok(report) => Some(Ok(report)),
        Err(TryRecvError::Empty) => None,
        Err(TryRecvError::Disconnected) => Some(Err(ApiError::Shutdown)),
    }))
}

/// Writes `text` into a new file in `dir` and gives its name: `name`, or with a number when there is one.
fn write_new(dir: &Path, name: &str, text: &str) -> std::io::Result<String> {
    dc_api::ui_guard::may_block("saving a report");
    let stem = name.strip_suffix(".txt").unwrap_or(name);
    let mut last = std::io::Error::from(std::io::ErrorKind::AlreadyExists);
    for number in 1..100_u8 {
        let name = if number == 1 {
            name.to_owned()
        } else {
            format!("{stem}-{number}.txt")
        };
        match std::fs::File::create_new(dir.join(&name)) {
            Ok(mut file) => {
                file.write_all(text.as_bytes())?;
                file.sync_all()?;
                return Ok(name);
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => last = error,
            Err(error) => return Err(error),
        }
    }
    Err(last)
}

/// This person's Downloads folder. On Linux the desktop can have another one, named in a file of its own.
pub(crate) fn system_downloads() -> Option<PathBuf> {
    let var = |name: &str| std::env::var_os(name);
    let config = var("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| Some(PathBuf::from(var("HOME")?).join(".config")));
    let named = config
        .filter(|_| cfg!(target_os = "linux"))
        .and_then(|dir| std::fs::read_to_string(dir.join("user-dirs.dirs")).ok());
    downloads_from(var, named.as_deref())
}

// derived-doc: the file's form is xdg-user-dirs' `XDG_DOWNLOAD_DIR="$HOME/Downloads"`, an absolute path or one
// from `$HOME`.
fn downloads_from(
    var: impl Fn(&str) -> Option<OsString>,
    user_dirs: Option<&str>,
) -> Option<PathBuf> {
    let home = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    let home = var(home).map(PathBuf::from).filter(|p| p.is_absolute())?;
    let named = user_dirs
        .into_iter()
        .flat_map(str::lines)
        .find_map(|line| line.trim().strip_prefix("XDG_DOWNLOAD_DIR="))
        .map(|value| value.trim().trim_matches('"'))
        .and_then(|value| match value.strip_prefix("$HOME/") {
            Some(below) => Some(home.join(below)),
            None => Some(PathBuf::from(value)).filter(|p| p.is_absolute()),
        });
    Some(named.unwrap_or_else(|| home.join("Downloads")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_report_never_takes_the_place_of_another_file() {
        let dir = tempfile::tempdir().unwrap();
        let name = file_name("2026-12-23");
        assert_eq!(write_new(dir.path(), &name, "one").unwrap(), name);
        assert_eq!(
            write_new(dir.path(), &name, "two").unwrap(),
            "device-center-check-2026-12-23-2.txt"
        );
        assert_eq!(
            std::fs::read_to_string(dir.path().join(&name)).unwrap(),
            "one"
        );
        assert!(write_new(&dir.path().join("none"), &name, "three").is_err());
    }

    #[test]
    fn a_computer_whose_bluetooth_cannot_be_reached_has_a_report() {
        let mut checks = Checks::default();
        checks.ask(Target::Computer, "this computer's Bluetooth".to_owned());
        assert!(!checks.tick(None, &InputHub::default(), (true, None)));
        assert_eq!(checks.stage(), Stage::Running, "the app still starts");
        let why = Some("device-center could not start: no bus");
        let began = std::time::Instant::now();
        while !checks.tick(None, &InputHub::default(), (false, why)) {
            assert!(began.elapsed() < std::time::Duration::from_secs(10));
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        let Stage::Done(report) = checks.stage() else {
            panic!("{:?}", checks.stage());
        };
        assert!(
            report
                .first_line
                .contains("could not reach the computer's Bluetooth")
        );
        assert!(!report.well);
    }

    #[cfg(unix)]
    #[test]
    fn the_downloads_folder_is_the_desktops_own() {
        let home = |name: &str| (name == "HOME").then(|| OsString::from("/home/min"));
        let at = |file: Option<&str>| downloads_from(home, file).unwrap();
        assert_eq!(at(None), Path::new("/home/min/Downloads"));
        let german = "# a comment\nXDG_DESKTOP_DIR=\"$HOME/x\"\nXDG_DOWNLOAD_DIR=\"$HOME/Heruntergeladen\"\n";
        assert_eq!(at(Some(german)), Path::new("/home/min/Heruntergeladen"));
        assert_eq!(
            at(Some("XDG_DOWNLOAD_DIR=\"/data/in\"")),
            Path::new("/data/in")
        );
        assert_eq!(
            at(Some("XDG_DOWNLOAD_DIR=\"in\"")),
            Path::new("/home/min/Downloads")
        );
        assert_eq!(downloads_from(|_| None, None), None);
    }
}
