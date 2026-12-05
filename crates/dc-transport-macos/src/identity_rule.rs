//! Pure decisions of the cold-SDP-cache identification (M3 review I1, carry from M4a).
//!
//! A connected device with no cached service records is listed as not identified yet. The
//! IOBluetooth layer runs one SDP query for it; these rules decide when to start it and what its
//! outcome means. The mirror on Windows is `needs_uncached_requery` (W3).

use crate::error::{MacError, from_ioreturn};
use std::time::Duration;

/// How long an identification query may take before it is given up as [`MacError::Timeout`].
/// Behaviour defined here; the docs give no figure.
pub const IDENTITY_TIMEOUT: Duration = Duration::from_secs(10);

/// Where the query for one device stands on this connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueryState {
    /// None started yet.
    Idle,
    /// One is running.
    InFlight,
    /// One finished or failed; it is not repeated on this connection.
    Tried,
}

/// What the layer knows about one device when it decides whether to query it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IdentityFacts {
    /// macOS says the device is connected.
    pub connected: bool,
    /// macOS has cached service records for it (`services` is not nil).
    pub cached: bool,
    /// Where its query stands.
    pub query: QueryState,
}

/// Whether to start an SDP query.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdentityAction {
    /// Run `performSDPQuery:` once.
    Query,
    /// Do nothing.
    Skip,
}

/// Query only a connected device with no cached records, once per connection: a query that
/// found nothing must not repeat on every relist.
#[must_use]
pub fn identity_action(facts: IdentityFacts) -> IdentityAction {
    let IdentityFacts {
        connected,
        cached,
        query,
    } = facts;
    match (connected, cached, query) {
        (true, false, QueryState::Idle) => IdentityAction::Query,
        (false, _, QueryState::Idle | QueryState::InFlight | QueryState::Tried)
        | (_, true, QueryState::Idle | QueryState::InFlight | QueryState::Tried)
        | (_, _, QueryState::InFlight | QueryState::Tried) => IdentityAction::Skip,
    }
}

/// Whether a completion callback belongs to the query now stored for its address (review I3).
/// A timed-out target is leaked and may still call back later, after a newer query for the same
/// address started; that late callback must not remove or retire the newer entry. The values are
/// the targets' addresses.
#[must_use]
pub fn is_current_target(stored: usize, callback: usize) -> bool {
    stored == callback
}

/// What a finished query means.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdentityOutcome {
    /// The records are cached now: tell the manager to list again.
    Identified,
    /// The device stays "not identified yet", with this typed reason.
    Failed(MacError),
}

/// The meaning of `sdpQueryComplete:status:`: an error status is its [`MacError`]; success with
/// still no cached records is [`MacError::ServiceNotFound`] (the query ran, nothing arrived).
#[must_use]
pub fn identity_outcome(status: i32, cached: bool) -> IdentityOutcome {
    match from_ioreturn(status) {
        Some(error) => IdentityOutcome::Failed(error),
        None if cached => IdentityOutcome::Identified,
        None => IdentityOutcome::Failed(MacError::ServiceNotFound),
    }
}

/// Whether a query started `elapsed` ago has timed out.
#[must_use]
pub fn identity_timed_out(elapsed: Duration) -> bool {
    elapsed >= IDENTITY_TIMEOUT
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts(connected: bool, cached: bool, query: QueryState) -> IdentityFacts {
        IdentityFacts {
            connected,
            cached,
            query,
        }
    }

    #[test]
    fn only_a_connected_uncached_untried_device_is_queried() {
        // Behaviour defined here (carry from the M3 review I1; mirrors W3 needs_uncached_requery).
        assert_eq!(
            identity_action(facts(true, false, QueryState::Idle)),
            IdentityAction::Query
        );
        for skip in [
            facts(false, false, QueryState::Idle),
            facts(true, true, QueryState::Idle),
            facts(true, false, QueryState::InFlight),
            facts(true, false, QueryState::Tried),
        ] {
            assert_eq!(identity_action(skip), IdentityAction::Skip);
        }
    }

    #[test]
    fn a_finished_query_identifies_or_fails_with_a_typed_reason() {
        assert_eq!(identity_outcome(0, true), IdentityOutcome::Identified);
        assert_eq!(
            identity_outcome(0, false),
            IdentityOutcome::Failed(MacError::ServiceNotFound)
        );
        assert_eq!(
            // derived-doc: IOReturn.h, kIOReturnTimeout = iokit_common_err(0x2d6) = 0xE00002D6
            // (https://raw.githubusercontent.com/apple-oss-distributions/xnu/main/iokit/IOKit/IOReturn.h,
            // read 2026-11-30; same source as `error.rs` `ioreturn_codes_map`).
            identity_outcome(i32::from_ne_bytes(0xE000_02D6_u32.to_ne_bytes()), false),
            IdentityOutcome::Failed(MacError::Timeout)
        );
    }

    #[test]
    fn a_late_completion_of_an_old_target_is_not_the_current_query() {
        // Review I3 (behaviour defined here): only the stored target's own callback counts.
        assert!(is_current_target(0x1000, 0x1000));
        assert!(!is_current_target(0x2000, 0x1000));
    }

    #[test]
    fn a_query_times_out_after_the_limit() {
        assert!(!identity_timed_out(Duration::from_secs(9)));
        assert!(identity_timed_out(IDENTITY_TIMEOUT));
    }
}
