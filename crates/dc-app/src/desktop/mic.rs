//! The headset microphone (feature 4): the app's side. The desktop thread reads and changes it
//! through the sound system; this keeps the last reading, the write waiting for an answer and
//! the last one not confirmed, for the Microphone page and its "More" row.
//!
//! - The sound system is read while a page that shows the microphone is open, every
//!   [`READ_EVERY`], and while only the tray shows it, every [`TRAY_READ_EVERY`]; a reading older than [`CURRENT_FOR`] is not shown as current (rule A1).
//! - One write at a time. Its switch keeps the confirmed value until the answer (rule A5); an
//!   answer that is not the write's (a late one) changes nothing.
//! - With no desktop (a replay), every part reads "not on this system", as Settings does (G113).

use std::time::{Duration, Instant};

use dc_api::desktop::DesktopError;
use dc_api::desktop::mic::MicReading;
use dc_api::desktop::service::{Command, Desktop, MicCommand};
use dc_core::DeviceId;

use crate::view::microphone::{Control, MicState, NotConfirmed, Waiting};

/// How often the sound system is read while the page is open.
pub const READ_EVERY: Duration = Duration::from_secs(2);
/// How often it is read while only the tray shows it (its menu's microphone line): under
/// [`CURRENT_FOR`], so the line stays current between readings.
pub const TRAY_READ_EVERY: Duration = Duration::from_secs(4);
/// A reading older than this is not shown.
pub const CURRENT_FOR: Duration = Duration::from_secs(6);
/// A read not answered in this time may be asked again.
const ASK_AGAIN: Duration = Duration::from_secs(10);

/// What "not on this system" reads as, for a run with no desktop.
static NONE: Result<MicReading, DesktopError> = Err(DesktopError::NotOnThisSystem);

/// A write sent and not answered.
#[derive(Debug, Clone, Copy)]
struct Sent {
    request: u64,
    /// The headset, for a mute.
    device: Option<DeviceId>,
    waiting: Waiting,
}

/// The app's side of the headset microphone.
#[derive(Debug, Default)]
pub struct Mics {
    reading: Option<(Result<MicReading, DesktopError>, Instant)>,
    /// A read asked and not answered, since then.
    asked: Option<Instant>,
    next: u64,
    sent: Option<Sent>,
    not_confirmed: Option<(Option<DeviceId>, NotConfirmed)>,
}

impl Mics {
    /// A page or the tray shows the microphone: asks for a reading when one is due, `every`
    /// apart. Returns whether a reading went out of date (the page must be drawn again).
    pub fn want(&mut self, desktop: &Desktop, now: Instant, every: Duration) -> bool {
        if !desktop.present() {
            return false;
        }
        let since = |at: Instant| now.saturating_duration_since(at);
        let due = self
            .reading
            .as_ref()
            .is_none_or(|(_, at)| since(*at) >= every);
        let asking = self.asked.is_some_and(|at| since(at) < ASK_AGAIN);
        if due && !asking && desktop.send(Command::Mic(MicCommand::Read)) {
            self.asked = Some(now);
        }
        self.reading
            .as_ref()
            .is_some_and(|(_, at)| since(*at) >= CURRENT_FOR)
    }

    /// What the page of `device` shows at `now`.
    pub fn state(&self, desktop: &Desktop, device: DeviceId, now: Instant) -> MicState<'_> {
        if !desktop.present() {
            return MicState {
                reading: Some(&NONE),
                waiting: None,
                not_confirmed: None,
            };
        }
        let mine = |of: Option<DeviceId>| of.is_none_or(|d| d == device);
        MicState {
            reading: self
                .reading
                .as_ref()
                .filter(|(_, at)| now.saturating_duration_since(*at) < CURRENT_FOR)
                .map(|(reading, _)| reading),
            waiting: self.sent.filter(|s| mine(s.device)).map(|s| s.waiting),
            not_confirmed: self
                .not_confirmed
                .filter(|(of, _)| mine(*of))
                .map(|(_, n)| n),
        }
    }

    /// Whether a change waits for the sound system's answer.
    pub fn write_pending(&self) -> bool {
        self.sent.is_some()
    }

    /// Asks the sound system to set `control` of `device` to `to`. Nothing is sent while another
    /// write waits.
    pub fn set(&mut self, desktop: &Desktop, device: DeviceId, control: Control, to: bool) {
        if self.sent.is_some() {
            return;
        }
        self.next = self.next.wrapping_add(1);
        let request = self.next;
        let (command, device) = match control {
            Control::Mute => (
                MicCommand::SetMute {
                    request,
                    device,
                    mute: to,
                },
                Some(device),
            ),
            Control::Keep => (MicCommand::SetKeep { request, keep: to }, None),
        };
        if desktop.send(Command::Mic(command)) {
            self.sent = Some(Sent {
                request,
                device,
                waiting: Waiting { control, to },
            });
            self.not_confirmed = None;
        } else {
            tracing::warn!("a microphone change was dropped: the desktop thread is behind");
        }
    }

    /// Takes the desktop's answer. Returns whether the page changed.
    pub fn answer(
        &mut self,
        request: Option<u64>,
        result: Result<MicReading, DesktopError>,
        now: Instant,
    ) -> bool {
        let Some(request) = request else {
            self.asked = None;
            self.reading = Some((result, now));
            return true;
        };
        let Some(sent) = self.sent.filter(|s| s.request == request) else {
            // Not the write that waits: changes nothing.
            return false;
        };
        self.sent = None;
        match result {
            Ok(reading) => self.reading = Some((Ok(reading), now)),
            Err(error) => {
                tracing::warn!(%error, "the sound system did not confirm a microphone change");
                self.not_confirmed = Some((
                    sent.device,
                    NotConfirmed {
                        control: sent.waiting.control,
                        still: !sent.waiting.to,
                    },
                ));
            }
        }
        true
    }
}

#[cfg(test)]
mod tests;
