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
    codecs.switch(&desktop, id(2), sbc());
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
    codecs.switch(&desktop, id(2), sbc());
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
    codecs.switch(&desktop, id(2), aac());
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
    codecs.switch(&desktop, id(2), sbc());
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
    codecs.switch(&desktop, id(2), aac());
    assert_eq!(codecs.state(&desktop, id(2), now).not_confirmed, None);
}
