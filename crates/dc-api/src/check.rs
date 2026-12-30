//! "Check my device": one press tells which step between this computer and a device failed.
//!
//! The steps are kept as they happen (`journal`), on the app's own link. [`DeviceManager::check`]
//! asks the device what the app asks it anyway, or tries once more to reach it, waits at most
//! [`CHECK_LIMIT`], and writes a [`Report`] in plain words. It changes nothing on the device and opens
//! no second channel. The report is text for the person to read, save or copy; nothing here sends
//! it anywhere.
//!
//! What a report never holds (rule D7): a name a person gave, an address, a serial number, a path,
//! the name of the computer or its user. `personal` and `wire` see to that, and
//! `privacy_tests` and `tests/check/privacy.rs` feed such data in through every way there is.

use std::sync::Arc;
use std::time::Duration;

use dc_core::DeviceId;
use dc_core::steps::RadioHealth;
use tokio::time::{Instant, sleep, timeout};

use crate::manager::{Control, Shared, or_cancelled};
use crate::session::SessionCommand;
use crate::works::Subject;
use crate::{ApiError, DeviceManager, REPLY_WAIT, Ticket};

pub(crate) mod journal;
pub(crate) mod personal;
mod report;
pub(crate) mod settings;
pub mod system;
mod verdict;
pub(crate) mod wire;
pub(crate) mod words;

#[cfg(test)]
mod privacy_tests;
#[cfg(test)]
mod wire_tests;

use journal::LinkLog;
use personal::Personal;
use report::{DeviceFacts, Facts};
pub(crate) use report::{FOOT, head};
pub use system::System;

/// The longest a check takes.
pub const CHECK_LIMIT: Duration = Duration::from_secs(28);
/// How long the system may take to say whether Bluetooth may be used and is on.
const HEALTH_LIMIT: Duration = Duration::from_secs(3);
/// How long an attempt asked for may take to begin.
const BEGIN_LIMIT: Duration = Duration::from_secs(3);
/// How long the device must have been quiet, with no question open, for the check to be over.
const QUIET: Duration = Duration::from_millis(1200);
/// How often the check looks whether it is over.
const LOOK: Duration = Duration::from_millis(100);

/// What a check found.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Report {
    /// What failed, or that all is well, in one or two sentences.
    pub first_line: String,
    /// Whether nothing failed.
    pub well: bool,
    /// The whole report, which starts with [`Report::first_line`].
    pub text: String,
    /// The device, for "Report that it works" ([`crate::works`]); `None` in a check of the computer alone, and
    /// from an app that is older than this.
    #[serde(default)]
    pub subject: Option<Subject>,
}

/// Whether the device of `snapshot` has a model, and not only a family.
pub(crate) fn is_named(snapshot: &crate::DeviceSnapshot) -> bool {
    words::named_model(snapshot).is_some()
}

/// The name of the file a report is saved in; it says nothing about the device or the person.
/// `day` is the date, written `2026-12-23`.
#[must_use]
pub fn file_name(day: &str) -> String {
    format!("device-center-check-{day}.txt")
}

impl DeviceManager {
    /// Checks device `id` (see the module documentation). The ticket answers with a report within
    /// [`CHECK_LIMIT`] and a few seconds, whatever the device does; dropping it ends the check.
    ///
    /// # Errors
    /// The ticket answers [`ApiError::Shutdown`] when the manager shuts down first, and nothing
    /// else: a device that is not listed, not connected or not known gets a report too.
    pub fn check(&self, id: &DeviceId) -> Ticket<Report> {
        let shared = Arc::clone(self.shared());
        let id = *id;
        self.report_of(async move { run(&shared, id).await })
    }

    /// Checks this computer's Bluetooth alone, for when the device is not listed: the permission, the
    /// radio, and how many devices are paired. The ticket answers as [`DeviceManager::check`]'s does.
    ///
    /// # Errors
    /// The ticket answers [`ApiError::Shutdown`] when the manager shuts down first.
    pub fn check_bluetooth(&self) -> Ticket<Report> {
        let shared = Arc::clone(self.shared());
        self.report_of(async move { run_computer(&shared).await })
    }

    /// Runs `check` until it is over, the manager shuts down, or nobody waits for it any more.
    fn report_of(&self, check: impl Future<Output = Report> + Send + 'static) -> Ticket<Report> {
        let (ticket, completer) = Ticket::pending(Arc::clone(self.shared().repaint()));
        let mut cancel = self.shared().shutdown_signal();
        self.shared().runtime().spawn(async move {
            let work = async {
                tokio::select! {
                    report = check => Some(report),
                    () = async {
                        while !completer.abandoned() {
                            sleep(LOOK).await;
                        }
                    } => None,
                }
            };
            match or_cancelled(&mut cancel, work).await {
                Some(Some(report)) => completer.complete(Ok(report)),
                // Nobody waits for it.
                Some(None) => {}
                None => completer.complete(Err(ApiError::Shutdown)),
            }
        });
        ticket
    }
}

/// The report when the app could not reach the system's Bluetooth at all, so there is no manager to
/// ask. `why` is the text of the error it started with. It reads files, so never call it on a UI thread.
#[must_use]
pub fn without_bluetooth(why: &str) -> Report {
    report::without_bluetooth(why, &System::read(), &Personal::new([]))
}

/// `None` when the system does not answer in time.
async fn health(shared: &Shared) -> Option<RadioHealth> {
    timeout(HEALTH_LIMIT, shared.transport().health())
        .await
        .ok()
}

/// The system's files, read off the threads that drive the links.
async fn system() -> System {
    tokio::task::spawn_blocking(System::read)
        .await
        .unwrap_or_default()
}

async fn run_computer(shared: &Arc<Shared>) -> Report {
    let began = Instant::now();
    let health = health(shared).await;
    let devices = shared.count_devices();
    let system = system().await;
    let listed = shared.listed_now();
    report::of_this_computer(&system, health, listed, devices, began.elapsed())
}

async fn run(shared: &Arc<Shared>, id: DeviceId) -> Report {
    let began = Instant::now();
    let health = health(shared).await;
    if start(shared, id) {
        let limit = CHECK_LIMIT.saturating_sub(began.elapsed());
        let _ = timeout(limit, settled(shared, id, began)).await;
    }
    let device = shared.with_entry(id, |snapshot, kind, connected| DeviceFacts {
        maker: words::maker(kind),
        has_session: kind.session().is_some(),
        connected,
        snapshot,
        ids: None,
    });
    let device = device.map(|d| DeviceFacts {
        ids: shared.ids_of(id),
        ..d
    });
    let system = system().await;
    let facts = Facts {
        system,
        health,
        listed: shared.listed_now(),
        device,
        log: shared.journal.of(id),
        now: Instant::now(),
        began,
        personal: Personal::new(shared.device_names()),
    };
    report::write(&facts)
}

/// Asks the device again what the app asks it, or has it tried again now. Returns whether there is
/// anything to wait for.
fn start(shared: &Arc<Shared>, id: DeviceId) -> bool {
    let connected = shared
        .with_entry(id, |_, kind, connected| {
            connected && kind.session().is_some()
        })
        .unwrap_or_default();
    if !connected {
        return false;
    }
    match shared.control_of(id) {
        CheckControl::Session(sender) => {
            // A full queue means that it is being asked already.
            let _ = sender.try_send(SessionCommand::Refresh);
        }
        CheckControl::Refused => shared.allow_again(id),
        CheckControl::Waiting => {
            shared.check_now.send_replace(Some(id));
        }
    }
    true
}

/// How a check gets a device to say something.
pub(crate) enum CheckControl {
    /// A session runs: it can ask again.
    Session(tokio::sync::mpsc::Sender<SessionCommand>),
    /// The system refused it, and nothing would try again by itself.
    Refused,
    /// An attempt runs, or the next one waits for its time.
    Waiting,
}

impl From<&Control> for CheckControl {
    fn from(control: &Control) -> Self {
        match control {
            Control::Session(sender) => Self::Session(sender.clone()),
            Control::Refused(_) | Control::NotChosen => Self::Refused,
            Control::Idle
            | Control::Busy
            | Control::HeldBySystem
            | Control::NoAnswer
            | Control::RefusedByDevice
            | Control::NotOpened => Self::Waiting,
        }
    }
}

/// Waits until the device has had its chance: the attempt failed, or it answered all it was asked
/// and went quiet.
async fn settled(shared: &Arc<Shared>, id: DeviceId, began: Instant) {
    loop {
        sleep(LOOK).await;
        let log = shared.journal.of(id);
        let gone = !shared
            .with_entry(id, |_, _, connected| connected)
            .unwrap_or_default();
        if gone {
            return;
        }
        let over = match log.links.last() {
            Some(link) if link.is_open() => {
                let first_read = shared
                    .snapshot_of(id)
                    .is_some_and(|s| s.awaiting_first_read);
                !first_read && is_quiet(link, began)
            }
            // One that was under way when the check began counts too.
            Some(link) if link.is_over() && ended_after(link, began) => true,
            Some(link) if !link.is_over() => false,
            Some(_) | None => began.elapsed() >= BEGIN_LIMIT,
        };
        if over {
            return;
        }
    }
}

/// Whether the attempt or the link came to its end after `began`.
fn ended_after(link: &LinkLog, began: Instant) -> bool {
    let at = link
        .failed
        .as_ref()
        .map(|(at, _)| *at)
        .or(link.ended.map(|(at, _)| at));
    at.and_then(|at| link.started.checked_add(at))
        .is_some_and(|at| at >= began)
}

/// Whether nothing was said for a while and no question can still be answered.
fn is_quiet(link: &LinkLog, began: Instant) -> bool {
    let now = link.started.elapsed();
    let since = |at: Duration| now.saturating_sub(at);
    let waiting = link
        .questions
        .iter()
        .any(|q| q.answered.is_none() && since(q.at) < REPLY_WAIT);
    let last = link
        .questions
        .last()
        .map(|q| q.at)
        .max(link.last_byte)
        .or(link.opened)
        .unwrap_or_default();
    !waiting && since(last) >= QUIET && began.elapsed() >= QUIET
}
