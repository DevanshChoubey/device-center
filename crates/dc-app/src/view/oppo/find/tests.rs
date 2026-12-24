//! Every expected text is the mock's (design/mock/index.html `oxFindRow`, `oxBanner`,
//! `oxFindDialog`, scenes `oppo-find…`, approved 2026-12-21 by the coordinator, under the owner's
//! delegation). Which model is rung is dc-protocol's `guard::FIND_WRITES`.

use dc_core::{Brand, LinkState};

use super::super::tests::{NAME, of, trail};
use super::*;
use crate::view::fixtures::now;

const MOCK: &str = include_str!("../../../../../../design/mock/index.html");

fn started() -> Ring {
    Ring::Started(now().at)
}

fn row_of(ring: Option<Ring>) -> Row {
    row(&trail(), ring, None, &now()).expect("the Nord Buds 4 is rung")
}

#[test]
fn only_a_model_the_guard_names_has_the_row() {
    assert!(offered(&trail()));
    // The Buds 4 since two owners rang theirs (`oppo::guard`, 2026-12-24).
    assert!(offered(&of(Brand::OnePlus, "Buds 4")));
    // Real ones play no tone (PN-OPPO-135 names it all the same, PN-OPPO-420).
    let t200 = of(Brand::Realme, "Buds T200");
    assert!(!offered(&t200));
    assert_eq!(row(&t200, None, None, &now()), None);
}

// Rule A1: the earbuds report no ringing state, so no text says that they ring.
#[test]
fn no_text_claims_that_they_ring() {
    let time = clock_time(now().at, &now().tz);
    let s = trail();
    for (ring, sub, end) in [
        (
            None,
            "Plays a loud sound from the buds".to_owned(),
            End::Open,
        ),
        (
            Some(Ring::Starting),
            "Plays a loud sound from the buds".to_owned(),
            End::Busy("Starting\u{2026}"),
        ),
        (
            Some(started()),
            format!("Sound started at {time}"),
            End::Stop,
        ),
        (
            Some(Ring::Stopping(Some(now().at))),
            format!("Sound started at {time}"),
            End::Busy("Stopping\u{2026}"),
        ),
        (
            Some(Ring::StartNotConfirmed),
            "They may or may not be ringing".to_owned(),
            End::Stop,
        ),
        (
            Some(Ring::StopNotConfirmed),
            "They may still be ringing".to_owned(),
            End::Stop,
        ),
        (
            Some(Ring::LinkLost),
            "They may still be ringing".to_owned(),
            End::Stop,
        ),
    ] {
        let r = row_of(ring);
        assert_eq!((r.sub, r.end), (sub, end), "{ring:?}");
        let words = banner(&s, ring, &now()).map(|b| format!("{} {}", b.bold, b.rest));
        assert!(
            !words.is_some_and(|w| w.contains("are ringing") || w.contains("is ringing")),
            "{ring:?}"
        );
    }
}

// While a stop can be asked for, both the row and the banner have the button.
#[test]
fn a_stop_is_on_the_page_while_they_may_ring() {
    let s = trail();
    for ring in [
        started(),
        Ring::StartNotConfirmed,
        Ring::StopNotConfirmed,
        Ring::LinkLost,
    ] {
        assert_eq!(row_of(Some(ring)).end, End::Stop, "{ring:?}");
        let b = banner(&s, Some(ring), &now()).expect("a banner");
        assert!(b.stop, "{ring:?}");
    }
    // The coordinator's ruling of 2026-12-21: also while an earlier stop waits, on the banner.
    let b = banner(&s, Some(Ring::Stopping(None)), &now()).expect("a banner");
    assert!(b.stop);
    assert_eq!(banner(&s, None, &now()), None);
    assert_eq!(banner(&s, Some(Ring::Starting), &now()), None);
}

#[test]
fn a_lost_link_says_they_may_still_ring() {
    let mut s = trail();
    s.link = LinkState::NotConnected { last_seen: None };
    let r = row(&s, Some(Ring::LinkLost), None, &now()).unwrap();
    assert_eq!(
        (r.sub.as_str(), r.end),
        ("Connect first to play a sound", End::Off)
    );
    let b = banner(&s, Some(Ring::LinkLost), &now()).unwrap();
    assert_eq!(b.bold, "The earbuds may still be ringing.");
    assert!(!b.stop, "nothing can be sent");
    assert_eq!(banner(&s, None, &now()), None);
}

#[test]
fn a_refused_start_says_nothing_was_played() {
    let refusal = ApiError::NotConnected;
    let r = row(&trail(), None, Some(&refusal), &now()).unwrap();
    assert_eq!(r.end, End::Open);
    assert_eq!(r.refused, Some(format!("No sound was played: {refusal}.")));
}

#[test]
fn the_copy_is_the_mocks() {
    let body: String = BODY
        .iter()
        .map(|(text, bold)| {
            if *bold {
                format!("<b>{text}</b>")
            } else {
                (*text).to_owned()
            }
        })
        .collect();
    for literal in [
        body.as_str(),
        TITLE,
        "Play a sound on ${d.name}?",
        &format!("<span>Plays on</span><b>{PLAYS_ON}</b>"),
        &format!("<span>Effect</span><b>{EFFECT}</b>"),
        &format!(">{PLAY}</button>"),
    ] {
        assert!(MOCK.contains(literal), "the mock does not say {literal:?}");
    }
    assert_eq!(dialog_title(&trail()), format!("Play a sound on {NAME}?"));
    assert_eq!(stop_name(&trail()), format!("Stop the sound on {NAME}"));
}
