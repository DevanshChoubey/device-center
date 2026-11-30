//! Refused opens: the OS said no (`Unsupported`, `PermissionDenied`), so no supervisor runs until
//! the refusal is cleared, and the device's snapshot shows why.

use dc_core::{LinkState, ReadError, Timestamp};
use dc_transport::{BtAddr, PERMISSION_DENIED, TransportError};

use super::kind::Kind;
use super::table::{Listing, os_link};
use super::{Control, Entry, Shared, supervisor};

/// Why the OS refuses to open this device at all, if that is what `error` says. Exhaustive: a new
/// transport error must be placed here (rule A3).
pub(super) fn refusal(error: &TransportError) -> Option<&'static str> {
    match error {
        TransportError::Unsupported { reason } => Some(reason),
        TransportError::PermissionDenied => Some(PERMISSION_DENIED),
        TransportError::AdapterMissing
        | TransportError::AdapterOff
        | TransportError::NotPaired
        | TransportError::NotConnected
        | TransportError::ProfileBusy
        | TransportError::Timeout
        | TransportError::Os(_) => None,
    }
}

impl Entry {
    /// Allows the next listing to spawn a supervisor again, and takes the refusal off the
    /// snapshot: the device shows as not connected, every reading `NotConnected`, until the next
    /// listing says otherwise (a supervisor then moves it to `Connecting`). Without a refusal it
    /// changes nothing.
    pub(super) fn clear_refusal(&mut self, now: Timestamp) {
        if self.refused.take().is_none() {
            return;
        }
        if matches!(self.control, Control::Refused(_)) {
            self.control = Control::Idle;
        }
        if let Kind::SonyV1 { model, profile } = self.kind {
            let session = supervisor::SessionKind::SonyV1 { model, profile };
            self.state.send_if_modified(|s| {
                let before = s.clone();
                if !matches!(s.link, LinkState::NotConnected { .. }) {
                    s.link = LinkState::NotConnected {
                        last_seen: Some(now),
                    };
                }
                session.unreadable(s, &ReadError::NotConnected);
                *s != before
            });
        }
    }
}

/// Clears the refusal of the device with this address.
pub(super) fn clear_refusals(shared: &Shared, addr: BtAddr) {
    let now = shared.clock.now();
    for entry in shared.devices().values_mut() {
        if entry.addr == addr {
            entry.clear_refusal(now);
        }
    }
}

/// With the event stream closed nothing relists a refused device, so none may show as connected.
pub(super) fn mark_refused_events_closed(shared: &Shared) {
    let now = shared.clock.now();
    for entry in shared.devices().values_mut() {
        if let (Some(_), Kind::SonyV1 { model, profile }) = (entry.refused, entry.kind) {
            let session = supervisor::SessionKind::SonyV1 { model, profile };
            entry.mark_events_closed(session, now);
        }
    }
}

impl Entry {
    /// A refused device whose connection can no longer be followed: not connected as of `now`,
    /// every reading saying so. `refused` stays set, so no open happens either.
    pub(super) fn mark_events_closed(&self, session: supervisor::SessionKind, now: Timestamp) {
        let Some(reason) = self.refused else {
            return;
        };
        self.state.send_if_modified(|s| {
            let before = s.clone();
            if !matches!(s.link, LinkState::NotConnected { .. }) {
                s.link = LinkState::NotConnected {
                    last_seen: Some(now),
                };
            }
            session.refused_events_closed(s, reason);
            *s != before
        });
    }
}

/// A listed device whose open the OS refused has no supervisor: keep its link following the OS,
/// end the refusal when the listing says it disconnected, and never show it connected once the
/// event stream is closed.
pub(super) fn follow_refused(
    entry: &mut Entry,
    session: supervisor::SessionKind,
    connected: bool,
    listing: Listing,
) {
    let now = listing.now;
    if !listing.events_open {
        // Nothing would list this device again, so a `Connected` link would outlive the truth.
        entry.mark_events_closed(session, now);
    } else if !connected {
        // A later `connected: true` is a new connection.
        entry.clear_refusal(now);
    } else {
        entry
            .state
            .send_if_modified(|s| os_link(&mut s.link, true, now));
    }
}
