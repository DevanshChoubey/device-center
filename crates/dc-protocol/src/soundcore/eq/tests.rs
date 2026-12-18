//! Equalizer tests. Expected frames: derived-upstream, `soundcoreConfig.js`
//! `equalizerForMode`/`encodeEqualizer`/`applyDrc` :283-404 at c7d169b, produced by upstream's own
//! functions under node 26 from the fixture block below (see `preset_frames.txt`).

use super::*;
use crate::soundcore::frame::{Direction, Frame, encode};
use proptest::prelude::*;

const SET_EQUALIZER: u16 = 0x0387;

/// The fixture block: preset 2, channel 0 `a0 96 82 78 78 78 78 78 78 00`, nothing else set.
fn fixture() -> Vec<u8> {
    let mut b = vec![
        0x02, 0x00, 0xa0, 0x96, 0x82, 0x78, 0x78, 0x78, 0x78, 0x78, 0x78, 0x00,
    ];
    b.extend([0xff; 10]);
    b.extend([0x00, 0x00]);
    b.extend([0xff; 20]);
    b.extend([0x00; 5]);
    b.extend([0xff; 20]);
    b.extend([0x00, 0x00]);
    b
}

fn block() -> EqBlock {
    EqBlock::decode(&fixture()).expect("fixture decodes")
}

fn frame_of(block: &EqBlock) -> String {
    let raw = encode(
        Direction::HostToDevice,
        &Frame {
            command: SET_EQUALIZER,
            body: encode_set(block),
        },
    )
    .expect("frame");
    raw.iter()
        .map(|b| format!("{b:02x}"))
        .collect::<Vec<_>>()
        .join(" ")
}

fn spaced(hex: &str) -> String {
    hex.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[test]
fn fixture_block_decodes() {
    let b = block();
    assert_eq!(b.state(), Ok(EqState::Preset(EqPreset::BassBooster)));
    assert_eq!(
        b.eq[0],
        Some([0xa0, 0x96, 0x82, 0x78, 0x78, 0x78, 0x78, 0x78, 0x78, 0x00])
    );
    assert_eq!(b.eq[1], None);
    assert!(!b.hear_enabled);
    assert_eq!(b.custom_curve, [None, None]);
    assert_eq!(EqBlock::decode(&fixture()[..70]), None);
}

#[test]
fn presets_match_upstream_bytes() {
    let table = include_str!("preset_frames.txt");
    let mut seen = 0;
    for line in table
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
    {
        let (id, frame) = line.split_once(' ').expect("id and frame");
        let id: u16 = id.parse().expect("id");
        let preset = EqPreset::from_id(id);
        assert_eq!(preset.id(), id);
        let next = apply(&block(), EqChange::Preset(preset)).expect("applies");
        assert_eq!(frame_of(&next), spaced(frame), "preset {id}");
        seen += 1;
    }
    assert_eq!(seen, 22);
}

#[test]
fn custom_matches_upstream_bytes() {
    // The script's float-vs-exact check shows no tie for this vector.
    let next = apply(&block(), EqChange::Custom([3, 2, 1, 0, -1, -2, -3, 6])).expect("applies");
    assert_eq!(
        frame_of(&next),
        "08 ee 00 00 00 03 87 67 00 fe fe 00 00 96 8c 82 78 6e 64 5a b4 78 00 ff ff ff ff ff ff ff ff ff ff 00 00 00 ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff 00 00 00 00 00 ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff 7b 79 78 78 77 78 70 82 78 00 7b 79 78 78 77 78 70 82 78 00 00 9f"
    );
}

#[test]
fn drc_tie_rounds_exactly() {
    // derived-upstream: applyDrc :310-327, worked by hand: band 5's sum is 0.5 exactly, which
    // rounds away from zero to 1. Upstream's f64 gives 0.4999... and sends `71 78 75` and
    // checksum `ad`; this is the one recorded deviation (docs/upstream-sync.md).
    let next = apply(&block(), EqChange::Custom([-5, -2, 3, 4, -4, -3, -4, -4])).expect("applies");
    assert_eq!(
        frame_of(&next),
        "08 ee 00 00 00 03 87 67 00 fe fe 00 00 46 64 96 a0 50 5a 50 50 78 00 ff ff ff ff ff ff ff ff ff ff 00 00 00 ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff 00 00 00 00 00 ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff 73 77 7a 7f 71 79 75 74 78 00 73 77 7a 7f 71 79 75 74 78 00 00 af"
    );
}

#[test]
fn unknown_preset_is_refused() {
    assert_eq!(
        apply(&block(), EqChange::Preset(EqPreset::Unknown(99))),
        Err(EqError::Unknown)
    );
    assert_eq!(EqPreset::from_id(22), EqPreset::Unknown(22));
}

#[test]
fn band_7_db_is_refused() {
    assert_eq!(
        apply(&block(), EqChange::Custom([7, 0, 0, 0, 0, 0, 0, 0])),
        Err(EqError::OutOfRange)
    );
    assert_eq!(
        apply(&block(), EqChange::Custom([0, 0, 0, 0, 0, 0, 0, -7])),
        Err(EqError::OutOfRange)
    );
}

#[test]
fn no_channel_is_refused() {
    let mut b = block();
    b.eq = [None, None];
    assert_eq!(
        apply(&b, EqChange::Preset(EqPreset::Flat)),
        Err(EqError::NoChannel)
    );
    b.preset_id = 0xFEFE;
    assert_eq!(b.state(), Err(EqError::NoChannel));
}

#[test]
fn trailing_bands_are_kept() {
    let next = apply(&block(), EqChange::Custom([1, 1, 1, 1, 1, 1, 1, 1])).expect("applies");
    let channel = next.eq[0].expect("channel");
    assert_eq!(channel[8..], [0x78, 0x00]);
    assert_eq!(next.state(), Ok(EqState::Custom([10; 8])));
}

#[test]
fn hear_id_is_shown_and_turned_off_by_a_change() {
    let mut b = block();
    b.hear_enabled = true;
    b.hear_type = 2;
    b.music = 7;
    assert_eq!(
        b.state(),
        Ok(EqState::HearId {
            kind: HearIdKind::Genre,
            genre: Some(7)
        })
    );
    let next = apply(&b, EqChange::Preset(EqPreset::Flat)).expect("applies");
    assert!(!next.hear_enabled);
}

#[test]
fn debug_omits_hearing_curves() {
    let mut b = block();
    b.hear_curve = [Some([0x99; 10]), None];
    assert!(!format!("{b:?}").to_lowercase().contains("99"));
}

proptest! {
    #[test]
    fn drc_is_bounded(t in proptest::array::uniform8(-6i16..=6)) {
        // A sanity bound, not an expected value.
        let tenths = t.map(|v| v.saturating_mul(10));
        let out = drc(tenths);
        for (i, o) in out.iter().enumerate() {
            let sum: i64 = DRC[i].iter().zip(tenths.iter())
                .map(|(c, v)| c.abs().saturating_mul(i64::from(*v).abs())).sum::<i64>();
            let bound = (sum / 1_000_000).saturating_add(13);
            prop_assert!(i64::from(*o).abs() <= bound);
        }
    }

    #[test]
    fn set_body_is_always_93_bytes(t in proptest::array::uniform8(-6i8..=6)) {
        let next = apply(&block(), EqChange::Custom(t)).expect("applies");
        prop_assert_eq!(encode_set(&next).len(), SET_BODY_LENGTH);
    }
}

#[test]
fn drc_of_zero_is_zero() {
    assert_eq!(drc([0; 8]), [0; 8]);
}
