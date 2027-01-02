//! The parts of the rows that need no page.

#![allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "test support"
)]

use dc_api::input_devices::{
    Dpi, DpiStages, KeyAction, KeyChange, KeyOffer, KeyPosition, KeyStroke, MediaKey, MouseButton,
};

use super::names::{self, Board, Kind};
use super::{Resolutions, StagesRow, stage_words};
use crate::view::galaxy::WriteLine;

const RAZER: Resolutions = Resolutions {
    min: 100,
    max: 30_000,
    step: 1,
};

#[test]
fn the_buttons_go_in_fifties_and_stop_at_the_ends() {
    assert_eq!(
        (RAZER.less(1600), RAZER.more(1600)),
        (Some(1550), Some(1650))
    );
    assert_eq!(
        (RAZER.less(1610), RAZER.more(1610)),
        (Some(1600), Some(1650))
    );
    assert_eq!((RAZER.less(100), RAZER.more(100)), (None, Some(150)));
    assert_eq!(
        (RAZER.less(30_000), RAZER.more(30_000)),
        (Some(29_950), None)
    );
    // A mouse whose own steps are wider, and one whose grid does not start at a multiple of them.
    let wide = Resolutions {
        min: 200,
        max: 1000,
        step: 200,
    };
    assert_eq!((wide.less(400), wide.more(400)), (Some(200), Some(600)));
    let odd = Resolutions {
        min: 130,
        max: 1000,
        step: 100,
    };
    assert_eq!((odd.more(130), odd.more(930)), (Some(230), None));
}

#[test]
fn a_typed_value_is_taken_only_as_it_is() {
    assert_eq!(RAZER.typed(" 1234 "), Some(1234));
    for text in ["", "99", "30001", "-5", "1e3", "70000"] {
        assert_eq!(RAZER.typed(text), None, "{text}");
    }
    let fifties = Resolutions { step: 50, ..RAZER };
    assert_eq!(
        (fifties.typed("1650"), fifties.typed("1660")),
        (Some(1650), None)
    );
}

fn list(values: &[u16], active: u8) -> DpiStages {
    let stages = values.iter().map(|v| Dpi { x: *v, y: *v }).collect();
    DpiStages { stages, active }
}

#[test]
fn removing_a_stage_keeps_the_one_in_use() {
    let now = list(&[400, 800, 1600], 1);
    let row = StagesRow {
        now: now.clone(),
        unmarked: false,
        waits: None,
        takes: RAZER,
        most: 5,
        always: None,
        fixed: false,
        enabled: true,
        line: WriteLine::None,
        retry: None,
    };
    assert_eq!(row.removed(&now, 0), Some(list(&[800, 1600], 0)));
    assert_eq!(row.removed(&now, 1), Some(list(&[400, 1600], 1)));
    assert_eq!(row.removed(&now, 2), Some(list(&[400, 800], 1)));
    assert_eq!(row.removed(&list(&[400, 800], 1), 1), Some(list(&[400], 0)));
    assert_eq!(row.removed(&list(&[400], 0), 0), None);
    let five = StagesRow {
        always: Some(2),
        ..row.clone()
    };
    assert_eq!((five.removed(&now, 0), five.added(&now)), (None, None));
    let fixed = StagesRow {
        fixed: true,
        ..row.clone()
    };
    assert_eq!((fixed.removed(&now, 0), fixed.added(&now)), (None, None));
    assert_eq!(row.choose(1), None, "it is in use");
    let unmarked = StagesRow {
        unmarked: true,
        ..row.clone()
    };
    assert_eq!(unmarked.choose(0), None, "which one is in use is not known");
    assert_eq!(row.save(&now), None, "nothing is changed");
    let fast = list(&[20_000], 0);
    assert_eq!(row.added(&fast), Some(list(&[20_000, 30_000], 0)));
    assert_eq!(stage_words(&now), "stage 2 (800 DPI)");
}

#[test]
fn a_card_on_home_has_the_drawing_of_its_kind() {
    use std::sync::Arc;

    use dc_api::input_devices::InputDevices;
    use dc_api::peripherals::Kind;
    use dc_core::{Clock, Timestamp};
    use jiff::tz::TimeZone;

    use crate::paint::svg::Art;
    use crate::view::home::Via;
    use crate::view::time::Now;

    let at = Timestamp::from_millis(0);
    let mouse = "device 1532 00ab\n";
    let devices = InputDevices::replay(mouse, [0; 32], Clock::fixed(at), Arc::new(|| {})).unwrap();
    devices.listed().wait().unwrap();
    let mut s = devices.snapshots().pop().unwrap();
    let now = Now {
        at,
        tz: TimeZone::UTC,
    };
    for (kind, art) in [(Kind::Mouse, Art::Mouse), (Kind::Keyboard, Art::Keyboard)] {
        s.peripheral.kind = kind;
        let card = super::card(&super::Shown::read(s.clone()), None, 0, &now);
        assert_eq!(card.via, Via::Usb(art));
    }
}

fn offers(all: &[(u8, &str)]) -> Vec<KeyOffer> {
    let offer = |(place, name): &(u8, &str)| KeyOffer {
        position: KeyPosition::from(*place),
        name: (*name).to_owned(),
        read_only: None,
    };
    all.iter().map(offer).collect()
}

fn refs(all: &[KeyOffer]) -> Vec<&KeyOffer> {
    all.iter().collect()
}

fn board_of(all: &[KeyOffer]) -> Board {
    names::board(&refs(all))
}

/// The rows of a small keyboard whose places are the grid: a column every six.
const SMALL: [(u8, &str); 17] = [
    (1, "Esc"),
    (7, "1"),
    (79, "Backspace"),
    (2, "Tab"),
    (8, "Q"),
    (3, "Caps Lock"),
    (9, "A"),
    (4, "Left Shift"),
    (76, "Right Shift"),
    (5, "Left Ctrl"),
    (77, "Right Ctrl"),
    (41, "Space"),
    (13, "2"),
    (19, "3"),
    (25, "4"),
    (31, "5"),
    (37, "6"),
];

/// Where a key is in the drawing: its row, where it starts and how wide it is.
fn seat(board: &Board, all: &[(u8, &str)], name: &str) -> (u8, u8, u8) {
    let index = all.iter().position(|(_, n)| *n == name).unwrap();
    let key = board.keys.iter().find(|k| k.index == index).unwrap();
    (key.row, key.x, key.width)
}

#[test]
fn a_keyboard_is_drawn_row_by_row_and_the_open_keys_fill_their_row() {
    let board = board_of(&offers(&SMALL));
    assert!(board.as_built);
    assert_eq!(
        (board.width, board.rows, board.keys.len()),
        (36, 5, SMALL.len())
    );
    let seat = |name| seat(&board, &SMALL, name);
    assert_eq!((seat("Esc"), seat("Backspace")), ((0, 0, 4), (0, 28, 8)));
    // What is left goes to the right Shift, and to the keys right of Space.
    assert_eq!(
        (seat("Left Shift"), seat("Right Shift")),
        ((3, 0, 9), (3, 9, 27))
    );
    assert_eq!(
        (seat("Space"), seat("Right Ctrl")),
        ((4, 5, 25), (4, 30, 6))
    );
}

/// The `MonsGeek` M1 V5 TMR ISO, model 4211, in the order of the service (crates/dc-protocol/src/input/rongyuan/keymap).
#[rustfmt::skip]
const ISO: [(u8, &str); 82] = [
    (0, "Esc"), (6, "F1"), (12, "F2"), (18, "F3"), (24, "F4"), (30, "F5"), (36, "F6"), (42, "F7"), (48, "F8"),
    (54, "F9"), (60, "F10"), (66, "F11"), (72, "F12"), (1, "`"),
    (7, "1"), (13, "2"), (19, "3"), (25, "4"), (31, "5"), (37, "6"), (43, "7"), (49, "8"), (55, "9"), (61, "0"),
    (67, "-"), (73, "="), (79, "Backspace"),
    (2, "Tab"), (8, "Q"), (14, "W"), (20, "E"), (26, "R"), (32, "T"), (38, "Y"), (44, "U"), (50, "I"), (56, "O"),
    (62, "P"), (68, "["), (74, "]"),
    (3, "Caps Lock"), (9, "A"), (15, "S"), (21, "D"), (27, "F"), (33, "G"), (39, "H"), (45, "J"), (51, "K"),
    (57, "L"), (63, ";"), (69, "'"), (81, "Enter"),
    (4, "Left Shift"), (16, "Z"), (22, "X"), (28, "C"), (34, "V"), (40, "B"), (46, "N"), (52, "M"), (58, ","),
    (64, "."), (70, "/"), (76, "Right Shift"),
    (75, "Key left of Enter"), (10, "Key left of Z"),
    (5, "Left Ctrl"), (11, "Left Win"), (17, "Left Alt"), (41, "Space"), (59, "Right Alt"), (71, "Right Ctrl"),
    (78, "Delete"), (85, "Home"), (86, "Page Up"), (87, "Page Down"), (88, "End"),
    (82, "Up"), (77, "Left"), (83, "Down"), (89, "Right"),
];

#[test]
fn a_tall_enter_reaches_into_the_row_above() {
    let mut all = ISO.to_vec();
    all.push((65, "Fn"));
    let board = board_of(&offers(&all));
    assert!(board.as_built);
    assert_eq!((board.width, board.rows), (64, 6));
    let seat = |name| seat(&board, &all, name);
    assert_eq!(
        (seat("Left Shift"), seat("Key left of Z"), seat("Z")),
        ((4, 0, 5), (4, 5, 4), (4, 9, 4))
    );
    assert_eq!(
        (seat("Key left of Enter"), seat("Enter")),
        ((3, 51, 4), (3, 55, 5))
    );
    // The room for its upper part is before the column at the right.
    assert_eq!((seat("]"), seat("Page Up")), ((2, 50, 4), (2, 60, 4)));
    assert_eq!(board.keys.iter().filter(|k| k.tall).count(), 1);
    assert_eq!(seat("Up").1, seat("Down").1);
    // No two keys overlap.
    for row in 0..board.rows {
        let mut row: Vec<_> = board.keys.iter().filter(|k| k.row == row).collect();
        row.sort_by_key(|k| k.x);
        for pair in row.windows(2) {
            let [a, b] = pair else { continue };
            assert!(a.x + a.width <= b.x, "{a:?} {b:?}");
        }
    }
    // Another keyboard gives the key beside Enter a place in the row above.
    let at = all.iter().position(|k| k.1 == "Key left of Enter").unwrap();
    all[at].0 = 80;
    assert_eq!(board_of(&offers(&all)), board);
    // The arrow up stands over the one down also when there is no key right of it.
    let short: Vec<(u8, &str)> = all.iter().copied().filter(|k| k.1 != "End").collect();
    let board = board_of(&offers(&short));
    let seat = |name| super::tests::seat(&board, &short, name);
    assert_eq!(seat("Up").1, seat("Down").1);
}

#[test]
fn a_keyboard_with_other_places_has_its_keys_in_order() {
    let in_order = |all: &[(u8, &str)]| {
        let board = board_of(&offers(all));
        assert_eq!(board.keys.len(), all.len());
        !board.as_built
    };
    let mut other = SMALL;
    // Caps Lock where another keyboard would have it.
    other[5].0 = 30;
    assert!(in_order(&other));
    assert!(in_order(&[]));
    // A key of the right column with a place in the last row.
    let mut low = SMALL.to_vec();
    low.push((71, "Delete"));
    assert!(in_order(&low));
    let board = board_of(&offers(&other));
    let last = board.keys.last().unwrap();
    assert_eq!((board.rows, last.row, last.x, last.width), (2, 1, 8, 4));
}

#[test]
fn only_the_mouse_that_was_drawn_has_numbers_in_a_drawing() {
    let buttons = offers(&[(1, "Left button"), (9, "Wheel up"), (4, "Back button")]);
    let spots = names::spots(Some("Razer Basilisk V3 Pro"), &refs(&buttons));
    assert_eq!(spots.iter().map(|s| s.0).collect::<Vec<_>>(), [0, 2]);
    for other in [
        Some("Razer Naga Pro"),
        Some("Razer Basilisk V3 Pro 35K"),
        None,
    ] {
        assert_eq!(names::spots(other, &refs(&buttons)), []);
    }
}

#[test]
fn keys_are_named_as_on_a_us_keyboard() {
    // derived-doc: the keyboard page of the USB HID usage tables, by the crate `hut` 0.6.0, 2026-12-23.
    let key = |modifiers, usage| {
        names::action_name(KeyAction::Key(KeyStroke::new(modifiers, usage).unwrap()))
    };
    for (usage, name) in [
        (0x04, "A"),
        (0x1D, "Z"),
        (0x1E, "1"),
        (0x26, "9"),
        (0x27, "0"),
        (0x29, "Escape"),
        (0x39, "Caps Lock"),
        (0x3A, "F1"),
        (0x45, "F12"),
        (0x4C, "Delete"),
        (0x52, "Up"),
        (0x59, "Keypad 1"),
        (0x61, "Keypad 9"),
        (0x65, "Menu"),
        (0x68, "F13"),
        (0x73, "F24"),
    ] {
        assert_eq!(key(0, usage), name);
    }
    assert_eq!(key(0x01, 0x06), "Left Ctrl + C");
    assert_eq!(key(0x22, 0), "Left Shift + Right Shift");
    // Every key has a name of its own.
    let all = (0x04..=0x73).filter_map(|u| KeyStroke::new(0, u));
    let mut names: Vec<String> = all.map(|k| names::action_name(KeyAction::Key(k))).collect();
    let count = names.len();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), count);
    assert!(!names.iter().any(|n| n.starts_with("Key ")), "{names:?}");
}

#[test]
fn each_kind_offers_what_it_says() {
    let first = |kind: Kind| kind.changes(&[]).first().copied();
    assert_eq!(
        first(Kind::Mouse),
        Some(KeyChange::Mouse(MouseButton::Left))
    );
    assert_eq!(first(Kind::Media), Some(KeyChange::Media(MediaKey::Mute)));
    assert_eq!(Kind::Nothing.changes(&[]), [KeyChange::Off]);
    let counts = [Kind::Special, Kind::Letters, Kind::FKeys].map(|k| k.changes(&[]).len());
    assert_eq!(counts, [22, 36, 24]);
    // The original is never a chip: only its own button asks for it.
    for kind in names::OF_A_BUTTON.iter().chain(names::OF_A_KEY) {
        assert!(!kind.changes(&[]).contains(&KeyChange::Original));
    }
}

#[test]
fn a_key_of_a_layer_is_named_without_it_and_shows_what_is_not_printed() {
    let all = offers(&[
        (0, "Layer 1, row 1, column 2: -"),
        (1, "Layer 2, row 1, column 2"),
    ]);
    let layers: Vec<_> = all.iter().map(names::layer).collect();
    assert_eq!(layers, [Some(1), Some(2)]);
    let names: Vec<_> = all.iter().map(names::full_name).collect();
    assert_eq!(names, ["Row 1, column 2: -", "Row 1, column 2"]);
    let minus = KeyAction::Key(KeyStroke::new(0, 0x2D).unwrap());
    let caps: Vec<_> = all.iter().map(|o| names::on_cap(o, Some(minus))).collect();
    assert_eq!(caps, ["-", "-"]);
    assert_eq!(names::on_cap(&all[0], Some(KeyAction::Off)), "None");
    // Nothing is known of the second: not what is printed on it, nor what it does.
    assert_eq!(names::on_cap(&all[1], None), "");
}
