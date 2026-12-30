use super::*;
use crate::headsets::guard::nova;
use crate::headsets::models::MODELS;

// observed: GameBuds X 1038:2317, Windows, firmware unreported, GG 123.0.0,
// 2026-11-09. loteran/Arctis-Sound-Manager #337 comment 6730712435, capture.pcapng.
// Packet 84 (B0), packets 527 and 535 (C9, with HID report id 0, before padding).
const STATUS: [u8; 64] = [
    0xb0, 1, 1, 3, 3, 0x3d, 0x64, 10, 2, 0, 0, 30, 1, 3, 0xcd, 0xcd, 0x50, 0xb5, 0xb5, 0x52, 0, 0,
    0, 0x49, 0x49, 0x50, 0xb6, 0xb6, 0x52, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
];
const ASSISTANT: [u8; 28] = [
    0, 0xc9, 0xcd, 0xcd, 0x50, 0xb5, 0xb5, 0x52, 0, 0, 0, 0x51, 0x51, 0x50, 0xb6, 0xb6, 0x52, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0,
];
const NOISE: [u8; 28] = [
    0, 0xc9, 0xcd, 0xcd, 0x50, 0xb5, 0xb5, 0x52, 0, 0, 0, 0x49, 0x49, 0x50, 0xb6, 0xb6, 0x52, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0,
];

// derived-doc: gamebuds.yaml at the commit and date pinned in REMAP, L225-254
// and L408-513. Offsets in the status, not the command. The capture above singles
// out left 1; tests/test_gamebuds_buttons.py L55-78 independently identifies right 2.
const PRESSES: [(Extra, usize); 4] = [
    (Extra::GameBudsLeftSingle, 23),
    (Extra::GameBudsLeftDouble, 26),
    (Extra::GameBudsRightSingle, 14),
    (Extra::GameBudsRightDouble, 17),
];
const CHOICES: [u8; 10] = [0, 0x49, 0x51, 0x53, 0xb5, 0xb6, 0xcd, 0xe2, 0xe9, 0xea];

fn model() -> &'static Model {
    find(0x1038, 0x2317).unwrap()
}

#[test]
fn only_the_two_dongles_offer_the_four_presses_and_only_with_the_table() {
    assert_eq!(REMAP.basis.lacks(0xc9), None);
    assert_eq!(denied(Family::GameBuds, 0xc9), None);
    assert_eq!(REMAP.families, &[Family::GameBuds]);
    assert_eq!(find(0x1038, 0x230a), Some(model()));
    for m in MODELS {
        let allowed = m.vendor == 0x1038 && m.products == [0x230a, 0x2317];
        assert_eq!(Buttons::read(m, &STATUS).is_some(), allowed);
        for (what, _) in PRESSES {
            assert!(what.game_buds_button());
            assert_eq!(m.extra(what).is_some(), allowed);
            assert!(nova::encode(m, &nova::Ask::Set(what, 0xcd)).is_err());
        }
    }
    assert!(super::super::check(Family::GameBuds, &ASSISTANT, None).is_err());
    let old = Buttons::read(model(), &STATUS).unwrap();
    for offer in model().extras {
        if !PRESSES.iter().any(|(what, _)| *what == offer.what) {
            assert!(!offer.what.game_buds_button());
            assert!(old.change(offer.what, 0x51).is_err());
        }
    }
}

#[test]
fn the_captured_change_and_restore_are_exact_and_confirmation_needs_all_26_bytes() {
    let what = Extra::GameBudsLeftSingle;
    let before = Buttons::read(model(), &STATUS).unwrap();
    assert_eq!(before.value(what), Some(0x49));
    let (frame, expected) = before.change(what, 0x51).unwrap();
    assert_eq!(frame.bytes(), ASSISTANT);
    assert!(!expected.matches(&before));
    let mut after = STATUS;
    after[23..25].fill(0x51);
    after[5] = 55; // A battery may change in the meantime.
    let read = Buttons::read(model(), &after).unwrap();
    assert!(expected.matches(&read));
    let (restore, restored) = read.change(what, 0x49).unwrap();
    assert_eq!(restore.bytes(), NOISE);
    assert!(restored.matches(&before));

    for i in 14..40 {
        let mut wrong = after;
        wrong[i] ^= 1;
        assert!(!expected.matches(&Buttons::read(model(), &wrong).unwrap()));
    }
    for i in 0..ASSISTANT.len() {
        let mut corrupt = ASSISTANT;
        corrupt[i] ^= 1;
        assert!(before.check(what, 0x51, &corrupt).is_err());
        assert!(before.check(what, 0x51, &ASSISTANT[..i]).is_err());
    }
    assert!(before.check(what, 0x51, &[0; 28]).is_err());
    assert!(
        before
            .check(what, 0x51, &frame.padded(64).unwrap())
            .is_err()
    );
}

#[test]
fn each_press_only_changes_its_pair_and_every_offered_action_can_be_restored() {
    for (what, at) in PRESSES {
        assert_eq!(model().extra(what).unwrap().all(), CHOICES);
        // Synthetic sentinel bytes. Even a split mapping on another gesture stays split.
        let mut status = STATUS;
        for (n, byte) in (0x70..).zip(&mut status[14..40]) {
            *byte = n;
        }
        status[at..at + 2].fill(0xcd);
        let old = Buttons::read(model(), &status).unwrap();
        for action in 0..=u8::MAX {
            let change = old.change(what, action);
            assert_eq!(old.takes(what, action), change.is_ok());
            if !CHOICES.contains(&action) || action == 0xcd {
                assert!(change.is_err());
                continue;
            }
            let (frame, expected) = change.unwrap();
            let mut new = status;
            new[at..at + 2].fill(action);
            assert_eq!(frame.bytes(), [&[0, 0xc9], &new[14..40]].concat());
            let read = Buttons::read(model(), &new).unwrap();
            assert!(expected.matches(&read));
            let (reverse, _) = read.change(what, 0xcd).unwrap();
            assert_eq!(reverse.bytes(), [&[0, 0xc9], &status[14..40]].concat());
        }
    }
}

#[test]
fn unreadable_tables_and_unrestorable_targets_stay_closed() {
    for len in 0..64 {
        assert!(Buttons::read(model(), &STATUS[..len]).is_none());
    }
    assert!(Buttons::read(model(), &[STATUS.as_slice(), &[0]].concat()).is_none());
    for (at, value) in [(0, 0xc9), (3, 2), (4, 1), (5, 101), (6, 255)] {
        let mut invalid = STATUS;
        invalid[at] = value;
        assert!(Buttons::read(model(), &invalid).is_none());
    }
    let mut empty = STATUS;
    empty[14..20].fill(0);
    assert!(Buttons::read(model(), &empty).is_none());
    empty[14..16].fill(0xcd);
    let last = Buttons::read(model(), &empty).unwrap();
    assert!(!last.takes(Extra::GameBudsRightSingle, 0));
    assert!(last.change(Extra::GameBudsRightSingle, 0).is_err());
    for (what, at) in PRESSES {
        for pair in [[0x49, 0x51], [0xff, 0xff], [0, 0xfe]] {
            let mut status = STATUS;
            status[at..at + 2].copy_from_slice(&pair);
            let read = Buttons::read(model(), &status).unwrap();
            assert_eq!(read.value(what), None);
            assert!(read.change(what, 0xe9).is_err());
        }
    }
}
