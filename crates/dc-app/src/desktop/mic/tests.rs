use std::collections::BTreeMap;

use dc_api::desktop::fake;
use dc_api::desktop::mic::{Headset, Keep, Quality};

use super::*;

fn later(now: Instant, millis: u64) -> Instant {
    now.checked_add(Duration::from_millis(millis)).unwrap()
}

fn id(byte: u8) -> DeviceId {
    DeviceId::from_bytes([byte; 16])
}

fn reading(muted: bool) -> MicReading {
    MicReading {
        headsets: BTreeMap::from([(
            id(2),
            Headset {
                muted,
                quality: Quality::Music,
            },
        )]),
        keep: Keep::Off,
        other_mic: true,
    }
}

#[test]
fn with_no_desktop_nothing_is_asked_and_the_page_is_not_on_this_system() {
    let desktop = Desktop::none();
    let mut mics = Mics::default();
    let now = Instant::now();
    assert!(!mics.want(&desktop, now, READ_EVERY));
    mics.set(&desktop, id(2), Control::Mute, true, now);
    let s = mics.state(&desktop, id(2), now);
    assert_eq!(s.reading, Some(&Err(DesktopError::NotOnThisSystem)));
    assert_eq!(s.waiting, None);
    assert_eq!(s.not_confirmed, None);
}

#[test]
fn a_reading_is_asked_once_then_every_two_seconds() {
    let (desktop, remote) = fake::desktop();
    let mut mics = Mics::default();
    let now = Instant::now();
    mics.want(&desktop, now, READ_EVERY);
    assert_eq!(remote.commands(), [Command::Mic(MicCommand::Read)]);
    mics.want(&desktop, later(now, 500), READ_EVERY);
    assert_eq!(remote.commands(), [], "one read at a time");
    assert!(mics.state(&desktop, id(2), now).reading.is_none());
    assert!(mics.answer(None, Ok(reading(false)), later(now, 600)));
    assert_eq!(
        mics.state(&desktop, id(2), later(now, 600)).reading,
        Some(&Ok(reading(false)))
    );
    mics.want(&desktop, later(now, 1_000), READ_EVERY);
    assert_eq!(remote.commands(), [], "not due yet");
    mics.want(&desktop, later(now, 2_600), READ_EVERY);
    assert_eq!(remote.commands(), [Command::Mic(MicCommand::Read)]);
}

#[test]
fn a_read_never_answered_is_asked_again_after_ten_seconds() {
    let (desktop, remote) = fake::desktop();
    let mut mics = Mics::default();
    let now = Instant::now();
    mics.want(&desktop, now, READ_EVERY);
    remote.commands();
    mics.want(&desktop, later(now, 9_999), READ_EVERY);
    assert_eq!(remote.commands(), []);
    mics.want(&desktop, later(now, 10_000), READ_EVERY);
    assert_eq!(remote.commands(), [Command::Mic(MicCommand::Read)]);
}

#[test]
fn a_reading_older_than_six_seconds_is_not_shown() {
    let (desktop, _remote) = fake::desktop();
    let mut mics = Mics::default();
    let now = Instant::now();
    mics.answer(None, Ok(reading(true)), now);
    assert!(!mics.want(&desktop, later(now, 5_999), READ_EVERY));
    assert!(
        mics.state(&desktop, id(2), later(now, 5_999))
            .reading
            .is_some()
    );
    assert!(
        mics.want(&desktop, later(now, 6_000), READ_EVERY),
        "the page is drawn again"
    );
    assert_eq!(mics.state(&desktop, id(2), later(now, 6_000)).reading, None);
}

#[test]
fn a_write_waits_for_its_answer_and_only_one_is_sent() {
    let (desktop, remote) = fake::desktop();
    let mut mics = Mics::default();
    let now = Instant::now();
    mics.answer(None, Ok(reading(false)), now);
    mics.set(&desktop, id(2), Control::Mute, true, now);
    assert_eq!(
        remote.commands(),
        [Command::Mic(MicCommand::SetMute {
            request: 1,
            device: id(2),
            mute: true,
        })]
    );
    mics.set(&desktop, id(2), Control::Keep, true, now);
    assert_eq!(remote.commands(), [], "one write at a time");
    let waiting = Some(Waiting {
        control: Control::Mute,
        to: true,
    });
    assert_eq!(mics.state(&desktop, id(2), now).waiting, waiting);
    assert_eq!(
        mics.state(&desktop, id(3), now).waiting,
        None,
        "another headset's page does not wait"
    );
    // The page keeps the confirmed value until the answer (rule A5).
    assert_eq!(
        mics.state(&desktop, id(2), now).reading,
        Some(&Ok(reading(false)))
    );
    // A late answer to an older request changes nothing.
    assert!(!mics.answer(Some(7), Ok(reading(true)), now));
    assert_eq!(mics.state(&desktop, id(2), now).waiting, waiting);
    assert!(mics.answer(Some(1), Ok(reading(true)), later(now, 300)));
    let s = mics.state(&desktop, id(2), later(now, 300));
    assert_eq!(s.waiting, None);
    assert_eq!(s.reading, Some(&Ok(reading(true))));
    mics.set(&desktop, id(2), Control::Keep, true, now);
    assert_eq!(
        remote.commands(),
        [Command::Mic(MicCommand::SetKeep {
            request: 2,
            keep: true,
        })]
    );
}

#[test]
fn a_write_not_confirmed_keeps_the_old_value_until_the_next_write() {
    let (desktop, remote) = fake::desktop();
    let mut mics = Mics::default();
    let now = Instant::now();
    mics.answer(None, Ok(reading(false)), now);
    mics.set(&desktop, id(2), Control::Mute, true, now);
    remote.commands();
    assert!(mics.answer(
        Some(1),
        Err(DesktopError::Refused(
            "the mute did not read back".to_owned()
        )),
        now
    ));
    let s = mics.state(&desktop, id(2), now);
    assert_eq!(s.waiting, None);
    assert_eq!(
        s.not_confirmed,
        Some(NotConfirmed {
            control: Control::Mute,
            still: false,
        })
    );
    assert_eq!(s.reading, Some(&Ok(reading(false))), "the reading is kept");
    assert_eq!(mics.state(&desktop, id(3), now).not_confirmed, None);
    // A reading does not clear it; the next write does.
    mics.answer(None, Ok(reading(false)), now);
    assert!(mics.state(&desktop, id(2), now).not_confirmed.is_some());
    mics.set(&desktop, id(2), Control::Mute, true, now);
    assert_eq!(mics.state(&desktop, id(2), now).not_confirmed, None);
}

#[test]
fn keep_is_for_every_headset() {
    let (desktop, _remote) = fake::desktop();
    let mut mics = Mics::default();
    let now = Instant::now();
    mics.set(&desktop, id(2), Control::Keep, true, now);
    let waiting = Some(Waiting {
        control: Control::Keep,
        to: true,
    });
    assert_eq!(mics.state(&desktop, id(2), now).waiting, waiting);
    assert_eq!(mics.state(&desktop, id(3), now).waiting, waiting);
}

#[test]
fn the_tray_reads_at_its_own_pace() {
    let (desktop, remote) = fake::desktop();
    let mut mics = Mics::default();
    let now = Instant::now();
    mics.answer(None, Ok(reading(false)), now);
    mics.want(&desktop, later(now, 2_000), TRAY_READ_EVERY);
    assert_eq!(remote.commands(), [], "not before four seconds");
    mics.want(&desktop, later(now, 4_000), TRAY_READ_EVERY);
    assert_eq!(remote.commands(), [Command::Mic(MicCommand::Read)]);
    // Read under the time a reading is current, so the tray line stays current.
    assert!(TRAY_READ_EVERY < CURRENT_FOR);
}

#[test]
fn a_change_not_answered_by_the_deadline_is_not_confirmed() {
    let (desktop, _remote) = fake::desktop();
    let mut mics = Mics::default();
    let now = Instant::now();
    mics.answer(None, Ok(reading(false)), now);
    mics.set(&desktop, id(2), Control::Mute, true, now);
    assert_eq!(mics.give_up_after(now), Some(GIVE_UP), "the app wakes then");
    let just_before = now
        .checked_add(GIVE_UP.checked_sub(Duration::from_millis(1)).unwrap())
        .unwrap();
    assert!(!mics.expire(just_before), "still within the deadline");
    assert!(mics.write_pending());
    let at = now.checked_add(GIVE_UP).unwrap();
    assert!(mics.expire(at), "the page changes at the deadline");
    assert!(!mics.write_pending(), "the switch no longer waits");
    assert_eq!(mics.give_up_after(at), None);
    let s = mics.state(&desktop, id(2), at);
    assert_eq!(s.waiting, None);
    assert_eq!(
        s.not_confirmed,
        Some(NotConfirmed {
            control: Control::Mute,
            still: false,
        })
    );
    assert!(
        s.reading.is_none(),
        "the change may or may not have happened: the old reading is not shown"
    );
    assert!(!mics.expire(later(at, 1)), "given up once");
    // The answer that comes after the deadline changes nothing.
    assert!(!mics.answer(Some(1), Ok(reading(true)), later(at, 2)));
}

#[test]
fn a_change_dropped_because_the_desktop_is_behind_is_not_confirmed() {
    let (desktop, remote) = fake::desktop();
    let mut mics = Mics::default();
    let now = Instant::now();
    mics.answer(None, Ok(reading(false)), now);
    // Fill the command queue: the desktop thread is behind.
    while desktop.send(Command::Mic(MicCommand::Read)) {}
    mics.set(&desktop, id(2), Control::Mute, true, now);
    assert!(!mics.write_pending(), "nothing was sent, nothing waits");
    let s = mics.state(&desktop, id(2), now);
    assert_eq!(s.waiting, None);
    assert_eq!(
        s.not_confirmed,
        Some(NotConfirmed {
            control: Control::Mute,
            still: false,
        }),
        "shown, not only logged"
    );
    assert_eq!(
        s.reading,
        Some(&Ok(reading(false))),
        "nothing reached the sound system: the current reading stays true"
    );
    assert!(
        remote
            .commands()
            .iter()
            .all(|c| *c == Command::Mic(MicCommand::Read)),
        "the change was not sent"
    );
    // "Try again" once the queue has room sends it.
    mics.set(&desktop, id(2), Control::Mute, true, now);
    assert!(mics.write_pending());
    assert_eq!(mics.state(&desktop, id(2), now).not_confirmed, None);
}

#[test]
fn a_reading_that_shows_the_change_asked_for_clears_not_confirmed() {
    let (desktop, _remote) = fake::desktop();
    let mut mics = Mics::default();
    let now = Instant::now();
    mics.answer(None, Ok(reading(false)), now);
    mics.set(&desktop, id(2), Control::Mute, true, now);
    let at = now.checked_add(GIVE_UP).unwrap();
    assert!(mics.expire(at));
    // The mute happened after all: "It is still on" with "Try again" would be false.
    mics.answer(None, Ok(reading(true)), later(at, 10));
    let s = mics.state(&desktop, id(2), later(at, 10));
    assert_eq!(s.reading, Some(&Ok(reading(true))));
    assert_eq!(s.not_confirmed, None);
}

#[test]
fn a_reading_that_shows_keep_as_asked_clears_not_confirmed() {
    let (desktop, _remote) = fake::desktop();
    let mut mics = Mics::default();
    let now = Instant::now();
    mics.answer(None, Ok(reading(false)), now);
    mics.set(&desktop, id(2), Control::Keep, true, now);
    assert!(mics.expire(now.checked_add(GIVE_UP).unwrap()));
    let kept = MicReading {
        keep: Keep::On,
        ..reading(false)
    };
    mics.answer(None, Ok(kept), later(now, 20_000));
    assert_eq!(
        mics.state(&desktop, id(3), later(now, 20_000))
            .not_confirmed,
        None,
        "keep is for every headset"
    );
}
