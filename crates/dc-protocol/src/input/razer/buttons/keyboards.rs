//! Which keys each Razer keyboard has. What they do while Fn is held, the second layer, is read and changed on those where a
//! real one was seen with it; the others have the same commands by one list alone (`Couiz/rztray` 6518c4db).
//!
//! The numbers are the positions of the first PC keyboards, the same on each of these. Who read and changed which
//! keyboard: `docs/research/input/remapping.md`.

use crate::input::keys::Layout;

use super::tables::{Button, Kind, Mouse, NOT_TRIED, Profile, Second, TRIED, YES};

const FN: Option<&str> = Some("the Fn key always stays the Fn key");

/// The keys that all of them have, and `more`.
macro_rules! keys {
    ($($more:tt)*) => {
        &[
        (110, "Esc", YES), (112, "F1", YES), (113, "F2", YES), (114, "F3", YES), (115, "F4", YES), (116, "F5", YES),
        (117, "F6", YES), (118, "F7", YES), (119, "F8", YES), (120, "F9", YES), (121, "F10", YES), (122, "F11", YES),
        (123, "F12", YES), (1, "`", YES), (2, "1", YES), (3, "2", YES), (4, "3", YES), (5, "4", YES), (6, "5", YES),
        (7, "6", YES), (8, "7", YES), (9, "8", YES), (10, "9", YES), (11, "0", YES), (12, "-", YES), (13, "=", YES),
        (15, "Backspace", YES), (16, "Tab", YES), (17, "Q", YES), (18, "W", YES), (19, "E", YES), (20, "R", YES),
        (21, "T", YES), (22, "Y", YES), (23, "U", YES), (24, "I", YES), (25, "O", YES), (26, "P", YES), (27, "[", YES),
        (28, "]", YES), (29, "\\", YES), (30, "Caps Lock", YES), (31, "A", YES), (32, "S", YES), (33, "D", YES),
        (34, "F", YES), (35, "G", YES), (36, "H", YES), (37, "J", YES), (38, "K", YES), (39, "L", YES), (40, ";", YES),
        (41, "'", YES), (43, "Enter", YES), (44, "Left Shift", YES), (46, "Z", YES), (47, "X", YES), (48, "C", YES),
        (49, "V", YES), (50, "B", YES), (51, "N", YES), (52, "M", YES), (53, ",", YES), (54, ".", YES), (55, "/", YES),
        (57, "Right Shift", YES), (58, "Left Ctrl", YES), (60, "Left Alt", YES), (61, "Space", YES),
        (62, "Right Alt", YES), (64, "Right Ctrl", YES), (75, "Insert", YES), (76, "Delete", YES), (79, "Left", YES),
        (83, "Up", YES), (84, "Down", YES), (85, "Page Up", YES), (86, "Page Down", YES), (89, "Right", YES),
            $($more)*
        ]
    };
}

/// The keys of the smallest ones: no function keys, nothing right of Enter.
macro_rules! small {
    ($($more:tt)*) => {
        &[
        (110, "Esc", YES), (2, "1", YES), (3, "2", YES), (4, "3", YES), (5, "4", YES), (6, "5", YES), (7, "6", YES),
        (8, "7", YES), (9, "8", YES), (10, "9", YES), (11, "0", YES), (12, "-", YES), (13, "=", YES),
        (15, "Backspace", YES), (16, "Tab", YES), (17, "Q", YES), (18, "W", YES), (19, "E", YES), (20, "R", YES),
        (21, "T", YES), (22, "Y", YES), (23, "U", YES), (24, "I", YES), (25, "O", YES), (26, "P", YES), (27, "[", YES),
        (28, "]", YES), (29, "\\", YES), (30, "Caps Lock", YES), (31, "A", YES), (32, "S", YES), (33, "D", YES),
        (34, "F", YES), (35, "G", YES), (36, "H", YES), (37, "J", YES), (38, "K", YES), (39, "L", YES), (40, ";", YES),
        (41, "'", YES), (43, "Enter", YES), (44, "Left Shift", YES), (46, "Z", YES), (47, "X", YES), (48, "C", YES),
        (49, "V", YES), (50, "B", YES), (51, "N", YES), (52, "M", YES), (53, ",", YES), (54, ".", YES), (55, "/", YES),
        (57, "Right Shift", YES), (58, "Left Ctrl", YES), (60, "Left Alt", YES), (61, "Space", YES),
        (62, "Right Alt", YES), (64, "Right Ctrl", YES),
            $($more)*
        ]
    };
}

#[rustfmt::skip]
const HUNTSMAN_MINI: &[Button] = small![(129, "Menu", YES)];
#[rustfmt::skip]
const BLACKWIDOW_MINI: &[Button] = small![
    (75, "Insert", YES), (76, "Delete", YES), (79, "Left", YES), (83, "Up", YES), (84, "Down", YES),
    (85, "Page Up", YES), (86, "Page Down", YES), (89, "Right", YES),
];
#[rustfmt::skip]
const NO_NUMBERS: &[Button] = keys![(80, "Home", YES), (81, "End", YES), (129, "Menu", YES)];
#[rustfmt::skip]
const LOW_NO_NUMBERS: &[Button] = keys![(80, "Home", YES), (81, "End", YES)];
/// Its left Win key and its Fn key have no number in the maker's list.
#[rustfmt::skip]
const FULL: &[Button] = keys![
    (124, "Print Screen", YES), (125, "Scroll Lock", YES), (126, "Pause", YES), (129, "Menu", YES),
    (80, "Home", YES), (81, "End", YES), (90, "Num Lock", YES),
    (91, "Num 7", YES), (92, "Num 4", YES), (93, "Num 1", YES), (95, "Num /", YES), (96, "Num 8", YES),
    (97, "Num 5", YES), (98, "Num 2", YES), (99, "Num 0", YES), (100, "Num *", YES), (101, "Num 9", YES),
    (102, "Num 6", YES), (103, "Num 3", YES), (104, "Num .", YES), (105, "Num -", YES), (106, "Num +", YES),
    (108, "Num Enter", YES),
];

#[rustfmt::skip]
const HUNTSMAN: &[Button] = keys![
    (124, "Print Screen", YES), (125, "Scroll Lock", YES), (126, "Pause", YES), (127, "Left Win", YES),
    (129, "Menu", YES), (59, "Fn", FN), (80, "Home", YES), (81, "End", YES), (90, "Num Lock", YES),
    (91, "Num 7", YES), (92, "Num 4", YES), (93, "Num 1", YES), (95, "Num /", YES), (96, "Num 8", YES),
    (97, "Num 5", YES), (98, "Num 2", YES), (99, "Num 0", YES), (100, "Num *", YES), (101, "Num 9", YES),
    (102, "Num 6", YES), (103, "Num 3", YES), (104, "Num .", YES), (105, "Num -", YES), (106, "Num +", YES),
    (108, "Num Enter", YES),
];

/// The Huntsman V3 Pro family, without the keys that the Tenkeyless ones say they lack.
#[rustfmt::skip]
const V3_NO_NUMBERS: &[Button] = keys![
    (127, "Left Win", YES), (129, "Menu", YES), (59, "Fn", FN), (80, "Home", YES), (81, "End", YES),
];
#[rustfmt::skip]
const V3_TENKEYLESS: &[Button] = keys![
    (124, "Print Screen", YES), (125, "Scroll Lock", YES), (126, "Pause", YES),
    (127, "Left Win", YES), (129, "Menu", YES), (59, "Fn", FN), (80, "Home", YES), (81, "End", YES),
];
#[rustfmt::skip]
const V3_MINI: &[Button] = small![(127, "Left Win", YES), (129, "Menu", YES), (59, "Fn", FN)];

/// A keyboard with analog keys, of which only is asked what its keys do now: `super::super::hall` changes how they react.
const fn v3(products: &'static [u16], keys: &'static [Button]) -> Mouse {
    keyboard(products, 80, NOT_TRIED, keys).only_read(Profile::Now)
}

/// Another keyboard: the first of its ids is what its backups are called.
const fn keyboard(
    products: &'static [u16],
    length: u8,
    tried: bool,
    keys: &'static [Button],
) -> Mouse {
    Mouse::new(products, tried, keys).with_keys(length)
}

pub(super) static KEYBOARDS: &[Mouse] = &[
    Mouse {
        products: &[0x026C],
        layout: Some(Layout::HuntsmanV2),
        profile: Profile::Asked(1),
        kind: Kind::Keyboard(10),
        id: None,
        tried: true,
        // OpenRazerProfiler d7ac6710, docs/PROTOCOLO.md lines 68 to 70: both layers were read, and written back, on a real one; its
        // page for them was not tried (line 135).
        second: Second::NotTried,
        buttons: HUNTSMAN,
    },
    Mouse {
        products: &[0x02B3],
        layout: Some(Layout::BlackWidowV4Pro75),
        profile: Profile::Asked(1),
        kind: Kind::Keyboard(80),
        id: None,
        tried: true,
        // justinthevoid/uncoil 46055f5e, docs/PROTOCOL.md lines 322 to 328: Fn and P changed on a real one.
        second: Second::Tried,
        buttons: keys![],
    },
    // Huntsman Mini. BlackWidow V3 Mini HyperSpeed: cable, receiver.
    keyboard(&[0x0257], 10, NOT_TRIED, HUNTSMAN_MINI),
    keyboard(&[0x0258, 0x0271], 10, NOT_TRIED, BLACKWIDOW_MINI),
    // BlackWidow V3 Pro, cable. Couiz/rztray 6518c4db, docs/protocol.md section 3.7: its author's own one; no line says that the second layer
    // was read or written there, and it is one ordinary source for this model, so that layer stays closed.
    keyboard(&[0x025A], 10, TRIED, FULL),
    // DeathStalker V2 Pro and its Tenkeyless: cable, receiver.
    keyboard(&[0x0292, 0x0290], 10, NOT_TRIED, FULL),
    keyboard(&[0x0298, 0x0296], 10, NOT_TRIED, NO_NUMBERS),
    // BlackWidow V4 Low-profile HyperSpeed, its Tenkeyless, BlackWidow V4 Tenkeyless HyperSpeed.
    keyboard(&[0x02C9], 80, NOT_TRIED, FULL),
    keyboard(&[0x02D4, 0x02D2], 80, NOT_TRIED, LOW_NO_NUMBERS),
    keyboard(&[0x02D7, 0x02D5], 80, NOT_TRIED, NO_NUMBERS),
    // Huntsman V3 Pro; its Tenkeyless, Signature Edition and Low-profile; its Mini; V3 TKL 8KHz.
    v3(&[0x02A6, 0x02CF], HUNTSMAN),
    v3(&[0x02A7, 0x02D0, 0x02D8, 0x02E6], V3_NO_NUMBERS),
    v3(&[0x02B0], V3_MINI),
    v3(&[0x02E5], V3_TENKEYLESS),
    // Huntsman V2 Analog; Huntsman Mini Analog, whose keys are those of the V3 Pro Mini (easyrazer 695830eb, `huntsman-v2-analog/protocol.md` L417).
    v3(&[0x0266], HUNTSMAN),
    v3(&[0x0282], V3_MINI),
];
