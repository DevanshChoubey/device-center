//! Where the keys are on keyboards known only from lists.
//!
//! The lists are the maker's own, for that very model: `assets/monsgeek.json` of `ItsTatsuya/monsgeek-app` f3f15906,
//! and `data/device_matrices.json` of `echtzeit-solutions/monsgeek-akko-linux` b9bce32b where it found the model by its
//! exact name or driver, or by the layout the maker names for it. They count as one source. The second is the map in
//! the keyboard itself: a key is changed only if the keyboard, when it was first read, had what is printed on the key at
//! the place listed here ([`Board::doubt`]), and only if three of four keys are so.
//!
//! Left out: places the first list found only by a similar name, and what is not a key with a print: the knob, media
//! keys, and keys only Japanese keyboards have.

use super::boards::{
    ARROWS, Board, COLUMN_68, COLUMN_M1, ESC, F_ROW, F_ROW_FAR, FAR, FLAT_ENTER, LETTERS, NEAR,
    Place, RIGHT, TALL_ENTER,
};

const fn board(
    ids: &'static [u32],
    (old, magnetic): (bool, bool),
    fn_key: Option<u8>,
    places: Places,
) -> Board {
    Board {
        ids,
        old,
        magnetic,
        listed: true,
        fn_key,
        places,
    }
}

type Places = &'static [&'static [Place]];

const fn magnetic(ids: &'static [u32], fn_key: Option<u8>, places: Places) -> Board {
    board(ids, (false, true), fn_key, places)
}

/// Of the newer set, with switches that do not measure.
const fn plain(ids: &'static [u32], fn_key: Option<u8>, places: Places) -> Board {
    board(ids, (false, false), fn_key, places)
}

/// Of the older set.
const fn older(ids: &'static [u32], fn_key: Option<u8>, places: Places) -> Board {
    board(ids, (true, false), fn_key, places)
}

#[rustfmt::skip]
pub(super) static LISTED: &[Board] = &[
    // MonsGeek M1 V5 TMR.
    magnetic(&[2247, 2679], Some(65), &[LETTERS, F_ROW, FLAT_ENTER, FAR, RIGHT, COLUMN_M1, ARROWS]),
    // AJAZZ AK680 MAX.
    magnetic(&[2255], None, &[LETTERS, ESC, FLAT_ENTER, FAR, RIGHT, COLUMN_68, ARROWS]),
    // Attack Shark X65HE.
    magnetic(&[2268], None, &[
        LETTERS, ESC, FLAT_ENTER, FAR, COLUMN_68, ARROWS,
        &[(65, "Right Alt")],
    ]),
    // Attack Shark X68HE, Attack Shark X68PRO HE.
    magnetic(&[2270, 2370, 2472], None, &[
        LETTERS, ESC, FLAT_ENTER, TALL_ENTER, FAR, ARROWS,
        &[(65, "Right Ctrl"), (85, "Delete"), (86, "Page Up"), (87, "Page Down")],
    ]),
    // MonsGeek FUN60, MonsGeek FUN60 PRO, MonsGeek FUN60 MAX, MonsGeek FUN60 Ultra.
    magnetic(&[2299, 2305, 2306, 2381, 2464, 2600, 3299], Some(71), &[
        LETTERS, ESC, FLAT_ENTER, FAR,
        &[(65, "Right Alt"), (77, "Menu"), (83, "Right Ctrl")],
    ]),
    // Attack Shark X65PRO.
    magnetic(&[2308], None, &[
        LETTERS, ESC, FLAT_ENTER, FAR, ARROWS,
        &[(10, "Key left of Z"), (59, "Right Alt"), (86, "Delete"), (87, "Page Up"), (88, "Page Down")],
    ]),
    // Attack Shark X82PRO HE.
    magnetic(&[2356], None, &[
        LETTERS, ESC, FLAT_ENTER, FAR, RIGHT, ARROWS,
        &[(85, "Delete"), (86, "Page Up"), (87, "Page Down"), (88, "End")],
    ]),
    // Akko MOD007 V5 HE.
    magnetic(&[2453], None, &[
        F_ROW, FLAT_ENTER, ARROWS,
        &[
            (2, "Tab"), (3, "Caps Lock"), (4, "Left Shift"), (5, "Left Ctrl"), (7, "1"), (8, "Q"), (9, "A"),
            (10, "Z"), (11, "Left Win"), (13, "2"), (14, "W"), (15, "S"), (16, "X"), (17, "Left Alt"), (19, "3"),
            (20, "E"), (21, "D"), (22, "C"), (25, "4"), (26, "R"), (27, "F"), (28, "V"), (31, "5"), (32, "T"),
            (33, "G"), (34, "B"), (35, "Space"), (37, "6"), (38, "Y"), (39, "H"), (40, "N"), (43, "7"),
            (44, "U"), (45, "J"), (46, "M"), (49, "8"), (50, "I"), (51, "K"), (52, ","), (55, "9"), (56, "O"),
            (57, "L"), (58, "."), (61, "0"), (62, "P"), (63, ";"), (64, "/"), (65, "Right Alt"), (67, "-"),
            (68, "["), (69, "'"), (70, "Right Shift"), (73, "="), (74, "]"), (79, "Backspace"), (81, "Enter"),
            (85, "Delete"), (86, "Home"), (87, "Page Up"), (88, "Page Down"),
        ],
    ]),
    // MonsGeek M1 V5 TMR.
    magnetic(&[2536], Some(65), &[LETTERS, F_ROW, TALL_ENTER, FAR, RIGHT, COLUMN_M1, ARROWS]),
    // Attack Shark K85.
    magnetic(&[2552], None, &[
        LETTERS, F_ROW, FLAT_ENTER, FAR, RIGHT, COLUMN_M1, ARROWS,
        &[(84, "Insert")],
    ]),
    // Akko Mineral02, Akko Gem02, Akko Gem 02.
    magnetic(&[2581, 2619, 2885, 3273], None, &[
        LETTERS, F_ROW, FLAT_ENTER, NEAR, ARROWS,
        &[
            (65, "Right Alt"), (78, "Delete"), (84, "Home"), (85, "End"), (86, "Page Up"), (87, "Page Down"),
            (90, "Insert"), (91, "Num Lock"), (92, "Num 7"), (93, "Num 4"), (94, "Num 1"), (95, "Num 0"),
            (96, "Print Screen"), (97, "Num /"), (98, "Num 8"), (99, "Num 5"), (100, "Num 2"),
            (102, "Scroll Lock"), (103, "Num *"), (104, "Num 9"), (105, "Num 6"), (106, "Num 3"), (107, "Num ."),
            (108, "Pause"), (109, "Num -"), (110, "Num +"), (113, "Num Enter"),
        ],
    ]),
    // MonsGeek M3 V5.
    magnetic(&[2585], Some(77), &[
        LETTERS, F_ROW, FLAT_ENTER, TALL_ENTER, NEAR,
        &[
            (65, "Right Alt"), (71, "Right Win"), (83, "Right Ctrl"), (84, "Print Screen"), (85, "Insert"),
            (86, "Delete"), (89, "Left"), (90, "Scroll Lock"), (91, "Home"), (92, "End"), (94, "Up"),
            (95, "Down"), (96, "Pause"), (97, "Page Up"), (98, "Page Down"), (101, "Right"),
        ],
    ]),
    // MonsGeek M2 V5.
    magnetic(&[2601], Some(71), &[
        LETTERS, F_ROW, FLAT_ENTER, TALL_ENTER, NEAR, ARROWS,
        &[
            (65, "Right Alt"), (78, "Delete"), (84, "Home"), (85, "Num Lock"), (86, "Num 7"), (87, "Num 4"),
            (88, "Num 1"), (90, "End"), (91, "Num /"), (92, "Num 8"), (93, "Num 5"), (94, "Num 2"),
            (95, "Num 0"), (96, "Page Up"), (97, "Num *"), (98, "Num 9"), (99, "Num 6"), (100, "Num 3"),
            (101, "Num ."), (102, "Page Down"), (103, "Num -"), (104, "Num +"), (107, "Num Enter"),
        ],
    ]),
    // Attack Shark Beat75.
    magnetic(&[2633], None, &[
        LETTERS, F_ROW, FLAT_ENTER, NEAR, ARROWS,
        &[(65, "Right Ctrl"), (84, "Home"), (85, "Delete"), (86, "End"), (87, "Page Up"), (88, "Page Down")],
    ]),
    // MonsGeek FUN75.
    magnetic(&[2648], Some(65), &[
        LETTERS, F_ROW, FLAT_ENTER, TALL_ENTER, FAR, RIGHT, COLUMN_M1, ARROWS,
        &[(84, "Insert")],
    ]),
    // Attack Shark X68Ultra, Akko RAY68, Attack Shark X68MAX, Akko MOD68, Akko MOD68 HE.
    magnetic(&[2650, 2743, 2755, 2833, 3162, 3815, 3820], None, &[
        LETTERS, ESC, FLAT_ENTER, NEAR, RIGHT, COLUMN_68, ARROWS,
    ]),
    // Attack Shark X87Ultra.
    magnetic(&[2660], None, &[
        LETTERS, F_ROW, FLAT_ENTER, NEAR,
        &[
            (59, "Right Alt"), (71, "Menu"), (77, "Right Ctrl"), (83, "Left"), (85, "Insert"), (86, "Delete"),
            (88, "Up"), (89, "Down"), (91, "Home"), (92, "End"), (95, "Right"), (97, "Page Up"),
            (98, "Page Down"),
        ],
    ]),
    // MonsGeek Verve68, MonsGeek FUN68, MonsGeek Shine68, MonsGeek Verve68T.
    magnetic(&[2721, 2811, 3091, 3099, 3269, 3270, 3460, 3463], Some(65), &[
        LETTERS, ESC, FLAT_ENTER, NEAR, RIGHT, COLUMN_68, ARROWS,
    ]),
    // Attack Shark K86.
    plain(&[2730], None, &[
        F_ROW_FAR, FLAT_ENTER, NEAR,
        &[
            (2, "Tab"), (3, "Caps Lock"), (4, "Left Shift"), (7, "1"), (8, "Q"), (9, "A"), (13, "2"), (14, "W"),
            (15, "S"), (16, "Z"), (19, "3"), (20, "E"), (21, "D"), (22, "X"), (25, "4"), (26, "R"), (27, "F"),
            (28, "C"), (31, "5"), (32, "T"), (33, "G"), (34, "V"), (37, "6"), (38, "Y"), (39, "H"), (40, "B"),
            (43, "7"), (44, "U"), (45, "J"), (46, "N"), (49, "8"), (50, "I"), (51, "K"), (52, "M"), (55, "9"),
            (56, "O"), (57, "L"), (58, ","), (61, "0"), (62, "P"), (63, ";"), (64, "."), (65, "Right Alt"),
            (67, "-"), (68, "["), (69, "'"), (70, "/"), (73, "="), (74, "]"), (77, "Menu"), (79, "Backspace"),
            (81, "Enter"), (82, "Right Shift"), (83, "Right Ctrl"), (85, "Print Screen"), (86, "Insert"),
            (87, "Delete"), (89, "Left"), (91, "Scroll Lock"), (92, "Home"), (93, "End"), (94, "Up"),
            (95, "Down"), (97, "Pause"), (98, "Page Up"), (99, "Page Down"), (101, "Right"),
        ],
    ]),
    // Attack Shark X85Ultra.
    magnetic(&[2769], None, &[
        LETTERS, F_ROW, FLAT_ENTER, NEAR, ARROWS,
        &[(59, "Right Alt"), (84, "Delete"), (85, "Home"), (86, "End"), (87, "Page Up"), (88, "Page Down")],
    ]),
    // Akko TAC75 HE, Akko MOD007S V3-HE US, Akko MOD007S V3-HE UK.
    magnetic(&[2782, 3321, 3322], None, &[
        LETTERS, F_ROW, FLAT_ENTER, TALL_ENTER, FAR, RIGHT, COLUMN_M1, ARROWS,
        &[(84, "Insert")],
    ]),
    // Attack Shark X96HE.
    magnetic(&[2792], None, &[
        LETTERS, F_ROW, FLAT_ENTER, NEAR, RIGHT, ARROWS,
        &[
            (84, "Delete"), (85, "Home"), (86, "Page Up"), (87, "Page Down"), (90, "Insert"), (91, "Num Lock"),
            (92, "Num 7"), (93, "Num 4"), (94, "Num 1"), (95, "Num 0"), (97, "Print Screen"),
            (98, "Scroll Lock"), (99, "Pause"), (100, "Num /"), (101, "Num *"), (102, "Num -"), (103, "Num 8"),
            (104, "Num 9"), (105, "Num +"), (106, "Num 5"), (107, "Num 6"), (108, "Num 2"), (109, "Num 3"),
            (110, "Num Enter"), (111, "Num ."),
        ],
    ]),
    // Attack Shark R86PROHE.
    magnetic(&[2793, 2982], None, &[
        LETTERS, F_ROW, FLAT_ENTER, NEAR,
        &[
            (59, "Right Alt"), (71, "Menu"), (77, "Right Ctrl"), (78, "Pause"), (82, "Up"), (83, "Left"),
            (84, "Page Up"), (85, "Print Screen"), (86, "Insert"), (87, "Delete"), (89, "Down"),
            (90, "Page Down"), (91, "Scroll Lock"), (92, "Home"), (93, "End"), (95, "Right"),
        ],
    ]),
    // Attack Shark R82PROHE, Attack Shark R82HE.
    magnetic(&[2798, 2844], None, &[
        LETTERS, F_ROW, FLAT_ENTER, NEAR, ARROWS,
        &[(65, "Right Ctrl"), (84, "Delete"), (85, "Home"), (86, "Page Up"), (87, "Page Down")],
    ]),
    // Akko MOD007 V5 HE.
    magnetic(&[2839, 3113, 3401, 3402], None, &[
        LETTERS, F_ROW, FLAT_ENTER, NEAR, ARROWS,
        &[(65, "Right Alt"), (85, "Delete"), (86, "Page Up"), (87, "Page Down"), (88, "End")],
    ]),
    // MonsGeek M2 V5 HE.
    magnetic(&[2845], Some(59), &[
        LETTERS, F_ROW, FLAT_ENTER, NEAR,
        &[
            (53, "Right Alt"), (65, "Left"), (71, "Down"), (77, "Right"), (78, "Delete"), (82, "Up"),
            (83, "Num 0"), (84, "Home"), (85, "Num Lock"), (86, "Num 7"), (87, "Num 4"), (88, "Num 1"),
            (89, "Num ."), (90, "End"), (91, "Num /"), (92, "Num 8"), (93, "Num 5"), (94, "Num 2"),
            (96, "Page Up"), (97, "Num *"), (98, "Num 9"), (99, "Num 6"), (100, "Num 3"), (102, "Page Down"),
            (103, "Num -"), (104, "Num +"), (106, "Num Enter"),
        ],
    ]),
    // Attack Shark X87Ultra.
    magnetic(&[2852], None, &[
        F_ROW, FLAT_ENTER, NEAR,
        &[
            (2, "Tab"), (3, "Caps Lock"), (4, "Left Shift"), (7, "1"), (8, "Q"), (9, "A"), (13, "2"), (14, "W"),
            (15, "S"), (16, "Z"), (19, "3"), (20, "E"), (21, "D"), (22, "X"), (25, "4"), (26, "R"), (27, "F"),
            (28, "C"), (31, "5"), (32, "T"), (33, "G"), (34, "V"), (37, "6"), (38, "Y"), (39, "H"), (40, "B"),
            (43, "7"), (44, "U"), (45, "J"), (46, "N"), (49, "8"), (50, "I"), (51, "K"), (52, "M"), (55, "9"),
            (56, "O"), (57, "L"), (58, ","), (59, "Right Alt"), (61, "0"), (62, "P"), (63, ";"), (64, "."),
            (67, "-"), (68, "["), (69, "'"), (70, "/"), (71, "Menu"), (73, "="), (74, "]"), (77, "Right Ctrl"),
            (79, "Backspace"), (81, "Enter"), (82, "Right Shift"), (83, "Left"), (85, "Insert"), (86, "Delete"),
            (87, "Page Down"), (88, "Up"), (89, "Down"), (91, "Home"), (92, "End"), (93, "Page Up"),
            (95, "Right"),
        ],
    ]),
    // YUNZII RT75 PRO.
    magnetic(&[2865], None, &[
        LETTERS, F_ROW_FAR, FLAT_ENTER, NEAR, RIGHT, COLUMN_68, ARROWS,
        &[(84, "Insert")],
    ]),
    // Akko MOD007B V3-HE(US).
    magnetic(&[2871], None, &[LETTERS, F_ROW, FLAT_ENTER, FAR, RIGHT, COLUMN_M1, ARROWS]),
    // MonsGeek M3 V5 HE, MonsGeek FUN87 HE.
    magnetic(&[2874, 4088], Some(71), &[
        LETTERS, F_ROW, FLAT_ENTER, NEAR,
        &[
            (59, "Right Alt"), (65, "Right Win"), (77, "Right Ctrl"), (83, "Left"), (84, "Print Screen"),
            (85, "Insert"), (86, "Delete"), (87, "Pause"), (88, "Up"), (89, "Down"), (90, "Scroll Lock"),
            (91, "Home"), (92, "End"), (93, "Page Up"), (94, "Page Down"), (95, "Right"),
        ],
    ]),
    // Akko K0039, Akko TAC87.
    magnetic(&[2881, 3200], None, &[
        LETTERS, F_ROW, FLAT_ENTER, TALL_ENTER, NEAR,
        &[
            (59, "Right Alt"), (65, "Right Win"), (77, "Right Ctrl"), (82, "Up"), (83, "Left"),
            (84, "Print Screen"), (85, "Insert"), (86, "Delete"), (87, "Pause"), (89, "Down"),
            (90, "Scroll Lock"), (91, "Home"), (92, "End"), (93, "Page Up"), (94, "Page Down"), (95, "Right"),
        ],
    ]),
    // EPOMAKER RT85.
    plain(&[2895], None, &[
        LETTERS, F_ROW, FLAT_ENTER, NEAR,
        &[
            (65, "Right Alt"), (75, "Key left of Enter"), (77, "Right Ctrl"), (78, "Delete"), (83, "Left"),
            (84, "Print Screen"), (85, "Home"), (88, "Up"), (89, "Down"), (90, "Page Up"), (91, "Page Down"),
            (95, "Right"),
        ],
    ]),
    // Attack Shark X68PRO HE, Attack Shark X68HE, Attack Shark R68HE.
    magnetic(&[2901, 2902, 3650], None, &[
        LETTERS, ESC, FLAT_ENTER, TALL_ENTER, NEAR, ARROWS,
        &[
            (6, "F1"), (12, "F2"), (18, "F3"), (24, "F4"), (30, "F5"), (36, "F6"), (42, "F7"), (48, "F8"),
            (54, "F9"), (60, "F10"), (66, "F11"), (71, "Right Ctrl"), (72, "F12"), (85, "Delete"),
            (86, "Page Up"), (87, "Page Down"),
        ],
    ]),
    // Akko Mineral01, Akko Gem 01.
    magnetic(&[2903, 3275], None, &[
        LETTERS, F_ROW, FLAT_ENTER, NEAR, ARROWS,
        &[(65, "Right Alt"), (78, "Delete"), (84, "Home"), (85, "End"), (86, "Page Up"), (87, "Page Down")],
    ]),
    // Attack Shark X82PRO HE, Attack Shark X82HE.
    magnetic(&[2935, 3086], None, &[
        LETTERS, F_ROW, FLAT_ENTER, NEAR, RIGHT, COLUMN_M1, ARROWS,
        &[(84, "Insert")],
    ]),
    // Attack Shark X65PRO.
    magnetic(&[2938], None, &[
        LETTERS, ESC, FLAT_ENTER, NEAR, ARROWS,
        &[(10, "Key left of Z"), (59, "Right Alt"), (86, "Delete"), (87, "Page Up"), (88, "Page Down")],
    ]),
    // Attack Shark X65.
    magnetic(&[2942], None, &[
        LETTERS, ESC, FLAT_ENTER, NEAR, COLUMN_68, ARROWS,
        &[(10, "Key left of Z"), (59, "Right Alt")],
    ]),
    // Attack Shark R85Ultra.
    magnetic(&[2968], None, &[
        LETTERS, F_ROW, FLAT_ENTER, NEAR, ARROWS,
        &[(71, "Right Ctrl"), (85, "Delete"), (86, "Page Up"), (87, "Page Down")],
    ]),
    // Attack Shark K85PROHE, Akko M1 V5 HE, Attack Shark K85, Akko 5075 V3 HE.
    magnetic(&[2978, 3300, 3334, 3357], None, &[LETTERS, F_ROW, FLAT_ENTER, NEAR, RIGHT, COLUMN_M1, ARROWS]),
    // Akko FUN60 KizunaAI SE.
    magnetic(&[3052], None, &[
        ESC,
        &[
            (2, "Tab"), (3, "Caps Lock"), (4, "Left Shift"), (5, "Left Ctrl"), (7, "1"), (8, "Q"), (9, "A"),
            (11, "Left Win"), (13, "2"), (14, "W"), (15, "S"), (16, "Z"), (17, "Left Alt"), (19, "3"), (20, "E"),
            (21, "D"), (22, "X"), (25, "4"), (26, "R"), (27, "F"), (28, "C"), (31, "5"), (32, "T"), (33, "G"),
            (34, "V"), (37, "6"), (38, "Y"), (39, "H"), (40, "B"), (43, "7"), (44, "U"), (45, "J"), (46, "N"),
            (47, "Space"), (49, "8"), (50, "I"), (51, "K"), (52, "M"), (55, "9"), (56, "O"), (57, "L"),
            (58, ","), (61, "0"), (62, "P"), (63, ";"), (64, "."), (67, "-"), (68, "["), (69, "'"), (70, "/"),
            (71, "Right Alt"), (73, "="), (74, "]"), (75, "Key left of Enter"), (79, "Backspace"), (81, "Enter"),
            (82, "Right Shift"), (83, "Right Ctrl"),
        ],
    ]),
    // Akko Armor Alice.
    magnetic(&[3105], None, &[
        ARROWS,
        &[
            (1, "Delete"), (2, "Page Up"), (3, "Page Down"), (7, "Esc"), (8, "Tab"), (9, "Caps Lock"),
            (10, "Left Shift"), (13, "1"), (14, "Q"), (15, "A"), (16, "Z"), (17, "Left Ctrl"), (19, "2"),
            (20, "W"), (21, "S"), (22, "X"), (23, "Left Win"), (25, "3"), (26, "E"), (27, "D"), (28, "C"),
            (29, "Left Alt"), (31, "4"), (32, "R"), (33, "F"), (34, "V"), (35, "Space"), (37, "5"), (38, "T"),
            (39, "G"), (40, "B"), (41, "6"), (44, "Y"), (45, "H"), (46, "Right B"), (47, "Right Space"),
            (49, "7"), (50, "U"), (51, "J"), (52, "N"), (55, "8"), (56, "I"), (57, "K"), (58, "M"), (61, "9"),
            (62, "O"), (63, "L"), (64, ","), (67, "0"), (68, "P"), (69, ";"), (70, "."), (71, "Right Alt"),
            (73, "-"), (74, "["), (76, "/"), (79, "="), (80, "]"), (81, "'"), (85, "Backspace"), (86, "\\"),
            (87, "Enter"), (88, "Right Shift"),
        ],
    ]),
    // Akko FUN87 KizunaAI PE.
    magnetic(&[3187], None, &[
        F_ROW, NEAR,
        &[
            (2, "Tab"), (3, "Caps Lock"), (4, "Left Shift"), (7, "1"), (8, "Q"), (9, "A"), (13, "2"), (14, "W"),
            (15, "S"), (16, "Z"), (19, "3"), (20, "E"), (21, "D"), (22, "X"), (25, "4"), (26, "R"), (27, "F"),
            (28, "C"), (31, "5"), (32, "T"), (33, "G"), (34, "V"), (37, "6"), (38, "Y"), (39, "H"), (40, "B"),
            (43, "7"), (44, "U"), (45, "J"), (46, "N"), (49, "8"), (50, "I"), (51, "K"), (52, "M"), (55, "9"),
            (56, "O"), (57, "L"), (58, ","), (61, "0"), (62, "P"), (63, ";"), (64, "."), (65, "Right Alt"),
            (67, "-"), (68, "["), (69, "'"), (70, "/"), (73, "="), (74, "]"), (75, "Key left of Enter"),
            (77, "Right Ctrl"), (78, "Backspace"), (81, "Enter"), (82, "Right Shift"), (83, "Left"),
            (84, "Print Screen"), (85, "Insert"), (86, "Delete"), (87, "Pause"), (88, "Up"), (89, "Down"),
            (90, "Scroll Lock"), (91, "Home"), (92, "End"), (93, "Page Up"), (94, "Page Down"), (95, "Right"),
        ],
    ]),
    // Attack Shark X820pro.
    magnetic(&[3221], None, &[
        LETTERS, F_ROW, FLAT_ENTER, NEAR, ARROWS,
        &[(71, "Right Ctrl"), (78, "Delete"), (85, "Home"), (86, "Page Up"), (87, "Page Down")],
    ]),
    // Akko MOD68 ISO.
    magnetic(&[3341, 3378], None, &[LETTERS, ESC, TALL_ENTER, NEAR, RIGHT, COLUMN_68, ARROWS]),
    // Akko 5087 V3 HE.
    magnetic(&[3359], None, &[
        LETTERS, F_ROW, FLAT_ENTER,
        &[
            (5, "Left Ctrl"), (11, "Left Win"), (17, "Left Alt"), (23, "Space"), (29, "Right Alt"),
            (35, "Right Win"), (47, "Right Ctrl"), (53, "Left"), (59, "Down"), (65, "Scroll Lock"), (71, "Home"),
            (77, "End"), (82, "Up"), (83, "Page Up"), (84, "Print Screen"), (85, "Insert"), (86, "Delete"),
            (87, "Pause"), (88, "Page Down"), (89, "Right"),
        ],
    ]),
    // Akko 5087V3 HE TMR.
    magnetic(&[3424], None, &[
        LETTERS, F_ROW, FLAT_ENTER, NEAR,
        &[
            (59, "Right Alt"), (65, "Right Win"), (77, "Right Ctrl"), (83, "Left"), (84, "Print Screen"),
            (85, "Insert"), (86, "Delete"), (87, "Pause"), (88, "Up"), (89, "Down"), (90, "Scroll Lock"),
            (91, "Home"), (92, "End"), (93, "Page Up"), (94, "Page Down"), (95, "Right"),
        ],
    ]),
    // MonsGeek FUN68 ISO.
    magnetic(&[3429], Some(65), &[LETTERS, ESC, TALL_ENTER, NEAR, RIGHT, COLUMN_68, ARROWS]),
    // Attack Shark X85PRO.
    plain(&[3451], None, &[
        LETTERS, F_ROW, FLAT_ENTER, TALL_ENTER, NEAR, RIGHT, ARROWS,
        &[(78, "Delete"), (85, "Home"), (86, "Page Up"), (87, "Page Down")],
    ]),
    // Attack Shark X820UItra.
    plain(&[3461], None, &[
        LETTERS, F_ROW, FLAT_ENTER, NEAR, ARROWS,
        &[(71, "Right Ctrl"), (78, "Delete"), (85, "Home"), (86, "Page Up"), (87, "Page Down")],
    ]),
    // Akko 5087 V5 HE.
    magnetic(&[3640], None, &[
        LETTERS, F_ROW, FLAT_ENTER, FAR,
        &[
            (59, "Right Alt"), (65, "Right Win"), (77, "Right Ctrl"), (83, "Left"), (84, "Print Screen"),
            (85, "Insert"), (86, "Delete"), (87, "Page Up"), (88, "Page Down"), (89, "Down"),
            (90, "Scroll Lock"), (91, "Home"), (92, "End"), (93, "Pause"), (94, "Up"), (95, "Right"),
        ],
    ]),
    // MonsGeek FUN60 PRO ISO.
    magnetic(&[3722], Some(71), &[
        LETTERS, ESC, TALL_ENTER, FAR,
        &[(65, "Right Alt"), (77, "Menu"), (83, "Right Ctrl")],
    ]),
    // Akko 5108 V5 HE.
    magnetic(&[3773], None, &[
        F_ROW_FAR, FLAT_ENTER, NEAR,
        &[
            (2, "Tab"), (3, "Caps Lock"), (4, "Left Shift"), (7, "1"), (8, "Q"), (9, "A"), (13, "2"), (14, "W"),
            (15, "S"), (16, "Z"), (19, "3"), (20, "E"), (21, "D"), (22, "X"), (25, "4"), (26, "R"), (27, "F"),
            (28, "C"), (31, "5"), (32, "T"), (33, "G"), (34, "V"), (37, "6"), (38, "Y"), (39, "H"), (40, "B"),
            (43, "7"), (44, "U"), (45, "J"), (46, "N"), (49, "8"), (50, "I"), (51, "K"), (52, "M"), (55, "9"),
            (56, "O"), (57, "L"), (58, ","), (61, "0"), (62, "P"), (63, ";"), (64, "."), (65, "Right Alt"),
            (67, "-"), (68, "["), (69, "'"), (70, "/"), (71, "Right Win"), (73, "="), (74, "]"),
            (79, "Backspace"), (81, "Enter"), (82, "Right Shift"), (83, "Right Ctrl"), (84, "Print Screen"),
            (85, "Insert"), (86, "Delete"), (87, "Num 4"), (89, "Left"), (90, "Scroll Lock"), (91, "Home"),
            (92, "End"), (93, "Num 5"), (94, "Up"), (95, "Down"), (96, "Pause"), (97, "Page Up"),
            (98, "Page Down"), (99, "Num 6"), (101, "Right"), (103, "Num Lock"), (104, "Num *"), (105, "Num 7"),
            (106, "Num 1"), (107, "Num 0"), (109, "Num /"), (110, "Num -"), (111, "Num 8"), (112, "Num 2"),
            (113, "Num ."), (116, "Num +"), (117, "Num 9"), (118, "Num 3"), (119, "Num Enter"),
        ],
    ]),
    // Akko 5075 V5 HE, Akko 5075 V5 HE TMR, Akko 5075 V5 HE-B, Akko RAID 75 HE, Akko MOD007 PC HE.
    magnetic(&[3779, 3800, 3951, 4049, 4341], None, &[
        LETTERS, F_ROW_FAR, FLAT_ENTER, TALL_ENTER, ARROWS,
        &[
            (5, "Left Ctrl"), (17, "Left Win"), (23, "Left Alt"), (35, "Space"), (53, "Right Alt"),
            (65, "Right Ctrl"), (84, "Delete"), (85, "Home"), (86, "Page Up"), (87, "Page Down"), (88, "End"),
        ],
    ]),
    // Akko 5087 V5 HE, Akko 5087 V5 HE TMR.
    magnetic(&[3782, 3791], None, &[
        LETTERS, F_ROW, FLAT_ENTER, NEAR,
        &[
            (65, "Right Alt"), (71, "Right Win"), (83, "Right Ctrl"), (84, "Print Screen"), (85, "Insert"),
            (86, "Delete"), (89, "Left"), (90, "Scroll Lock"), (91, "Home"), (92, "End"), (94, "Up"),
            (95, "Down"), (96, "Pause"), (97, "Page Up"), (98, "Page Down"), (101, "Right"),
        ],
    ]),
    // Akko 5075 V5 HE TMR.
    magnetic(&[3785], None, &[LETTERS, F_ROW, TALL_ENTER, FAR, RIGHT, COLUMN_M1, ARROWS]),
    // Womier SK75 TMR.
    magnetic(&[3804], None, &[
        LETTERS, F_ROW, FLAT_ENTER, FAR, ARROWS,
        &[(65, "Right Alt"), (78, "Delete"), (84, "Home"), (85, "End"), (86, "Page Up"), (87, "Page Down")],
    ]),
    // MonsGeek FUN60 Ultra TMR.
    magnetic(&[3853], Some(65), &[
        LETTERS, ESC, FLAT_ENTER, NEAR,
        &[(59, "Right Alt"), (71, "Menu"), (77, "Right Ctrl")],
    ]),
    // MonsGeek FUN60 MAX.
    magnetic(&[3906], Some(71), &[
        LETTERS, ESC, FLAT_ENTER, FAR,
        &[(65, "Right Alt"), (77, "Right Win"), (83, "Right Ctrl")],
    ]),
    // MonsGeek M1 V5 TMR ISO.
    magnetic(&[4158], Some(65), &[LETTERS, F_ROW, TALL_ENTER, NEAR, RIGHT, COLUMN_M1, ARROWS]),
    // MonsGeek M1 V5 TMR.
    magnetic(&[4212], Some(65), &[LETTERS, F_ROW, FLAT_ENTER, NEAR, RIGHT, COLUMN_M1, ARROWS]),
    // Akko 5108B Plus.
    older(&[1023], None, &[
        LETTERS, F_ROW_FAR, FLAT_ENTER, FAR,
        &[
            (47, "Right Alt"), (53, "Right Win"), (65, "Right Ctrl"), (71, "Left"), (77, "Down"), (82, "Up"),
            (83, "Right"), (84, "Print Screen"), (85, "Insert"), (86, "Delete"), (87, "Num 7"), (88, "Num 4"),
            (89, "Num 1"), (90, "Scroll Lock"), (91, "Home"), (92, "End"), (93, "Num 8"), (94, "Num 5"),
            (95, "Num 2"), (96, "Pause"), (97, "Page Up"), (98, "Page Down"), (99, "Num 9"), (100, "Num 6"),
            (101, "Num 3"), (104, "Num Lock"), (105, "Num *"), (106, "Num ."), (107, "Num 0"), (110, "Num /"),
            (111, "Num -"), (112, "Num +"), (113, "Num Enter"),
        ],
    ]),
    // Akko 5075B Plus, Akko 5075B Plus-S.
    older(&[1042, 1528], None, &[
        LETTERS, F_ROW, FLAT_ENTER, TALL_ENTER, FAR, COLUMN_M1, ARROWS,
        &[(53, "Right Alt"), (71, "Right Ctrl")],
    ]),
    // Attack Shark K86.
    older(&[1168], None, &[
        LETTERS, F_ROW, FLAT_ENTER, TALL_ENTER, FAR,
        &[
            (59, "Right Alt"), (71, "Menu"), (77, "Right Ctrl"), (83, "Left"), (84, "Print Screen"),
            (85, "Insert"), (86, "Delete"), (87, "Pause"), (88, "Up"), (89, "Down"), (90, "Scroll Lock"),
            (91, "Home"), (92, "End"), (93, "Page Up"), (94, "Page Down"), (95, "Right"),
        ],
    ]),
    // MonsGeek M3W.
    older(&[1200], Some(71), &[
        F_ROW_FAR, FLAT_ENTER, FAR,
        &[
            (2, "Tab"), (3, "Caps Lock"), (4, "Left Shift"), (7, "1"), (8, "Q"), (9, "A"), (10, "Key left of Z"),
            (13, "2"), (14, "W"), (15, "S"), (16, "Z"), (19, "3"), (20, "E"), (21, "D"), (22, "X"), (25, "4"),
            (26, "R"), (27, "F"), (28, "C"), (31, "5"), (32, "T"), (33, "G"), (34, "V"), (37, "6"), (38, "Y"),
            (39, "H"), (40, "B"), (43, "7"), (44, "U"), (45, "J"), (46, "N"), (49, "8"), (50, "I"), (51, "K"),
            (52, "M"), (55, "9"), (56, "O"), (57, "L"), (58, ","), (59, "Right Alt"), (61, "0"), (62, "P"),
            (63, ";"), (64, "."), (65, "Right Win"), (67, "-"), (68, "["), (69, "'"), (70, "/"), (73, "="),
            (74, "]"), (79, "Backspace"), (81, "Enter"), (82, "Right Shift"), (83, "Right Ctrl"),
            (84, "Print Screen"), (85, "Insert"), (86, "Delete"), (89, "Left"), (90, "Scroll Lock"),
            (91, "Home"), (92, "End"), (94, "Up"), (95, "Down"), (96, "Pause"), (97, "Page Up"),
            (98, "Page Down"), (101, "Right"),
        ],
    ]),
    // MonsGeek M7W, MonsGeek ICE75.
    older(&[1215, 1419], Some(65), &[LETTERS, F_ROW, FLAT_ENTER, TALL_ENTER, FAR, RIGHT, COLUMN_M1, ARROWS]),
    // Akko 3098B Plus, Akko 3098S.
    older(&[1280, 3656], None, &[
        LETTERS, F_ROW_FAR, FLAT_ENTER, TALL_ENTER, FAR, ARROWS,
        &[
            (53, "Right Alt"), (65, "Menu"), (71, "Right Ctrl"), (84, "Delete"), (85, "Num Lock"), (86, "Num 7"),
            (87, "Num 4"), (88, "Num 1"), (90, "Insert"), (91, "Num /"), (92, "Num 8"), (93, "Num 5"),
            (94, "Num 2"), (95, "Num 0"), (96, "Page Up"), (97, "Num *"), (98, "Num 9"), (99, "Num 6"),
            (100, "Num 3"), (101, "Num ."), (102, "Page Down"), (103, "Num -"), (104, "Num +"),
            (105, "Num Enter"),
        ],
    ]),
    // Attack Shark K75RGB.
    older(&[1343, 1679], None, &[
        LETTERS, F_ROW, FLAT_ENTER, TALL_ENTER, FAR, RIGHT, ARROWS,
        &[(85, "Delete"), (86, "Home"), (87, "Page Up"), (88, "Page Down")],
    ]),
    // Akko MOD007B PC.
    older(&[1395], None, &[
        LETTERS, F_ROW_FAR, FLAT_ENTER, TALL_ENTER, ARROWS,
        &[
            (5, "Left Ctrl"), (17, "Left Win"), (23, "Left Alt"), (35, "Space"), (53, "Right Alt"),
            (65, "Right Ctrl"), (84, "Delete"), (85, "Home"), (86, "Page Up"), (87, "Page Down"), (88, "End"),
        ],
    ]),
    // Akko MU01.
    older(&[1588], None, &[
        LETTERS, ESC, FLAT_ENTER, FAR, RIGHT, ARROWS,
        &[(85, "`"), (86, "Delete"), (87, "Page Up"), (88, "Page Down")],
    ]),
    // Akko TOP75B.
    older(&[1714], None, &[
        LETTERS, F_ROW_FAR, FLAT_ENTER, FAR, ARROWS,
        &[(65, "Right Alt"), (84, "Delete"), (85, "Home"), (86, "Page Up"), (87, "Page Down"), (88, "End")],
    ]),
    // Attack Shark X85PRO.
    older(&[1724], None, &[
        LETTERS, F_ROW, FLAT_ENTER, TALL_ENTER, FAR, RIGHT, ARROWS,
        &[(78, "Delete"), (85, "Home"), (86, "Page Up"), (87, "Page Down")],
    ]),
    // YUNZII B75 PRO.
    older(&[1882], None, &[
        LETTERS, F_ROW, FLAT_ENTER, FAR, RIGHT, ARROWS,
        &[(78, "Delete"), (85, "Insert"), (86, "End"), (87, "Page Up"), (88, "Page Down")],
    ]),
    // Akko 5098B.
    older(&[1923], None, &[
        LETTERS, F_ROW, FLAT_ENTER, TALL_ENTER, FAR, ARROWS,
        &[
            (65, "Right Alt"), (78, "Delete"), (84, "Home"), (85, "Num Lock"), (86, "Num 7"), (87, "Num 4"),
            (88, "Num 1"), (90, "End"), (91, "Num /"), (92, "Num 8"), (93, "Num 5"), (94, "Num 2"),
            (95, "Num 0"), (97, "Num *"), (98, "Num 9"), (99, "Num 6"), (100, "Num 3"), (101, "Num ."),
            (103, "Num -"), (104, "Num +"), (106, "Num Enter"),
        ],
    ]),
    // MonsGeek M1 V5.
    older(&[1933], Some(65), &[
        LETTERS, F_ROW_FAR, FLAT_ENTER, TALL_ENTER, FAR, RIGHT, ARROWS,
        &[(84, "Delete"), (85, "Home"), (86, "Page Up"), (87, "Page Down"), (88, "End")],
    ]),
    // Attack Shark X86.
    older(&[1967], None, &[
        LETTERS, F_ROW, FLAT_ENTER, FAR, ARROWS,
        &[(59, "Right Alt"), (78, "Delete"), (85, "Home"), (86, "Page Up"), (87, "Page Down")],
    ]),
    // Attack Shark X98PRO.
    older(&[1996], None, &[
        LETTERS, F_ROW_FAR, FLAT_ENTER, FAR, RIGHT, ARROWS,
        &[
            (75, "Key left of Enter"), (84, "Delete"), (85, "Home"), (86, "Page Up"), (87, "Page Down"),
            (91, "Num Lock"), (92, "Num 7"), (93, "Num 4"), (94, "Num 1"), (97, "Num /"), (98, "Num 8"),
            (99, "Num 5"), (100, "Num 2"), (101, "Num 0"), (103, "Num *"), (104, "Num 9"), (105, "Num 6"),
            (106, "Num 3"), (107, "Num ."), (109, "Num -"), (111, "Num +"), (113, "Num Enter"),
        ],
    ]),
    // Akko 5075B Plus-S.
    older(&[2567], None, &[
        LETTERS, F_ROW, FLAT_ENTER, TALL_ENTER, FAR, COLUMN_M1, ARROWS,
        &[(53, "Right Alt"), (59, "Right Win")],
    ]),
    // Akko TAC87.
    older(&[2735], None, &[
        LETTERS, F_ROW, FLAT_ENTER, FAR,
        &[
            (59, "Right Alt"), (65, "Right Win"), (77, "Right Ctrl"), (83, "Left"), (84, "Print Screen"),
            (85, "Insert"), (86, "Delete"), (87, "Page Up"), (88, "Page Down"), (89, "Down"),
            (90, "Scroll Lock"), (91, "Home"), (92, "End"), (93, "Pause"), (94, "Up"), (95, "Right"),
        ],
    ]),
    // Akko 3084BP-ISO-DE.
    older(&[2950], None, &[
        F_ROW, FAR, RIGHT, ARROWS,
        &[
            (2, "Tab"), (3, "Caps Lock"), (4, "Left Shift"), (7, "1"), (8, "Q"), (9, "A"), (10, "Key left of Z"),
            (13, "2"), (14, "W"), (15, "S"), (16, "Z"), (19, "3"), (20, "E"), (21, "D"), (22, "X"), (25, "4"),
            (26, "R"), (27, "F"), (28, "C"), (31, "5"), (32, "T"), (33, "G"), (34, "V"), (37, "6"), (38, "Y"),
            (39, "H"), (40, "B"), (43, "7"), (44, "U"), (45, "J"), (46, "N"), (49, "8"), (50, "I"), (51, "K"),
            (52, "M"), (55, "9"), (56, "O"), (57, "L"), (58, ","), (61, "0"), (62, "P"), (63, ";"), (64, "."),
            (67, "-"), (68, "["), (69, "'"), (70, "/"), (73, "="), (74, "]"), (75, "Enter"), (76, "Right Shift"),
            (78, "Print Screen"), (79, "Backspace"), (80, "Key left of Enter"), (81, "Page Down"), (84, "Pause"),
            (85, "Home"), (86, "Page Up"), (87, "Delete"), (88, "End"),
        ],
    ]),
    // Akko 3108 V3.
    older(&[3039], None, &[
        LETTERS, F_ROW, FLAT_ENTER, NEAR,
        &[
            (59, "Right Alt"), (65, "Right Win"), (77, "Right Ctrl"), (78, "Print Screen"), (83, "Left"),
            (84, "Scroll Lock"), (85, "Insert"), (86, "Delete"), (88, "Up"), (89, "Down"), (90, "Pause"),
            (91, "Home"), (92, "End"), (94, "Num 1"), (95, "Right"), (97, "Page Up"), (98, "Page Down"),
            (100, "Num 2"), (101, "Num 0"), (103, "Num Lock"), (104, "Num 7"), (105, "Num 4"), (106, "Num 3"),
            (107, "Num ."), (109, "Num /"), (110, "Num 8"), (111, "Num 5"), (112, "Num +"), (113, "Num Enter"),
            (115, "Num *"), (116, "Num 9"), (117, "Num 6"), (118, "Num -"),
        ],
    ]),
    // Akko 3087S US.
    older(&[3296], None, &[
        F_ROW, FLAT_ENTER, NEAR,
        &[
            (2, "Tab"), (3, "Caps Lock"), (4, "Left Shift"), (7, "1"), (8, "Q"), (9, "A"), (13, "2"), (14, "W"),
            (15, "S"), (16, "Z"), (19, "3"), (20, "E"), (21, "D"), (22, "X"), (25, "4"), (26, "R"), (27, "F"),
            (28, "C"), (31, "5"), (32, "T"), (33, "G"), (34, "V"), (37, "6"), (38, "Y"), (39, "H"), (40, "B"),
            (43, "7"), (44, "U"), (45, "J"), (46, "N"), (49, "8"), (50, "I"), (51, "K"), (52, "M"), (55, "9"),
            (56, "O"), (57, "L"), (58, ","), (61, "0"), (62, "P"), (63, ";"), (64, "."), (65, "Right Alt"),
            (67, "-"), (68, "["), (69, "'"), (70, "/"), (71, "Right Win"), (73, "="), (74, "]"),
            (79, "Backspace"), (81, "Enter"), (82, "Right Shift"), (83, "Right Ctrl"), (84, "Print Screen"),
            (85, "Insert"), (86, "Delete"), (89, "Left"), (90, "Scroll Lock"), (91, "Home"), (92, "End"),
            (94, "Up"), (95, "Down"), (96, "Pause"), (97, "Page Up"), (98, "Page Down"), (101, "Right"),
        ],
    ]),
    // Akko 5075S.
    older(&[3368], None, &[
        LETTERS, F_ROW_FAR, FLAT_ENTER, TALL_ENTER, FAR, ARROWS,
        &[
            (53, "Right Alt"), (71, "Right Ctrl"), (84, "Delete"), (85, "Home"), (86, "Page Up"),
            (87, "Page Down"), (88, "End"),
        ],
    ]),
    // Akko 5075S.
    older(&[3369], None, &[
        LETTERS, F_ROW_FAR, FLAT_ENTER, TALL_ENTER, FAR, RIGHT, ARROWS,
        &[(84, "Delete"), (85, "Home"), (86, "Page Up"), (87, "Page Down"), (88, "End")],
    ]),
    // Read from the maker's firmware for that very model: official ([`crate::sources`]). dniminenn/sharkfin 5402ec28,
    // `app/src-tauri/data/keymap-evidence.json`, with the version, the file and the place in it for each.
    // cherry MX8.2 TMR DE, firmware v320.
    magnetic(&[3098], Some(71), &[
        LETTERS, F_ROW_FAR, FLAT_ENTER, TALL_ENTER, NEAR,
        &[
            (65, "Right Alt"), (77, "Menu"), (83, "Right Ctrl"), (84, "Print Screen"), (85, "Insert"),
            (86, "Delete"), (89, "Left"), (90, "Scroll Lock"), (91, "Home"), (92, "End"), (94, "Up"), (95, "Down"),
            (96, "Pause"), (97, "Page Up"), (98, "Page Down"), (101, "Right"),
        ],
    ]),
    // CoolKiller CK75, firmware v307.
    older(&[391], Some(65), &[
        LETTERS, F_ROW, FLAT_ENTER, TALL_ENTER, FAR, RIGHT, ARROWS,
        &[
            (86, "Delete"), (87, "Page Up"), (88, "Page Down"),
        ],
    ]),
    // Akko ACR75 v2, firmware v303.
    older(&[606], Some(71), &[
        LETTERS, F_ROW_FAR, FLAT_ENTER, TALL_ENTER, FAR, ARROWS,
        &[
            (65, "Right Alt"), (84, "Delete"), (85, "Home"), (86, "Page Up"), (87, "Page Down"), (88, "End"),
        ],
    ]),
    // ROYALAXE L98, firmware v110_oledv108.
    older(&[768], Some(41), &[
        LETTERS, F_ROW_FAR, FLAT_ENTER, TALL_ENTER,
        &[
            (5, "Left Ctrl"), (17, "Left Win"), (23, "Left Alt"), (29, "Space"), (35, "Right Alt"),
            (47, "Right Ctrl"), (53, "Left"), (59, "Down"), (65, "Right"), (71, "Num 0"), (77, "Num ."), (82, "Up"),
            (83, "Page Down"), (84, "Delete"), (85, "Num Lock"), (86, "Num 7"), (87, "Num 4"), (88, "Num 1"),
            (89, "Num -"), (90, "Insert"), (91, "Num /"), (92, "Num 8"), (93, "Num 5"), (94, "Num 2"), (95, "Num +"),
            (96, "Page Up"), (97, "Num *"), (98, "Num 9"), (99, "Num 6"), (100, "Num 3"), (101, "Num Enter"),
        ],
    ]),
    // EPOMAKER RT100 Wired, firmware v507_oledv506.
    older(&[946], Some(59), &[
        F_ROW, FLAT_ENTER, FAR,
        &[
            (2, "Tab"), (3, "Caps Lock"), (4, "Left Shift"), (7, "1"), (8, "Q"), (9, "A"), (13, "2"), (14, "W"),
            (15, "S"), (16, "Z"), (19, "3"), (20, "E"), (21, "D"), (22, "X"), (25, "4"), (26, "R"), (27, "F"),
            (28, "C"), (31, "5"), (32, "T"), (33, "G"), (34, "V"), (37, "6"), (38, "Y"), (39, "H"), (40, "B"),
            (43, "7"), (44, "U"), (45, "J"), (46, "N"), (49, "8"), (50, "I"), (51, "K"), (52, "M"),
            (53, "Right Alt"), (55, "9"), (56, "O"), (57, "L"), (58, ","), (61, "0"), (62, "P"), (63, ";"),
            (64, "."), (65, "Right Ctrl"), (67, "-"), (68, "["), (69, "'"), (70, "/"), (71, "Left"), (73, "="),
            (74, "]"), (75, "Enter"), (76, "Right Shift"), (77, "Down"), (78, "Delete"), (79, "Backspace"),
            (81, "Num 4"), (82, "Up"), (83, "Right"), (84, "Page Up"), (85, "Num Lock"), (86, "Num 7"),
            (87, "Num 5"), (88, "Num 1"), (89, "Num 0"), (90, "Page Down"), (91, "Num /"), (92, "Num 8"),
            (93, "Num 6"), (94, "Num 2"), (95, "Num ."), (96, "Num -"), (97, "Num *"), (98, "Num 9"), (99, "Num +"),
            (100, "Num 3"), (101, "Num Enter"),
        ],
    ]),
    // Darmoshark Top75, firmware v113_oledv108.
    older(&[957], Some(65), &[
        LETTERS, F_ROW_FAR, FLAT_ENTER, TALL_ENTER, NEAR, RIGHT, ARROWS,
        &[
            (85, "Delete"), (86, "Home"), (87, "Page Up"), (88, "Page Down"),
        ],
    ]),
    // Keydous NJ87, firmware v118. 84, 90 and 93 are its knob (`Local84_Keydous_NJ87.json` L81-L90).
    older(&[1151], Some(65), &[
        F_ROW_FAR, FLAT_ENTER, NEAR,
        &[
            (2, "Tab"), (3, "Caps Lock"), (4, "Left Shift"), (7, "1"), (8, "Q"), (9, "A"), (13, "2"), (14, "W"),
            (15, "S"), (16, "Z"), (19, "3"), (20, "E"), (21, "D"), (22, "X"), (25, "4"), (26, "R"), (27, "F"),
            (28, "C"), (31, "5"), (32, "T"), (33, "G"), (34, "V"), (37, "6"), (38, "Y"), (39, "H"), (40, "B"),
            (43, "7"), (44, "U"), (45, "J"), (46, "N"), (49, "8"), (50, "I"), (51, "K"), (52, "M"), (55, "9"),
            (56, "O"), (57, "L"), (58, ","), (59, "Right Alt"), (61, "0"), (62, "P"), (63, ";"), (64, "."),
            (67, "-"), (68, "["), (69, "'"), (70, "/"), (71, "Menu"), (73, "="), (74, "]"), (75, "Enter"),
            (76, "Right Shift"), (77, "Right Ctrl"), (79, "Backspace"), (81, "Page Down"), (83, "Left"),
            (85, "Insert"), (86, "Delete"), (87, "Page Up"), (88, "Up"), (89, "Down"), (91, "Home"), (92, "End"),
            (95, "Right"),
        ],
    ]),
    // Keydous NJ98-CP, firmware v130_oledv112_mledv109.
    older(&[1259], Some(65), &[
        LETTERS, F_ROW_FAR, FLAT_ENTER, FAR, RIGHT, ARROWS,
        &[
            (84, "Delete"), (85, "Page Up"), (86, "Page Down"), (87, "Num 4"), (88, "Num 1"), (91, "Num Lock"),
            (92, "Num 7"), (93, "Num 5"), (94, "Num 2"), (95, "Num 0"), (97, "Num /"), (98, "Num 8"), (99, "Num 6"),
            (100, "Num 3"), (101, "Num ."), (103, "Num *"), (104, "Num 9"), (105, "Num -"), (106, "Num +"),
            (107, "Num Enter"),
        ],
    ]),
    // Monka A75, firmware v105.
    older(&[1549], Some(59), &[
        LETTERS, F_ROW, FLAT_ENTER, FAR, COLUMN_68, ARROWS,
        &[
            (65, "Right Ctrl"), (78, "Insert"),
        ],
    ]),
    // KiiBoom81 V3, firmware v104.
    older(&[1768], Some(65), &[
        LETTERS, F_ROW, FLAT_ENTER, RIGHT, ARROWS,
        &[
            (5, "Left Ctrl"), (11, "Left Win"), (23, "Left Alt"), (41, "Space"), (78, "Delete"), (85, "Home"),
            (86, "Page Up"), (87, "Page Down"),
        ],
    ]),
    // From the map of an owner's keyboard: the same project, `app/src/lib/layouts/vendor/Local*.json`. An ordinary source; the
    // second is the map in the keyboard itself, as for all above.
    // Ajazz ALUX68 PLUS.
    magnetic(&[2303], Some(65), &[
        LETTERS, ESC, FLAT_ENTER, FAR, RIGHT, COLUMN_68, ARROWS,
    ]),
    // VGN Neon75 Extreme.
    magnetic(&[3288, 3391], Some(71), &[
        LETTERS, F_ROW, FLAT_ENTER, NEAR, ARROWS,
        &[
            (65, "Right Alt"), (78, "Print Screen"), (84, "Delete"), (85, "Insert"), (86, "Page Up"),
            (87, "Page Down"),
        ],
    ]),
    // Siukie ACH105W.
    plain(&[3488], Some(71), &[
        F_ROW, FLAT_ENTER, NEAR,
        &[
            (2, "Tab"), (3, "Caps Lock"), (4, "Left Shift"), (7, "1"), (8, "Q"), (9, "A"), (13, "2"), (14, "W"),
            (15, "S"), (16, "Z"), (19, "3"), (20, "E"), (21, "D"), (22, "X"), (25, "4"), (26, "R"), (27, "F"),
            (28, "C"), (31, "5"), (32, "T"), (33, "G"), (34, "V"), (37, "6"), (38, "Y"), (39, "H"), (40, "B"),
            (43, "7"), (44, "U"), (45, "J"), (46, "N"), (49, "8"), (50, "I"), (51, "K"), (52, "M"), (55, "9"),
            (56, "O"), (57, "L"), (58, ","), (61, "0"), (62, "P"), (63, ";"), (64, "."), (65, "Right Alt"),
            (67, "-"), (68, "["), (69, "'"), (70, "/"), (73, "="), (74, "]"), (77, "Menu"), (78, "Print Screen"),
            (79, "Backspace"), (81, "Enter"), (82, "Right Shift"), (83, "Right Ctrl"), (84, "Scroll Lock"),
            (85, "Insert"), (86, "Delete"), (89, "Left"), (90, "Pause"), (91, "Home"), (92, "End"), (94, "Up"),
            (95, "Down"), (97, "Page Up"), (98, "Page Down"), (101, "Right"), (103, "Num Lock"), (104, "Num 7"),
            (105, "Num 4"), (106, "Num 1"), (107, "Num 0"), (108, "Num -"), (109, "Num /"), (110, "Num 8"),
            (111, "Num 5"), (112, "Num 2"), (113, "Num ."), (114, "Num +"), (115, "Num *"), (116, "Num 9"),
            (117, "Num 6"), (118, "Num 3"), (119, "Num Enter"),
        ],
    ]),
    // Siukie PL87W.
    plain(&[3489], Some(71), &[
        F_ROW_FAR, FLAT_ENTER, NEAR,
        &[
            (2, "Tab"), (3, "Caps Lock"), (4, "Left Shift"), (7, "1"), (8, "Q"), (9, "A"), (13, "2"), (14, "W"),
            (15, "S"), (16, "Z"), (19, "3"), (20, "E"), (21, "D"), (22, "X"), (25, "4"), (26, "R"), (27, "F"),
            (28, "C"), (31, "5"), (32, "T"), (33, "G"), (34, "V"), (37, "6"), (38, "Y"), (39, "H"), (40, "B"),
            (43, "7"), (44, "U"), (45, "J"), (46, "N"), (49, "8"), (50, "I"), (51, "K"), (52, "M"), (55, "9"),
            (56, "O"), (57, "L"), (58, ","), (61, "0"), (62, "P"), (63, ";"), (64, "."), (65, "Right Alt"),
            (67, "-"), (68, "["), (69, "'"), (70, "/"), (73, "="), (74, "]"), (77, "Menu"), (79, "Backspace"),
            (81, "Enter"), (82, "Right Shift"), (83, "Right Ctrl"), (84, "Print Screen"), (85, "Insert"),
            (86, "Delete"), (89, "Left"), (90, "Scroll Lock"), (91, "Home"), (92, "End"), (94, "Up"), (95, "Down"),
            (96, "Pause"), (97, "Page Up"), (98, "Page Down"), (101, "Right"),
        ],
    ]),
    // akko 5087 V5 HE TMR.
    magnetic(&[3813], Some(71), &[
        LETTERS, F_ROW, FLAT_ENTER, NEAR,
        &[
            (59, "Right Alt"), (65, "Menu"), (77, "Right Ctrl"), (83, "Left"), (84, "Print Screen"), (85, "Insert"),
            (86, "Delete"), (87, "Pause"), (88, "Up"), (89, "Down"), (90, "Scroll Lock"), (91, "Home"), (92, "End"),
            (93, "Page Up"), (94, "Page Down"), (95, "Right"),
        ],
    ]),
    // FEKER IK75 PRO.
    older(&[762], Some(59), &[
        LETTERS, F_ROW, FLAT_ENTER, FAR, ARROWS,
        &[
            (53, "Right Alt"), (71, "Right Ctrl"), (78, "Delete"), (85, "Insert"), (86, "End"), (87, "Page Up"),
            (88, "Page Down"),
        ],
    ]),
    // OUSAID DK67 V2.
    older(&[840], Some(59), &[
        LETTERS, ESC, FLAT_ENTER, FAR, ARROWS,
        &[
            (53, "Right Alt"), (71, "Right Ctrl"), (86, "Page Up"), (87, "Page Down"),
        ],
    ]),
    // KOODO Solar.
    older(&[1087], Some(65), &[
        LETTERS, F_ROW_FAR, FLAT_ENTER, FAR, RIGHT, ARROWS,
        &[
            (84, "Home"), (86, "Delete"), (87, "Page Up"), (88, "Page Down"),
        ],
    ]),
    // EPOMAKER RT100 Wired.
    older(&[1265], Some(59), &[
        F_ROW, TALL_ENTER, FAR,
        &[
            (2, "Tab"), (3, "Caps Lock"), (4, "Left Shift"), (7, "1"), (8, "Q"), (9, "A"), (13, "2"), (14, "W"),
            (15, "S"), (16, "Z"), (19, "3"), (20, "E"), (21, "D"), (22, "X"), (25, "4"), (26, "R"), (27, "F"),
            (28, "C"), (31, "5"), (32, "T"), (33, "G"), (34, "V"), (37, "6"), (38, "Y"), (39, "H"), (40, "B"),
            (43, "7"), (44, "U"), (45, "J"), (46, "N"), (49, "8"), (50, "I"), (51, "K"), (52, "M"),
            (53, "Right Alt"), (55, "9"), (56, "O"), (57, "L"), (58, ","), (61, "0"), (62, "P"), (63, ";"),
            (64, "."), (65, "Right Ctrl"), (67, "-"), (68, "["), (69, "'"), (70, "/"), (71, "Left"), (73, "="),
            (74, "]"), (76, "Right Shift"), (77, "Down"), (78, "Delete"), (79, "Backspace"), (80, "Enter"),
            (81, "Num 4"), (82, "Up"), (83, "Right"), (84, "Page Up"), (85, "Num Lock"), (86, "Num 7"),
            (87, "Num 5"), (88, "Num 1"), (89, "Num 0"), (90, "Page Down"), (91, "Num /"), (92, "Num 8"),
            (93, "Num 6"), (94, "Num 2"), (95, "Num ."), (96, "Num -"), (97, "Num *"), (98, "Num 9"), (99, "Num +"),
            (100, "Num 3"), (101, "Num Enter"),
        ],
    ]),
    // Machenike K600-B82.
    older(&[1721], Some(65), &[
        LETTERS, F_ROW, FLAT_ENTER, FAR, RIGHT, ARROWS,
        &[
            (84, "Delete"), (85, "Home"), (86, "End"), (87, "Page Up"), (88, "Page Down"),
        ],
    ]),
    // Luminkey Luminkey60 Pro.
    older(&[1855], Some(82), &[
        ESC, FAR,
        &[
            (2, "Tab"), (3, "Caps Lock"), (4, "Left Shift"), (7, "1"), (8, "Q"), (9, "A"), (13, "2"), (14, "W"),
            (15, "S"), (16, "Z"), (19, "3"), (20, "E"), (21, "D"), (22, "X"), (25, "4"), (26, "R"), (27, "F"),
            (28, "C"), (31, "5"), (32, "T"), (33, "G"), (34, "V"), (37, "6"), (38, "Y"), (39, "H"), (40, "B"),
            (43, "7"), (44, "U"), (45, "J"), (46, "N"), (49, "8"), (50, "I"), (51, "K"), (52, "M"), (55, "9"),
            (56, "O"), (57, "L"), (58, ","), (59, "Right Alt"), (61, "0"), (62, "P"), (63, ";"), (64, "."),
            (65, "Right Win"), (67, "-"), (68, "["), (69, "'"), (70, "/"), (73, "="), (74, "]"), (75, "\\"),
            (76, "Right Shift"), (77, "Right Ctrl"), (81, "Enter"), (85, "Backspace"),
        ],
    ]),
    // Typhoon Ultimate TKL.
    older(&[2045], Some(65), &[
        LETTERS, F_ROW, FLAT_ENTER, FAR,
        &[
            (59, "Right Alt"), (71, "Menu"), (77, "Right Ctrl"), (78, "Print Screen"), (83, "Left"),
            (84, "Scroll Lock"), (85, "Insert"), (87, "Delete"), (88, "Up"), (89, "Down"), (90, "Pause"),
            (91, "Home"), (92, "Page Up"), (93, "End"), (94, "Page Down"), (95, "Right"),
        ],
    ]),
    // Atas A75.
    older(&[2379], Some(65), &[
        LETTERS, F_ROW, FLAT_ENTER, FAR, ARROWS,
        &[
            (59, "Right Alt"), (78, "Delete"), (85, "Print Screen"), (86, "Page Up"), (87, "Page Down"),
        ],
    ]),
];
