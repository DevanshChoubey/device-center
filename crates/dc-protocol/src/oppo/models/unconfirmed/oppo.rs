// Facts (product ids, noise bits, preset ids, switch ids) from a private source, cited by key as
// `derived-private: PN-OPPO-<n>`; no code copied.

//! The unconfirmed OPPO models (PN-OPPO-151): rows as data (rule A10), read only. The Enco Quiet,
//! M31, M32 and M33 (PN-OPPO-172 to PN-OPPO-175) are neckbands without `oneButton`: their battery
//! parts come from their battery reply (`OppoModel::parts_from_reply`).

use dc_core::Brand::Oppo;

use super::super::Feature::{
    DualConnection, DynamicBass, GameMode, HighRes, InEarDetection, SpatialAudio, VocalEnhancement,
};
use super::super::NOISE_NORD4;
use super::super::OppoEqPreset::{Dynaudio, HdClarity, ThunderingBass, UltimateSound, Vocal};
use super::super::added::NOISE_FLAT;
use super::super::named;
use super::{NOISE_NORD4_ADAPTIVE, NOISE_NORD4_NO_MID, NOISE_X3, OppoModel, row};

/// The models, in the order of the source's list (PN-OPPO-172 to PN-OPPO-216). The Enco Air Lite,
/// R and Air2 have no game mode here: their game-mode push has the state in byte 3 (PN-OPPO-102).
pub const OPPO_UNCONFIRMED: [OppoModel; 45] = [
    // PN-OPPO-172.
    row(0x05_0010, Oppo, "Enco Quiet", true, &[], &[], &[]),
    // PN-OPPO-173.
    row(0x05_0410, Oppo, "Enco M31", true, &[], &[], &[]),
    // PN-OPPO-174.
    row(0x05_0810, Oppo, "Enco M32", true, &[], &[], &[]),
    // PN-OPPO-175.
    row(
        0x05_0C10,
        Oppo,
        "Enco M33",
        true,
        &NOISE_FLAT,
        &named::NATURE_BASS_BOLD_VOCALS,
        &[DynamicBass],
    ),
    // PN-OPPO-176.
    row(0x06_0410, Oppo, "Enco Free", true, &[], &[], &[]),
    // PN-OPPO-177.
    row(0x06_0412, Oppo, "O-Free", true, &[], &[], &[]),
    // PN-OPPO-178.
    row(0x06_0810, Oppo, "Enco W31", true, &[], &[], &[]),
    // PN-OPPO-179.
    row(
        0x06_0C10,
        Oppo,
        "Enco W51",
        true,
        &[],
        &[],
        &[InEarDetection],
    ),
    // PN-OPPO-180.
    row(0x06_1010, Oppo, "Enco W11", true, &[], &[], &[]),
    // PN-OPPO-181.
    row(0x06_1810, Oppo, "Enco Air", true, &[], &[], &[]),
    // PN-OPPO-182.
    row(
        0x06_1C10,
        Oppo,
        "Enco Play",
        true,
        &[],
        &[],
        &[VocalEnhancement],
    ),
    // PN-OPPO-183.
    row(0x06_2810, Oppo, "Enco Air Lite", true, &[], &[], &[]),
    // PN-OPPO-184.
    row(0x06_2C10, Oppo, "Enco W31 Lite", true, &[], &[], &[]),
    // PN-OPPO-185.
    row(
        0x06_3010,
        Oppo,
        "Enco R",
        true,
        &[],
        &named::NATURE_BASS_VOCALS_GENTLE,
        &[],
    ),
    // PN-OPPO-186.
    row(
        0x06_3410,
        Oppo,
        "Enco Air2",
        true,
        &[],
        &named::NATURE_BASS_VOCALS,
        &[],
    ),
    // PN-OPPO-187. equalizer not ported.
    row(
        0x06_3C10,
        Oppo,
        "Enco X2",
        true,
        &NOISE_NORD4,
        &[],
        &[InEarDetection, DualConnection, GameMode],
    ),
    // PN-OPPO-188.
    row(
        0x06_4010,
        Oppo,
        "Enco Free2i",
        true,
        &NOISE_FLAT,
        &named::CLASSIC,
        &[InEarDetection, DualConnection, GameMode],
    ),
    // PN-OPPO-189.
    row(
        0x06_4410,
        Oppo,
        "Enco Air2i",
        true,
        &[],
        &named::NATURE_BASS_VOCALS,
        &[GameMode],
    ),
    // PN-OPPO-190.
    row(
        0x06_4C10,
        Oppo,
        "Enco Air3",
        true,
        &[],
        &named::NATURE_BASS_VOCALS,
        &[DualConnection, GameMode, SpatialAudio],
    ),
    // PN-OPPO-191.
    row(
        0x06_5010,
        Oppo,
        "Enco R Pro",
        true,
        &NOISE_FLAT,
        &named::RENO_DAWN,
        &[InEarDetection, GameMode],
    ),
    // PN-OPPO-192.
    row(
        0x06_5810,
        Oppo,
        "Enco R2",
        true,
        &[],
        &named::RENO_SUNRISE_GLOW,
        &[DualConnection, GameMode, SpatialAudio],
    ),
    // PN-OPPO-193.
    row(
        0x06_6810,
        Oppo,
        "Enco X3i",
        true,
        &NOISE_NORD4,
        &named::NATURE_BASS_VOCALS,
        &[
            InEarDetection,
            DualConnection,
            HighRes,
            GameMode,
            SpatialAudio,
            DynamicBass,
        ],
    ),
    // PN-OPPO-194.
    row(
        0x06_6C10,
        Oppo,
        "Enco Air2（新声版）",
        true,
        &[],
        &named::NATURE_BASS_VOCALS,
        &[GameMode, SpatialAudio],
    ),
    // PN-OPPO-195. The equalizer: `guard::PRESETS_READ_BACK`.
    row(
        0x06_7410,
        Oppo,
        "Enco X3",
        true,
        &NOISE_X3,
        &[
            (UltimateSound, 0x00),
            (HdClarity, 0x01),
            (Vocal, 0x02),
            (ThunderingBass, 0x03),
            (Dynaudio, 0x07),
        ],
        &[InEarDetection, DualConnection, HighRes, SpatialAudio],
    ),
    // PN-OPPO-196.
    row(
        0x06_7810,
        Oppo,
        "Enco Air3s",
        true,
        &[],
        &named::NATURE_BASS_VOCALS,
        &[DualConnection, GameMode, SpatialAudio],
    ),
    // PN-OPPO-197.
    row(
        0x06_7C10,
        Oppo,
        "Enco Air4 Pro",
        true,
        &NOISE_NORD4,
        &named::NATURE_BASS_VOCALS,
        &[
            InEarDetection,
            DualConnection,
            HighRes,
            GameMode,
            SpatialAudio,
        ],
    ),
    // PN-OPPO-198.
    row(
        0x06_8410,
        Oppo,
        "Enco R3",
        true,
        &[],
        &named::RENO_PURPLE_GALAXY,
        &[GameMode, SpatialAudio],
    ),
    // PN-OPPO-199.
    row(
        0x06_8810,
        Oppo,
        "Enco Air 3i",
        true,
        &[],
        &named::NATURE_BASS_VOCALS,
        &[GameMode],
    ),
    // PN-OPPO-200. The equalizer: `guard::TWO_SOURCES`.
    row(
        0x06_8C10,
        Oppo,
        "Enco Free4",
        true,
        &NOISE_NORD4_ADAPTIVE,
        &named::ULTIMATE_VOCALS_BASS,
        &[
            InEarDetection,
            DualConnection,
            HighRes,
            GameMode,
            SpatialAudio,
        ],
    ),
    // PN-OPPO-201.
    row(
        0x06_9010,
        Oppo,
        "Enco Air4",
        true,
        &NOISE_FLAT,
        &named::NATURE_BASS_VOCALS,
        &[DualConnection, GameMode, SpatialAudio],
    ),
    // PN-OPPO-202.
    row(
        0x06_9850,
        Oppo,
        "Enco Air4i",
        true,
        &[],
        &named::NATURE_VOCALS_BASS,
        &[DualConnection, SpatialAudio],
    ),
    // PN-OPPO-203.
    row(
        0x06_9C10,
        Oppo,
        "Enco R3 Pro",
        true,
        &NOISE_NORD4,
        &named::GALACTIC,
        &[
            InEarDetection,
            DualConnection,
            HighRes,
            GameMode,
            SpatialAudio,
        ],
    ),
    // PN-OPPO-204.
    row(
        0x06_A010,
        Oppo,
        "Enco Buds3 Pro+",
        true,
        &NOISE_FLAT,
        &named::NATURE_BASS_VOCALS,
        &[DualConnection, GameMode, SpatialAudio],
    ),
    // PN-OPPO-205.
    row(
        0x06_A450,
        Oppo,
        "Enco Buds3",
        true,
        &[],
        &named::NATURE_VOCALS_BASS,
        &[DualConnection, GameMode, SpatialAudio],
    ),
    // PN-OPPO-206.
    row(
        0x06_AC50,
        Oppo,
        "Enco R4",
        true,
        &[],
        &named::NATURE_VOCALS_BASS,
        &[DualConnection, SpatialAudio],
    ),
    // PN-OPPO-207.
    row(
        0x06_B050,
        Oppo,
        "Enco Air4（新声版）",
        true,
        &[],
        &named::NATURE_VOCALS_BASS,
        &[DualConnection, GameMode, SpatialAudio],
    ),
    // PN-OPPO-208.
    row(
        0x06_B450,
        Oppo,
        "Enco R5",
        true,
        &[],
        &named::NATURE_VOCALS_BASS,
        &[DualConnection, GameMode, SpatialAudio],
    ),
    // PN-OPPO-209.
    row(
        0x06_B810,
        Oppo,
        "Enco Clip",
        true,
        &[],
        &named::OPEN,
        &[InEarDetection, DualConnection, GameMode, SpatialAudio],
    ),
    // PN-OPPO-210.
    row(
        0x06_BC10,
        Oppo,
        "Enco X3s",
        true,
        &NOISE_NORD4_ADAPTIVE,
        &named::ULTIMATE_VOCALS_BASS_DYNAUDIO,
        &[
            InEarDetection,
            DualConnection,
            HighRes,
            GameMode,
            SpatialAudio,
        ],
    ),
    // PN-OPPO-211.
    row(
        0x06_C010,
        Oppo,
        "Enco Free4 Dynaudio",
        true,
        &NOISE_NORD4_ADAPTIVE,
        &named::ULTIMATE_VOCALS_BASS_DYNAUDIO,
        &[
            InEarDetection,
            DualConnection,
            HighRes,
            GameMode,
            SpatialAudio,
        ],
    ),
    // PN-OPPO-212. The equalizer: `guard::TWO_SOURCES`.
    row(
        0x06_C810,
        Oppo,
        "Enco Air5s",
        true,
        &NOISE_NORD4_NO_MID,
        &named::ULTIMATE_BASS_VOCALS,
        &[
            InEarDetection,
            DualConnection,
            HighRes,
            SpatialAudio,
            DynamicBass,
        ],
    ),
    // PN-OPPO-213. The equalizer: `guard::TWO_SOURCES`.
    row(
        0x06_E010,
        Oppo,
        "Enco Clip2",
        true,
        &[],
        &named::CLIP2,
        &[
            InEarDetection,
            DualConnection,
            HighRes,
            GameMode,
            SpatialAudio,
        ],
    ),
    // PN-OPPO-214.
    row(
        0x06_E810,
        Oppo,
        "Enco Air5s（星光版）",
        true,
        &NOISE_NORD4_NO_MID,
        &named::ULTIMATE_BASS_VOCALS,
        &[
            InEarDetection,
            DualConnection,
            HighRes,
            SpatialAudio,
            DynamicBass,
        ],
    ),
    // PN-OPPO-215.
    row(
        0x06_F010,
        Oppo,
        "Enco Air4s",
        true,
        &NOISE_FLAT,
        &named::NATURE_BASS_VOCALS,
        &[DualConnection, GameMode, SpatialAudio],
    ),
    // PN-OPPO-216.
    row(
        0x06_F450,
        Oppo,
        "Enco Buds3s",
        true,
        &[],
        &named::ULTIMATE_BASS_VOCALS,
        &[DualConnection, GameMode, SpatialAudio],
    ),
];
