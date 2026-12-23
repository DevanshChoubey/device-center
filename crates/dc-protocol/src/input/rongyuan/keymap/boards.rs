//! Where the keys of each keyboard are.
//!
//! Only keyboards whose places someone tried on a real one, key by key or while playing, and for which a second
//! list has the same place for every key. Who and where: `docs/research/input/remapping.md`.

/// A key: its place and what is printed on it.
pub(super) type Place = (u8, &'static str);

/// One model.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Board {
    /// The model ids with these places.
    pub(super) ids: &'static [u32],
    /// The place of Fn. It is shown and never changed: without it the keyboard's own functions are out of reach.
    pub(super) fn_key: u8,
    /// Every other key, in the order they are shown.
    pub(super) places: &'static [&'static [Place]],
}

/// Keys that are in the same place on every keyboard here.
#[rustfmt::skip]
const LETTERS: &[Place] = &[
    (7, "1"), (13, "2"), (19, "3"), (25, "4"), (31, "5"), (37, "6"), (43, "7"), (49, "8"), (55, "9"), (61, "0"),
    (67, "-"), (73, "="), (79, "Backspace"),
    (2, "Tab"), (8, "Q"), (14, "W"), (20, "E"), (26, "R"), (32, "T"), (38, "Y"), (44, "U"), (50, "I"), (56, "O"),
    (62, "P"), (68, "["), (74, "]"), (80, "\\"),
    (3, "Caps Lock"), (9, "A"), (15, "S"), (21, "D"), (27, "F"), (33, "G"), (39, "H"), (45, "J"), (51, "K"),
    (57, "L"), (63, ";"), (69, "'"), (81, "Enter"),
    (4, "Left Shift"), (16, "Z"), (22, "X"), (28, "C"), (34, "V"), (40, "B"), (46, "N"), (52, "M"), (58, ","),
    (64, "."), (70, "/"), (76, "Right Shift"),
    (5, "Left Ctrl"), (41, "Space"),
];

/// The row of F keys, with Esc, and the key left of 1.
#[rustfmt::skip]
const F_ROW: &[Place] = &[
    (0, "Esc"), (6, "F1"), (12, "F2"), (18, "F3"), (24, "F4"), (30, "F5"), (36, "F6"), (42, "F7"), (48, "F8"),
    (54, "F9"), (60, "F10"), (66, "F11"), (72, "F12"), (1, "`"),
];

pub(super) static BOARDS: &[Board] = &[
    // MonsGeek FUN60 Ultra.
    Board {
        ids: &[2307, 2352],
        fn_key: 65,
        places: &[
            &[(1, "Esc")],
            LETTERS,
            &[
                (17, "Left Win"),
                (23, "Left Alt"),
                (59, "Right Alt"),
                (71, "Menu"),
                (77, "Right Ctrl"),
            ],
        ],
    },
    // MonsGeek FUN60 Ultra, another revision.
    Board {
        ids: &[2387],
        fn_key: 71,
        places: &[
            &[(1, "Esc")],
            LETTERS,
            &[
                (17, "Left Win"),
                (23, "Left Alt"),
                (65, "Right Alt"),
                (77, "Menu"),
                (83, "Right Ctrl"),
            ],
        ],
    },
    // MonsGeek M1 V5 TMR.
    Board {
        ids: &[2949],
        fn_key: 65,
        places: &[
            F_ROW,
            LETTERS,
            &[
                (11, "Left Win"),
                (17, "Left Alt"),
                (59, "Right Alt"),
                (71, "Right Ctrl"),
            ],
            &[
                (78, "Delete"),
                (85, "Home"),
                (86, "Page Up"),
                (87, "Page Down"),
                (88, "End"),
            ],
            &[(82, "Up"), (77, "Left"), (83, "Down"), (89, "Right")],
        ],
    },
    // Akko MOD68 HE.
    Board {
        ids: &[3163],
        fn_key: 65,
        places: &[
            &[(1, "Esc")],
            LETTERS,
            &[
                (11, "Left Win"),
                (17, "Left Alt"),
                (59, "Right Alt"),
                (71, "Right Ctrl"),
            ],
            &[
                (85, "Home"),
                (86, "Delete"),
                (87, "Page Up"),
                (88, "Page Down"),
            ],
            &[(82, "Up"), (77, "Left"), (83, "Down"), (89, "Right")],
        ],
    },
];
