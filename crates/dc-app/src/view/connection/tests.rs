//! Expected values: derived-doc, design/mock/index.html `pageFConn` "Sound codec", `codecSub`
//! and the Codec scenes (`codec` … `codec-best`), New features 6, approved 2026-12-05; G121
//! (`codec-reading`, `codec-noanswer`, `codec-notlisted`, `codec-best`) approved by the
//! coordinator 2026-12-06, and G121 (d) `codec-off` and `codec-off-refused` approved 2026-12-06.

use std::collections::BTreeMap;

use dc_api::desktop::codec::{Codec, HeadsetCodec};
use dc_core::LinkState;

use super::*;
use crate::view::fixtures::studio_cans;

const XM4: [Codec; 3] = [Codec::Ldac, Codec::Aac, Codec::Sbc];

#[expect(
    clippy::unnecessary_wraps,
    reason = "the page takes a reading as the desktop answers it, a `Result`"
)]
fn reading(link: Link, offered: Vec<Offer>) -> Result<CodecReading, DesktopError> {
    Ok(CodecReading {
        headsets: BTreeMap::from([(studio_cans(72).id, HeadsetCodec { link, offered })]),
    })
}

/// The mock's XM4: LDAC, AAC and SBC offered, `now` playing.
fn xm4(now: Codec) -> Result<CodecReading, DesktopError> {
    reading(
        Link::Music(now),
        XM4.iter().cloned().map(Offer::Named).collect(),
    )
}

fn state<'a>(
    r: &'a Result<CodecReading, DesktopError>,
    waiting: Option<&'a Offer>,
    not_confirmed: Option<&'a Offer>,
) -> CodecState<'a> {
    CodecState {
        reading: Some(r),
        waiting,
        not_confirmed,
    }
}

fn chips(page: &CodecPage) -> Vec<(String, bool, bool)> {
    match &page.row {
        CodecRow::Chips { chips, .. } => chips
            .iter()
            .map(|c| (c.label.to_string(), c.on, c.pending))
            .collect(),
        CodecRow::Dash(_) | CodecRow::Value { .. } => panic!("expected chips, got {page:?}"),
    }
}

fn line(page: &CodecPage) -> Option<CodecLine> {
    match &page.row {
        CodecRow::Chips { line, .. } => line.clone(),
        CodecRow::Dash(_) | CodecRow::Value { .. } => panic!("expected chips, got {page:?}"),
    }
}

fn chip(label: &str, on: bool, pending: bool) -> (String, bool, bool) {
    (label.to_owned(), on, pending)
}

#[test]
fn codec_choose() {
    let r = xm4(Codec::Ldac);
    let p = codec_page(&studio_cans(72), state(&r, None, None));
    assert_eq!(
        chips(&p),
        [
            chip("LDAC", true, false),
            chip("AAC", false, false),
            chip("SBC", false, false)
        ]
    );
    assert_eq!(line(&p), None);
    assert_eq!(p.note, Some(NOTE));
    assert_eq!(row_sub(&studio_cans(72), state(&r, None, None)), "LDAC");
}

#[test]
fn codec_wait() {
    let r = xm4(Codec::Ldac);
    let to = Offer::Named(Codec::Aac);
    let p = codec_page(&studio_cans(72), state(&r, Some(&to), None));
    assert_eq!(
        chips(&p),
        [
            chip("LDAC", true, false),
            chip("AAC", false, true),
            chip("SBC", false, false)
        ]
    );
    assert!(matches!(p.row, CodecRow::Chips { waiting: true, .. }));
    assert_eq!(
        line(&p),
        Some(CodecLine {
            text: "Waiting for the sound system to switch to AAC\u{2026}".to_owned(),
            again: None
        })
    );
    // The row keeps the confirmed codec while the switch waits.
    assert_eq!(
        row_sub(&studio_cans(72), state(&r, Some(&to), None)),
        "LDAC"
    );
}

#[test]
fn codec_done() {
    let r = xm4(Codec::Aac);
    let p = codec_page(&studio_cans(72), state(&r, None, None));
    assert_eq!(chips(&p)[1], chip("AAC", true, false));
    assert_eq!(row_sub(&studio_cans(72), state(&r, None, None)), "AAC");
}

#[test]
fn codec_refused() {
    let r = xm4(Codec::Ldac);
    let to = Offer::Named(Codec::Aac);
    let p = codec_page(&studio_cans(72), state(&r, None, Some(&to)));
    assert_eq!(chips(&p)[0], chip("LDAC", true, false));
    assert_eq!(
        line(&p),
        Some(CodecLine {
            text: "The sound system did not switch. Still on LDAC.".to_owned(),
            again: Some(to)
        })
    );
}

#[test]
fn codec_call() {
    let r = reading(
        Link::Call(Codec::Msbc),
        XM4.iter().cloned().map(Offer::Named).collect(),
    );
    let p = codec_page(&studio_cans(72), state(&r, None, None));
    assert_eq!(
        p,
        CodecPage {
            row: CodecRow::Value {
                sub: IN_CALL,
                value: "mSBC".into()
            },
            note: None
        }
    );
    assert_eq!(row_sub(&studio_cans(72), state(&r, None, None)), "mSBC");
}

#[test]
fn codec_os() {
    for error in [DesktopError::NotOnThisSystem, DesktopError::NoService] {
        let r = Err(error);
        let p = codec_page(&studio_cans(72), state(&r, None, None));
        assert_eq!(p, dash(NOT_ON_THIS_SYSTEM));
        assert_eq!(
            row_sub(&studio_cans(72), state(&r, None, None)),
            "Not available on this computer"
        );
    }
}

#[test]
fn codec_reading() {
    let s = CodecState {
        reading: None,
        waiting: None,
        not_confirmed: None,
    };
    assert_eq!(codec_page(&studio_cans(72), s), dash(READING));
    assert_eq!(row_sub(&studio_cans(72), s), READING);
}

#[test]
fn codec_noanswer() {
    let r = Err(DesktopError::Refused(
        "pw-dump did not answer in time".into(),
    ));
    assert_eq!(
        codec_page(&studio_cans(72), state(&r, None, None)),
        dash(NO_ANSWER)
    );
    assert_eq!(row_sub(&studio_cans(72), state(&r, None, None)), NO_ANSWER);
}

#[test]
fn codec_notlisted() {
    let r = Ok(CodecReading::default());
    assert_eq!(
        codec_page(&studio_cans(72), state(&r, None, None)),
        dash(NOT_LISTED)
    );
    assert_eq!(row_sub(&studio_cans(72), state(&r, None, None)), NOT_LISTED);
}

#[test]
fn codec_best() {
    let r = reading(
        Link::Music(Codec::Aac),
        vec![
            Offer::Best,
            Offer::Named(Codec::Aac),
            Offer::Named(Codec::Sbc),
        ],
    );
    let p = codec_page(&studio_cans(72), state(&r, None, None));
    assert_eq!(
        chips(&p),
        [
            chip("Best available", false, false),
            chip("AAC", true, false),
            chip("SBC", false, false)
        ]
    );
}

#[test]
fn not_connected_is_a_dash_and_says_so() {
    let mut d = studio_cans(72);
    d.link = LinkState::NotConnected { last_seen: None };
    let r = xm4(Codec::Ldac);
    assert_eq!(codec_page(&d, state(&r, None, None)), dash(NOT_CONNECTED));
    assert_eq!(row_sub(&d, state(&r, None, None)), NOT_CONNECTED);
}

// derived-doc: scenes `codec-off` and `codec-off-refused` (G121 (d)).
#[test]
fn off_offers_the_chips_with_none_on() {
    let r = reading(Link::Off, vec![Offer::Named(Codec::Aac)]);
    let p = codec_page(&studio_cans(72), state(&r, None, None));
    assert_eq!(chips(&p), [chip("AAC", false, false)]);
    assert_eq!(row_sub(&studio_cans(72), state(&r, None, None)), ROW_OFF);
    let to = Offer::Named(Codec::Aac);
    let failed = codec_page(&studio_cans(72), state(&r, None, Some(&to)));
    assert_eq!(
        line(&failed).map(|l| l.text),
        Some("The sound system did not switch.".to_owned())
    );
}
