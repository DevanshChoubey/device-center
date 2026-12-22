//! Sound correction: the app's side. Sound correction runs on its own thread; this keeps the last
//! reading, the change waiting for an answer and what did not happen, for the Sound correction
//! page and its "More" row.
//!
//! - It is read while a page that shows it is open, every [`READ_EVERY`]; a reading older than
//!   [`CURRENT_FOR`] is not shown as current (rule A1), except while a change waits.
//! - One change at a time. Its switch keeps the old value until the answer, which carries what
//!   the sound system shows then. A change not answered in [`GIVE_UP`] is not confirmed.
//! - The file chooser stays open as long as the user likes; only its button waits for it.
//! - With no desktop (a replay), it reads "not on this system".

use std::time::{Duration, Instant};

use dc_api::desktop::DesktopError;
use dc_api::desktop::service::{Command, Desktop};
use dc_api::desktop::soundfix::service::{Answer, Ask, Chosen, Failure, Reading, What};
use dc_core::DeviceId;

use crate::view::soundfix::{Notice, State};

/// How often it is read while a page shows it.
pub const READ_EVERY: Duration = Duration::from_secs(2);
/// A reading older than this is not shown.
pub const CURRENT_FOR: Duration = Duration::from_secs(6);
/// A read not answered in this time may be asked again.
const ASK_AGAIN: Duration = Duration::from_secs(10);
/// A change not answered in this time is not confirmed. Turning on and off each ask the sound
/// system for up to 5 s.
pub const GIVE_UP: Duration = Duration::from_secs(30);

/// What "not on this system" reads as, for a run with no desktop.
static NONE: Result<Reading, DesktopError> = Err(DesktopError::NotOnThisSystem);

/// A change sent and not answered.
#[derive(Debug, Clone, Copy)]
struct Sent {
    request: u64,
    at: Instant,
    device: DeviceId,
    on: bool,
}

/// The app's side of sound correction.
#[derive(Debug, Default)]
pub struct SoundFixes {
    reading: Option<(DeviceId, Result<Reading, DesktopError>, Instant)>,
    /// A read asked and not answered: of whom, since when.
    asked: Option<(DeviceId, Instant)>,
    next: u64,
    sent: Option<Sent>,
    /// The file chooser is open (its request).
    choosing: Option<u64>,
    /// What the last change or import of a device came to.
    notice: Option<(DeviceId, Notice)>,
}

impl SoundFixes {
    /// A page shows sound correction of `device`: asks for a reading when one is due. Returns
    /// whether a reading went out of date.
    pub fn want(&mut self, desktop: &Desktop, device: DeviceId, now: Instant) -> bool {
        if !desktop.present() {
            return false;
        }
        let since = |at: Instant| now.saturating_duration_since(at);
        let held = self.reading.as_ref().filter(|(of, _, _)| *of == device);
        let due = held.is_none_or(|(_, _, at)| since(*at) >= READ_EVERY);
        let stale = held.is_some_and(|(_, _, at)| since(*at) >= CURRENT_FOR);
        let asking = self
            .asked
            .is_some_and(|(of, at)| of == device && since(at) < ASK_AGAIN);
        if due && !asking && self.sent.is_none() {
            let ask = Ask {
                device,
                request: None,
                what: What::Read,
            };
            if desktop.send(Command::SoundFix(ask)) {
                self.asked = Some((device, now));
            }
        }
        stale
    }

    /// What the page of `device` is drawn from at `now`.
    pub fn state(&self, desktop: &Desktop, device: DeviceId, now: Instant) -> State<'_> {
        if !desktop.present() {
            return State {
                reading: Some(&NONE),
                waiting: None,
                choosing: false,
                notice: None,
            };
        }
        let waiting = self.sent.filter(|s| s.device == device).map(|s| s.on);
        State {
            reading: self
                .reading
                .as_ref()
                .filter(|(of, _, at)| {
                    *of == device
                        && (waiting.is_some() || now.saturating_duration_since(*at) < CURRENT_FOR)
                })
                .map(|(_, reading, _)| reading),
            waiting,
            choosing: self.choosing.is_some(),
            notice: self
                .notice
                .as_ref()
                .filter(|(of, _)| *of == device)
                .map(|(_, n)| n),
        }
    }

    /// Whether a change waits for its answer.
    pub fn write_pending(&self) -> bool {
        self.sent.is_some()
    }

    /// Turns it on or off for `device`. Nothing is sent while another change waits.
    pub fn set(&mut self, desktop: &Desktop, device: DeviceId, on: bool, now: Instant) {
        if self.sent.is_some() {
            return;
        }
        let request = self.next_request();
        let ask = Ask {
            device,
            request: Some(request),
            what: What::Set(on),
        };
        if desktop.send(Command::SoundFix(ask)) {
            self.sent = Some(Sent {
                request,
                at: now,
                device,
                on,
            });
            self.notice = None;
        } else {
            tracing::warn!("a sound correction change was dropped: the desktop thread is behind");
            self.notice = Some((device, Notice::NotDone(on)));
        }
    }

    /// Opens the file chooser to import a profile for `device`.
    pub fn choose(&mut self, desktop: &Desktop, device: DeviceId) {
        if self.choosing.is_some() {
            return;
        }
        let request = self.next_request();
        let ask = Ask {
            device,
            request: Some(request),
            what: What::Choose,
        };
        if desktop.send(Command::SoundFix(ask)) {
            self.choosing = Some(request);
            self.notice = None;
        }
    }

    /// Uses the imported profile `name` for `device`.
    pub fn use_profile(&mut self, desktop: &Desktop, device: DeviceId, name: String) {
        let request = self.next_request();
        let ask = Ask {
            device,
            request: Some(request),
            what: What::Use(name),
        };
        if desktop.send(Command::SoundFix(ask)) {
            self.notice = None;
        }
    }

    fn next_request(&mut self) -> u64 {
        self.next = self.next.wrapping_add(1);
        self.next
    }

    /// How long until the waiting change is given up, if one waits.
    pub fn give_up_after(&self, now: Instant) -> Option<Duration> {
        self.sent
            .map(|s| GIVE_UP.saturating_sub(now.saturating_duration_since(s.at)))
    }

    /// Gives up a change not answered [`GIVE_UP`] after it was sent. Returns whether the page
    /// changed.
    pub fn expire(&mut self, now: Instant) -> bool {
        let Some(sent) = self
            .sent
            .take_if(|s| now.saturating_duration_since(s.at) >= GIVE_UP)
        else {
            return false;
        };
        tracing::warn!("the sound system did not answer a sound correction change in time");
        self.notice = Some((sent.device, Notice::NotDone(sent.on)));
        // The change may or may not have happened: nothing is current until the next reading.
        self.reading = None;
        true
    }

    /// Takes an answer. Returns whether the page changed.
    pub fn answer(&mut self, answer: Answer, now: Instant) -> bool {
        let Answer {
            device,
            request,
            reading,
            failure,
            imported,
        } = answer;
        if request.is_none() {
            self.asked = None;
        }
        if request.is_some() && self.choosing == request {
            self.choosing = None;
        }
        if self.sent.is_some_and(|s| Some(s.request) == request) {
            self.sent = None;
        }
        if let Some(notice) = notice_of(failure, imported) {
            self.notice = Some((device, notice));
        }
        // A read asked before a change that still waits says nothing about it.
        if request.is_some() || self.sent.is_none() {
            self.reading = Some((device, reading, now));
        }
        true
    }
}

fn notice_of(failure: Option<Failure>, imported: Option<Chosen>) -> Option<Notice> {
    match failure {
        Some(Failure::NotConfirmed) => Some(Notice::NotConfirmed),
        Some(Failure::TurnOff) => Some(Notice::NotDone(false)),
        Some(Failure::TurnOn(error)) => Some(Notice::Refused(error.to_string())),
        Some(Failure::Import(error)) => Some(Notice::NotImported(error.to_string())),
        Some(Failure::NoChooser) => Some(Notice::NoChooser),
        None => imported.map(Notice::Imported),
    }
}
