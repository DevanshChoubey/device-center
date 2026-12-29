// Facts (product ids, noise bits, preset ids, switch ids) from a private source, cited by key as
// `derived-private: PN-OPPO-<n>`; no code copied.

//! The unconfirmed realme models (PN-OPPO-151): rows as data (rule A10), read only. The three
//! realme speakers have no row: no source gives a speaker's battery shape (PN-OPPO-153), and every row
//! is read as earbuds; they are recognised by name only (`super::super::speakers`). The neckbands without `oneButton` (Buds Wireless 2S,
//! 2, 2 Neo, Pro; PN-OPPO-217, PN-OPPO-234 to PN-OPPO-236) take their battery parts from their
//! battery reply (`OppoModel::parts_from_reply`).

use dc_core::Brand::Realme;

use super::super::Feature::{
    AutoAnswer, DualConnection, DynamicBass, GameMode, HighRes, InEarDetection, SpatialAudio,
    VocalEnhancement, WindNoise,
};
use super::super::oneplus::NOISE_LIGHT_DEEP;
use super::super::realme::NOISE_LEVELS_NO_AUTO;
use super::super::{NOISE_LEVELS, NOISE_NO_LEVELS, PRESETS_REALME};
use super::{OppoModel, row};

/// The models, in the order of the source's list (PN-OPPO-217 to PN-OPPO-237). The Buds Wireless 3
/// Neo, Wireless 6 Neo, Wireless 6 and Wireless 6 ANC have `oneButton`: one battery
/// (PN-OPPO-100). The Buds Air Pro's game mode is `06` by its `gameId` (PN-OPPO-154).
pub const REALME_UNCONFIRMED: [OppoModel; 21] = [
    // PN-OPPO-217.
    row(0x05_0412, Realme, "Buds Wireless 2S", true, &[], &[], &[]),
    // PN-OPPO-218.
    row(
        0x05_0C12,
        Realme,
        "Buds Wireless 3 Neo",
        false,
        &[],
        &PRESETS_REALME,
        &[GameMode, DualConnection, AutoAnswer, DynamicBass],
    ),
    // PN-OPPO-219.
    row(
        0x05_1812,
        Realme,
        "Buds Wireless 6 Neo",
        false,
        &[],
        &PRESETS_REALME,
        &[
            GameMode,
            DualConnection,
            SpatialAudio,
            DynamicBass,
            AutoAnswer,
        ],
    ),
    // PN-OPPO-220.
    row(
        0x05_1C52,
        Realme,
        "Buds Wireless 6",
        false,
        &[],
        &PRESETS_REALME,
        &[
            GameMode,
            DualConnection,
            SpatialAudio,
            DynamicBass,
            AutoAnswer,
        ],
    ),
    // PN-OPPO-221.
    row(
        0x05_2052,
        Realme,
        "Buds Wireless 6 ANC",
        false,
        &NOISE_LEVELS,
        &PRESETS_REALME,
        &[
            GameMode,
            VocalEnhancement,
            DualConnection,
            SpatialAudio,
            WindNoise,
            DynamicBass,
            AutoAnswer,
        ],
    ),
    // PN-OPPO-222. Its settings, derived-upstream: `Omega-Destroyer/PairFree` 629c134
    // `data/oneplus/realme.json` L10825-L10889, the maker's data (strong 3, light 2, off 0, transparency
    // 1; switches 4, 8, 11, 17, 26 and game mode); `guard::TWO_SOURCES` for what is changed.
    row(
        0x06_0812,
        Realme,
        "Buds Air 3",
        true,
        &NOISE_LIGHT_DEEP,
        &[],
        &[
            InEarDetection,
            DualConnection,
            GameMode,
            WindNoise,
            AutoAnswer,
        ],
    ),
    // PN-OPPO-223.
    row(0x06_0C12, Realme, "Buds Q2s", true, &[], &[], &[]),
    // PN-OPPO-224.
    row(
        0x06_3812,
        Realme,
        "Buds N1 Pro",
        true,
        &NOISE_LEVELS,
        &PRESETS_REALME,
        &[
            InEarDetection,
            GameMode,
            VocalEnhancement,
            HighRes,
            WindNoise,
            AutoAnswer,
            DynamicBass,
        ],
    ),
    // PN-OPPO-225.
    row(
        0x06_4012,
        Realme,
        "Buds N1",
        true,
        &NOISE_LEVELS_NO_AUTO,
        &PRESETS_REALME,
        &[
            GameMode,
            VocalEnhancement,
            DualConnection,
            SpatialAudio,
            WindNoise,
            DynamicBass,
        ],
    ),
    // PN-OPPO-226.
    row(
        0x06_6012,
        Realme,
        "TechLife Buds",
        true,
        &[],
        &PRESETS_REALME,
        &[GameMode, DualConnection, SpatialAudio],
    ),
    // PN-OPPO-227.
    row(
        0x06_7452,
        Realme,
        "Buds T500 Pro Harry Potter Edition",
        true,
        &NOISE_LEVELS,
        &PRESETS_REALME,
        &[
            InEarDetection,
            GameMode,
            VocalEnhancement,
            DualConnection,
            HighRes,
            SpatialAudio,
            WindNoise,
            DynamicBass,
            AutoAnswer,
        ],
    ),
    // PN-OPPO-228.
    row(
        0x06_7852,
        Realme,
        "TechLife Buds T500 Pro",
        true,
        &NOISE_LEVELS,
        &PRESETS_REALME,
        &[
            InEarDetection,
            GameMode,
            VocalEnhancement,
            DualConnection,
            HighRes,
            SpatialAudio,
            WindNoise,
            DynamicBass,
            AutoAnswer,
        ],
    ),
    // PN-OPPO-229.
    row(0x1B_5374, Realme, "Buds Air 2 Neo", true, &[], &[], &[]),
    // PN-OPPO-230.
    row(0x3D_59CF, Realme, "Buds Air", true, &[], &[], &[]),
    // PN-OPPO-231.
    row(0x69_3878, Realme, "Buds Q2", true, &[], &[], &[]),
    // PN-OPPO-232.
    row(
        0x20_0006,
        Realme,
        "Buds Air Pro",
        true,
        &NOISE_NO_LEVELS,
        &[],
        &[InEarDetection, GameMode],
    ),
    // PN-OPPO-233.
    row(0xBA_5D56, Realme, "Buds Air 2", true, &[], &[], &[]),
    // PN-OPPO-234.
    row(0xC1_E2B1, Realme, "Buds Wireless 2", true, &[], &[], &[]),
    // PN-OPPO-235.
    row(
        0xC7_0A6D,
        Realme,
        "Buds Wireless 2 Neo",
        true,
        &[],
        &[],
        &[],
    ),
    // PN-OPPO-236.
    row(0xE3_009F, Realme, "Buds Wireless Pro", true, &[], &[], &[]),
    // PN-OPPO-237.
    row(0xF8_5450, Realme, "Buds Air Neo", true, &[], &[], &[]),
];
