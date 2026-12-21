//! Our rules A1 and A4 (one start per confirmation, nothing sent again, the sound's state never
//! guessed), not output of the app. What the earbuds answer becomes a `FindSound` in dc-api
//! (`session/oppo/tests/find.rs`, `session/galaxy/tests/find.rs`); here it is what the app makes of
//! it.

use dc_api::{DeviceSnapshot, FIND_EFFECT};

use super::*;

fn noon() -> Timestamp {
    Timestamp::from_millis(1_000)
}

fn id(n: u8) -> DeviceId {
    DeviceId::from_bytes([n; 16])
}

fn confirmation(n: u8) -> Confirmation {
    let device = DeviceSnapshot::not_connected(id(n), Some("Trail Buds".to_owned()), None, None);
    Confirmation::shown(&device, FIND_EFFECT)
}

fn ring(sound: FindSound) -> Option<Ring> {
    Ring::of(sound, &FindAsk::default())
}

fn asked(starting: bool, stopping: bool, refused: Option<FindAction>) -> FindAsk {
    FindAsk {
        starting,
        stopping,
        refused: refused.map(|action| (action, ApiError::NotConnected)),
    }
}

/// Every sound that may go on, once a stop is needed.
fn may_ring() -> [FindSound; 6] {
    let (at, sent_at) = (noon(), noon());
    [
        FindSound::Starting { sent_at },
        FindSound::Accepted { at },
        FindSound::Sent { at },
        FindSound::Stopping {
            sent_at,
            accepted: true,
        },
        FindSound::StopNotConfirmed { sent_at },
        FindSound::LinkEnded { sent_at },
    ]
}

#[test]
fn a_start_is_known_only_from_its_answer() {
    let (at, sent_at) = (noon(), noon());
    assert_eq!(
        ring(FindSound::Accepted { at }),
        Some(Ring::Started(noon()))
    );
    assert_eq!(ring(FindSound::Starting { sent_at }), Some(Ring::Starting));
    // It may have reached them, so a stop must stay on the page.
    assert_eq!(ring(FindSound::Sent { at }), Some(Ring::StartNotConfirmed));
    // Not sent yet: the ticket alone says that it waits.
    let waits = asked(true, false, None);
    assert_eq!(Ring::of(FindSound::Quiet, &waits), Some(Ring::Starting));
    // Refused before it was sent, or by the earbuds.
    let refused = asked(false, false, Some(FindAction::Start));
    assert_eq!(Ring::of(FindSound::Quiet, &refused), None);
}

#[test]
fn only_a_confirmed_stop_makes_them_quiet() {
    assert_eq!(ring(FindSound::Quiet), None);
    let sent_at = noon();
    assert_eq!(
        ring(FindSound::StopNotConfirmed { sent_at }),
        Some(Ring::StopNotConfirmed)
    );
    for sound in may_ring() {
        // A stop that could not be sent, whatever the reason.
        let not_sent = asked(false, false, Some(FindAction::Stop));
        assert_eq!(
            Ring::of(sound, &not_sent),
            Some(Ring::StopNotConfirmed),
            "{sound:?}"
        );
        let waits = asked(false, true, None);
        assert!(
            matches!(Ring::of(sound, &waits), Some(Ring::Stopping(_))),
            "{sound:?}"
        );
        assert!(ring(sound).is_some(), "{sound:?}");
    }
}

#[test]
fn a_stop_that_waits_keeps_the_time_of_an_accepted_start_only() {
    let sent_at = noon();
    for (accepted, at) in [(true, Some(noon())), (false, None)] {
        assert_eq!(
            ring(FindSound::Stopping { sent_at, accepted }),
            Some(Ring::Stopping(at))
        );
    }
}

#[test]
fn one_dialog_opens() {
    let mut finds = Finds::new();
    assert!(finds.open(id(1), confirmation(1)));
    assert_eq!(finds.dialog(), Some(id(1)));
    assert!(!finds.open(id(2), confirmation(2)), "one is open");
    finds.cancel();
    assert_eq!(finds.dialog(), None);
    assert_eq!(finds.of(id(1)), FindAsk::default(), "Cancel starts nothing");
}

#[test]
fn a_new_link_ends_a_refusal_and_keeps_the_sound() {
    let mut finds = Finds::new();
    finds
        .refusals
        .insert(id(2), (FindAction::Start, ApiError::NotConnected));
    finds.link_changed(id(2));
    assert_eq!(finds.of(id(2)).refused, None);
    let sent_at = noon();
    assert_eq!(ring(FindSound::LinkEnded { sent_at }), Some(Ring::LinkLost));
}

#[test]
fn a_device_that_disconnects_closes_its_dialog_and_one_that_leaves_is_dropped() {
    let mut finds = Finds::new();
    finds
        .refusals
        .insert(id(1), (FindAction::Start, ApiError::NotConnected));
    assert!(finds.open(id(2), confirmation(2)));
    finds.retain(&[id(1), id(2)], &[id(2)]);
    assert_eq!(finds.dialog(), Some(id(2)));
    finds.retain(&[id(1), id(2)], &[id(1)]);
    assert_eq!(finds.dialog(), None, "its device is not connected");
    assert!(finds.of(id(1)).refused.is_some());
    finds.retain(&[id(2)], &[id(2)]);
    assert_eq!(finds.of(id(1)).refused, None);
}

// With no manager nothing is sent, and it is said.
#[test]
fn what_cannot_be_asked_for_is_refused() {
    let mut finds = Finds::new();
    assert!(!finds.confirm(None), "no dialog is open");
    assert!(finds.open(id(1), confirmation(1)));
    assert!(!finds.confirm(None));
    assert_eq!(finds.dialog(), None, "the confirmation is used up");
    assert_eq!(
        finds.of(id(1)).refused,
        Some((FindAction::Start, ApiError::NotConnected))
    );
    let stop = crate::view::oppo::find::STOP_SETTING;
    assert!(!finds.stop(None, id(1), stop));
    assert_eq!(
        finds.of(id(1)).refused,
        Some((FindAction::Stop, ApiError::NotConnected))
    );
}
