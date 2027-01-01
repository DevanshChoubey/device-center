//! Questions paired with their answers, for each family that says which is which. The messages are
//! those of the recorded exchanges in `tests/fixtures`, which carry their own provenance.

// clippy's test allowances cover `#[test]` functions only; the helper here is test code too.
#![allow(
    clippy::unwrap_used,
    clippy::arithmetic_side_effects,
    reason = "test helpers outside #[test] functions"
)]

use dc_transport::{Dir, parse};

use super::wire::{Family, Role, asked, holds_text, pairs, tell};
use crate::frames::FrameDirection;

/// How many questions of a recorded exchange have a name, and how many are paired with an answer.
fn paired(family: Family, fixture: &str) -> (usize, usize, usize) {
    let mut open: Vec<u32> = Vec::new();
    let (mut questions, mut named, mut answered) = (0, 0, 0);
    for line in parse(fixture).unwrap().lines {
        let direction = match line.dir {
            Dir::In => FrameDirection::FromDevice,
            Dir::Out => FrameDirection::ToDevice,
        };
        let Some(told) = tell(family, direction, &line.bytes) else {
            continue;
        };
        match told.role {
            Role::Asks if direction == FrameDirection::ToDevice => {
                questions += 1;
                named += usize::from(asked(family, &told).is_some());
                open.push(told.key);
            }
            Role::Answers => {
                if let Some(at) = open.iter().position(|k| *k == told.key) {
                    open.remove(at);
                    answered += 1;
                }
            }
            Role::Asks | Role::Tells => {}
        }
    }
    (questions, named, answered)
}

macro_rules! fixture {
    ($name:literal) => {
        include_str!(concat!("../../tests/fixtures/", $name, ".txt"))
    };
}

/// `silent` is how many questions the exchange itself leaves without an answer: the Ear is not
/// known to answer the two about the protocol.
#[test]
fn every_question_of_a_recorded_start_is_named_and_paired() {
    for (family, name, silent, text) in [
        (Family::Sony, "xm4", 0, fixture!("xm4_init_derived")),
        (Family::Sony, "wf xm5", 0, fixture!("wf_xm5_init_derived")),
        (Family::Oppo, "air 7", 0, fixture!("oppo_air7_init_derived")),
        (
            Family::Oppo,
            "buds 4",
            0,
            fixture!("oppo_buds4_init_derived"),
        ),
        (
            Family::Nothing,
            "ear",
            2,
            fixture!("nothing_ear_init_derived"),
        ),
        (
            Family::Soundcore,
            "liberty",
            0,
            fixture!("liberty_4_nc_init_derived"),
        ),
        (
            Family::Bose,
            "ultra",
            0,
            fixture!("qc_ultra_headphones_init_derived"),
        ),
        (Family::Gfps, "buds", 0, fixture!("gfps_buds_init_derived")),
        (
            Family::Cambridge,
            "a100",
            0,
            fixture!("cambridge_a100_init_derived"),
        ),
        (
            Family::Xiaomi,
            "buds 6",
            0,
            fixture!("redmi_buds_6_play_init_derived"),
        ),
        (
            Family::Sennheiser,
            "momentum",
            0,
            fixture!("momentum_4_init_derived"),
        ),
        (
            Family::Vivo,
            "tws 4",
            0,
            fixture!("vivo_tws_4_init_derived"),
        ),
        (
            Family::Jabra,
            "elite 8",
            0,
            fixture!("elite_8_active_init_derived"),
        ),
    ] {
        assert!(pairs(family));
        let (questions, named, answered) = paired(family, text);
        assert!(questions > 0, "{name}");
        assert_eq!(named, questions, "{name}: names");
        assert_eq!(answered + silent, questions, "{name}: answers");
    }
}

#[test]
fn text_is_told_from_numbers() {
    for text in ["Mias", "Мо", "電話"] {
        assert!(holds_text(text.as_bytes()), "{text}");
    }
    assert!(holds_text(b"\x01M\0i\0a\0s\0\x02"));
    // All batteries full; a version; masked names.
    assert!(!holds_text(&[0x64, 0x64, 0x64, 0x64]));
    assert!(!holds_text(b"\x00143.143.101"));
    assert!(!holds_text(b"\x00****"));
}

#[test]
fn only_exactly_one_whole_message_is_told() {
    let battery = [0xAA, 0x07, 0, 0, 0x06, 0x01, 5, 0, 0];
    let to = FrameDirection::ToDevice;
    assert!(tell(Family::Oppo, to, &battery).is_some());
    assert_eq!(tell(Family::Oppo, to, &battery[..8]), None);
    for more in [
        [&battery[..], &[1]].concat(),
        [&[1][..], &battery].concat(),
        [&[0xAA, 0x41][..], &battery].concat(),
        [&battery[..], &battery].concat(),
    ] {
        assert_eq!(tell(Family::Oppo, to, &more), None, "{more:02x?}");
    }
}

// observed: the "Check my device" report of the owner's `soundcore R50i VI`, 2027-01-01 (dc-protocol
// captures/a3969_18.46_equalizer.txt): the equalizer change and the state were left out as text, and the state was cut short of
// the bytes of gaming mode and the touch tone. Both are numbers. derived: the state with its serial number as a masker leaves it.
#[test]
fn the_numbers_of_a_soundcore_equalizer_and_state_are_shown_whole() {
    use dc_protocol::soundcore::frame::{Direction, Frame, encode};
    const EXCHANGE: &str =
        include_str!("../../../dc-protocol/src/soundcore/captures/a3969_18.46_equalizer.txt");
    let body = |start: &str| -> Vec<u8> {
        let line = EXCHANGE
            .lines()
            .find_map(|l| l.strip_prefix(start))
            .unwrap();
        line.split_whitespace()
            .map(|b| u8::from_str_radix(b, 16).unwrap())
            .collect()
    };
    let told = |dir: FrameDirection, command: u16, body: Vec<u8>| {
        let to = match dir {
            FrameDirection::ToDevice => Direction::HostToDevice,
            FrameDirection::FromDevice => Direction::DeviceToHost,
        };
        let bytes = encode(to, &Frame { command, body }).unwrap();
        tell(Family::Soundcore, dir, &bytes).unwrap()
    };
    // Acoustic as the state of the report has it: its bytes are letters and signs
    let acoustic = [
        0x01, 0x00, 0xa0, 0x82, 0x8c, 0x8c, 0xa0, 0xa0, 0xa0, 0x8c, 0x78, 0x00,
    ];
    let mut set = body("> 0283 ");
    set[2..10].copy_from_slice(&[0x77, 0x7b, 0x7a, 0x78, 0x7b, 0x7c, 0x78, 0x7d]);
    let shown = told(FrameDirection::ToDevice, 0x0283, set);
    assert_eq!((shown.left_out, shown.whole), (None, true));

    let mut state = body("< 0101 ");
    state[32..44].copy_from_slice(&acoustic);
    state[44..52].copy_from_slice(b"wxyzwxyz");
    let mut masked = state.clone();
    masked[20..32].fill(b'*');
    let shown = told(FrameDirection::FromDevice, 0x0101, masked);
    assert_eq!((shown.left_out, shown.whole), (None, true));

    // a state whose serial number is not masked, and a body of another length, are held to the rule as before
    let unmasked = told(FrameDirection::FromDevice, 0x0101, state);
    assert_eq!((unmasked.left_out, unmasked.whole), (Some("text"), false));
    let named = told(FrameDirection::ToDevice, 0x0283, b"Mias Buds".to_vec());
    assert_eq!((named.left_out, named.whole), (Some("text"), false));
}
