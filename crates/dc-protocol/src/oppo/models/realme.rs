// Facts (product ids, noise bits, preset ids, switch ids) from a private source, cited by key as
// `derived-private: PN-OPPO-<n>`; no code copied.

//! The owner-confirmed realme models that were not in the table: rows as data (rule A10).
//!
//! The same mapping as the `OnePlus` and OPPO rows ([`super::ONEPLUS_MODELS`]), with two additions
//! for realme entries (PN-OPPO-143). A switch list is the entry's `statusQuery`, then the ids its
//! flags add (`1A` for `windMode`, `09` for `voiceBoost`, `1D` for `bassBands` 3), once each, only
//! the ids we handle, then auto answer `08` where realme Link's data lists it (`Omega-Destroyer/PairFree` 629c134,
//! `data/oneplus/realme.json`). The private notes say that the buds never report it (PN-OPPO-145); a real Buds Air 5
//! does, and takes the change (rorcoder999/budtune 3c1c12f, `docs/protocol.md` L78 and section 2.3). A pair that leaves
//! it out of its answer reads "not reported", and no change goes out. An entry with no `statusQuery` lists no switch: the source then asks a default
//! list and lets the reply decide, which a row cannot say. realme Link's four presets (modes 101 to
//! 104) are Balanced, Deep Bass, Vocal and Clear Bass at ids 0 to 3, as on BudsLink's realme rows
//! (PN-OPPO-142).
//!
//! Left out on every row: the hearing profile (`0B`), personalised noise control (`0C`), gestures,
//! custom EQ, the bass bands, virtual bass (`36`), codecs, the dual connection device list, find my
//! earbuds, and volume enhancer, which the buds do not report (PN-OPPO-145).
//! The rows with the hearing profile and custom EQ are listed apart (`super::sound`).

use dc_core::Brand;

use super::Feature::{
    AutoAnswer, DualConnection, DynamicBass, GameMode, HighRes, InEarDetection, SpatialAudio,
    VocalEnhancement, WindNoise,
};
use super::{
    AncLevel, NOISE_LEVELS, NOISE_NO_LEVELS, NoiseBytes, NoiseMode, NoiseReport, OppoEqPreset,
    OppoModel, PRESETS_REALME, SessionRules,
};

/// The realme levels without Smart: Off slot 0, Transparency slot 1, Light (our Low) slot 2, Deep
/// (our High) slot 3, Medium slot 4 (Buds T310; PN-OPPO-121, PN-OPPO-12, PN-OPPO-13).
pub(super) const NOISE_LEVELS_NO_AUTO: [NoiseBytes; 5] = [
    NoiseBytes {
        mode: NoiseMode::Off,
        set: &[0x01],
        event: &[0x01],
    },
    NoiseBytes {
        mode: NoiseMode::Transparency,
        set: &[0x02],
        event: &[0x02],
    },
    NoiseBytes {
        mode: NoiseMode::NoiseCancelling {
            level: Some(AncLevel::Low),
        },
        set: &[0x04],
        event: &[0x04],
    },
    NoiseBytes {
        mode: NoiseMode::NoiseCancelling {
            level: Some(AncLevel::Mid),
        },
        set: &[0x10],
        event: &[0x10],
    },
    NoiseBytes {
        mode: NoiseMode::NoiseCancelling {
            level: Some(AncLevel::High),
        },
        set: &[0x08],
        event: &[0x08],
    },
];

/// The Buds T01 has presets, but none is named here: the notes call id 1 Balanced (PN-OPPO-114) and
/// `PairFree` calls it Bass Boost+, with Balanced at 0 (`realme.json`, `0ebba78`), and no reading
/// settles it.
const PRESETS_T01: [(OppoEqPreset, u8); 3] = [
    (OppoEqPreset::Unknown(0x00), 0x00),
    (OppoEqPreset::Unknown(0x01), 0x01),
    (OppoEqPreset::Unknown(0x02), 0x02),
];

/// The rows whose earbuds answer with their own sequence number: Buds T100 (both ids map to
/// `060020`), T110 and T01 (PN-OPPO-144: `seqless`; PN-OPPO-150).
pub(super) const OWN_SEQ: [u32; 3] = [0x06_0020, 0x06_2812, 0x06_4412];

/// A row whose only difference from `row` is its product id would break the lookup by name, so a
/// second id of a model maps to its row (PN-OPPO-146): (second id, the row's id).
const SECOND_IDS: [(u32, u32); 1] = [(0x06_1412, 0x06_0020)];

/// The table id for a reported product id: the row's own id for a model's second id.
pub(super) fn row_id(id: u32) -> u32 {
    SECOND_IDS
        .iter()
        .find(|(second, _)| *second == id)
        .map_or(id, |(_, row)| *row)
}

const fn realme(
    product_id: u32,
    name: &'static str,
    noise: &'static [NoiseBytes],
    eq_presets: &'static [(OppoEqPreset, u8)],
    features: &'static [super::Feature],
) -> OppoModel {
    OppoModel {
        product_id,
        name,
        brand: Brand::Realme,
        left_right_case: true,
        noise,
        noise_report: NoiseReport::Value,
        eq_presets,
        features,
        session: SessionRules::Lockstep,
    }
}

/// The models, in the order of the source's confirmed list (owner lines PN-OPPO-124 to
/// PN-OPPO-141 and PN-OPPO-148). No entry has `oneButton`, so each has two buds and a case (PN-OPPO-100).
pub const REALME_MODELS: [OppoModel; 19] = [
    // PN-OPPO-106: no `statusQuery`, no noise or preset data. Game mode: `guard::TWO_SOURCES`.
    realme(0x06_1812, "Buds Air 3 Neo", &[], &[], &[GameMode]),
    // PN-OPPO-107.
    realme(0x06_1012, "Buds Air 3S", &[], &PRESETS_REALME, &[GameMode]),
    // PN-OPPO-108.
    realme(
        0x06_2012,
        "Buds Air 5",
        &NOISE_LEVELS,
        &PRESETS_REALME,
        &[
            InEarDetection,
            GameMode,
            VocalEnhancement,
            WindNoise,
            AutoAnswer,
            DynamicBass,
        ],
    ),
    // PN-OPPO-109.
    realme(
        0x06_1C12,
        "Buds Air 5 Pro",
        &NOISE_LEVELS,
        &PRESETS_REALME,
        &[
            GameMode,
            VocalEnhancement,
            DualConnection,
            HighRes,
            SpatialAudio,
            InEarDetection,
            WindNoise,
            AutoAnswer,
            DynamicBass,
        ],
    ),
    // PN-OPPO-110.
    realme(
        0x06_3412,
        "Buds Air6",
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
    // PN-OPPO-111.
    realme(
        0x06_3012,
        "Buds Air6 Pro",
        &NOISE_LEVELS,
        &PRESETS_REALME,
        &[
            GameMode,
            VocalEnhancement,
            DualConnection,
            HighRes,
            SpatialAudio,
            InEarDetection,
            WindNoise,
            AutoAnswer,
            DynamicBass,
        ],
    ),
    // PN-OPPO-112.
    realme(
        0x06_6C12,
        "Buds Air8 Pro",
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
    // PN-OPPO-113.
    realme(
        0x06_5C12,
        "Buds Clip",
        &[],
        &PRESETS_REALME,
        &[GameMode, DualConnection, SpatialAudio, DynamicBass],
    ),
    // PN-OPPO-114.
    realme(0x06_4412, "Buds T01", &[], &PRESETS_T01, &[GameMode]),
    // PN-OPPO-115; its second id `061412` maps here ([`row_id`]).
    realme(
        0x06_0020,
        "Buds T100",
        &[],
        &[],
        &[GameMode, VocalEnhancement],
    ),
    // PN-OPPO-116.
    realme(0x06_2812, "Buds T110", &[], &[], &[GameMode]),
    // PN-OPPO-117.
    realme(
        0x06_5452,
        "Buds T200",
        &NOISE_NO_LEVELS,
        &PRESETS_REALME,
        &[GameMode, DualConnection, HighRes, SpatialAudio, DynamicBass],
    ),
    // PN-OPPO-118.
    realme(
        0x06_5852,
        "Buds T200x",
        &NOISE_NO_LEVELS,
        &PRESETS_REALME,
        &[GameMode, DualConnection],
    ),
    // PN-OPPO-119.
    realme(
        0x06_5052,
        "Buds T200 Lite",
        &[],
        &PRESETS_REALME,
        &[GameMode, DualConnection],
    ),
    // PN-OPPO-120.
    realme(
        0x06_2412,
        "Buds T300",
        &NOISE_NO_LEVELS,
        &PRESETS_REALME,
        &[GameMode, SpatialAudio],
    ),
    // PN-OPPO-121.
    realme(
        0x06_3C12,
        "Buds T310",
        &NOISE_LEVELS_NO_AUTO,
        &PRESETS_REALME,
        &[
            GameMode,
            VocalEnhancement,
            DualConnection,
            SpatialAudio,
            DynamicBass,
            WindNoise,
        ],
    ),
    // PN-OPPO-122.
    realme(
        0x06_7052,
        "Buds T500",
        &NOISE_NO_LEVELS,
        &PRESETS_REALME,
        &[GameMode, DualConnection, SpatialAudio, DynamicBass],
    ),
    // PN-OPPO-123.
    realme(
        0x06_6452,
        "Buds T500 Pro",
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
    // PN-OPPO-147. BudsLink's Buds Wireless 3 (`200005`, in `OPPO_MODELS`) has the same name and other
    // data, so this row is found by its id only. `1A` is left out: below firmware `1.1.0.100` the
    // earbuds answer `1A=0` for any id (PN-OPPO-149), and this app does not gate a switch on the
    // firmware.
    realme(
        0x05_0812,
        "Buds Wireless 3",
        &NOISE_NO_LEVELS,
        &PRESETS_REALME,
        &[GameMode, DualConnection, SpatialAudio, DynamicBass],
    ),
];

#[cfg(test)]
mod tests;
