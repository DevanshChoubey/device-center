//! The gestures that only the maker's own list opens, a row per model ([`super`]).
//!
//! `0401 <count> (<bud> <button> <gesture> <function>)`: `PairFree` 629c134 `docs/oneplus/PROTOCOL.md` L111 and L252, and the
//! numbers of the functions in `docs/oneplus/CATALOG_MAPPING.md` L19 to L33 (the app's `Ha.a` and `N.e`). Each
//! gesture offers what the list has for it, but for the voice assistant and switching devices, whose
//! numbers are disputed. A gesture with one function left is not here: what it did before could not be put back.

use super::super::super::gestures::Gesture::{DoubleTap, LongPress, SingleTap, TripleTap};
use super::super::super::gestures::GestureAction::{
    self, GameMode, NextTrack, NoiseControlCycle, None, PlayPause, PreviousTrack, VolumeDown,
    VolumeUp,
};
use super::{Official, Opened, heymelody, realme_link};

/// Every function this app writes; a gesture offers those its model lists for it.
const EVERY: &[GestureAction] = &[
    None,
    PlayPause,
    PreviousTrack,
    NextTrack,
    NoiseControlCycle,
    VolumeUp,
    VolumeDown,
    GameMode,
];
/// The `OnePlus` Buds and Buds Z: their previous track is `04`, which this app never writes.
const NO_PREVIOUS: &[GestureAction] = &[PlayPause, NextTrack];

/// The rows.
pub(super) static GESTURES: &[Official] = &[
    // OnePlus Buds
    heymelody(
        0x06_0414,
        Opened::Gestures(&[DoubleTap], NO_PREVIOUS),
        at!(PAIRFREE, "412-L438"),
    ),
    // OnePlus Buds Z
    heymelody(
        0x06_0814,
        Opened::Gestures(&[DoubleTap], NO_PREVIOUS),
        at!(PAIRFREE, "460-L486"),
    ),
    // OPPO Enco W51
    heymelody(
        0x06_0C10,
        Opened::Gestures(&[DoubleTap], EVERY),
        at!(PAIRFREE, "499-L550"),
    ),
    // OnePlus Nord Buds
    heymelody(
        0x06_1414,
        Opened::Gestures(&[SingleTap, DoubleTap, TripleTap], EVERY),
        at!(PAIRFREE, "1063-L1152"),
    ),
    // OnePlus Buds N
    heymelody(
        0x06_1814,
        Opened::Gestures(&[SingleTap, DoubleTap, TripleTap], EVERY),
        at!(PAIRFREE, "1288-L1377"),
    ),
    // OPPO Enco Play
    heymelody(
        0x06_1C10,
        Opened::Gestures(&[DoubleTap, TripleTap, LongPress], EVERY),
        at!(PAIRFREE, "1390-L1469"),
    ),
    // OnePlus Nord Buds CE
    heymelody(
        0x06_1C14,
        Opened::Gestures(&[SingleTap, DoubleTap, TripleTap], EVERY),
        at!(PAIRFREE, "1507-L1587"),
    ),
    // OnePlus Buds Pro 2
    heymelody(
        0x06_2014,
        Opened::Gestures(&[SingleTap, DoubleTap, TripleTap], EVERY),
        at!(PAIRFREE, "1834-L1947"),
    ),
    // OPPO Enco Air Lite
    heymelody(
        0x06_2810,
        Opened::Gestures(&[SingleTap, DoubleTap, TripleTap, LongPress], EVERY),
        at!(PAIRFREE, "2279-L2371"),
    ),
    // OnePlus Buds Ace
    heymelody(
        0x06_2814,
        Opened::Gestures(&[SingleTap, DoubleTap, TripleTap], EVERY),
        at!(PAIRFREE, "2428-L2558"),
    ),
    // OPPO Enco R
    heymelody(
        0x06_3010,
        Opened::Gestures(&[SingleTap, DoubleTap, TripleTap, LongPress], EVERY),
        at!(PAIRFREE, "2762-L2863"),
    ),
    // OnePlus Buds Pro 2（轻享版）
    heymelody(
        0x06_3014,
        Opened::Gestures(&[SingleTap, DoubleTap, TripleTap], EVERY),
        at!(PAIRFREE, "2951-L3064"),
    ),
    // realme Buds N1 Pro
    realme_link(
        0x06_3812,
        Opened::Gestures(&[DoubleTap, TripleTap, LongPress], EVERY),
        at!(REALME, "8601-L8784"),
    ),
    // OPPO Enco X2
    heymelody(
        0x06_3C10,
        Opened::Gestures(&[SingleTap, DoubleTap, TripleTap], EVERY),
        at!(PAIRFREE, "3633-L3771"),
    ),
    // OPPO Enco Free2i
    heymelody(
        0x06_4010,
        Opened::Gestures(&[SingleTap, DoubleTap, TripleTap], EVERY),
        at!(PAIRFREE, "4082-L4174"),
    ),
    // realme Buds N1
    realme_link(
        0x06_4012,
        Opened::Gestures(&[DoubleTap, TripleTap, LongPress], EVERY),
        at!(REALME, "8324-L8499"),
    ),
    // OPPO Enco Air2i
    heymelody(
        0x06_4410,
        Opened::Gestures(&[SingleTap, DoubleTap, TripleTap, LongPress], EVERY),
        at!(PAIRFREE, "4493-L4594"),
    ),
    // OnePlus Buds V
    heymelody(
        0x06_4814,
        Opened::Gestures(&[SingleTap, DoubleTap, TripleTap], EVERY),
        at!(PAIRFREE, "5006-L5129"),
    ),
    // OPPO Enco Air3
    heymelody(
        0x06_4C10,
        Opened::Gestures(&[SingleTap, DoubleTap, TripleTap, LongPress], EVERY),
        at!(PAIRFREE, "5161-L5262"),
    ),
    // OnePlus Buds Ace 2
    heymelody(
        0x06_4C14,
        Opened::Gestures(&[SingleTap, DoubleTap, TripleTap], EVERY),
        at!(PAIRFREE, "5328-L5462"),
    ),
    // OPPO Enco R Pro
    heymelody(
        0x06_5010,
        Opened::Gestures(&[SingleTap, DoubleTap, TripleTap], EVERY),
        at!(PAIRFREE, "5529-L5625"),
    ),
    // OPPO Enco R2
    heymelody(
        0x06_5810,
        Opened::Gestures(&[SingleTap, DoubleTap, TripleTap, LongPress], EVERY),
        at!(PAIRFREE, "6147-L6248"),
    ),
    // realme TechLife Buds
    realme_link(
        0x06_6012,
        Opened::Gestures(&[DoubleTap, TripleTap], EVERY),
        at!(REALME, "481-L606"),
    ),
    // OnePlus Buds 3V
    heymelody(
        0x06_6054,
        Opened::Gestures(&[SingleTap, DoubleTap, TripleTap], EVERY),
        at!(PAIRFREE, "6894-L7035"),
    ),
    // OnePlus Buds Ace 3
    heymelody(
        0x06_6414,
        Opened::Gestures(&[SingleTap, DoubleTap, TripleTap], EVERY),
        at!(PAIRFREE, "7137-L7279"),
    ),
    // OPPO Enco X3i
    heymelody(
        0x06_6810,
        Opened::Gestures(&[SingleTap, DoubleTap, TripleTap], EVERY),
        at!(PAIRFREE, "7379-L7513"),
    ),
    // OPPO Enco Air2（新声版）
    heymelody(
        0x06_6C10,
        Opened::Gestures(&[SingleTap, DoubleTap, TripleTap, LongPress], EVERY),
        at!(PAIRFREE, "7831-L7932"),
    ),
    // OPPO Enco X3
    heymelody(
        0x06_7410,
        Opened::Gestures(&[SingleTap, DoubleTap, TripleTap], EVERY),
        at!(PAIRFREE, "8430-L8595"),
    ),
    // OnePlus Flow Buds
    heymelody(
        0x06_7414,
        Opened::Gestures(&[SingleTap, DoubleTap, TripleTap], EVERY),
        at!(PAIRFREE, "8701-L8851"),
    ),
    // realme Buds T500 Pro Harry Potter Edition
    realme_link(
        0x06_7452,
        Opened::Gestures(&[DoubleTap, TripleTap, LongPress], EVERY),
        at!(REALME, "5630-L5837"),
    ),
    // OPPO Enco Air3s
    heymelody(
        0x06_7810,
        Opened::Gestures(&[SingleTap, DoubleTap, TripleTap, LongPress], EVERY),
        at!(PAIRFREE, "8906-L9007"),
    ),
    // realme TechLife Buds T500 Pro
    realme_link(
        0x06_7852,
        Opened::Gestures(&[DoubleTap, TripleTap, LongPress], EVERY),
        at!(REALME, "1269-L1476"),
    ),
    // OPPO Enco Air4 Pro
    heymelody(
        0x06_7C10,
        Opened::Gestures(&[SingleTap, DoubleTap, TripleTap], EVERY),
        at!(PAIRFREE, "9425-L9559"),
    ),
    // OPPO Enco R3
    heymelody(
        0x06_8410,
        Opened::Gestures(&[SingleTap, DoubleTap, TripleTap, LongPress], EVERY),
        at!(PAIRFREE, "9765-L9866"),
    ),
    // OPPO Enco Air 3i
    heymelody(
        0x06_8810,
        Opened::Gestures(&[SingleTap, DoubleTap, TripleTap, LongPress], EVERY),
        at!(PAIRFREE, "9940-L10041"),
    ),
    // OPPO Enco Air4
    heymelody(
        0x06_9010,
        Opened::Gestures(&[SingleTap, DoubleTap, TripleTap], EVERY),
        at!(PAIRFREE, "10404-L10538"),
    ),
    // OPPO Enco Air4i
    heymelody(
        0x06_9850,
        Opened::Gestures(&[SingleTap, DoubleTap, TripleTap], EVERY),
        at!(PAIRFREE, "10590-L10731"),
    ),
    // OPPO Enco R3 Pro
    heymelody(
        0x06_9C10,
        Opened::Gestures(&[SingleTap, DoubleTap, TripleTap], EVERY),
        at!(PAIRFREE, "10819-L10953"),
    ),
    // OPPO Enco Buds3 Pro+
    heymelody(
        0x06_A010,
        Opened::Gestures(&[SingleTap, DoubleTap, TripleTap], EVERY),
        at!(PAIRFREE, "11018-L11152"),
    ),
    // OPPO Enco Buds3
    heymelody(
        0x06_A450,
        Opened::Gestures(&[SingleTap, DoubleTap, TripleTap], EVERY),
        at!(PAIRFREE, "11195-L11336"),
    ),
    // OPPO Enco R4
    heymelody(
        0x06_AC50,
        Opened::Gestures(&[SingleTap, DoubleTap, TripleTap], EVERY),
        at!(PAIRFREE, "11583-L11724"),
    ),
    // OPPO Enco Air4（新声版）
    heymelody(
        0x06_B050,
        Opened::Gestures(&[SingleTap, DoubleTap, TripleTap], EVERY),
        at!(PAIRFREE, "11768-L11909"),
    ),
    // OPPO Enco R5
    heymelody(
        0x06_B450,
        Opened::Gestures(&[SingleTap, DoubleTap, TripleTap], EVERY),
        at!(PAIRFREE, "11954-L12095"),
    ),
    // OPPO Enco Clip
    heymelody(
        0x06_B810,
        Opened::Gestures(&[DoubleTap, TripleTap, LongPress], EVERY),
        at!(PAIRFREE, "12139-L12268"),
    ),
    // OPPO Enco X3s
    heymelody(
        0x06_BC10,
        Opened::Gestures(&[SingleTap, DoubleTap, TripleTap], EVERY),
        at!(PAIRFREE, "12379-L12544"),
    ),
    // OPPO Enco Free4 Dynaudio
    heymelody(
        0x06_C010,
        Opened::Gestures(&[SingleTap, DoubleTap, TripleTap], EVERY),
        at!(PAIRFREE, "12659-L12824"),
    ),
    // OPPO Enco Air5s
    heymelody(
        0x06_C810,
        Opened::Gestures(&[SingleTap, DoubleTap, TripleTap], EVERY),
        at!(PAIRFREE, "13197-L13347"),
    ),
    // OPPO Enco Clip2
    heymelody(
        0x06_E010,
        Opened::Gestures(&[DoubleTap, TripleTap], EVERY),
        at!(PAIRFREE, "13669-L13799"),
    ),
    // OPPO Enco Air5s（星光版）
    heymelody(
        0x06_E810,
        Opened::Gestures(&[SingleTap, DoubleTap, TripleTap], EVERY),
        at!(PAIRFREE, "14088-L14230"),
    ),
    // OPPO Enco Air4s
    heymelody(
        0x06_F010,
        Opened::Gestures(&[SingleTap, DoubleTap, TripleTap], EVERY),
        at!(PAIRFREE, "14636-L14770"),
    ),
    // OPPO Enco Buds3s
    heymelody(
        0x06_F450,
        Opened::Gestures(&[SingleTap, DoubleTap, TripleTap], EVERY),
        at!(PAIRFREE, "14822-L14963"),
    ),
];
