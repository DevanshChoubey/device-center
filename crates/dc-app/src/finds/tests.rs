//! Our rules A1 and A4 (one start per confirmation, nothing sent again, the sound's state never
//! guessed), not output of the app. No manager is needed: the answers are given to `after`.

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

/// One device in `ring`, with no command waiting.
fn ringing(ring: Ring) -> Finds {
    let mut finds = Finds::new();
    finds.by_device.insert(id(1), Find { ring, ticket: None });
    finds
}

fn ring_after(ring: Ring, answer: Result<WriteOutcome, ApiError>) -> Option<Ring> {
    match after(ring, answer, noon()) {
        After::Ring(ring) => Some(ring),
        After::Quiet => None,
        After::Refused(error) => panic!("not a refusal: {error}"),
    }
}

#[test]
fn a_start_is_known_only_from_its_answer() {
    let start = |answer| ring_after(Ring::Starting, answer);
    assert_eq!(
        start(Ok(WriteOutcome::Confirmed)),
        Some(Ring::Started(noon()))
    );
    // It may have reached them, so a stop must stay on the page.
    for lost in [
        Ok(WriteOutcome::NotConfirmed),
        Err(ApiError::Shutdown),
        Err(ApiError::Transport("link lost".to_owned())),
    ] {
        assert_eq!(start(lost), Some(Ring::StartNotConfirmed));
    }
    let refused = after(Ring::Starting, Err(ApiError::NotConnected), noon());
    assert!(matches!(refused, After::Refused(ApiError::NotConnected)));
}

#[test]
fn only_a_confirmed_stop_makes_them_quiet() {
    let stop = |answer| ring_after(Ring::Stopping(Some(noon())), answer);
    assert_eq!(stop(Ok(WriteOutcome::Confirmed)), None);
    for not in [
        Ok(WriteOutcome::NotConfirmed),
        Err(ApiError::NotConnected),
        Err(ApiError::Shutdown),
    ] {
        assert_eq!(stop(not), Some(Ring::StopNotConfirmed));
    }
}

#[test]
fn one_dialog_opens_and_none_over_a_sound() {
    let mut finds = Finds::new();
    assert!(finds.open(id(1), confirmation(1)));
    assert_eq!(finds.dialog(), Some(id(1)));
    assert!(!finds.open(id(2), confirmation(2)), "one is open");
    finds.cancel();
    assert_eq!(finds.dialog(), None);
    assert_eq!(finds.ring(id(1)), None, "Cancel starts nothing");

    let mut finds = ringing(Ring::StopNotConfirmed);
    assert!(!finds.open(id(1), confirmation(1)), "they may be ringing");
}

#[test]
fn a_lost_link_keeps_the_sound_and_ends_a_refusal() {
    let mut finds = ringing(Ring::Started(noon()));
    finds.refusals.insert(id(2), ApiError::NotConnected);
    finds.link_changed(id(1));
    finds.link_changed(id(2));
    assert_eq!(finds.ring(id(1)), Some(Ring::LinkLost));
    assert!(Ring::LinkLost.can_stop(), "a way to stop stays");
    assert_eq!(finds.refusal(id(2)), None);
    assert_eq!(finds.ring(id(2)), None);
}

#[test]
fn a_device_that_disconnects_closes_its_dialog_and_one_that_leaves_is_dropped() {
    let mut finds = ringing(Ring::Started(noon()));
    assert!(finds.open(id(2), confirmation(2)));
    finds.retain(&[id(1), id(2)], &[id(2)]);
    assert_eq!(finds.dialog(), Some(id(2)));
    finds.retain(&[id(1), id(2)], &[id(1)]);
    assert_eq!(finds.dialog(), None, "its device is not connected");
    assert_eq!(finds.ring(id(1)), Some(Ring::Started(noon())));
    finds.retain(&[id(2)], &[id(2)]);
    assert_eq!(finds.ring(id(1)), None);
}

#[test]
fn a_stop_waits_for_the_command_before_it() {
    for ring in [Ring::Starting, Ring::Stopping(None)] {
        assert!(!ring.can_stop(), "{ring:?}");
    }
    for ring in [
        Ring::Started(noon()),
        Ring::StartNotConfirmed,
        Ring::StopNotConfirmed,
        Ring::LinkLost,
    ] {
        assert!(ring.can_stop(), "{ring:?}");
    }
}
