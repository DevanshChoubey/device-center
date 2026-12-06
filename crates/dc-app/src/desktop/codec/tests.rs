use std::collections::BTreeMap;

use dc_api::desktop::codec::{Codec, HeadsetCodec, Link};
use dc_api::desktop::fake;

use super::*;

fn later(now: Instant, millis: u64) -> Instant {
    now.checked_add(Duration::from_millis(millis)).unwrap()
}

fn id(byte: u8) -> DeviceId {
    DeviceId::from_bytes([byte; 16])
}

fn on(codec: Codec) -> CodecReading {
    CodecReading {
        headsets: BTreeMap::from([(
            id(2),
            HeadsetCodec {
                link: Link::Music(codec),
                offered: vec![Offer::Named(Codec::Aac), Offer::Named(Codec::Sbc)],
            },
        )]),
    }
}

fn aac() -> Offer {
    Offer::Named(Codec::Aac)
}

fn sbc() -> Offer {
    Offer::Named(Codec::Sbc)
}

#[test]
fn with_no_desktop_nothing_is_asked_and_the_page_is_not_on_this_system() {
    let desktop = Desktop::none();
    let mut codecs = Codecs::default();
    let now = Instant::now();
    assert!(!codecs.want(&desktop, now, READ_EVERY));
    codecs.switch(&desktop, id(2), sbc(), now);
    let s = codecs.state(&desktop, id(2), now);
    assert_eq!(s.reading, Some(&Err(DesktopError::NotOnThisSystem)));
    assert_eq!(s.waiting, None);
    assert_eq!(s.not_confirmed, None);
    assert!(!codecs.write_pending());
}

#[test]
fn a_reading_is_asked_once_then_every_two_seconds_and_goes_old() {
    let (desktop, remote) = fake::desktop();
    let mut codecs = Codecs::default();
    let now = Instant::now();
    codecs.want(&desktop, now, READ_EVERY);
    assert_eq!(remote.commands(), [Command::Codec(CodecCommand::Read)]);
    codecs.want(&desktop, later(now, 500), READ_EVERY);
    assert_eq!(remote.commands(), [], "one read at a time");
    assert!(codecs.state(&desktop, id(2), now).reading.is_none());
    assert!(codecs.answer(None, Ok(on(Codec::Aac)), later(now, 600)));
    assert_eq!(
        codecs.state(&desktop, id(2), later(now, 600)).reading,
        Some(&Ok(on(Codec::Aac)))
    );
    codecs.want(&desktop, later(now, 1_000), READ_EVERY);
    assert_eq!(remote.commands(), [], "not due yet");
    codecs.want(&desktop, later(now, 2_600), READ_EVERY);
    assert_eq!(remote.commands(), [Command::Codec(CodecCommand::Read)]);
    // Unanswered past CURRENT_FOR: the reading is no longer shown.
    assert!(codecs.want(&desktop, later(now, 6_600), READ_EVERY));
    assert!(
        codecs
            .state(&desktop, id(2), later(now, 6_600))
            .reading
            .is_none()
    );
}

#[test]
fn a_switch_waits_for_its_answer_and_shows_the_confirmed_reading() {
    let (desktop, remote) = fake::desktop();
    let mut codecs = Codecs::default();
    let now = Instant::now();
    codecs.answer(None, Ok(on(Codec::Aac)), now);
    codecs.switch(&desktop, id(2), sbc(), now);
    assert_eq!(
        remote.commands(),
        [Command::Codec(CodecCommand::Switch {
            request: 1,
            device: id(2),
            to: sbc()
        })]
    );
    assert!(codecs.write_pending());
    let s = codecs.state(&desktop, id(2), now);
    assert_eq!(s.waiting, Some(&sbc()));
    assert_eq!(
        s.reading,
        Some(&Ok(on(Codec::Aac))),
        "the confirmed codec stays"
    );
    assert_eq!(
        codecs.state(&desktop, id(3), now).waiting,
        None,
        "another headset's page"
    );
    codecs.switch(&desktop, id(2), aac(), now);
    assert_eq!(remote.commands(), [], "one switch at a time");
    assert!(
        !codecs.answer(Some(9), Ok(on(Codec::Ldac)), now),
        "not the switch's answer"
    );
    assert!(codecs.answer(Some(1), Ok(on(Codec::Sbc)), now));
    let s = codecs.state(&desktop, id(2), now);
    assert_eq!(s.waiting, None);
    assert_eq!(s.reading, Some(&Ok(on(Codec::Sbc))));
}

#[test]
fn a_switch_not_confirmed_shows_nothing_until_the_reading_after_it() {
    let (desktop, _remote) = fake::desktop();
    let mut codecs = Codecs::default();
    let now = Instant::now();
    codecs.answer(None, Ok(on(Codec::Aac)), now);
    codecs.switch(&desktop, id(2), sbc(), now);
    assert!(codecs.answer(
        Some(1),
        Err(DesktopError::Refused("the codec did not read back".into())),
        now
    ));
    let s = codecs.state(&desktop, id(2), now);
    assert_eq!(s.not_confirmed, Some(&sbc()));
    assert!(
        s.reading.is_none(),
        "the old reading is not shown after a failure"
    );
    codecs.answer(None, Ok(on(Codec::Aac)), later(now, 10));
    let s = codecs.state(&desktop, id(2), later(now, 10));
    assert_eq!(s.reading, Some(&Ok(on(Codec::Aac))));
    assert_eq!(s.not_confirmed, Some(&sbc()));
    // A new switch clears it.
    codecs.switch(&desktop, id(2), aac(), now);
    assert_eq!(codecs.state(&desktop, id(2), now).not_confirmed, None);
}

#[test]
fn a_switch_not_answered_by_the_deadline_is_not_confirmed() {
    let (desktop, _remote) = fake::desktop();
    let mut codecs = Codecs::default();
    let now = Instant::now();
    codecs.answer(None, Ok(on(Codec::Aac)), now);
    codecs.switch(&desktop, id(2), sbc(), now);
    assert_eq!(
        codecs.give_up_after(now),
        Some(GIVE_UP),
        "the app wakes then"
    );
    let just_before = now
        .checked_add(GIVE_UP.checked_sub(Duration::from_millis(1)).unwrap())
        .unwrap();
    assert_eq!(
        codecs.give_up_after(just_before),
        Some(Duration::from_millis(1))
    );
    assert!(!codecs.expire(just_before), "still within the deadline");
    assert_eq!(
        codecs.state(&desktop, id(2), just_before).waiting,
        Some(&sbc())
    );
    let at = now.checked_add(GIVE_UP).unwrap();
    assert!(codecs.expire(at), "the page changes at the deadline");
    assert!(!codecs.write_pending(), "the chips no longer wait");
    assert_eq!(codecs.give_up_after(at), None);
    let s = codecs.state(&desktop, id(2), at);
    assert_eq!(s.waiting, None);
    assert_eq!(s.not_confirmed, Some(&sbc()));
    assert!(
        s.reading.is_none(),
        "the switch may or may not have happened: the old reading is not shown"
    );
    assert!(!codecs.expire(later(at, 1)), "given up once");
    // The answer that comes after the deadline changes nothing.
    assert!(!codecs.answer(Some(1), Ok(on(Codec::Sbc)), later(at, 2)));
    assert_eq!(
        codecs.state(&desktop, id(2), later(at, 2)).not_confirmed,
        Some(&sbc())
    );
}

#[test]
fn a_switch_dropped_because_the_desktop_is_behind_is_not_confirmed() {
    let (desktop, remote) = fake::desktop();
    let mut codecs = Codecs::default();
    let now = Instant::now();
    codecs.answer(None, Ok(on(Codec::Aac)), now);
    // Fill the command queue: the desktop thread is behind.
    while desktop.send(Command::Codec(CodecCommand::Read)) {}
    codecs.switch(&desktop, id(2), sbc(), now);
    assert!(!codecs.write_pending(), "nothing was sent, nothing waits");
    let s = codecs.state(&desktop, id(2), now);
    assert_eq!(s.waiting, None);
    assert_eq!(s.not_confirmed, Some(&sbc()), "shown, not only logged");
    assert_eq!(
        s.reading,
        Some(&Ok(on(Codec::Aac))),
        "nothing reached the sound system: the current reading stays true"
    );
    assert!(
        remote
            .commands()
            .iter()
            .all(|c| *c == Command::Codec(CodecCommand::Read)),
        "the switch was not sent"
    );
    // "Try again" once the queue has room sends it.
    codecs.switch(&desktop, id(2), sbc(), now);
    assert!(codecs.write_pending());
    assert_eq!(codecs.state(&desktop, id(2), now).not_confirmed, None);
}

#[test]
fn a_reading_that_shows_the_codec_asked_for_clears_not_confirmed() {
    let (desktop, _remote) = fake::desktop();
    let mut codecs = Codecs::default();
    let now = Instant::now();
    codecs.answer(None, Ok(on(Codec::Aac)), now);
    codecs.switch(&desktop, id(2), sbc(), now);
    let at = now.checked_add(GIVE_UP).unwrap();
    assert!(codecs.expire(at));
    // The switch happened after all: the next reading shows it. "Still on SBC" with "Try
    // again" would be false.
    codecs.answer(None, Ok(on(Codec::Sbc)), later(at, 10));
    let s = codecs.state(&desktop, id(2), later(at, 10));
    assert_eq!(s.reading, Some(&Ok(on(Codec::Sbc))));
    assert_eq!(s.not_confirmed, None);
}

#[test]
fn a_reading_that_shows_another_codec_keeps_not_confirmed() {
    let (desktop, _remote) = fake::desktop();
    let mut codecs = Codecs::default();
    let now = Instant::now();
    codecs.answer(None, Ok(on(Codec::Aac)), now);
    codecs.switch(&desktop, id(2), sbc(), now);
    assert!(codecs.expire(now.checked_add(GIVE_UP).unwrap()));
    codecs.answer(None, Ok(on(Codec::Aac)), later(now, 20_000));
    assert_eq!(
        codecs
            .state(&desktop, id(2), later(now, 20_000))
            .not_confirmed,
        Some(&sbc())
    );
}
