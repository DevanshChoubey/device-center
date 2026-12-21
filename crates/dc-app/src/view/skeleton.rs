//! When a skeleton may stand in for a value: only while a read is in flight right now.
//!
//! A shimmer means "the device is being asked" (rule A1, design/mock/NOTES.md "Skeleton loading").
//! So a value is a skeleton only when the link is [`LinkState::Connecting`], or is
//! [`LinkState::Connected`] and younger than the session's reply deadline ([`REPLY_WAIT`]) or its
//! session says it still waits for a first reading (`DeviceSnapshot::awaiting_first_read`), and
//! the value is one nothing has answered yet. Everything else keeps its words: a stale value
//! with its "values from" line, an unsupported feature, a typed error, a busy control channel,
//! a pending write (its value is a value), a device never read that is not connecting, and a
//! device that stopped answering (`Reconnecting`, the drawn link of a silent one).
//!
//! The functions take the link and the reading as the screens draw them (`core::drawn`), and the
//! time from [`Now`], never from egui, so a test's paused clock decides the deadline.

use std::time::Duration;

use dc_api::{DeviceSnapshot, REPLY_WAIT};
use dc_core::{LinkState, ReadError, Reading};

use super::time::Now;

/// The hidden label of a value not read yet (mock `vh("Not read yet")`).
pub const NOT_READ_YET: &str = "Not read yet";
/// The hidden label of the battery part placeholders (mock :679, :690).
pub const BATTERY_NOT_READ_YET: &str = "Battery: not read yet";
/// The hidden label of the listening mode strip (mock :664).
pub const MODE_STRIP_NOT_READ_YET: &str = "Listening mode: not read yet";
/// The hidden label of the Home card's mode line (mock :717).
pub const MODE_NOT_READ_YET: &str = "Mode: not read yet";
/// The hidden label of the Add device scan rows (mock :1232).
pub const SEARCHING: &str = "Searching for nearby devices";
/// The hidden label of the model line while the model is checked (mock :1253).
pub const MODEL_NOT_READ_YET: &str = "Model: not read yet";

/// How long a connected link is young enough for a first read to be in flight.
pub const DEADLINE: Duration = REPLY_WAIT;

/// Whether a read on this link can be in flight now: the link is connecting, or is connected and
/// younger than [`DEADLINE`] at `now`.
pub fn link_in_flight(link: &LinkState, now: &Now) -> bool {
    match link {
        LinkState::Connecting => true,
        LinkState::Connected { since } => {
            // A link that came up after `now` (the clock stepped back) has no age we can trust:
            // it is past the deadline, so a shimmer always ends.
            let age = now.at.as_millis().saturating_sub(since.as_millis());
            u128::try_from(age).is_ok_and(|ms| ms < DEADLINE.as_millis())
        }
        LinkState::Reconnecting { .. }
        | LinkState::Lost { .. }
        | LinkState::NotConnected { .. } => false,
    }
}

/// How long until a connected link passes [`DEADLINE`], when it has not yet: the time to wake for
/// so a still placeholder turns into its text on time.
pub fn time_left(link: &LinkState, now: &Now) -> Option<Duration> {
    match link {
        LinkState::Connected { since } if link_in_flight(link, now) => {
            let age = now.at.as_millis().saturating_sub(since.as_millis());
            let age = Duration::from_millis(u64::try_from(age).unwrap_or(0));
            Some(DEADLINE.saturating_sub(age))
        }
        LinkState::Connecting
        | LinkState::Connected { .. }
        | LinkState::Reconnecting { .. }
        | LinkState::Lost { .. }
        | LinkState::NotConnected { .. } => None,
    }
}

/// Whether `reading` is a value a read in flight has not delivered: `None` (a part the snapshot
/// has no reading of yet) or `Error(NotReadYet)`, on a link that is in flight. While the link is
/// connecting, a device never read still carries `Error(NotConnected)`: that counts as not read.
pub fn in_flight<T>(link: &LinkState, reading: Option<&Reading<T>>, now: &Now) -> bool {
    link_in_flight(link, now) && unanswered(link, reading)
}

/// Whether nothing has answered `reading` yet on this link.
fn unanswered<T>(link: &LinkState, reading: Option<&Reading<T>>) -> bool {
    let connecting = matches!(link, LinkState::Connecting);
    match reading {
        None => true,
        Some(Reading::Value { .. } | Reading::Unsupported { .. }) => false,
        Some(Reading::Error(error)) => match error {
            ReadError::NotReadYet => true,
            ReadError::NotConnected => connecting,
            // Typed results: the device answered, or cannot, or another app is in the way.
            ReadError::ControlChannelBusy
            | ReadError::HeldBySystem
            | ReadError::ConnectionRefused
            | ReadError::NoReply
            | ReadError::ModelNotRecognised
            | ReadError::FeatureNotOnModel
            | ReadError::LinkDropped
            | ReadError::NotReported
            | ReadError::InvalidValue { .. } => false,
        },
    }
}

/// Whether the device's session waits for a first reading past [`DEADLINE`]. The session ends it,
/// so it needs no wake: the next snapshot draws the text.
fn session_waits(snapshot: &DeviceSnapshot) -> bool {
    snapshot.awaiting_first_read && matches!(snapshot.link, LinkState::Connected { .. })
}

/// [`link_in_flight`] for a device: also while its session still waits for a first reading.
pub fn device_in_flight(snapshot: &DeviceSnapshot, now: &Now) -> bool {
    session_waits(snapshot) || link_in_flight(&snapshot.link, now)
}

/// [`in_flight`] for a part of a device: also while its session still waits for a first reading.
pub fn part_in_flight<T>(
    snapshot: &DeviceSnapshot,
    reading: Option<&Reading<T>>,
    now: &Now,
) -> bool {
    in_flight(&snapshot.link, reading, now)
        || (session_waits(snapshot) && unanswered(&snapshot.link, reading))
}

/// [`part_in_flight`] for a reading that is there.
pub fn reading_in_flight<T>(snapshot: &DeviceSnapshot, reading: &Reading<T>, now: &Now) -> bool {
    part_in_flight(snapshot, Some(reading), now)
}

#[cfg(test)]
mod tests {
    use dc_core::{Freshness, Timestamp, WriteState};

    use super::*;
    use crate::view::fixtures::{at, now};

    fn since(secs_before_now: i64) -> LinkState {
        // The fixture's now is 14:32:00.
        LinkState::Connected {
            since: Timestamp::from_millis(
                at("2026-11-25T14:32:00Z")
                    .as_millis()
                    .saturating_sub(secs_before_now.saturating_mul(1000)),
            ),
        }
    }

    const UNREAD: Option<&Reading<u8>> = Some(&Reading::Error(ReadError::NotReadYet));

    // derived-doc: design/mock/NOTES.md "Skeleton loading" (Ends) and the owner's ruling of
    // 2026-12-01: a skeleton only while Connecting, or Connected with the value at NotReadYet and
    // the link younger than the session's reply deadline (REPLY_WAIT, 5 s).
    #[test]
    fn a_connecting_link_with_a_value_not_read_is_in_flight() {
        let c = LinkState::Connecting;
        assert!(in_flight(&c, UNREAD, &now()));
        assert!(in_flight::<u8>(&c, None, &now()));
        // A device never read carries NotConnected until its session starts.
        let never: Reading<u8> = Reading::Error(ReadError::NotConnected);
        assert!(in_flight(&c, Some(&never), &now()));
    }

    #[test]
    fn a_young_connected_link_is_in_flight_until_the_deadline() {
        assert!(in_flight(&since(0), UNREAD, &now()));
        assert!(in_flight(&since(4), UNREAD, &now()));
        assert!(
            !in_flight(&since(5), UNREAD, &now()),
            "the deadline is exclusive"
        );
        assert!(!in_flight(&since(60), UNREAD, &now()));
        // Corrected (was: in flight). A clock that reads before the link came up gives no age to
        // trust; a shimmer must always end, so it is past the deadline (rule A1, NOTES.md "Ends").
        assert!(!in_flight(&since(-3), UNREAD, &now()));
        assert_eq!(time_left(&since(-3), &now()), None);
    }

    // provenance: derived-doc, CLAUDE.md "Never show stale, partial or guessed device state as
    // current": "did not answer" is not true while the session still waits.
    #[test]
    fn a_reading_the_session_still_awaits_is_in_flight_past_the_deadline() {
        let unread: Reading<u8> = Reading::Error(ReadError::NotReadYet);
        let mut s = crate::view::fixtures::studio_cans(80);
        s.link = since(9);
        s.awaiting_first_read = true;
        assert!(reading_in_flight(&s, &unread, &now()));
        assert!(part_in_flight::<u8>(&s, None, &now()));
        assert!(device_in_flight(&s, &now()));
        let silent: Reading<u8> = Reading::Error(ReadError::NoReply);
        assert!(!reading_in_flight(&s, &silent, &now()));

        s.awaiting_first_read = false;
        assert!(!reading_in_flight(&s, &unread, &now()));
        assert!(!device_in_flight(&s, &now()));

        s.awaiting_first_read = true;
        s.link = LinkState::Reconnecting {
            lost_at: at("2026-11-25T14:31:58Z"),
        };
        assert!(!reading_in_flight(&s, &unread, &now()));
        assert!(!device_in_flight(&s, &now()));
    }

    #[test]
    fn a_connected_link_is_never_waiting_on_not_connected() {
        let r: Reading<u8> = Reading::Error(ReadError::NotConnected);
        assert!(!in_flight(&since(1), Some(&r), &now()));
    }

    // NOTES.md "Where it deliberately does NOT appear".
    #[test]
    fn typed_results_and_unsupported_are_never_in_flight() {
        for link in [LinkState::Connecting, since(1)] {
            for error in [
                ReadError::ControlChannelBusy,
                ReadError::NoReply,
                ReadError::ModelNotRecognised,
                ReadError::FeatureNotOnModel,
                ReadError::LinkDropped,
                ReadError::NotReported,
                ReadError::InvalidValue {
                    what: "mode",
                    raw: 7,
                },
            ] {
                let r: Reading<u8> = Reading::Error(error);
                assert!(!in_flight(&link, Some(&r), &now()), "{r:?}");
            }
            let unsupported: Reading<u8> = Reading::Unsupported {
                reason: "not on this model".to_owned(),
            };
            assert!(!in_flight(&link, Some(&unsupported), &now()));
        }
    }

    #[test]
    fn a_stale_value_or_a_pending_write_is_never_a_skeleton() {
        let stale: Reading<u8> = Reading::Value {
            value: 1,
            freshness: Freshness::Stale {
                since: at("2026-11-25T14:29:00Z"),
            },
        };
        assert!(!in_flight(&LinkState::Connecting, Some(&stale), &now()));
        let pending: Reading<WriteState<u8>> = Reading::Value {
            value: WriteState::Pending {
                requested: 2,
                last_confirmed: 1,
                since: at("2026-11-25T14:31:59Z"),
            },
            freshness: Freshness::Live {
                received_at: at("2026-11-25T14:32:00Z"),
            },
        };
        assert!(!in_flight(&since(1), Some(&pending), &now()));
    }

    #[test]
    fn a_link_that_is_not_coming_up_is_never_in_flight() {
        for link in [
            LinkState::Reconnecting {
                lost_at: at("2026-11-25T14:29:00Z"),
            },
            LinkState::Lost {
                at: at("2026-11-25T14:29:00Z"),
            },
            LinkState::NotConnected { last_seen: None },
            LinkState::NotConnected {
                last_seen: Some(at("2026-11-24T19:05:00Z")),
            },
        ] {
            assert!(!in_flight(&link, UNREAD, &now()), "{link:?}");
            assert!(!in_flight::<u8>(&link, None, &now()), "{link:?}");
        }
    }

    #[test]
    fn the_time_left_counts_down_to_the_deadline() {
        assert_eq!(time_left(&since(1), &now()), Some(Duration::from_secs(4)));
        assert_eq!(time_left(&since(5), &now()), None);
        assert_eq!(time_left(&LinkState::Connecting, &now()), None);
    }
}
