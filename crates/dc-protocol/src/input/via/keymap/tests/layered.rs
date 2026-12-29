//! Keys that lead to another layer, and keys that are something else while they are held: the codes of the maker's own source, and that there is
//! always a way back, by the map that is read right before the change. The keyboard is synthetic.

use dc_core::layers::{LayerKey, NoWay, does};

use super::*;

/// The key in the second row and first column, and the same one layer up each time.
const KEY: u16 = 16;
const LAYER: u16 = 96;
const BELOW: u16 = 0x0001;

fn wants(key: LayerKey) -> KeyChange {
    KeyChange::Function(MouseFunction::Layers(key))
}

fn refused(why: NoWay) -> KeyOutcome {
    KeyOutcome::Refused(NotChanged::ReadOnly(why.reason()))
}

/// Asks for it with a copy that was made before.
fn ask(board: &mut Keyboard, backup: &KeyBackup, key: u16, change: KeyChange) -> KeyOutcome {
    board.writes.clear();
    let outcome = board.change(backup, key, change).unwrap();
    if matches!(outcome, KeyOutcome::Refused(_)) {
        assert_eq!(board.writes, [[0_u8; 6]; 0]);
    }
    outcome
}

fn copy_of(board: &mut Keyboard) -> KeyBackup {
    back_up(&board.reading()).unwrap()
}

fn is(board: &Keyboard, key: u16, code: u16) {
    assert_eq!(board.codes[usize::from(key)], code);
}

#[test]
fn each_is_written_with_its_code_and_read_back() {
    let mut board = Keyboard::k3();
    let start = board.codes.clone();
    let reading = board.reading();
    let layers = reading.more.layers.unwrap();
    assert_eq!((layers.count, layers.places), (4, 96));
    assert!(reading.more.not_tried);
    let backup = back_up(&reading).unwrap();
    let tap = 0x14;
    for (key, code) in [
        (LayerKey::Held(1), 0x5221),
        (LayerKey::OnOff(3), 0x5263),
        (LayerKey::TapOrLayer { tap, layer: 2 }, 0x4214),
        (LayerKey::TapOrHold { tap, held: 0x01 }, 0x2114),
        (LayerKey::TapOrHold { tap, held: 0x08 }, 0x2814),
    ] {
        let KeyOutcome::Confirmed(now) = ask(&mut board, &backup, KEY, wants(key)) else {
            panic!("not confirmed");
        };
        is(&board, KEY, code);
        assert_eq!(board.writes.len(), 1);
        assert_eq!(now.map.action(KeyPosition(KEY)), Some(does(key)));
        let named = now.offers.iter().find(|o| o.position == KeyPosition(KEY));
        // A tap still types it.
        let name = &named.unwrap().name;
        assert_eq!(name.ends_with(": Q"), key.tap().is_some(), "{name}");
    }
    let back = ask(&mut board, &backup, KEY, KeyChange::Original);
    assert!(matches!(back, KeyOutcome::Confirmed(_)));
    assert_eq!(board.codes, start);
}

#[test]
fn a_layer_the_keyboard_does_not_have_is_never_written() {
    let mut board = Keyboard::k3();
    let backup = copy_of(&mut board);
    for target in [0, 4, 5, 15] {
        for key in [
            LayerKey::Held(target),
            LayerKey::OnOff(target),
            LayerKey::TapOrLayer {
                tap: 4,
                layer: target,
            },
        ] {
            let outcome = ask(&mut board, &backup, KEY, wants(key));
            assert_eq!(outcome, refused(NoWay::NoSuchLayer), "{key:?}");
        }
    }
    let outcome = ask(&mut board, &backup, KEY, wants(LayerKey::Below));
    assert_eq!(outcome, refused(NoWay::NothingBelow));
    let outcome = ask(&mut board, &backup, KEY + LAYER, wants(LayerKey::OnOff(3)));
    assert_eq!(outcome, refused(NoWay::OnlyFirst));
}

/// The copy, and what a page showed, are from before: another program has put a key there since.
#[test]
fn the_way_back_is_checked_on_the_map_that_is_there_now() {
    let mut board = Keyboard::k3();
    let backup = copy_of(&mut board);
    board.codes[usize::from(KEY + LAYER)] = B;
    for key in [LayerKey::Held(1), LayerKey::TapOrLayer { tap: 4, layer: 1 }] {
        let outcome = ask(&mut board, &backup, KEY, wants(key));
        assert_eq!(outcome, refused(NoWay::Taken(1)), "{key:?}");
    }
    let outcome = ask(&mut board, &backup, KEY, wants(LayerKey::OnOff(2)));
    assert_eq!(outcome, refused(NoWay::Taken(1)));
    // Of a layer that is on only while it is held just the place there counts.
    let outcome = ask(&mut board, &backup, KEY, wants(LayerKey::Held(2)));
    assert!(matches!(outcome, KeyOutcome::Confirmed(_)));
}

#[test]
fn the_way_back_is_not_written_over() {
    let mut board = Keyboard::k3();
    let backup = copy_of(&mut board);
    let done = ask(&mut board, &backup, KEY, wants(LayerKey::OnOff(1)));
    assert!(matches!(done, KeyOutcome::Confirmed(_)));
    for layer in 1..4 {
        for change in [types(0x05), KeyChange::Off, wants(LayerKey::Held(3))] {
            let outcome = ask(&mut board, &backup, KEY + layer * LAYER, change);
            assert_eq!(outcome, refused(NoWay::LeadsHere(0)), "{layer} {change:?}");
        }
    }
    // A key beside it is free, and so are all once the first one is itself again.
    let done = ask(&mut board, &backup, KEY + LAYER + 1, types(0x05));
    assert!(matches!(done, KeyOutcome::Confirmed(_)));
    let done = ask(&mut board, &backup, KEY, KeyChange::Original);
    assert!(matches!(done, KeyOutcome::Confirmed(_)));
    let done = ask(&mut board, &backup, KEY + LAYER, types(0x05));
    assert!(matches!(done, KeyOutcome::Confirmed(_)));
    is(&board, KEY + LAYER, B);
}

#[test]
fn an_original_that_led_to_a_layer_always_goes_back() {
    let mut board = Keyboard::k3();
    let (above, higher) = (KEY + LAYER, usize::from(KEY + 2 * LAYER));
    // As the maker made it, with something of its own above.
    board.codes[usize::from(KEY)] = 0x5261;
    board.codes[higher] = B;
    let start = board.codes.clone();
    let backup = copy_of(&mut board);
    let done = ask(&mut board, &backup, KEY, types(0x05));
    assert!(matches!(done, KeyOutcome::Confirmed(_)));
    board.codes[usize::from(above)] = 0x0006;
    let done = ask(&mut board, &backup, KEY, KeyChange::Original);
    assert!(matches!(done, KeyOutcome::Confirmed(_)));
    is(&board, KEY, 0x5261);
    // The one above goes back, too: what leads there did so before.
    let done = ask(&mut board, &backup, above, KeyChange::Original);
    assert!(matches!(done, KeyOutcome::Confirmed(_)));
    assert_eq!(board.codes, start);
}

#[test]
fn an_original_above_waits_for_the_key_that_leads_there() {
    let mut board = Keyboard::k3();
    let above = KEY + LAYER;
    board.codes[usize::from(above)] = B;
    let start = board.codes.clone();
    let mut backup = copy_of(&mut board);
    let done = ask(&mut board, &backup, above, wants(LayerKey::Below));
    assert!(matches!(done, KeyOutcome::Confirmed(_)));
    is(&board, above, BELOW);
    let done = ask(&mut board, &backup, KEY, wants(LayerKey::OnOff(1)));
    assert!(matches!(done, KeyOutcome::Confirmed(_)));
    let outcome = ask(&mut board, &backup, above, KeyChange::Original);
    assert_eq!(outcome, refused(NoWay::LeadsHere(0)));
    // All at once: the key that leads there goes first.
    board.writes.clear();
    let talk = restore(&MODEL, 0, &mut backup, Timestamp::from_millis(90_000)).unwrap();
    assert!(matches!(board.talk(talk), KeyOutcome::Confirmed(_)));
    assert_eq!(board.codes, start);
    let layers: Vec<u8> = board.writes.iter().map(|w| w[0]).collect();
    assert_eq!(layers, [0, 1]);
}

/// Before version 11 the numbers mean other keys.
#[test]
fn an_older_keyboard_is_offered_none_of_them() {
    for (version, there) in [(9, false), (10, false), (11, true), (12, true), (13, true)] {
        let mut board = Keyboard::new(K3, version, 4, 6, 16);
        let reading = board.reading();
        assert_eq!(reading.more.layers.is_some(), there, "{version}");
        if !there {
            let backup = back_up(&reading).unwrap();
            for key in [LayerKey::Held(1), LayerKey::Below] {
                let outcome = board.change(&backup, KEY + LAYER, wants(key));
                assert_eq!(outcome, Err(NotChanged::NotPossible));
                assert_eq!(board.writes, [[0_u8; 6]; 0]);
            }
        }
    }
}
