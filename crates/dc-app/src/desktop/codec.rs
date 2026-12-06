//! The headset codec (feature 5): the app's side. The desktop thread reads and switches it
//! through the sound system; this keeps the last reading, the switch waiting for an answer and
//! the last one not confirmed, for the Connection page and its "More" row.
//!
//! - The sound system is read only while a page that shows the codec is open, every
//!   [`READ_EVERY`]; a reading older than [`CURRENT_FOR`] is not shown as current (rule A1).
//! - One switch at a time. Its chips keep the confirmed codec until the answer (rule A5); an
//!   answer that is not the switch's changes nothing.
//! - A switch not confirmed drops the reading: "Still on …" is said only from the reading the
//!   desktop takes after the failure.
//! - A switch not answered in [`GIVE_UP`] is not confirmed, so its chips never wait forever. A
//!   switch the desktop thread had no room for is not confirmed at once; nothing reached the
//!   sound system, so the reading stays.
//! - A reading that shows the codec a switch not confirmed asked for clears it: the switch
//!   happened after all.
//! - With no desktop (a replay), the page reads "not on this system".

use std::time::{Duration, Instant};

use dc_api::desktop::DesktopError;
use dc_api::desktop::codec::{CodecReading, Link, Offer};
use dc_api::desktop::service::{CodecCommand, Command, Desktop};
use dc_core::DeviceId;

use crate::view::connection::CodecState;

/// How often the sound system is read while the page is open.
pub const READ_EVERY: Duration = Duration::from_secs(2);
/// A reading older than this is not shown.
pub const CURRENT_FOR: Duration = Duration::from_secs(6);
/// A read not answered in this time may be asked again. Longer than the desktop thread's
/// longest switch (10 reads 200 ms apart), which a read may wait behind.
const ASK_AGAIN: Duration = Duration::from_secs(10);
/// A switch not answered in this time is not confirmed. Past `ASK_AGAIN` (10 s), which already
/// covers the desktop thread's longest switch and a read it may wait behind.
pub const GIVE_UP: Duration = Duration::from_secs(15);
const _: () = assert!(GIVE_UP.as_millis() > ASK_AGAIN.as_millis());

/// What "not on this system" reads as, for a run with no desktop.
static NONE: Result<CodecReading, DesktopError> = Err(DesktopError::NotOnThisSystem);

/// A switch sent and not answered.
#[derive(Debug, Clone)]
struct Sent {
    request: u64,
    /// When it was sent.
    at: Instant,
    device: DeviceId,
    to: Offer,
}

/// The app's side of the headset codecs.
#[derive(Debug, Default)]
pub struct Codecs {
    reading: Option<(Result<CodecReading, DesktopError>, Instant)>,
    /// A read asked and not answered, since then.
    asked: Option<Instant>,
    next: u64,
    sent: Option<Sent>,
    /// The last switch not confirmed: the headset and the codec asked for ("Try again").
    not_confirmed: Option<(DeviceId, Offer)>,
}

impl Codecs {
    /// A page shows the codec: asks for a reading when one is due, `every` apart. Returns whether
    /// a reading went out of date (the page must be drawn again).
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
        if due && !asking && desktop.send(Command::Codec(CodecCommand::Read)) {
            self.asked = Some(now);
        }
        self.reading
            .as_ref()
            .is_some_and(|(_, at)| since(*at) >= CURRENT_FOR)
    }

    /// What the page of `device` shows at `now`.
    pub fn state(&self, desktop: &Desktop, device: DeviceId, now: Instant) -> CodecState<'_> {
        if !desktop.present() {
            return CodecState {
                reading: Some(&NONE),
                waiting: None,
                not_confirmed: None,
            };
        }
        CodecState {
            reading: self
                .reading
                .as_ref()
                .filter(|(_, at)| now.saturating_duration_since(*at) < CURRENT_FOR)
                .map(|(reading, _)| reading),
            waiting: self
                .sent
                .as_ref()
                .filter(|s| s.device == device)
                .map(|s| &s.to),
            not_confirmed: self
                .not_confirmed
                .as_ref()
                .filter(|(d, _)| *d == device)
                .map(|(_, to)| to),
        }
    }

    /// Whether a switch waits for the sound system's answer.
    pub fn write_pending(&self) -> bool {
        self.sent.is_some()
    }

    /// Asks the sound system to switch `device` to `to` at `now`. Nothing is sent while another
    /// switch waits. A switch the desktop thread has no room for is not confirmed.
    pub fn switch(&mut self, desktop: &Desktop, device: DeviceId, to: Offer, now: Instant) {
        if self.sent.is_some() {
            return;
        }
        self.next = self.next.wrapping_add(1);
        let request = self.next;
        let command = CodecCommand::Switch {
            request,
            device,
            to: to.clone(),
        };
        if desktop.send(Command::Codec(command)) {
            self.sent = Some(Sent {
                request,
                at: now,
                device,
                to,
            });
            self.not_confirmed = None;
        } else {
            tracing::warn!("a codec switch was dropped: the desktop thread is behind");
            // Nothing reached the sound system: the reading is still true, so it stays.
            self.not_confirmed = Some((device, to));
        }
    }

    /// How long until the waiting switch is given up, if one waits.
    pub fn give_up_after(&self, now: Instant) -> Option<Duration> {
        self.sent
            .as_ref()
            .map(|s| GIVE_UP.saturating_sub(now.saturating_duration_since(s.at)))
    }

    /// Gives up a switch not answered [`GIVE_UP`] after it was sent: it is not confirmed. Returns
    /// whether the page changed.
    pub fn expire(&mut self, now: Instant) -> bool {
        let Some(sent) = self
            .sent
            .take_if(|s| now.saturating_duration_since(s.at) >= GIVE_UP)
        else {
            return false;
        };
        tracing::warn!("the sound system did not answer a codec switch in time");
        self.not_confirmed = Some((sent.device, sent.to));
        // The switch may or may not have happened: nothing is current until the next reading.
        self.reading = None;
        true
    }

    /// Takes the desktop's answer. Returns whether the page changed.
    pub fn answer(
        &mut self,
        request: Option<u64>,
        result: Result<CodecReading, DesktopError>,
        now: Instant,
    ) -> bool {
        let Some(request) = request else {
            self.asked = None;
            // A switch given up that happened after all: the reading shows the codec asked for,
            // so "Still on …" with "Try again" would be false.
            if let (Some((device, Offer::Named(to))), Ok(reading)) = (&self.not_confirmed, &result)
                && reading
                    .headsets
                    .get(device)
                    .is_some_and(|h| matches!(&h.link, Link::Music(c) if c == to))
            {
                self.not_confirmed = None;
            }
            self.reading = Some((result, now));
            return true;
        };
        let Some(sent) = self.sent.take_if(|s| s.request == request) else {
            // Not the switch that waits: changes nothing.
            return false;
        };
        match result {
            Ok(reading) => self.reading = Some((Ok(reading), now)),
            Err(error) => {
                tracing::warn!(%error, "the sound system did not confirm a codec switch");
                self.not_confirmed = Some((sent.device, sent.to));
                // The desktop reads again after a failed switch; until then nothing is current.
                self.reading = None;
            }
        }
        true
    }
}

#[cfg(test)]
mod tests;
