//! The update state machine: when to ask, what to download, and what a click does. It blocks, so
//! it lives on the thread of [`Updater`](crate::Updater), never on a UI thread.

use std::fs::File;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use dc_core::{Clock, Timestamp};

use crate::http::{Http, NetError, fetch};
use crate::release::{file_url, latest, page};
use crate::store::{self, Stored};
use crate::verify::{SignedSums, VerifyError};
use crate::{Channel, Launcher, Version};

/// How long after the start the first check waits.
const FIRST: i64 = 30_000;
/// The time between two checks.
const DAY: i64 = 24 * 60 * 60 * 1000;
/// A last check this far in the future means the clock was set back.
const AHEAD: i64 = 5 * 60 * 1000;
const SUMS: &str = "SHA256SUMS";
const SIGNATURE: &str = "SHA256SUMS.minisig";
const MAX_SUMS: usize = 64 * 1024;
const MAX_SIGNATURE: usize = 4 * 1024;
/// The release files are about 20 MB.
pub(crate) const MAX_FILE: usize = 200 * 1024 * 1024;
const SMALL_TIMEOUT: Duration = Duration::from_secs(30);
const FILE_TIMEOUT: Duration = Duration::from_secs(600);

/// Where the update stands.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Phase {
    /// GitHub was never asked.
    #[default]
    NotChecked,
    /// Asking now.
    Checking,
    /// The last check failed and nothing newer is known.
    CheckFailed,
    /// No newer version.
    UpToDate,
    /// A newer version, not downloaded.
    Available(Version),
    /// Its file is being downloaded and checked.
    Downloading(Version),
    /// Downloaded and verified: a click installs it.
    Ready(Version),
    /// The system is installing it.
    Installing(Version),
    /// Installed: it runs after a restart.
    Installed(Version),
    /// The disk image was opened for the user to drag from (macOS, where the app could not
    /// replace itself).
    Opened(Version),
}

/// What went wrong last.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    /// GitHub could not be asked.
    Check,
    /// The download failed.
    Download,
    /// The download is not what was signed.
    Verify,
    /// The system did not install it.
    Install,
}

/// What the app must do after an install.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Restart {
    /// Close, so the setup program can replace the files; it starts the app again.
    Quit,
    /// Close and start this program again.
    Relaunch(PathBuf),
}

/// What a front end shows.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Status {
    /// How this copy was installed; `None` until it was looked up.
    pub channel: Option<Channel>,
    /// Where the update stands.
    pub phase: Phase,
    /// What went wrong last, until something succeeds.
    pub problem: Option<Problem>,
    /// When GitHub was last asked.
    pub last_checked: Option<Timestamp>,
    /// This copy can install a signed update (it has the key and a release file of its kind).
    pub installable: bool,
    /// Whether it checks by itself.
    pub automatic: bool,
    /// A newer version no notification was shown for.
    pub tell: Option<Version>,
    /// The app must now close.
    pub restart: Option<Restart>,
}

impl Status {
    /// The newer version, in any phase that has one.
    #[must_use]
    pub fn newer(&self) -> Option<Version> {
        match self.phase {
            Phase::Available(v)
            | Phase::Downloading(v)
            | Phase::Ready(v)
            | Phase::Installing(v)
            | Phase::Installed(v)
            | Phase::Opened(v) => Some(v),
            Phase::NotChecked | Phase::Checking | Phase::CheckFailed | Phase::UpToDate => None,
        }
    }
}

/// What this copy is.
#[derive(Debug, Clone)]
pub struct Config {
    /// The running version.
    pub current: Version,
    /// How it was installed.
    pub channel: Channel,
    /// The processor, as `std::env::consts::ARCH` names it.
    pub arch: String,
    /// The key releases are signed with ([`PUBLIC_KEY`](crate::PUBLIC_KEY)).
    pub public_key: Option<String>,
    /// Where the check's time and the downloads are kept; without one nothing is downloaded.
    pub state_dir: Option<PathBuf>,
    /// The running program, started again after an install.
    pub exe: PathBuf,
}

/// Told after every change of the status.
pub type Changed = Arc<dyn Fn() + Send + Sync>;

/// The state machine.
pub struct Engine {
    pub(crate) config: Config,
    http: Box<dyn Http>,
    pub(crate) launcher: Box<dyn Launcher>,
    pub(crate) clock: Clock,
    started: Timestamp,
    stored: Stored,
    status: Status,
    shared: Arc<Mutex<Status>>,
    changed: Changed,
    cancel: Arc<AtomicBool>,
    /// Files held open while the system runs them (Windows).
    pub(crate) held: Vec<File>,
}

impl Engine {
    /// The state as the last run left it. A download that still verifies is ready again; no
    /// request is made.
    #[must_use]
    pub fn new(
        config: Config,
        http: Box<dyn Http>,
        launcher: Box<dyn Launcher>,
        clock: Clock,
        automatic: bool,
    ) -> Self {
        let stored = config
            .state_dir
            .as_deref()
            .map_or_else(Stored::default, Stored::load);
        let installable = config.public_key.is_some()
            && config.state_dir.is_some()
            && config
                .channel
                .file_name(config.current, &config.arch)
                .is_some();
        let status = Status {
            channel: Some(config.channel),
            last_checked: stored.last_check,
            installable,
            automatic,
            ..Status::default()
        };
        let started = clock.now();
        let mut engine = Self {
            config,
            http,
            launcher,
            clock,
            started,
            stored,
            status,
            shared: Arc::default(),
            changed: Arc::new(|| {}),
            cancel: Arc::default(),
            held: Vec::new(),
        };
        engine.restore();
        engine.publish();
        engine
    }

    fn restore(&mut self) {
        if !self.config.channel.may_check() {
            return;
        }
        if let Some(version) = self.stored.available.filter(|v| *v > self.config.current) {
            self.status.phase = if self.verified(version).is_ok() {
                Phase::Ready(version)
            } else {
                Phase::Available(version)
            };
            self.status.problem = self.stored.failed.then_some(Problem::Check);
        } else {
            self.forget_downloads();
            self.status.phase = match (self.stored.last_check, self.stored.failed) {
                (None, _) => Phase::NotChecked,
                (Some(_), true) => Phase::CheckFailed,
                (Some(_), false) => Phase::UpToDate,
            };
        }
    }

    /// Reports changes into `shared`, and stops a running request when `cancel` is set.
    pub(crate) fn attach(
        &mut self,
        shared: Arc<Mutex<Status>>,
        cancel: Arc<AtomicBool>,
        changed: Changed,
    ) {
        self.shared = shared;
        self.cancel = cancel;
        self.changed = changed;
        self.publish();
    }

    /// The status now.
    #[must_use]
    pub fn status(&self) -> Status {
        self.status.clone()
    }

    fn publish(&mut self) {
        self.status.tell = self.status.newer().filter(|v| self.stored.told != Some(*v));
        self.status
            .clone_into(&mut self.shared.lock().unwrap_or_else(PoisonError::into_inner));
        (self.changed)();
    }

    pub(crate) fn set(&mut self, phase: Phase, problem: Option<Problem>) {
        self.status.phase = phase;
        self.status.problem = problem;
        self.publish();
    }

    pub(crate) fn set_restart(&mut self, restart: Restart) {
        self.status.restart = Some(restart);
        self.publish();
    }

    fn save(&self) {
        if let Some(dir) = &self.config.state_dir {
            self.stored.save(dir);
        }
    }

    /// How long until the next check by itself; `None` when there is none.
    #[must_use]
    pub fn due_in(&self) -> Option<Duration> {
        if !(self.status.automatic && self.config.channel.may_check()) {
            return None;
        }
        let now = self.clock.now().as_millis();
        let first = self.started.as_millis().saturating_add(FIRST);
        let due = match self.stored.last_check.map(Timestamp::as_millis) {
            Some(last) if last <= now.saturating_add(AHEAD) => first.max(last.saturating_add(DAY)),
            Some(_) | None => first,
        };
        let wait = u64::try_from(due.saturating_sub(now)).unwrap_or(0);
        Some(Duration::from_millis(wait))
    }

    /// Checks when it is time to.
    pub fn tick(&mut self) {
        if self.due_in() == Some(Duration::ZERO) {
            self.check();
        }
    }

    /// Turns checking by itself on or off.
    pub fn set_automatic(&mut self, on: bool) {
        self.status.automatic = on;
        self.publish();
    }

    /// The notification for `version` was shown.
    pub fn told(&mut self, version: Version) {
        self.stored.told = Some(version);
        self.save();
        self.publish();
    }

    /// Asks GitHub for the latest release. With checking by itself on, a newer version this copy
    /// can install is downloaded and verified at once. Nothing is installed.
    pub fn check(&mut self) {
        if !self.config.channel.may_check() {
            return;
        }
        match self.status.phase {
            Phase::Downloading(_) | Phase::Installing(_) | Phase::Installed(_) => return,
            Phase::NotChecked
            | Phase::Checking
            | Phase::CheckFailed
            | Phase::UpToDate
            | Phase::Available(_)
            | Phase::Ready(_)
            | Phase::Opened(_) => {}
        }
        let before = self.status.phase;
        self.cancel.store(false, Ordering::Relaxed);
        self.set(Phase::Checking, None);
        self.stored.last_check = Some(self.clock.now());
        self.status.last_checked = self.stored.last_check;
        let answer = latest(self.http.as_ref(), &self.cancel);
        self.stored.failed = answer.is_err();
        match answer {
            Ok(found) => {
                if let Some(version) = found.filter(|v| *v > self.config.current) {
                    self.found(version, before);
                } else {
                    self.stored.available = None;
                    self.save();
                    self.forget_downloads();
                    self.set(Phase::UpToDate, None);
                }
            }
            Err(error) => {
                tracing::info!(%error, "the update check failed");
                self.save();
                match before {
                    Phase::Available(_) | Phase::Ready(_) | Phase::Opened(_) => {
                        self.set(before, Some(Problem::Check));
                    }
                    Phase::NotChecked
                    | Phase::Checking
                    | Phase::CheckFailed
                    | Phase::UpToDate
                    | Phase::Downloading(_)
                    | Phase::Installing(_)
                    | Phase::Installed(_) => self.set(Phase::CheckFailed, Some(Problem::Check)),
                }
            }
        }
    }

    fn found(&mut self, version: Version, before: Phase) {
        self.stored.available = Some(version);
        self.save();
        if before == Phase::Ready(version) && self.verified(version).is_ok() {
            self.set(before, None);
            return;
        }
        self.set(Phase::Available(version), None);
        if self.status.automatic {
            self.download();
        }
    }

    /// Downloads and verifies the newer version, if this copy can install one.
    pub fn download(&mut self) {
        let Phase::Available(version) = self.status.phase else {
            return;
        };
        if !(self.status.installable && self.config.channel.may_check()) {
            return;
        }
        self.cancel.store(false, Ordering::Relaxed);
        self.set(Phase::Downloading(version), None);
        match self.fetch_verified(version) {
            Ok(()) => self.set(Phase::Ready(version), None),
            Err(problem) => {
                self.forget_downloads();
                self.set(Phase::Available(version), problem);
            }
        }
    }

    /// The signature is checked before the file is asked for, and the file is kept only when it
    /// is the signed one. `Err(None)`: stopped by the user.
    fn fetch_verified(&mut self, version: Version) -> Result<(), Option<Problem>> {
        let (Some(key), Some(dir), Some(name)) = (
            self.config.public_key.clone(),
            self.config.state_dir.clone(),
            self.config.channel.file_name(version, &self.config.arch),
        ) else {
            return Err(Some(Problem::Download));
        };
        let failed = |error: NetError| {
            tracing::warn!(%error, "the update was not downloaded");
            match error {
                NetError::Cancelled => None,
                NetError::Transport(_)
                | NetError::Host
                | NetError::Status(_)
                | NetError::Redirect
                | NetError::TooLarge => Some(Problem::Download),
            }
        };
        let untrusted = |error: VerifyError| {
            tracing::warn!(%error, "the downloaded update was refused");
            Some(Problem::Verify)
        };
        let unsaved = |error: std::io::Error| {
            tracing::warn!(%error, "the update was not saved");
            Some(Problem::Download)
        };
        let get = |file: &str, max, timeout| {
            let url = file_url(version, file);
            fetch(self.http.as_ref(), &url, max, timeout, &self.cancel).map_err(failed)
        };
        let folder = store::downloads(&dir).map_err(unsaved)?;
        store::clear(&folder);
        let sums = get(SUMS, MAX_SUMS, SMALL_TIMEOUT)?;
        let signature = get(SIGNATURE, MAX_SIGNATURE, SMALL_TIMEOUT)?;
        let signed = SignedSums::open(&key, &sums, &signature).map_err(untrusted)?;
        let bytes = get(&name, MAX_FILE, FILE_TIMEOUT)?;
        signed.check(&name, &bytes).map_err(untrusted)?;
        store::replace(&folder.join(SUMS), &sums)
            .and_then(|()| store::replace(&folder.join(SIGNATURE), &signature))
            .and_then(|()| store::replace(&folder.join(&name), &bytes))
            .map_err(unsaved)
    }

    /// The downloaded file of `version`, checked again from the disk: its open handle, its bytes
    /// and its path.
    pub(crate) fn verified(&self, version: Version) -> Result<(File, Vec<u8>, PathBuf), ()> {
        let (Some(key), Some(dir), Some(name), true) = (
            self.config.public_key.as_deref(),
            self.config.state_dir.as_deref(),
            self.config.channel.file_name(version, &self.config.arch),
            self.status.installable,
        ) else {
            return Err(());
        };
        let folder = store::downloads(dir).map_err(drop)?;
        let read = |file: &str, max| store::open(&folder.join(file), max).map_err(drop);
        let (_, sums) = read(SUMS, MAX_SUMS)?;
        let (_, signature) = read(SIGNATURE, MAX_SIGNATURE)?;
        let signed = SignedSums::open(key, &sums, &signature).map_err(drop)?;
        let (file, bytes) = read(&name, MAX_FILE)?;
        signed.check(&name, &bytes).map_err(drop)?;
        Ok((file, bytes, folder.join(name)))
    }

    pub(crate) fn forget_downloads(&self) {
        if let Some(folder) = self
            .config
            .state_dir
            .as_deref()
            .and_then(|dir| store::downloads(dir).ok())
        {
            store::clear(&folder);
        }
    }

    /// Opens the release's page in the browser.
    pub fn open_page(&self) {
        let Some(version) = self.status.newer() else {
            return;
        };
        if let Err(error) = crate::install::open_url(self.launcher.as_ref(), &page(version)) {
            tracing::warn!(%error, "the release page could not be opened");
        }
    }
}
