//! Where the keys of each keyboard are, and what was changed on a real one.
//!
//! Here are only keyboards whose places someone tried on a real one, key by key or while playing, or read from its own memory,
//! and for which a second list has the same place for every key. Who and where: `docs/research/input/remapping.md`.
//! Every other one is in [`super::listed`].

use dc_core::input_keys::{DepthLimits, PressDepth};

/// A key: its place and what is printed on it.
pub(super) type Place = (u8, &'static str);

/// The keyboards with one and the same set of places.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Board {
    /// The model ids with these places.
    pub(super) ids: &'static [u32],
    /// Whether it has the older command set.
    pub(super) old: bool,
    /// Whether its keys measure how far they are pressed.
    pub(super) magnetic: bool,
    /// Whether its places are known only from the maker's list, so that each needs the keyboard's own word.
    pub(super) listed: bool,
    /// The place of Fn, where it is known. It is shown and never changed: without it the keyboard's own functions are
    /// out of reach.
    pub(super) fn_key: Option<u8>,
    /// Every other key, in the order they are shown.
    pub(super) places: &'static [&'static [Place]],
}

/// What someone changed on a real keyboard with this model id, and read back. It decides only what is said of a change
/// and, for [`Tried::limits`], how deep a key can go: two separate sources say how the keys and depths of either set
/// are changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Tried {
    pub(super) id: u32,
    /// The first firmware version it counts for, and the first it does not: around the one that was tried, up to
    /// the next change of units. Where nobody told the version, every one we can read.
    firmware: (u16, u16),
    /// What a key does.
    pub(super) keys: bool,
    /// How far a key is pressed, and the depths it takes.
    pub(super) depths: Option<DepthLimits>,
}

/// From 0.10 mm: less becomes something else in the keyboard (dniminenn/sharkfin 5402ec28, docs/PROTOCOL.md line 690).
const fn up_to(most: u16) -> DepthLimits {
    DepthLimits {
        min: PressDepth(10),
        max: PressDepth(most),
    }
}

/// What the makers' software takes for the 4211 and for every newer board without limits of its own.
const USUAL: Option<DepthLimits> = Some(up_to(330));

const fn tried(id: u32, firmware: (u16, u16), keys: bool, depths: Option<DepthLimits>) -> Tried {
    Tried {
        id,
        firmware,
        keys,
        depths,
    }
}

/// Depths in hundredths of a millimetre.
const HUNDREDTHS: (u16, u16) = (0x0300, 0x0500);
/// Depths in halves of a hundredth.
const HALVES: (u16, u16) = (0x0500, 0x0600);
/// The version is not told.
const EITHER: (u16, u16) = (0x0300, 0x0600);
/// A keyboard without magnetic keys: its version changes no unit.
const ANY: (u16, u16) = (0, u16::MAX);

/// Who, and on which firmware: `docs/research/input/remapping.md`.
static TRIED: &[Tried] = &[
    tried(655, ANY, true, None),
    tried(742, ANY, true, None),
    tried(983, ANY, true, None),
    tried(1798, ANY, true, None),
    tried(1819, ANY, true, None),
    tried(2304, HUNDREDTHS, false, USUAL),
    tried(2307, HUNDREDTHS, true, Some(up_to(340))),
    tried(2403, HUNDREDTHS, true, USUAL),
    tried(2704, HALVES, true, USUAL),
    tried(2744, EITHER, true, USUAL),
    tried(2785, HUNDREDTHS, true, None),
    tried(2819, HALVES, true, None),
    tried(2924, HALVES, true, USUAL),
    tried(3013, ANY, true, None),
    tried(3123, HALVES, true, USUAL),
    tried(3163, HALVES, true, None),
    tried(3417, HUNDREDTHS, true, None),
    tried(3518, HALVES, false, USUAL),
    tried(4010, ANY, true, None),
    tried(4211, HALVES, true, USUAL),
    tried(4258, EITHER, true, USUAL),
];

/// Rapid trigger: turned on and off, and read back, on a real keyboard (`OpenFun60` fb385b9 `docs/PROTOCOL.md` L3 and L70 to
/// L80). Hallboard did the same on a TK75 V5, whose model number it does not tell.
const RAPID: &[(u32, (u16, u16))] = &[(2307, HUNDREDTHS)];

impl Tried {
    /// Whether rapid trigger was changed on the model `id` with this firmware.
    pub(super) fn rapid(id: u32, firmware: u16) -> bool {
        let mut tried = RAPID.iter();
        tried.any(|(of, (from, to))| *of == id && (*from..*to).contains(&firmware))
    }

    /// What was tried on the model `id` with this firmware.
    pub(super) fn of(id: u32, firmware: u16) -> Option<&'static Self> {
        let of_model = TRIED.iter().find(|t| t.id == id)?;
        let (from, to) = of_model.firmware;
        (from..to).contains(&firmware).then_some(of_model)
    }

    /// The depths the model `id` takes.
    pub(super) fn limits(id: u32) -> Option<DepthLimits> {
        let of_model = TRIED.iter().find(|t| t.id == id);
        of_model.and_then(|t| t.depths).or(USUAL)
    }
}

/// Keys that are in the same place on almost every keyboard here.
#[rustfmt::skip]
pub(super) const LETTERS: &[Place] = &[
    (7, "1"), (13, "2"), (19, "3"), (25, "4"), (31, "5"), (37, "6"), (43, "7"), (49, "8"), (55, "9"), (61, "0"),
    (67, "-"), (73, "="), (79, "Backspace"),
    (2, "Tab"), (8, "Q"), (14, "W"), (20, "E"), (26, "R"), (32, "T"), (38, "Y"), (44, "U"), (50, "I"), (56, "O"),
    (62, "P"), (68, "["), (74, "]"),
    (3, "Caps Lock"), (9, "A"), (15, "S"), (21, "D"), (27, "F"), (33, "G"), (39, "H"), (45, "J"), (51, "K"),
    (57, "L"), (63, ";"), (69, "'"), (81, "Enter"),
    (4, "Left Shift"), (16, "Z"), (22, "X"), (28, "C"), (34, "V"), (40, "B"), (46, "N"), (52, "M"), (58, ","),
    (64, "."), (70, "/"), (76, "Right Shift"),
];

/// Every key of the Akko Air01 but the arrows and the column at its right: the row of Z is one place further left.
#[rustfmt::skip]
const AIR01: &[Place] = &[
    (0, "Esc"), (6, "F1"), (12, "F2"), (18, "F3"), (24, "F4"), (30, "F5"), (36, "F6"), (42, "F7"), (48, "F8"),
    (54, "F9"), (60, "F10"), (66, "F11"), (72, "F12"), (78, "Print Screen"), (84, "Insert"),
    (1, "`"), (7, "1"), (13, "2"), (19, "3"), (25, "4"), (31, "5"), (37, "6"), (43, "7"), (49, "8"), (55, "9"),
    (61, "0"), (67, "-"), (73, "="), (79, "Backspace"), (85, "Home"),
    (2, "Tab"), (8, "Q"), (14, "W"), (20, "E"), (26, "R"), (32, "T"), (38, "Y"), (44, "U"), (50, "I"), (56, "O"),
    (62, "P"), (68, "["), (74, "]"), (80, "\\"), (86, "End"),
    (3, "Caps Lock"), (9, "A"), (15, "S"), (21, "D"), (27, "F"), (33, "G"), (39, "H"), (45, "J"), (51, "K"),
    (57, "L"), (63, ";"), (69, "'"), (75, "Enter"), (81, "Page Up"),
    (4, "Left Shift"), (10, "Z"), (16, "X"), (22, "C"), (28, "V"), (34, "B"), (40, "N"), (46, "M"), (52, ","),
    (58, "."), (64, "/"), (70, "Right Shift"), (88, "Page Down"),
    (11, "Left Ctrl"), (17, "Left Win"), (23, "Left Alt"), (41, "Space"), (65, "Right Alt"), (71, "Right Win"),
];

/// The key above Enter on a keyboard with a flat Enter.
pub(super) const FLAT_ENTER: &[Place] = &[(80, "\\")];
/// The two keys a keyboard with a tall Enter has more.
pub(super) const TALL_ENTER: &[Place] = &[(75, "Key left of Enter"), (10, "Key left of Z")];

/// The row of F keys, with Esc, and the key left of 1.
#[rustfmt::skip]
pub(super) const F_ROW: &[Place] = &[
    (0, "Esc"), (6, "F1"), (12, "F2"), (18, "F3"), (24, "F4"), (30, "F5"), (36, "F6"), (42, "F7"), (48, "F8"),
    (54, "F9"), (60, "F10"), (66, "F11"), (72, "F12"), (1, "`"),
];

/// The same, with the knob where most have F1.
#[rustfmt::skip]
pub(super) const F_ROW_FAR: &[Place] = &[
    (0, "Esc"), (12, "F1"), (18, "F2"), (24, "F3"), (30, "F4"), (36, "F5"), (42, "F6"), (48, "F7"), (54, "F8"),
    (60, "F9"), (66, "F10"), (72, "F11"), (78, "F12"), (1, "`"),
];

/// Esc of a keyboard without that row.
pub(super) const ESC: &[Place] = &[(1, "Esc")];
pub(super) const ARROWS: &[Place] = &[(82, "Up"), (77, "Left"), (83, "Down"), (89, "Right")];

/// The space bar and the keys left of it.
pub(super) const NEAR: &[Place] = &[
    (5, "Left Ctrl"),
    (11, "Left Win"),
    (17, "Left Alt"),
    (41, "Space"),
];
/// The same, one place further right.
pub(super) const FAR: &[Place] = &[
    (5, "Left Ctrl"),
    (17, "Left Win"),
    (23, "Left Alt"),
    (41, "Space"),
];
/// The keys at its right, with Fn between them.
pub(super) const RIGHT: &[Place] = &[(59, "Right Alt"), (71, "Right Ctrl")];

pub(super) const COLUMN_68: &[Place] = &[
    (85, "Home"),
    (86, "Delete"),
    (87, "Page Up"),
    (88, "Page Down"),
];
pub(super) const COLUMN_M1: &[Place] = &[
    (78, "Delete"),
    (85, "Home"),
    (86, "Page Up"),
    (87, "Page Down"),
    (88, "End"),
];

const fn magnetic(ids: &'static [u32], fn_key: u8, places: &'static [&'static [Place]]) -> Board {
    Board {
        ids,
        old: false,
        magnetic: true,
        listed: false,
        fn_key: Some(fn_key),
        places,
    }
}

const fn older(ids: &'static [u32], fn_key: u8, places: &'static [&'static [Place]]) -> Board {
    Board {
        ids,
        old: true,
        magnetic: false,
        listed: false,
        fn_key: Some(fn_key),
        places,
    }
}

#[rustfmt::skip]
pub(super) static BOARDS: &[Board] = &[
    // Veekos Shine60.
    magnetic(&[2744], 65, &[
        ESC, LETTERS, FLAT_ENTER, NEAR, &[(59, "Right Alt"), (71, "Menu"), (77, "Right Ctrl")],
    ]),
    // MonsGeek FUN60 Ultra.
    magnetic(&[2307, 2352], 65, &[
        ESC, LETTERS, FLAT_ENTER, FAR, &[(59, "Right Alt"), (71, "Menu"), (77, "Right Ctrl")],
    ]),
    // MonsGeek FUN60 Ultra, another revision, and FUN60 PRO.
    magnetic(&[2304, 2387, 2785], 71, &[
        ESC, LETTERS, FLAT_ENTER, FAR, &[(65, "Right Alt"), (77, "Menu"), (83, "Right Ctrl")],
    ]),
    // MonsGeek M1 V5 HE and M1 V5 TMR.
    magnetic(&[2819, 2949], 65, &[F_ROW, LETTERS, FLAT_ENTER, NEAR, RIGHT, COLUMN_M1, ARROWS]),
    // MonsGeek M1 V5 TMR ISO.
    magnetic(&[4211], 65, &[F_ROW, LETTERS, TALL_ENTER, NEAR, RIGHT, COLUMN_M1, ARROWS]),
    // Akko MOD007S V3 HE UK.
    magnetic(&[2704], 65, &[F_ROW, LETTERS, TALL_ENTER, FAR, RIGHT, COLUMN_M1, ARROWS]),
    // Akko MOD68 HE and RAY68.
    magnetic(&[2924, 3163], 65, &[ESC, LETTERS, FLAT_ENTER, NEAR, RIGHT, COLUMN_68, ARROWS]),
    // AJAZZ ALUX68 MAX.
    magnetic(&[2403], 65, &[ESC, LETTERS, FLAT_ENTER, FAR, RIGHT, COLUMN_68, ARROWS]),
    // Nyfter HE 82K.
    magnetic(&[4258], 65, &[
        F_ROW, LETTERS, TALL_ENTER, FAR, RIGHT,
        &[(78, "Print Screen"), (85, "Delete"), (86, "Page Up"), (87, "Page Down")], ARROWS,
    ]),
    // Attack Shark R85HE.
    magnetic(&[3123], 65, &[
        F_ROW, LETTERS, FLAT_ENTER, NEAR, &[(71, "Right Ctrl")],
        &[(85, "Delete"), (86, "Page Up"), (87, "Page Down")], ARROWS,
    ]),
    // EPOMAKER HE65 V2.
    magnetic(&[3417], 71, &[
        ESC, LETTERS, FLAT_ENTER, NEAR, &[(65, "Right Alt")],
        &[(86, "Delete"), (87, "Page Up"), (88, "Page Down")], ARROWS,
    ]),
    // EPOMAKER HE75 V2.
    magnetic(&[3518], 71, &[
        F_ROW, LETTERS, FLAT_ENTER, NEAR, &[(65, "Right Alt")],
        &[(78, "Print Screen"), (84, "Insert"), (85, "Delete"), (86, "Page Up"), (87, "Page Down")], ARROWS,
    ]),
    // Akko Air01, one revision.
    Board {
        ids: &[3013],
        old: false,
        magnetic: false,
        listed: false,
        fn_key: Some(5),
        places: &[AIR01, &[(82, "Up"), (77, "Left"), (83, "Down"), (89, "Right")]],
    },
    // Akko Air01, the other: the row of Z is where most have it, and the keys below it are not.
    Board {
        ids: &[4010],
        old: false,
        magnetic: false,
        listed: false,
        fn_key: Some(5),
        places: &[
            F_ROW,
            &[(78, "Print Screen"), (84, "Insert")],
            LETTERS,
            FLAT_ENTER,
            &[(11, "Left Ctrl"), (17, "Left Win"), (23, "Left Alt"), (41, "Space"), (59, "Right Alt"), (65, "Right Ctrl")],
            &[(85, "Home"), (86, "End"), (87, "Page Up"), (88, "Page Down")],
            &[(82, "Up"), (71, "Left"), (77, "Down"), (83, "Right")],
        ],
    },
    // MonsGeek M1W.
    older(&[983], 65, &[
        F_ROW_FAR, LETTERS, FLAT_ENTER, FAR, RIGHT,
        &[(84, "Delete"), (85, "Home"), (86, "Page Up"), (87, "Page Down"), (88, "End")], ARROWS,
    ]),
    // Akko MU01, European.
    older(&[1798], 65, &[
        ESC, LETTERS, &[(80, "Key left of Enter"), (10, "Key left of Z")], FAR, RIGHT,
        &[(85, "`"), (86, "Delete"), (87, "Page Up"), (88, "Page Down")], ARROWS,
    ]),
    // EPOMAKER TH80.
    older(&[742], 59, &[
        F_ROW_FAR, LETTERS, FLAT_ENTER, FAR, &[(53, "Right Alt"), (71, "Right Ctrl")],
        &[(85, "Delete"), (86, "Page Up"), (87, "Page Down")], ARROWS,
    ]),
    // Keydous NJ80 AP500.
    older(&[655], 41, &[
        F_ROW_FAR, LETTERS, FLAT_ENTER,
        &[(5, "Left Ctrl"), (17, "Left Win"), (23, "Left Alt"), (29, "Space"), (35, "Right Alt"), (47, "Right Ctrl")],
        &[(71, "Delete"), (77, "Page Up"), (83, "Page Down")],
        &[(82, "Up"), (53, "Left"), (59, "Down"), (65, "Right")],
    ]),
    // Gamakay TK75-PRO.
    older(&[1819], 59, &[
        F_ROW, LETTERS, FLAT_ENTER, FAR, &[(65, "Right Ctrl")],
        &[(78, "Delete"), (85, "Home"), (86, "Page Up"), (87, "Page Down")], ARROWS,
    ]),
];
