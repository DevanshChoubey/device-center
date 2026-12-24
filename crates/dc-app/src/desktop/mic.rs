//! The headset microphone (feature 4): the app's side. The desktop thread reads and changes it
//! through the sound system; this keeps the last reading, the write waiting for an answer and
//! the last one not confirmed, for the Microphone page and its "More" row.
//!
//! - The sound system is read while a page that shows the microphone is open, every
//!   [`READ_EVERY`], and while only the tray shows it, every [`TRAY_READ_EVERY`]; a reading older than [`CURRENT_FOR`] is not shown as current (rule A1).
//! - One write at a time. Its switch keeps the confirmed value until the answer (rule A5); an
//!   answer that is not the write's (a late one) changes nothing.
//! - A change not answered in [`GIVE_UP`] is not confirmed, so its switch never waits forever,
//!   and the reading is dropped until the next one (the change may or may not have happened). A
//!   change the desktop thread had no room for is not confirmed at once; nothing reached the
//!   sound system, so the reading stays. A reading that shows the value asked for clears it.
//! - With no desktop (a replay), every part reads "not on this system", as Settings does (G113).

use std::time::{Duration, Instant};

use dc_api::desktop::DesktopError;
use dc_api::desktop::mic::{Keep, MicReading};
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
/// A change not answered in this time is not confirmed. Past `ASK_AGAIN` (10 s), as the codec's.
pub const GIVE_UP: Duration = Duration::from_secs(15);
const _: () = assert!(GIVE_UP.as_millis() > ASK_AGAIN.as_millis());

/// What "not on this system" reads as, for a run with no desktop.
static NONE: Result<MicReading, DesktopError> = Err(DesktopError::NotOnThisSystem);

/// A write sent and not answered.
#[derive(Debug, Clone, Copy)]
struct Sent {
    request: u64,
    /// When it was sent.
    at: Instant,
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
            reading: self.current(now),
            waiting: self.sent.filter(|s| mine(s.device)).map(|s| s.waiting),
            not_confirmed: self
                .not_confirmed
                .filter(|(of, _)| mine(*of))
                .map(|(_, n)| n),
        }
    }

    /// The last reading, while it is current.
    pub fn current(&self, now: Instant) -> Option<&Result<MicReading, DesktopError>> {
        self.reading
            .as_ref()
            .filter(|(_, at)| now.saturating_duration_since(*at) < CURRENT_FOR)
            .map(|(reading, _)| reading)
    }

    /// Whether music quality was kept at the last reading, however old.
    pub fn kept(&self) -> bool {
        matches!(&self.reading, Some((Ok(r), _)) if r.keep == Keep::On)
    }

    /// Whether a change waits for the sound system's answer.
    pub fn write_pending(&self) -> bool {
        self.sent.is_some()
    }

    /// Asks the sound system to set `control` of `device` to `to` at `now`. Nothing is sent while
    /// another write waits. A change the desktop thread has no room for is not confirmed.
    pub fn set(
        &mut self,
        desktop: &Desktop,
        device: DeviceId,
        control: Control,
        to: bool,
        now: Instant,
    ) {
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
                at: now,
                device,
                waiting: Waiting { control, to },
            });
            self.not_confirmed = None;
        } else {
            tracing::warn!("a microphone change was dropped: the desktop thread is behind");
            // Nothing reached the sound system: the reading is still true, so it stays.
            self.not_confirmed = Some((
                device,
                NotConfirmed {
                    control,
                    still: !to,
                },
            ));
        }
    }

    /// How long until the waiting change is given up, if one waits.
    pub fn give_up_after(&self, now: Instant) -> Option<Duration> {
        self.sent
            .map(|s| GIVE_UP.saturating_sub(now.saturating_duration_since(s.at)))
    }

    /// Gives up a change not answered [`GIVE_UP`] after it was sent: it is not confirmed. Returns
    /// whether the page changed.
    pub fn expire(&mut self, now: Instant) -> bool {
        let Some(sent) = self
            .sent
            .take_if(|s| now.saturating_duration_since(s.at) >= GIVE_UP)
        else {
            return false;
        };
        tracing::warn!("the sound system did not answer a microphone change in time");
        self.not_confirmed = Some((
            sent.device,
            NotConfirmed {
                control: sent.waiting.control,
                still: !sent.waiting.to,
            },
        ));
        // The change may or may not have happened: nothing is current until the next reading.
        self.reading = None;
        true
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
            if let Ok(reading) = &result
                && self
                    .not_confirmed
                    .is_some_and(|(device, n)| shows(reading, device, n.control, !n.still))
            {
                // A change not confirmed that happened after all: "still …" would be false.
                self.not_confirmed = None;
            }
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

/// Whether `reading` shows `control` (of `device`, for a mute) set to `to`.
fn shows(reading: &MicReading, device: Option<DeviceId>, control: Control, to: bool) -> bool {
    match control {
        Control::Mute => device
            .and_then(|d| reading.headsets.get(&d))
            .is_some_and(|h| h.muted == to),
        Control::Keep => match reading.keep {
            Keep::On => to,
            Keep::Off | Keep::NoOtherMic => !to,
            Keep::NotOnThisSystem => false,
        },
    }
}

#[cfg(test)]
mod tests;
