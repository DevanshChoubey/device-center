//! The conversations with an open device.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use dc_core::Clock;
use dc_protocol::input::{self, Conversation, Exchange, Found, Presence};
use dc_transport::input::{HidError, InputBus, InputLink};

use super::{InputState, Known, RESCAN, SLICE};

/// What one conversation heard.
pub(super) struct Heard {
    pub(super) found: Vec<Found>,
    /// The slots nothing is known of ([`Conversation::unheard`]).
    pub(super) unheard: Vec<u8>,
}

impl Heard {
    fn of(talk: &dyn Conversation) -> Self {
        Self {
            found: talk.found(),
            unheard: talk.unheard(),
        }
    }
}

/// Has the whole conversation with one interface.
pub(super) fn ask(bus: &dyn InputBus, known: &Known, stop: &AtomicBool) -> Result<Heard, HidError> {
    let model = known.interface.model;
    if input::opened_only_for_settings(model) {
        bus.may_open(&known.interface)?;
        return Ok(Heard::of(&*input::ask(model)));
    }
    let mut link = bus.open(&known.interface)?;
    let mut talk = if known.system_battery {
        input::ask_without_battery(model)
    } else {
        input::ask(model)
    };
    let failed = |talk: &dyn Conversation, error: HidError| match error {
        // One transfer failed: what was read before it stands.
        HidError::Os(_) if talk.found().iter().any(|f| f.presence == Presence::On) => {
            Ok(Heard::of(talk))
        }
        HidError::Os(_)
        | HidError::Unplugged
        | HidError::PermissionDenied
        | HidError::NotTheListedInterface
        | HidError::NotOnThisPlatform => Err(error),
    };
    while !stop.load(Ordering::Relaxed)
        && let Some(next) = talk.next()
    {
        match exchange(&mut *link, &next, stop) {
            Ok(Some(report)) => hear(report, |r| talk.answer(r)),
            Ok(None) => {}
            Err(error) => return failed(&*talk, error),
        }
    }
    Ok(Heard::of(&*talk))
}

/// Gives a report to a conversation, and overwrites it afterwards. On a device that answers every program that has it open, it can be the answer to
/// somebody else's question.
pub(super) fn hear(mut report: Vec<u8>, answer: impl FnOnce(&[u8])) {
    answer(&report);
    overwrite(&mut report);
}

/// Puts zeros into `report`, also where nobody reads them afterwards.
pub(super) fn overwrite(report: &mut [u8]) {
    report.fill(0);
    std::hint::black_box(report);
}

/// Does one exchange; its answer, when one is read and the service is not stopping.
pub(super) fn exchange(
    link: &mut dyn InputLink,
    next: &Exchange,
    stop: &AtomicBool,
) -> Result<Option<Vec<u8>>, HidError> {
    if let Some(frame) = &next.frame {
        link.send(frame)?;
    }
    #[cfg(any(test, feature = "testing"))]
    let quick = QUICK.get();
    #[cfg(not(any(test, feature = "testing")))]
    let quick = false;
    let mut left = if quick { Duration::ZERO } else { next.wait };
    while !left.is_zero() && !stop.load(Ordering::Relaxed) {
        let slice = left.min(SLICE);
        std::thread::sleep(slice);
        left = left.saturating_sub(slice);
    }
    if next.read && !stop.load(Ordering::Relaxed) {
        return link.fetch().map(Some);
    }
    Ok(None)
}

impl Known {
    /// Asks for the batteries now, and says when to ask again.
    pub(super) fn ask_battery(
        &mut self,
        bus: &dyn InputBus,
        key: &[u8; 32],
        clock: &Clock,
        stop: &AtomicBool,
    ) {
        self.system_battery = bus.system_has_battery(&self.interface);
        let heard = ask(bus, self, stop);
        let wait = self.take_in(heard, key, clock);
        let settling = std::mem::take(&mut self.settling);
        let wait = if settling { wait.min(RESCAN) } else { wait };
        self.next = Instant::now().checked_add(wait);
        let snapshots = &self.snapshots;
        let on = |slot: &u8| {
            snapshots
                .get(slot)
                .is_some_and(|s| s.state == InputState::On)
        };
        self.read.retain(|slot, _| on(slot));
        self.keys_read.retain(|slot, _| on(slot));
        // While it was off, another mouse can have taken its slot.
        if !snapshots.values().all(|s| s.state == InputState::On) {
            self.lose_touch();
        }
    }
}

#[cfg(any(test, feature = "testing"))]
std::thread_local! {
    /// Whether a made-up device needs none of the waits: set before a service is made, which takes it over.
    pub(super) static QUICK: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Whether another Device Center is waited for as long as in the real program even so: for a test in which both get their turn.
    pub(super) static PATIENT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
