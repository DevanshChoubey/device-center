//! The feature switches that only the maker's own list opens, a row per model ([`super`]).
//!
//! `0403 <id> <0|1>`. `HeyMelody`'s flags and their ids: `PairFree` 629c134
//! `docs/oneplus/CATALOG_MAPPING.md` L15 and L36 to L43 (`PollCommandManager`, `setSwitchFeature`); realme Link's ids:
//! `docs/oneplus/PROTOCOL.md` L253; dynamic bass of realme is the switch of its screen with one level (`"bass": "single"`,
//! `ITEM_DYNAMIC_LOW_SOUND`; `OneplusModels.kt` L64). Game mode and dual connection also wait for the link
//! ([`super::super::BY_LINK`]). Not here: high-res audio, 3D audio of `OnePlus` and OPPO (`HeyMelody` writes `0422`),
//! and what a real pair contradicts (`docs/oppo-id-audit.md`).

use super::super::super::models::Feature::{
    AutoAnswer, DualConnection, DynamicBass, GameMode, HearingProfile, InEarDetection,
    SpatialAudio, VocalEnhancement, WindNoise,
};
use super::{Official, Opened, heymelody, realme_link};

/// The rows.
pub(super) static SWITCHES: &[Official] = &[
    // OnePlus Nord Buds 4
    heymelody(
        0x06_7014,
        Opened::Switches(&[DynamicBass]),
        at!(PAIRFREE, "8312-L8331"),
    ),
    // OnePlus Buds Pro 2
    heymelody(
        0x06_2014,
        Opened::Switches(&[InEarDetection, DualConnection, DynamicBass, HearingProfile]),
        at!(PAIRFREE, "1948-L1966"),
    ),
    // OnePlus Buds 3
    heymelody(
        0x06_3C14,
        Opened::Switches(&[DynamicBass]),
        at!(PAIRFREE, "4006-L4026"),
    ),
    // OnePlus Buds Ace
    heymelody(
        0x06_2814,
        Opened::Switches(&[DynamicBass]),
        at!(PAIRFREE, "2559-L2566"),
    ),
    // OnePlus Buds Pro 4
    heymelody(
        0x06_7814,
        Opened::Switches(&[DynamicBass]),
        at!(PAIRFREE, "9317-L9347"),
    ),
    // OnePlus Buds Pro 2R
    heymelody(
        0x06_3414,
        Opened::Switches(&[InEarDetection, DualConnection, DynamicBass, HearingProfile]),
        at!(PAIRFREE, "3383-L3401"),
    ),
    // OnePlus BulletsWireless Z2 ANC
    heymelody(
        0x05_0C14,
        Opened::Switches(&[DynamicBass]),
        at!(PAIRFREE, "229-L235"),
    ),
    // OnePlus Bullets Wireless Z3
    heymelody(
        0x05_1014,
        Opened::Switches(&[DynamicBass]),
        at!(PAIRFREE, "348-L357"),
    ),
    // OnePlus Nord Buds 2
    heymelody(
        0x06_2414,
        Opened::Switches(&[DynamicBass]),
        at!(PAIRFREE, "2262-L2269"),
    ),
    // OPPO Enco Air2 Pro
    heymelody(
        0x06_3810,
        Opened::Switches(&[GameMode]),
        at!(PAIRFREE, "3550-L3557"),
    ),
    // OPPO Enco Air5 Pro
    heymelody(
        0x06_C410,
        Opened::Switches(&[InEarDetection, DynamicBass, HearingProfile]),
        at!(PAIRFREE, "13087-L13108"),
    ),
    // OPPO Enco Buds2 Pro
    heymelody(
        0x06_8010,
        Opened::Switches(&[GameMode]),
        at!(PAIRFREE, "9734-L9737"),
    ),
    // OPPO Enco Free3
    heymelody(
        0x06_6010,
        Opened::Switches(&[DualConnection]),
        at!(PAIRFREE, "6836-L6854"),
    ),
    // OPPO Enco X4
    heymelody(
        0x06_EC10,
        Opened::Switches(&[DynamicBass]),
        at!(PAIRFREE, "14555-L14585"),
    ),
    // realme Buds Air 3S
    realme_link(
        0x06_1012,
        Opened::Switches(&[GameMode]),
        at!(REALME, "2089-L2095"),
    ),
    // realme Buds Air 5 Pro
    realme_link(
        0x06_1C12,
        Opened::Switches(&[DualConnection, AutoAnswer, DynamicBass]),
        at!(REALME, "1843-L1861"),
    ),
    // realme Buds Air6
    realme_link(
        0x06_3412,
        Opened::Switches(&[VocalEnhancement, AutoAnswer, DynamicBass]),
        at!(REALME, "2421-L2434"),
    ),
    // realme Buds Air6 Pro
    realme_link(
        0x06_3012,
        Opened::Switches(&[VocalEnhancement, AutoAnswer, DynamicBass]),
        at!(REALME, "2706-L2724"),
    ),
    // realme Buds Air8 Pro
    realme_link(
        0x06_6C12,
        Opened::Switches(&[WindNoise, VocalEnhancement, AutoAnswer]),
        at!(REALME, "3926-L3942"),
    ),
    // realme Buds Clip
    realme_link(
        0x06_5C12,
        Opened::Switches(&[GameMode, DualConnection]),
        at!(REALME, "4205-L4213"),
    ),
    // realme Buds T500
    realme_link(
        0x06_7052,
        Opened::Switches(&[DualConnection, SpatialAudio]),
        at!(REALME, "966-L974"),
    ),
    // realme Buds T500 Pro
    realme_link(
        0x06_6452,
        Opened::Switches(&[VocalEnhancement, AutoAnswer]),
        at!(REALME, "5304-L5317"),
    ),
    // realme Buds Wireless 3
    realme_link(
        0x05_0812,
        Opened::Switches(&[DynamicBass]),
        at!(REALME, "7804"),
    ),
    // OnePlus Buds Pro
    heymelody(
        0x06_0C14,
        Opened::Switches(&[InEarDetection, DualConnection, HearingProfile]),
        at!(PAIRFREE, "671-L682"),
    ),
    // OnePlus Nord Buds CE
    heymelody(
        0x06_1C14,
        Opened::Switches(&[GameMode]),
        at!(PAIRFREE, "1588-L1590"),
    ),
    // OnePlus Buds Pro 2（轻享版）
    heymelody(
        0x06_3014,
        Opened::Switches(&[
            InEarDetection,
            GameMode,
            DualConnection,
            DynamicBass,
            HearingProfile,
        ]),
        at!(PAIRFREE, "3065-L3083"),
    ),
    // OnePlus Buds V
    heymelody(
        0x06_4814,
        Opened::Switches(&[GameMode]),
        at!(PAIRFREE, "5130-L5133"),
    ),
    // OnePlus Buds Ace 2
    heymelody(
        0x06_4C14,
        Opened::Switches(&[GameMode, DualConnection, DynamicBass, HearingProfile]),
        at!(PAIRFREE, "5463-L5478"),
    ),
    // OnePlus Buds 3V
    heymelody(
        0x06_6054,
        Opened::Switches(&[DualConnection]),
        at!(PAIRFREE, "7036-L7047"),
    ),
    // OnePlus Buds Ace 3
    heymelody(
        0x06_6414,
        Opened::Switches(&[InEarDetection, DualConnection, DynamicBass, HearingProfile]),
        at!(PAIRFREE, "7280-L7301"),
    ),
    // OnePlus Flow Buds
    heymelody(
        0x06_7414,
        Opened::Switches(&[InEarDetection, DualConnection, DynamicBass, HearingProfile]),
        at!(PAIRFREE, "8852-L8873"),
    ),
    // OPPO Enco M33
    heymelody(
        0x05_0C10,
        Opened::Switches(&[DynamicBass]),
        at!(PAIRFREE, "112-L118"),
    ),
    // OPPO Enco W51
    heymelody(
        0x06_0C10,
        Opened::Switches(&[InEarDetection]),
        at!(PAIRFREE, "551-L557"),
    ),
    // OPPO Enco Play
    heymelody(
        0x06_1C10,
        Opened::Switches(&[VocalEnhancement]),
        at!(PAIRFREE, "1470-L1475"),
    ),
    // OPPO Enco X2
    heymelody(
        0x06_3C10,
        Opened::Switches(&[InEarDetection, HearingProfile]),
        at!(PAIRFREE, "3772-L3788"),
    ),
    // OPPO Enco Free2i
    heymelody(
        0x06_4010,
        Opened::Switches(&[InEarDetection, GameMode, DualConnection]),
        at!(PAIRFREE, "4175-L4184"),
    ),
    // OPPO Enco Air2i
    heymelody(
        0x06_4410,
        Opened::Switches(&[GameMode]),
        at!(PAIRFREE, "4595-L4597"),
    ),
    // OPPO Enco Air3
    heymelody(
        0x06_4C10,
        Opened::Switches(&[GameMode, DualConnection]),
        at!(PAIRFREE, "5263-L5274"),
    ),
    // OPPO Enco R Pro
    heymelody(
        0x06_5010,
        Opened::Switches(&[InEarDetection, GameMode]),
        at!(PAIRFREE, "5626-L5633"),
    ),
    // OPPO Enco R2
    heymelody(
        0x06_5810,
        Opened::Switches(&[GameMode, DualConnection]),
        at!(PAIRFREE, "6249-L6260"),
    ),
    // OPPO Enco X3i
    heymelody(
        0x06_6810,
        Opened::Switches(&[
            InEarDetection,
            GameMode,
            DualConnection,
            DynamicBass,
            HearingProfile,
        ]),
        at!(PAIRFREE, "7514-L7534"),
    ),
    // OPPO Enco Air2（新声版）
    heymelody(
        0x06_6C10,
        Opened::Switches(&[GameMode]),
        at!(PAIRFREE, "7933-L7939"),
    ),
    // OPPO Enco X3
    heymelody(
        0x06_7410,
        Opened::Switches(&[InEarDetection, HearingProfile]),
        at!(PAIRFREE, "8596-L8617"),
    ),
    // OPPO Enco Air3s
    heymelody(
        0x06_7810,
        Opened::Switches(&[GameMode, DualConnection]),
        at!(PAIRFREE, "9008-L9019"),
    ),
    // OPPO Enco Air4 Pro
    heymelody(
        0x06_7C10,
        Opened::Switches(&[InEarDetection, GameMode, DualConnection, HearingProfile]),
        at!(PAIRFREE, "9560-L9577"),
    ),
    // OPPO Enco R3
    heymelody(
        0x06_8410,
        Opened::Switches(&[GameMode]),
        at!(PAIRFREE, "9867-L9873"),
    ),
    // OPPO Enco Air 3i
    heymelody(
        0x06_8810,
        Opened::Switches(&[GameMode]),
        at!(PAIRFREE, "10042-L10044"),
    ),
    // OPPO Enco Free4
    heymelody(
        0x06_8C10,
        Opened::Switches(&[HearingProfile]),
        at!(PAIRFREE, "10335-L10353"),
    ),
    // OPPO Enco Air4
    heymelody(
        0x06_9010,
        Opened::Switches(&[GameMode, DualConnection, HearingProfile]),
        at!(PAIRFREE, "10539-L10552"),
    ),
    // OPPO Enco Air4i
    heymelody(
        0x06_9850,
        Opened::Switches(&[DualConnection]),
        at!(PAIRFREE, "10732-L10743"),
    ),
    // OPPO Enco R3 Pro
    heymelody(
        0x06_9C10,
        Opened::Switches(&[InEarDetection, GameMode, DualConnection, HearingProfile]),
        at!(PAIRFREE, "10954-L10971"),
    ),
    // OPPO Enco Buds3 Pro+
    heymelody(
        0x06_A010,
        Opened::Switches(&[GameMode, DualConnection, HearingProfile]),
        at!(PAIRFREE, "11153-L11166"),
    ),
    // OPPO Enco Buds3
    heymelody(
        0x06_A450,
        Opened::Switches(&[GameMode, DualConnection]),
        at!(PAIRFREE, "11337-L11348"),
    ),
    // OPPO Enco R4
    heymelody(
        0x06_AC50,
        Opened::Switches(&[DualConnection]),
        at!(PAIRFREE, "11725-L11736"),
    ),
    // OPPO Enco Air4（新声版）
    heymelody(
        0x06_B050,
        Opened::Switches(&[GameMode, DualConnection]),
        at!(PAIRFREE, "11910-L11921"),
    ),
    // OPPO Enco R5
    heymelody(
        0x06_B450,
        Opened::Switches(&[GameMode, DualConnection]),
        at!(PAIRFREE, "12096-L12107"),
    ),
    // OPPO Enco Clip
    heymelody(
        0x06_B810,
        Opened::Switches(&[InEarDetection, GameMode, DualConnection]),
        at!(PAIRFREE, "12269-L12284"),
    ),
    // OPPO Enco X3s
    heymelody(
        0x06_BC10,
        Opened::Switches(&[InEarDetection, GameMode, DualConnection, HearingProfile]),
        at!(PAIRFREE, "12545-L12563"),
    ),
    // OPPO Enco Air5s
    heymelody(
        0x06_C810,
        Opened::Switches(&[DynamicBass]),
        at!(PAIRFREE, "13348-L13369"),
    ),
    // OPPO Enco Clip2
    heymelody(
        0x06_E010,
        Opened::Switches(&[InEarDetection, GameMode]),
        at!(PAIRFREE, "13800-L13817"),
    ),
    // OPPO Enco Air5s（星光版）
    heymelody(
        0x06_E810,
        Opened::Switches(&[InEarDetection, DualConnection, DynamicBass, HearingProfile]),
        at!(PAIRFREE, "14231-L14252"),
    ),
    // OPPO Enco Air4s
    heymelody(
        0x06_F010,
        Opened::Switches(&[GameMode, DualConnection, HearingProfile]),
        at!(PAIRFREE, "14771-L14784"),
    ),
    // OPPO Enco Buds3s
    heymelody(
        0x06_F450,
        Opened::Switches(&[GameMode, DualConnection]),
        at!(PAIRFREE, "14964-L14975"),
    ),
    // realme Buds Wireless 3 Neo
    realme_link(
        0x05_0C12,
        Opened::Switches(&[GameMode, DualConnection, AutoAnswer, DynamicBass]),
        at!(REALME, "7586-L7594"),
    ),
    // realme Buds Wireless 6 Neo
    realme_link(
        0x05_1812,
        Opened::Switches(&[GameMode, DualConnection, SpatialAudio, AutoAnswer]),
        at!(REALME, "8085-L8094"),
    ),
    // realme Buds Wireless 6
    realme_link(
        0x05_1C52,
        Opened::Switches(&[GameMode, DualConnection, SpatialAudio, AutoAnswer]),
        at!(REALME, "46-L55"),
    ),
    // realme Buds Wireless 6 ANC
    realme_link(
        0x05_2052,
        Opened::Switches(&[
            GameMode,
            DualConnection,
            WindNoise,
            VocalEnhancement,
            SpatialAudio,
            AutoAnswer,
        ]),
        at!(REALME, "275-L285"),
    ),
    // realme Buds Air 3
    realme_link(
        0x06_0812,
        Opened::Switches(&[WindNoise, AutoAnswer]),
        at!(REALME, "10879-L10889"),
    ),
    // realme Buds N1 Pro
    realme_link(
        0x06_3812,
        Opened::Switches(&[
            InEarDetection,
            GameMode,
            WindNoise,
            VocalEnhancement,
            AutoAnswer,
            DynamicBass,
        ]),
        at!(REALME, "8586-L8599"),
    ),
    // realme Buds N1
    realme_link(
        0x06_4012,
        Opened::Switches(&[
            GameMode,
            DualConnection,
            WindNoise,
            VocalEnhancement,
            SpatialAudio,
        ]),
        at!(REALME, "8310-L8320"),
    ),
    // realme TechLife Buds
    realme_link(
        0x06_6012,
        Opened::Switches(&[GameMode, DualConnection, SpatialAudio]),
        at!(REALME, "471-L479"),
    ),
    // realme Buds T500 Pro Harry Potter Edition
    realme_link(
        0x06_7452,
        Opened::Switches(&[
            InEarDetection,
            GameMode,
            DualConnection,
            WindNoise,
            VocalEnhancement,
            SpatialAudio,
            AutoAnswer,
        ]),
        at!(REALME, "5613-L5626"),
    ),
    // realme TechLife Buds T500 Pro
    realme_link(
        0x06_7852,
        Opened::Switches(&[
            InEarDetection,
            GameMode,
            DualConnection,
            WindNoise,
            VocalEnhancement,
            SpatialAudio,
            AutoAnswer,
        ]),
        at!(REALME, "1252-L1265"),
    ),
];
