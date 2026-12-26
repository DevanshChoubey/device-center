use super::*;
use crate::headsets::models::find;

const FOURTH: (u16, u16) = (0x9886, 0x002C);
const THIRD: (u16, u16) = (0x9886, 0x0015);
const NEWEST: (u16, u16) = (0x046D, 0x0B1C);

fn sent(ids: (u16, u16), ask: Ask, counter: u8) -> Result<Vec<u8>, Refusal> {
    encode(find(ids.0, ids.1).unwrap(), ask, counter).map(|f| {
        let bytes = f.bytes().to_vec();
        assert_eq!(bytes.len(), 64);
        let end = bytes.iter().rposition(|b| *b != 0).unwrap();
        bytes[..=end].to_vec()
    })
}

// Typed from `docs/research/headsets/sources.md`, "Astro A50" (derived-upstream: `tdryer/eh-fifty` 57066cc, `eh_fifty.py`
// L79-L111; `demoriaan/astro-a50-control` 97312e5, `docs/PROTOCOL.md` L12-L24; `Sapd/HeadsetControl` 580e62d,
// `logitech_astro_a50.hpp` L155-L165).
#[test]
fn the_frames_are_those_of_the_sources() {
    let mic = Slider::Microphone;
    for (ids, ask, counter, bytes) in [
        (FOURTH, Ask::Linked, 1, vec![2, 0x54, 0x40]),
        (FOURTH, Ask::Battery, 2, vec![2, 0x7C, 0x80]),
        (
            FOURTH,
            Ask::Slider(Slider::Sidetone),
            0,
            vec![2, 0x68, 1, 5],
        ),
        (
            FOURTH,
            Ask::SetSlider(mic, 100),
            3,
            vec![2, 0x62, 0xC2, 4, 100],
        ),
        (FOURTH, Ask::SetGate(3), 1, vec![2, 0x64, 0x41, 3]),
        (FOURTH, Ask::SetPreset(2), 1, vec![2, 0x67, 0x41, 2]),
        (THIRD, Ask::Balance, 1, vec![2, 0x72, 0x41, 1]),
        (NEWEST, Ask::Battery, 1, vec![2, 0x0C, 3, 0, 6, 0x0C]),
        (NEWEST, Ask::Balance, 1, vec![2, 0x0C, 3, 0, 0x0A, 0x0C]),
    ] {
        assert_eq!(sent(ids, ask, counter), Ok(bytes), "{ask:?}");
    }
}

#[test]
fn a_base_gets_only_what_its_generation_takes() {
    let side = Slider::Sidetone;
    for ask in [
        Ask::SetSlider(side, 101),
        Ask::SetGate(4),
        Ask::SetPreset(0),
        Ask::SetPreset(4),
    ] {
        assert!(sent(FOURTH, ask, 1).is_err(), "{ask:?}");
    }
    for ask in [
        Ask::Linked,
        Ask::Battery,
        Ask::Gate,
        Ask::SetGate(1),
        Ask::Preset,
        Ask::SetPreset(1),
    ] {
        assert!(sent(THIRD, ask, 1).is_err(), "{ask:?}");
    }
    for ask in [Ask::Linked, Ask::Slider(side), Ask::SetSlider(side, 1)] {
        assert!(sent(NEWEST, ask, 1).is_err(), "{ask:?}");
    }
    assert!(sent((0x1532, 0x0565), Ask::Battery, 1).is_err());
}

#[test]
fn what_is_never_sent_is_refused_in_every_form() {
    for n in NEVER_SENT {
        for family in n.families {
            for count in [0u8, 1, 2, 6, 9] {
                let mut bytes = vec![REPORT, n.number, 0x40 | count];
                bytes.resize(LENGTH, 0);
                assert_eq!(check(*family, &bytes), Err(Refusal::NeverSent(n.why)));
            }
            let list = LISTS.iter().find(|(f, _)| f == family).unwrap().1;
            assert!(list.iter().all(|s| s.id != n.number), "{}", n.why);
        }
    }
}

#[test]
fn bytes_that_no_question_has_are_refused() {
    let good = build(Family::AstroFour, Ask::Battery, 1);
    assert_eq!(check(Family::AstroFour, &good), Ok(()));
    for (at, value) in [
        (0, 6),
        (1, 0x0A),
        (1, 0x78),
        (2, 0x41),
        (2, 0x7F),
        (3, 1),
        (63, 1),
    ] {
        let mut bad = good.clone();
        bad[at] = value;
        assert!(check(Family::AstroFour, &bad).is_err(), "{at} {value}");
    }
    let good = build(Family::AstroFive, Ask::Battery, 1);
    // Its settings: sidetone, light, noise gate, equalizer; and one byte more.
    for (at, value) in [
        (4, 9),
        (4, 0x0F),
        (4, 0x14),
        (4, 0x0D),
        (2, 4),
        (6, 1),
        (5, 0),
    ] {
        let mut bad = good.clone();
        bad[at] = value;
        assert!(check(Family::AstroFive, &bad).is_err(), "{at} {value}");
    }
}

#[test]
fn every_command_rests_on_a_source() {
    for (_, list) in LISTS {
        for s in *list {
            assert_eq!(s.basis.lacks(u16::from(s.id)), None, "{}", s.name);
        }
    }
}
