// derived-upstream (the BudsLink names): opoBudsConfig.js `Cmd` :19-101 and `FeatureId` :118-129, commit
// c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5. The second sources are derived-doc: utkarshhxd/realme-buds-control
// buds/protocol.py at e095201 and Omega-Destroyer/PairFree docs/oneplus/PROTOCOL.md and
// data/oneplus/commands.json at 46e760b, Omega-Destroyer/PairFree
// docs/oneplus/CATALOG_MAPPING.md at 46e760b (the gesture function bytes; requests 0200 and 0201), and OP22007/Sony-Sound-Studio
// src-tauri/src/oneplus_models.json at c089ec8 (`BY_LINK` game mode ids), read 2026-12-17 (facts
// only). The denylist is
// derived-private: PN-OPPO-43. See docs/oppo-id-audit.md. The extra sources (`MORE_COMMANDS`,
// `MORE_SWITCHES`) are derived-doc: PairFree at 0ebba78, Sony-Sound-Studio at c089ec8,
// realme-buds-control at e095201 and hakimifr/realme-buds at b8122f9, read 2026-12-21 (facts only).
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The OPPO guard's lists. They are data; [`super`] checks them.

use super::{
    Answered, ByLink, Feature, Function, Gives, InitSent, MoreSource, NeverSent, Off, Origin,
    PresetsReadBack, ReadBack, Sent, Switch, Target,
};
use crate::oppo::models::{AncLevel, NoiseMode};
use crate::wire::Source;

use Gives::{IdOnly, Payload};
use Origin::{Air7Pro, HeyMelody, RealmeControl, RealmeLink};

/// A row of the command or switch tables in realme-buds-control's `buds/protocol.py`.
macro_rules! rbc {
    ($name:literal, $id:literal, $line:literal) => {
        Source::Command {
            name: $name,
            id: $id,
            url: concat!(
                "https://github.com/utkarshhxd/realme-buds-control/blob/e0952011a13ed0f7addd9901a18218283038bdbd/",
                "buds/protocol.py#L",
                $line
            ),
            date: "2026-12-17",
        }
    };
}

/// A row of `PairFree`'s `OnePlus` protocol notes (`docs/oneplus/`, `data/oneplus/`).
macro_rules! pairfree {
    ($name:literal, $id:literal, $file:literal, $line:literal) => {
        Source::Command {
            name: $name,
            id: $id,
            url: concat!(
                "https://github.com/Omega-Destroyer/PairFree/blob/46e760b52cf5f172083491f3366afd7da3ee820b/",
                $file,
                "#L",
                $line
            ),
            date: "2026-12-17",
        }
    };
}

const fn sent(command: u16, budslink: &'static str, second: Source) -> Sent {
    Sent {
        command,
        budslink,
        second,
    }
}

const fn switch(feature: Feature, budslink: &'static str, second: Source) -> Switch {
    Switch {
        feature,
        budslink,
        second,
    }
}

const fn never(first: u16, last: u16, name: &'static str, what: &'static str) -> NeverSent {
    NeverSent {
        first,
        last,
        name,
        what,
    }
}

/// Every command we send.
pub static SENT: &[Sent] = &[
    sent(0x0100, "HANDSHAKE", rbc!("CMD_CAPABILITY", 0x0100, "33")),
    sent(
        0x0103,
        "PRODUCT_ID",
        pairfree!("Product id", 0x0103, "docs/oneplus/PROTOCOL.md", "58"),
    ),
    sent(0x0105, "VERSION", rbc!("CMD_FIRMWARE", 0x0105, "34")),
    sent(0x0106, "BATTERY", rbc!("CMD_BATTERY", 0x0106, "35")),
    // The gesture table (BudsLink `KEY_FUNCTION`, opoBudsConfig.js:32), read with no payload
    // (derived-private: PN-OPPO-248).
    sent(
        0x0108,
        "KEY_FUNCTION",
        rbc!("CMD_KEY_FUNCTIONS", 0x0108, "36"),
    ),
    sent(0x010C, "ANC", rbc!("CMD_ANC_STATE", 0x010C, "37")),
    sent(
        0x010D,
        "FEATURE_SWITCH",
        rbc!("CMD_GET_FEATURE", 0x010D, "38"),
    ),
    sent(0x010F, "EQ", rbc!("CMD_GET_EQ_PRESET", 0x010F, "39")),
    // The dual connection device list, read with no payload (BudsLink `GET_MULTI_CONNECT_INFO`,
    // opoBudsConfig.js:81, `_getMultiConnectInfo` opoBudsSocket.js:996-998; derived-private:
    // PN-OPPO-415). Its names and addresses are masked by the scrubber (`oppo/scrub.rs`) and no
    // address is kept (`oppo/hosts.rs`). Also realme-buds-control `buds/protocol.py:113` (bit 29).
    sent(
        0x0112,
        "GET_MULTI_CONNECT_INFO",
        pairfree!("MULTI_CONNECT", 0x0112, "data/oneplus/commands.json", "36"),
    ),
    // The custom equalizer list, read with no payload (BudsLink `getCustomEqInfo`,
    // opoBudsSocket.js:706-708; derived-private: PN-OPPO-368). Also PairFree
    // `data/oneplus/commands.json:30` (`CUSTOM_EQ`, 290).
    sent(
        0x0122,
        "GET_ALL_EQ_INFO",
        rbc!("CMD_GET_EQ_LIST", 0x0122, "41"),
    ),
    sent(
        0x0124,
        "GET_BASS_ENGINE",
        rbc!("CMD_BASS_ENGINE", 0x0124, "42"),
    ),
    sent(
        0x0205,
        "REGISTER_NOTIFICATION",
        pairfree!("SET_EVENTS", 0x0205, "data/oneplus/commands.json", "46"),
    ),
    // Find my earbuds: `01` start, `00` stop, both buds, no side byte (BudsLink `FIND_BUDS`,
    // opoBudsConfig.js:55, `setFindBuds` opoBudsSocket.js:987-994; derived-private: PN-OPPO-420).
    // Sent only after a confirmation (rule A4). Also PairFree `docs/oneplus/PROTOCOL.md:122` ("one
    // boolean byte") and realme-buds-control `buds/protocol.py:108` (bit 5).
    sent(
        0x0400,
        "FIND_BUDS",
        pairfree!("FIND", 0x0400, "data/oneplus/commands.json", "35"),
    ),
    // The gesture write (BudsLink `SET_KEY_FUNCTION`, opoBudsConfig.js:58): one gesture of one
    // bud (derived-private: PN-OPPO-248).
    sent(
        0x0401,
        "SET_KEY_FUNCTION",
        pairfree!("SET_KEYS", 0x0401, "data/oneplus/commands.json", "29"),
    ),
    sent(
        0x0403,
        "SET_FEATURE_SWITCH",
        rbc!("CMD_SET_FEATURE", 0x0403, "45"),
    ),
    sent(0x0404, "SET_ANC", rbc!("CMD_SET_ANC", 0x0404, "46")),
    sent(0x0406, "SET_EQ", rbc!("CMD_SET_EQ_PRESET", 0x0406, "47")),
    sent(
        0x041B,
        "SET_BASS_ENGINE",
        rbc!("CMD_SET_BASS_ENGINE", 0x041B, "49"),
    ),
];

/// Every switch we change.
pub static SWITCHES: &[Switch] = &[
    switch(
        Feature::InEarDetection,
        "IN_EAR",
        rbc!("FEATURES 4: Wear detection", 0x04, "74"),
    ),
    switch(
        Feature::GameMode,
        "GAME_MODE",
        rbc!("FEATURES 6: Game mode", 0x06, "76"),
    ),
    switch(
        Feature::AutoAnswer,
        "AUTO_ANSWER",
        rbc!("FEATURES 8: Auto answer", 0x08, "77"),
    ),
    switch(
        Feature::VocalEnhancement,
        "VOLUME_ENHANCER",
        rbc!("FEATURES 9: Vocal enhance", 0x09, "78"),
    ),
    // Dual connection (BudsLink `DUAL_DEVICE`, opoBudsConfig.js:123). Also PairFree
    // `docs/oneplus/CATALOG_MAPPING.md:43` ("17 dual connection") and :49.
    switch(
        Feature::DualConnection,
        "DUAL_DEVICE",
        rbc!("FEATURES 17: Dual device connect", 0x11, "80"),
    ),
    switch(
        Feature::WindNoise,
        "WIND_NOISE",
        rbc!("FEATURES 26: Wind noise reduction", 0x1A, "83"),
    ),
    switch(
        Feature::SpatialAudio,
        "SPATIAL",
        rbc!("FEATURES 27: Spatial audio", 0x1B, "84"),
    ),
    switch(
        Feature::DynamicBass,
        "DYNAMIC_BASS",
        rbc!("FEATURES 29: Dynamic bass engine", 0x1D, "85"),
    ),
    // The hearing profile. BudsLink does not change it; first source derived-private: PN-OPPO-372.
    // Also PairFree `docs/oneplus/PROTOCOL.md:201` (`0403` `11, 1`, the enhancement switch).
    switch(
        Feature::HearingProfile,
        "PN-OPPO-372",
        rbc!("FEATURES 11: Hearing enhancement", 0x0B, "79"),
    ),
];

const fn function(function: u8, second: Source) -> Function {
    Function {
        function,
        // The function table of the private notes; the bytes it marks as measured on Buds 4.
        first: "PN-OPPO-249",
        second,
    }
}

/// A function of the maker's own table, as `PairFree`'s notes give it (`docs/oneplus/CATALOG_MAPPING.md`).
macro_rules! maker_fn {
    ($name:literal, $id:literal, $line:literal) => {
        pairfree!($name, $id, "docs/oneplus/CATALOG_MAPPING.md", $line)
    };
}

/// Every gesture function we write. Switch device (`0D`) is not here: BudsLink writes `0A` for it
/// (`docs/oppo-id-audit.md`).
pub static FUNCTIONS: &[Function] = &[
    function(0x00, maker_fn!("none 0", 0x00, "27")),
    function(0x01, maker_fn!("play/pause 1", 0x01, "27")),
    // Not voice assistant `03`: BudsLink writes `04` for it, and a disputed byte is never written
    // (docs/oppo-id-audit.md "Disputed bytes").
    function(0x05, maker_fn!("previous 5", 0x05, "27")),
    function(0x06, maker_fn!("next 6", 0x06, "28")),
    function(0x08, maker_fn!("noise control switch 8", 0x08, "28")),
    function(0x0B, maker_fn!("volume up 11", 0x0B, "28")),
    function(0x0C, maker_fn!("volume down 12", 0x0C, "28")),
    function(0x11, maker_fn!("game mode 17", 0x11, "29")),
];

/// The confirmed models whose gestures are changed: those whose owner line names gestures, and the Buds 4, whose line names no
/// feature (PN-OPPO-257): an owner changed the double tap and used it (pacceka-buddha/BudsControl 7a93986, `docs/TESTING.md` L39, 3.11).
/// Not the Enco X4 (its owner
/// says gestures do not work yet, PN-OPPO-93), the Buds T200 Lite (its line names no feature,
/// PN-OPPO-137) or the Buds Wireless 5 ANC (one button: not ported, PN-OPPO-251).
pub static GESTURE_WRITES: &[u32] = &[
    // OnePlus: Buds Z2, Buds Clip, Buds Pro 4, Buds Pro 2R, Buds 3, Buds Pro 3, Nord Buds 2, 2r, 3, 3
    // Pro, 3r, 4, 4 Pro (derived-private: PN-OPPO-76, PN-OPPO-73, PN-OPPO-74, PN-OPPO-75,
    // PN-OPPO-6, PN-OPPO-7, PN-OPPO-79, PN-OPPO-80, PN-OPPO-9, PN-OPPO-8, PN-OPPO-81, PN-OPPO-255,
    // PN-OPPO-256).
    0x06_1014, 0x06_E410, 0x06_7814, 0x06_3414, 0x06_3C14, 0x06_4014, 0x06_2414, 0x06_2C14,
    0x06_5014, 0x06_4414, 0x06_5854, 0x06_7014, 0x06_6814, 0x06_5414,
    // OPPO: Enco Air2 Pro, Air3i, Air3 Pro, Air5, Air5 Pro, Buds, Buds2, Buds2 Pro, Buds3 Pro,
    // Free2, Free3, X (PN-OPPO-82 to PN-OPPO-86, PN-OPPO-425 for the Buds, PN-OPPO-88 to
    // PN-OPPO-92, PN-OPPO-94).
    0x06_3810, 0x06_7010, 0x06_5C10, 0x06_D810, 0x06_C410, 0x06_2410, 0x06_4810, 0x06_8010,
    0x06_A850, 0x06_2010, 0x06_6010, 0x06_1410,
    // realme: Buds Air 3S, Air 5, Air6, Air6 Pro, Air7, Air7 Pro, Air8, Air8 Pro, Clip, T01, T110,
    // T200, T200x, T300, T310, T500, T500 Pro (PN-OPPO-125, PN-OPPO-126, PN-OPPO-128, PN-OPPO-129,
    // PN-OPPO-252, PN-OPPO-253, PN-OPPO-254, PN-OPPO-130, PN-OPPO-131, PN-OPPO-132, PN-OPPO-134 to
    // PN-OPPO-136, PN-OPPO-138 to PN-OPPO-141).
    0x06_1012, 0x06_2012, 0x06_3412, 0x06_3012, 0x06_4812, 0x06_4C12, 0x06_6812, 0x06_6C12,
    0x06_5C12, 0x06_4412, 0x06_2812, 0x06_5452, 0x06_5852, 0x06_2412, 0x06_3C12, 0x06_7052,
    0x06_6452,
];

/// The confirmed models whose hearing profile is changed: those whose owner line names it and whose
/// row has the switch ([`OppoModel::has_hearing_profile`](super::OppoModel::has_hearing_profile)).
/// Not the Buds 4 (its line names no feature, PN-OPPO-257), nor the realme Buds Air7, T200, T500 Pro and
/// Buds Wireless 3, whose lines name it but whose entries do not ask `0B` (PN-OPPO-252, PN-OPPO-135,
/// PN-OPPO-141, PN-OPPO-148, PN-OPPO-373; the T500 Pro lists none, PN-OPPO-372).
pub static HEARING_WRITES: &[u32] = &[
    // OnePlus: Buds 3, Buds Pro 3, Nord Buds 3 Pro, Nord Buds 3, Buds Pro 4, Nord Buds 4, Nord Buds 4
    // Pro (derived-private: PN-OPPO-6, PN-OPPO-7, PN-OPPO-8, PN-OPPO-9, PN-OPPO-74, PN-OPPO-255,
    // PN-OPPO-256).
    0x06_3C14, 0x06_4014, 0x06_4414, 0x06_5014, 0x06_7814, 0x06_7014, 0x06_6814,
    // OPPO: Enco Air3 Pro, Air5, Free2, Free3, X4, X (PN-OPPO-84, PN-OPPO-85, PN-OPPO-91 to
    // PN-OPPO-94).
    0x06_5C10, 0x06_D810, 0x06_2010, 0x06_6010, 0x06_EC10, 0x06_1410,
    // realme: Buds Air6 Pro, Air7 Pro, Air8 Pro (PN-OPPO-129, PN-OPPO-253, PN-OPPO-130).
    0x06_3012, 0x06_4C12, 0x06_6C12,
];

/// The confirmed rows whose owner line names dual connection, and only those, change switch `11`
/// (the tier rule, docs/oppo-id-audit.md "Tiers"; owner ruling 3 of 2026-11-30: an ordinary
/// setting, with no prompt).
/// The bitmap read on the link must also list switch changes (bit 7; [`super::write_off_on_link`]).
pub static DUAL_WRITES: &[u32] = &[
    // OnePlus: Buds 3, Buds Pro 3, Nord Buds 3 Pro, Nord Buds 3, Buds Clip, Buds Pro 4, Nord Buds 3r,
    // Nord Buds 4, Nord Buds 4 Pro (derived-private: PN-OPPO-6 to PN-OPPO-9, PN-OPPO-73,
    // PN-OPPO-74, PN-OPPO-81, PN-OPPO-255, PN-OPPO-256).
    0x06_3C14, 0x06_4014, 0x06_4414, 0x06_5014, 0x06_E410, 0x06_7814, 0x06_5854, 0x06_7014,
    0x06_6814,
    // OPPO: Enco Air3 Pro, Air5, Air5 Pro, Buds3 Pro, Free2, X4 (PN-OPPO-84 to PN-OPPO-86,
    // PN-OPPO-90, PN-OPPO-91, PN-OPPO-93).
    0x06_5C10, 0x06_D810, 0x06_C410, 0x06_A850, 0x06_2010, 0x06_EC10,
    // realme: Buds Air6 Pro, Air8 Pro, T200, T200x, T310, T500 Pro, Wireless 3 `050812`, Air 7,
    // Air 7 Pro, Air 8 (PN-OPPO-129, PN-OPPO-130, PN-OPPO-135, PN-OPPO-136, PN-OPPO-139,
    // PN-OPPO-141, PN-OPPO-148, PN-OPPO-252 to PN-OPPO-254).
    0x06_3012, 0x06_6C12, 0x06_5452, 0x06_5852, 0x06_3C12, 0x06_6452, 0x05_0812, 0x06_4812,
    0x06_4C12, 0x06_6812,
];

/// The confirmed rows whose owner line names find my earbuds, and only those, are rung.
/// Not the OPPO Enco Buds: its owner's older line said it plays no sound (derived-private:
/// PN-OPPO-87) and the newer line names find my earbuds (PN-OPPO-425), but this app does not ring
/// that model; left out on purpose, so no tone is sent to it. Not the realme Buds T200 Lite
/// ("every feature except find my earbuds", PN-OPPO-137) or T200x (not named; both play no tone,
/// PN-OPPO-420). The `OnePlus` Buds 4, whose line names no
/// feature (PN-OPPO-257), were rung by two owners (pacceka-buddha/BudsControl 7a93986, `docs/TESTING.md` L38, 3.10;
/// erratos/OpoMelodyTray 2b3bf7b, `docs/protocol.md` L128-130). Not the realme Buds T200
/// either, although its line names it (PN-OPPO-135): real ones acknowledge `0400` and make no sound
/// (derived-upstream: `1215chen/realme_buds_watch_controller` 188523b, `docs/CALIBRATION.md` L24). The
/// bitmap read on the link must also list it (bit 5; [`super::write_off_on_link`]). Start is sent
/// only after a confirmation (rule A4, `dc_api::DeviceManager::find_earbuds`).
pub static FIND_WRITES: &[u32] = &[
    // OnePlus: Buds 3, Buds Pro 3, Nord Buds 3 Pro, Nord Buds 3, Buds Pro 2, Buds Clip, Buds Pro 4,
    // Buds Pro 2R, Buds Z2, BulletsWireless Z2 ANC, Nord Buds 2, Nord Buds 2r, Nord Buds 3r, Nord
    // Buds 4, Nord Buds 4 Pro (PN-OPPO-6 to PN-OPPO-10, PN-OPPO-73 to PN-OPPO-77, PN-OPPO-79 to
    // PN-OPPO-81, PN-OPPO-255, PN-OPPO-256).
    0x06_3C14, 0x06_4014, 0x06_4414, 0x06_5014, 0x06_2014, 0x06_E410, 0x06_7814, 0x06_3414,
    0x06_1014, 0x05_0C14, 0x06_2414, 0x06_2C14, 0x06_5854, 0x06_7014, 0x06_6814, 0x06_5414,
    // OPPO: Enco Air2 Pro, Air3 Pro, Air5, Air5 Pro, Buds2 Pro, Buds3 Pro, Free2, Free3, X4, X
    // (PN-OPPO-82, PN-OPPO-84 to PN-OPPO-86, PN-OPPO-89 to PN-OPPO-94).
    0x06_3810, 0x06_5C10, 0x06_D810, 0x06_C410, 0x06_8010, 0x06_A850, 0x06_2010, 0x06_6010,
    0x06_EC10, 0x06_1410,
    // realme: Buds Air 3S, Air 5, Air6, Air6 Pro, Clip, T300, T310, T500 Pro, Air 7, Air 7 Pro,
    // Air 8 (PN-OPPO-125, PN-OPPO-126, PN-OPPO-128, PN-OPPO-129, PN-OPPO-131, PN-OPPO-138,
    // PN-OPPO-139, PN-OPPO-141, PN-OPPO-252 to PN-OPPO-254).
    0x06_1012, 0x06_2012, 0x06_3412, 0x06_3012, 0x06_5C12, 0x06_2412, 0x06_3C12, 0x06_6452,
    0x06_4812, 0x06_4C12, 0x06_6812,
];

/// The models whose command bitmap ends before the bits that decide how game mode is switched (41
/// and 49), and whose real earbuds take `0403 06`: on these a bit past the end counts as clear. On
/// every other model it counts as not read, and nothing is sent.
///
/// derived-upstream: `OnePlus` Nord Buds 3 Pro, `8100` payload `00 FF 27 52 EE C7 14`
/// (S1M0N38/opnb3p c034d1b; GazzasaurusRex/oneplus-buds-omarchy b85229d,
/// `docs/devices/oneplus-nord-buds-3-pro.md` L228), the switch in Omega-Destroyer/PairFree 0ebba78,
/// `data/oneplus/reports/OnePlusNordBuds3Pro_064414_0.30.0.txt`, and chirag3082/nordbuds 4eba62d.
/// realme Buds Air 5, `00 BF 0F 5A 00` and the switch: linux-pilot/openBuds 57e27b3,
/// `docs/protocol.md` section 10a.
pub static GAME_SHORT_BITMAP: &[u32] = &[0x06_4414, 0x06_2012];

const fn init(
    command: u16,
    what: &'static str,
    source: &'static str,
    second: Option<Source>,
) -> InitSent {
    InitSent {
        command,
        what,
        source,
        second,
    }
}

/// The requests of the paced session's init (the Nord rows) that [`SENT`] does not have, or not
/// with this payload (`super::super::init`).
pub static INIT_SENT: &[InitSent] = &[
    init(
        0x0200,
        "which event codes the earbuds offer (no payload)",
        "derived-private: PN-OPPO-411",
        // the id and that it lists the events, not the empty payload or the reply's layout
        Some(pairfree!(
            "`0200` lists the events",
            0x0200,
            "docs/oneplus/CATALOG_MAPPING.md",
            "53"
        )),
    ),
    init(
        0x0201,
        "subscribe to one of battery, wearing, noise control",
        "derived-private: PN-OPPO-411",
        // the id and that it registers one event, not the payload byte or these three codes
        Some(pairfree!(
            "`0201` registers one",
            0x0201,
            "docs/oneplus/CATALOG_MAPPING.md",
            "53"
        )),
    ),
    init(
        0x0205,
        "subscribe to the offered ones of battery, wearing, noise control, count first",
        "derived-private: PN-OPPO-411",
        Some(pairfree!(
            "22 | `0205`",
            0x0205,
            "docs/oneplus/CAPABILITIES.md",
            "29"
        )),
    ),
    init(
        0x012F,
        "a batch of reads this app sends one by one, in one frame",
        "derived-private: PN-OPPO-412",
        Some(pairfree!(
            "56 | `012F`",
            0x012F,
            "docs/oneplus/CAPABILITIES.md",
            "63"
        )),
    ),
];

const fn answered(command: Option<u16>, what: &'static str) -> Answered {
    Answered {
        command,
        what,
        source: "derived-private: PN-OPPO-400",
        second: None,
    }
}

/// Every answer we give to a request of the earbuds (`super::super::answer`). One source each: the
/// clients in our second-source set that answer them take the table from the same source
/// (`docs/oppo-id-audit.md`).
pub static ANSWERED: &[Answered] = &[
    // PN-OPPO-246 has the same answer and PN-OPPO-21 says why it is needed. A capture shows it on the
    // air (hakimifr/realme-buds tests/test_real_capture.py:20), but that client sent it from the same
    // table, so it is not a second source.
    Answered {
        command: Some(0x8500),
        what: "the time",
        source: "derived-private: PN-OPPO-400, PN-OPPO-246",
        second: None,
    },
    answered(
        Some(0x850C),
        "whether the app in front is on a list the earbuds hold",
    ),
    answered(Some(0x851C), "the app's capabilities"),
    answered(Some(0x851D), "the phone's spatial audio mode"),
    answered(
        Some(0x8204),
        "the connected-devices push (F2) and the diagnostic push (F4)",
    ),
    answered(
        None,
        "a command outside groups 01-05 and 0F (answered: unknown request)",
    ),
];

/// What must never be sent.
pub static NEVER_SENT: &[NeverSent] = &[
    never(
        0x0107,
        0x0107,
        "Upgrade capability",
        "belongs to firmware upgrade",
    ),
    never(
        0x0117,
        0x0117,
        "Earphone identity",
        "returns identifiers of the earbuds",
    ),
    never(0x0125, 0x0125, "Account key", "returns an account key"),
    never(0x0300, 0x03FF, "Firmware upgrade", "replaces the firmware"),
    never(0x0405, 0x0405, "Fit test", "plays test sounds"),
    never(
        0x040B,
        0x040B,
        "Device action",
        "disconnects or forgets paired devices",
    ),
    never(
        0x040D,
        0x040E,
        "Golden Sound",
        "scans the ears and stores hearing data",
    ),
    never(
        0x0411,
        0x0412,
        "Golden Sound restore, personalised ANC test",
        "changes stored hearing data",
    ),
    // The phone's state, which the maker's app sends after the dual connection switch: only the
    // private notes give its payload (derived-private: PN-OPPO-419; PairFree
    // `docs/oneplus/CAPABILITIES.md:34` names the command, not its bytes), whose own code calls it
    // "meaning unknown". BudsLink switches dual connection without it.
    never(
        0x0413,
        0x0413,
        "Phone state",
        "only one source gives its bytes",
    ),
    never(
        0x0415,
        0x0415,
        "Golden Sound ear-scan data",
        "changes stored hearing data",
    ),
    // No owner line names custom curves (derived-private: PN-OPPO-374), and saving one also selects
    // it, which one source denies (docs/oppo-id-audit.md, "Custom equalizer").
    never(
        0x0418,
        0x0418,
        "Custom EQ create / save / delete",
        "deletes stored equalizers",
    ),
    never(
        0x041C,
        0x041C,
        "Account key",
        "binds the earbuds to an account",
    ),
    never(
        0x041E,
        0x041E,
        "3D audio source",
        "sources disagree about what it changes",
    ),
    never(
        0x0429,
        0x0429,
        "Device manager / preferred device",
        "unpairs devices",
    ),
    never(
        0x042C,
        0x042C,
        "Start or stop the sound record",
        "records sound",
    ),
    never(0x0F00, 0x0FFF, "Private channel", "vendor debug commands"),
];

/// The models whose preset ids go above 3, with the ids `0406` may carry for them; every other model
/// takes 0 to 3.
///
/// observed: Nord Buds 3 Pro (`064414`), ids 3, 4 and 5 written and read back by two owners:
/// GazzasaurusRex/oneplus-buds-omarchy `b85229d`, `docs/devices/oneplus-nord-buds-3-pro.md` L118-132,
/// and S1M0N38/opnb3p `c034d1b`, `docs/wire.md` L74-81 (firmware 155.155).
///
/// observed: Nord Buds 3 (`065014`), the same three numbers: an owner heard Balanced, Serenade and Bass
/// (chiragverma11/melodyctl issue 1, read 2026-12-24), as the maker's data has them (derived-private: PN-OPPO-4).
///
/// observed: OPPO Enco X3 (`067410`), each written and read back ([`PRESETS_READ_BACK`]).
pub static PRESETS_BY_MODEL: &[(u32, &[u8])] = &[
    (0x06_4414, &[3, 4, 5]),
    (0x06_5014, &[3, 4, 5]),
    (0x06_7410, &[0, 1, 2, 3, 7]),
];

/// The unconfirmed rows whose equalizer presets an owner set on a real pair and read back (`docs/oppo-id-audit.md`, "Equalizer
/// of two unconfirmed models"). The other source, also of the names, is the maker's own catalogue as `PairFree` has it.
pub const PRESETS_READ_BACK: &[PresetsReadBack] = &[
    PresetsReadBack {
        model: 0x06_0C14,
        owner: "https://github.com/GazzasaurusRex/oneplus-buds-omarchy/blob/b85229dc650b4ad78a4605d3e61c98b285dad4b7/docs/devices/oneplus-buds-pro.md#L21-L26",
        maker: "https://github.com/Omega-Destroyer/PairFree/blob/629c1344a354dc25a29b02ee1e3cf8718f97fafa/data/oneplus/devices.json#L597-L614",
    },
    PresetsReadBack {
        model: 0x06_7410,
        owner: "https://github.com/JonathanChan-geek/EncoX3-Mac/blob/1aec5e6f66e3f0545795f84025e823a1d76d956b/docs/evidence/2026-09-23-audio-verified.md#L9-L16",
        maker: "https://github.com/Omega-Destroyer/PairFree/blob/629c1344a354dc25a29b02ee1e3cf8718f97fafa/data/oneplus/devices.json#L8398-L8419",
    },
];

/// What is read but not changed, and why (`docs/oppo-id-audit.md`).
pub static OFF: &[Off] = &[
    Off {
        models: &[0x20_0005],
        what: Target::Every,
        // Nothing shows how the Buds Wireless 3 confirm a change.
        reason: "Device Center only shows the settings of this model",
    },
    Off {
        models: &[0x06_7014],
        what: Target::Switch(Feature::DynamicBass),
        // Only the maker's model data lists BassWave on the Nord Buds 4, and nothing shows it working.
        reason: "not confirmed on this model yet, so Device Center only shows it",
    },
    // derived-private: PN-OPPO-6 to PN-OPPO-10 (no owner line names bass boost). Not here since 2026-12-24, each written to a real
    // pair and read back: the Nord Buds 3 Pro `064414` (S1M0N38/opnb3p c034d1b, `docs/wire.md` L116-131; chirag3082/nordbuds 4eba62d,
    // `PROTOCOL.md` L36-47) and the Buds Pro 3 `064014` (nic0manz/oneplus_buds3_pro_dotnet ecb5ab8, `README.md` L24, `BudsConnection.cs`
    // L92-113). The maker's data has the same `1D`.
    Off {
        models: &[0x06_2014, 0x06_3C14, 0x06_5014],
        what: Target::Switch(Feature::DynamicBass),
        // Only the maker's model data lists bass boost on these earbuds, and nothing shows it working.
        reason: "not confirmed on this model yet, so Device Center only shows it",
    },
    // PN-OPPO-10: the Buds Pro 2's owner line names noise control alone among its settings, and
    // says low latency does not work yet. Its equalizer is not here since 2026-12-24: GazzasaurusRex/oneplus-buds-omarchy b85229d,
    // `docs/devices/oneplus-buds-pro-2.md` L28-35: 0 to 3 on a real pair, read back and heard, with the names of the maker's data.
    Off {
        models: &[0x06_2014],
        what: Target::Switch(Feature::InEarDetection),
        // Nothing shows in-ear detection working on the Buds Pro 2.
        reason: "not confirmed on this model yet, so Device Center only shows it",
    },
    Off {
        models: &[0x06_2014],
        what: Target::Switch(Feature::GameMode),
        // Game mode is reported not to work on the Buds Pro 2 yet.
        reason: "not confirmed on this model yet, so Device Center only shows it",
    },
    // derived-private: PN-OPPO-72 to PN-OPPO-81 (no owner line names bass boost).
    Off {
        models: &[
            0x06_2814, 0x06_7814, 0x06_3414, 0x05_0C14, 0x05_1014, 0x06_2414,
        ],
        what: Target::Switch(Feature::DynamicBass),
        // Only the maker's model data lists bass boost on these earbuds, and nothing shows it working.
        reason: "not confirmed on this model yet, so Device Center only shows it",
    },
    // derived-private: PN-OPPO-75: the Buds Pro 2R's owner line names neither noise control nor
    // wear detection, and says low latency does not work yet.
    Off {
        models: &[0x06_3414],
        what: Target::NoiseControl,
        // Nothing shows noise control working on the Buds Pro 2R.
        reason: "not confirmed on this model yet, so Device Center only shows it",
    },
    Off {
        models: &[0x06_3414],
        what: Target::Switch(Feature::InEarDetection),
        // Nothing shows in-ear detection working on the Buds Pro 2R.
        reason: "not confirmed on this model yet, so Device Center only shows it",
    },
    Off {
        models: &[0x06_3414],
        what: Target::Switch(Feature::GameMode),
        // Game mode is reported not to work on the Buds Pro 2R yet.
        reason: "not confirmed on this model yet, so Device Center only shows it",
    },
    // derived-private: PN-OPPO-72: the Buds Ace's owner line names noise control and low latency
    // only.
    Off {
        models: &[0x06_2814],
        what: Target::Equalizer,
        // Nothing shows the equalizer working on the Buds Ace.
        reason: "not confirmed on this model yet, so Device Center only shows it",
    },
    // derived-private: PN-OPPO-51 (`spatialModes`), PN-OPPO-98: 3D audio may go through `0x0422`
    // on this model, which this app does not send.
    Off {
        models: &[0x06_7814],
        what: Target::Switch(Feature::SpatialAudio),
        // These earbuds may switch 3D audio another way than this app does.
        reason: "not confirmed on this model yet, so Device Center only shows it",
    },
    // derived-private: PN-OPPO-82, PN-OPPO-89, PN-OPPO-91: the Enco Air2 Pro's and Buds2 Pro's owner
    // lines do not name low latency, and the Enco Free2's owner says the app shows it off. (Game mode
    // of the other OPPO rows is in `BY_LINK`.)
    Off {
        models: &[0x06_3810, 0x06_8010, 0x06_2010],
        what: Target::Switch(Feature::GameMode),
        // Which switch turns game mode on these earbuds is not known for sure yet.
        reason: "not confirmed on this model yet, so Device Center only shows it",
    },
    // derived-private: PN-OPPO-86, PN-OPPO-93 (no owner line names bass boost).
    Off {
        models: &[0x06_C410, 0x06_EC10],
        what: Target::Switch(Feature::DynamicBass),
        // Only the maker's model data lists bass boost on these earbuds, and nothing shows it working.
        reason: "not confirmed on this model yet, so Device Center only shows it",
    },
    // derived-private: PN-OPPO-70 (`spatialModes`), PN-OPPO-98: 3D audio may go through `0x0422`
    // on this model, which this app does not send.
    Off {
        models: &[0x06_EC10],
        what: Target::Switch(Feature::SpatialAudio),
        // These earbuds may switch 3D audio another way than this app does.
        reason: "not confirmed on this model yet, so Device Center only shows it",
    },
    // derived-private: PN-OPPO-92: the Enco Free3's owner line does not name 3D audio.
    Off {
        models: &[0x06_6010],
        what: Target::Switch(Feature::SpatialAudio),
        // Nothing shows 3D audio working on the Enco Free3.
        reason: "not confirmed on this model yet, so Device Center only shows it",
    },
    // derived-private: PN-OPPO-86: the Enco Air5 Pro's owner line does not name wear detection.
    Off {
        models: &[0x06_C410],
        what: Target::Switch(Feature::InEarDetection),
        // Nothing shows in-ear detection working on the Enco Air5 Pro.
        reason: "not confirmed on this model yet, so Device Center only shows it",
    },
    // derived-private: PN-OPPO-59, PN-OPPO-60, PN-OPPO-65, PN-OPPO-67, PN-OPPO-68, PN-OPPO-95: of
    // these earbuds' presets only Clear Vocals has a name of ours, so a change could not be undone
    // here. Local design.
    Off {
        models: &[0x06_3810, 0x06_7010, 0x06_4810, 0x06_A850, 0x06_2010],
        what: Target::Equalizer,
        reason: "Device Center knows only one of these earbuds' presets, so it only shows the preset",
    },
    // derived-private: PN-OPPO-125, PN-OPPO-127, PN-OPPO-131, PN-OPPO-137: the owner lines of the
    // Buds Air 3S, Air 5 Pro, Clip and T200 Lite do not name low latency. (Game mode of the other
    // realme rows is in `BY_LINK`.)
    Off {
        models: &[0x06_1012, 0x06_1C12, 0x06_5C12, 0x06_5052],
        what: Target::Switch(Feature::GameMode),
        // Which switch turns game mode on these earbuds is not known for sure yet.
        reason: "not confirmed on this model yet, so Device Center only shows it",
    },
    // derived-private: PN-OPPO-124 to PN-OPPO-141: no realme owner line names voice boost (`09`).
    Off {
        models: &[
            0x06_2012, 0x06_1C12, 0x06_3412, 0x06_3012, 0x06_6C12, 0x06_0020, 0x06_3C12, 0x06_6452,
        ],
        what: Target::Switch(Feature::VocalEnhancement),
        // Only the maker's model data lists voice boost on these earbuds, and nothing shows it working.
        reason: "not confirmed on this model yet, so Device Center only shows it",
    },
    // derived-private: PN-OPPO-143 (`1D` is realme's dynamic sound); no owner line names it.
    Off {
        models: &[
            0x06_6C12, 0x06_5C12, 0x06_5452, 0x06_3C12, 0x06_7052, 0x06_6452,
        ],
        what: Target::Switch(Feature::DynamicBass),
        // Only the maker's model data lists dynamic sound on these earbuds, and nothing shows it working.
        reason: "not confirmed on this model yet, so Device Center only shows it",
    },
    // derived-private: PN-OPPO-126, PN-OPPO-127, PN-OPPO-130: these lines do not name wind noise
    // reduction.
    Off {
        models: &[0x06_2012, 0x06_1C12, 0x06_6C12],
        what: Target::Switch(Feature::WindNoise),
        // Nothing shows wind noise reduction working on these earbuds.
        reason: "not confirmed on this model yet, so Device Center only shows it",
    },
    // derived-private: PN-OPPO-127: the Buds Air 5 Pro's owner line names noise control, and says
    // only that the switches are read back.
    Off {
        models: &[0x06_1C12],
        what: Target::Switch(Feature::InEarDetection),
        // Nothing shows in-ear detection working on the Buds Air 5 Pro.
        reason: "not confirmed on this model yet, so Device Center only shows it",
    },
    Off {
        models: &[0x06_1C12, 0x06_6C12],
        what: Target::Equalizer,
        // Nothing shows the equalizer working on these earbuds.
        reason: "not confirmed on this model yet, so Device Center only shows it",
    },
    // derived-private: PN-OPPO-127, PN-OPPO-140: these lines do not name 3D audio.
    Off {
        models: &[0x06_1C12, 0x06_7052],
        what: Target::Switch(Feature::SpatialAudio),
        // Nothing shows 3D audio working on these earbuds.
        reason: "not confirmed on this model yet, so Device Center only shows it",
    },
    // The Nord Buds 2: the sources disagree on which byte is off and which is noise cancelling (`models/oneplus.rs`). Written until
    // 2026-12-25.
    Off {
        models: &[0x06_2414],
        what: Target::NoiseControl,
        reason: "not confirmed on this model yet, so Device Center only shows it",
    },
    // derived-private: PN-OPPO-140: the Buds T500's owner line does not name noise control.
    Off {
        models: &[0x06_7052],
        what: Target::NoiseControl,
        // Nothing shows noise control working on the Buds T500.
        reason: "not confirmed on this model yet, so Device Center only shows it",
    },
    // derived-private: PN-OPPO-137: the Buds T200 Lite's owner line names no feature by name ("every
    // feature except find my earbuds"), so it does not name the equalizer.
    Off {
        models: &[0x06_5052],
        what: Target::Equalizer,
        // Nothing shows the equalizer working on the Buds T200 Lite.
        reason: "not confirmed on this model yet, so Device Center only shows it",
    },
    // derived-private: PN-OPPO-114, PN-OPPO-132: the sources disagree about the Buds T01's preset
    // names, and its line does not name the equalizer.
    Off {
        models: &[0x06_4412],
        what: Target::Equalizer,
        reason: "Device Center does not know the names of these earbuds' presets yet, so it only shows the preset",
    },
    Off {
        models: &[],
        what: Target::Switch(Feature::HighRes),
        reason: "changing high-res audio drops the connection or is refused by the earbuds; use the maker's app",
    },
];

/// The switches that are read only unless the command bitmap read on the link settles them
/// ([`super::write_off_on_link`]); `reason` is given where no link is at
/// hand; the app shows the answer of the link the session is on (`dc_api::oppo::switch_refusal`).
pub static BY_LINK: &[ByLink] = &[
    // Game mode `06` on the confirmed rows whose owner line names low latency (derived-private:
    // PN-OPPO-8, PN-OPPO-9, PN-OPPO-72, PN-OPPO-73, PN-OPPO-79 to PN-OPPO-81, PN-OPPO-83, PN-OPPO-84,
    // PN-OPPO-88, PN-OPPO-92, PN-OPPO-126, PN-OPPO-128 to PN-OPPO-136, PN-OPPO-138 to PN-OPPO-141,
    // PN-OPPO-148). The source writes `06` unless the bitmap has `0x0423`, then `28` (PN-OPPO-18,
    // PN-OPPO-245). The `OnePlus` rows' `06` is also Sony-Sound-Studio's (`oneplus_models.json`,
    // c089ec8: `"game_feature": 6` at :1285, :1328, :1044, :310, :1375, :1529, :1505).
    ByLink {
        models: &[
            0x06_4414, 0x06_5014, 0x06_2814, 0x06_E410, 0x06_2414, 0x06_2C14, 0x06_5854, 0x06_7010,
            0x06_5C10, 0x06_4810, 0x06_6010, 0x06_2012, 0x06_3412, 0x06_3012, 0x06_6C12, 0x06_4412,
            0x06_0020, 0x06_2812, 0x06_5452, 0x06_5852, 0x06_2412, 0x06_3C12, 0x06_7052, 0x06_6452,
            0x05_0812,
        ],
        feature: Feature::GameMode,
        reason: super::CAPS_NOT_READ,
    },
    // Dual connection `11` on the rows of `DUAL_WRITES`: changed on a link whose bitmap lists switch
    // changes (bit 7), the early branch of `write_off_on_link`.
    ByLink {
        models: DUAL_WRITES,
        feature: Feature::DualConnection,
        reason: super::CAPS_NOT_READ,
    },
    // 3D audio `1B` on the confirmed rows whose owner line names it (PN-OPPO-6, PN-OPPO-8, PN-OPPO-9,
    // PN-OPPO-73, PN-OPPO-78, PN-OPPO-81, PN-OPPO-83 to PN-OPPO-86): on a OnePlus or OPPO model the
    // source sends 3D audio as `0x0422` where the bitmap has `0x012A`, and leaves it to the phone
    // where the bitmap lacks `0xEF03`; else switch `1B` (PN-OPPO-103). The Buds Pro 4, Enco X4 and
    // Enco Free3 have their own `OFF` rows. The Nord Buds 4 and 4 Pro keep writing `1B` as shipped:
    // their approved app page has no read-only wording for 3D audio.
    ByLink {
        models: &[
            0x06_3C14, 0x06_4414, 0x06_5014, 0x06_E410, 0x05_1014, 0x06_5854, 0x06_7010, 0x06_5C10,
            0x06_D810, 0x06_C410,
        ],
        feature: Feature::SpatialAudio,
        reason: super::CAPS_NOT_READ,
    },
];

/// A file and line of one of the extra sources, read 2026-12-21.
macro_rules! more {
    ($repo:literal, $name:literal, $id:literal, $at:expr) => {
        Source::Command {
            name: $name,
            id: $id,
            url: concat!("https://github.com/", $repo, $at),
            date: "2026-12-21",
        }
    };
}

/// A frame the maker's app sent, unmodified, to a made-up Buds Pro 2: `PairFree`'s
/// `data/oneplus/emulator_vectors.json`.
macro_rules! app_frame {
    ($name:literal, $id:literal, $line:literal) => {
        more!(
            "Omega-Destroyer/PairFree/blob/0ebba7871fb916dfbd3cf61c94c54fe7cfde4951/",
            $name,
            $id,
            concat!("data/oneplus/emulator_vectors.json#L", $line)
        )
    };
}

/// `PairFree`'s reading of the makers' apps: `docs/oneplus/PROTOCOL.md`.
macro_rules! pairfree_doc {
    ($name:literal, $id:literal, $line:literal) => {
        more!(
            "Omega-Destroyer/PairFree/blob/0ebba7871fb916dfbd3cf61c94c54fe7cfde4951/",
            $name,
            $id,
            concat!("docs/oneplus/PROTOCOL.md#L", $line)
        )
    };
}

/// Sony-Sound-Studio's `OnePlus` client: `src-tauri/src/oneplus.rs`.
macro_rules! studio {
    ($name:literal, $id:literal, $line:literal) => {
        more!(
            "OP22007/Sony-Sound-Studio/blob/c089ec8fa7766f6f0b5f0931c96be37a60739fcd/",
            $name,
            $id,
            concat!("src-tauri/src/oneplus.rs#L", $line)
        )
    };
}

/// hakimifr/realme-buds: `docs/PROTOCOL.md`.
macro_rules! hakimifr {
    ($name:literal, $id:literal, $line:literal) => {
        more!(
            "hakimifr/realme-buds/blob/b8122f9f32c717f2739778e74b9f0138812c3e71/",
            $name,
            $id,
            concat!("docs/PROTOCOL.md#L", $line)
        )
    };
}

/// The capability table of realme-buds-control: it names the command, not its payload.
macro_rules! rbc_bit {
    ($name:literal, $id:literal, $line:literal) => {
        more!(
            "utkarshhxd/realme-buds-control/blob/e0952011a13ed0f7addd9901a18218283038bdbd/",
            $name,
            $id,
            concat!("buds/protocol.py#L", $line)
        )
    };
}

const fn also(id: u16, origin: Origin, gives: Gives, source: Source) -> MoreSource {
    MoreSource {
        id,
        origin,
        gives,
        source,
    }
}

/// What else gives the commands of [`SENT`], besides each row's own two sources. Writes first, the
/// riskiest at the top; two rows of one [`Origin`] are one source read twice.
///
/// `0x0112`, `0x0205` and `0x0400` have an extra source for the number alone. No row here gives
/// `0x0108` with our empty payload but hakimifr's, which read it from a real Buds Air 7 Pro.
pub static MORE_COMMANDS: &[MoreSource] = &[
    // One byte. The maker's app sent 3, 2, 1 and 0 (L156-181), the whole range the guard passes.
    also(
        0x0406,
        HeyMelody,
        Payload,
        app_frame!("0406 03", 0x0406, "156"),
    ),
    also(
        0x0406,
        HeyMelody,
        Payload,
        studio!("eqPreset", 0x0406, "1260"),
    ),
    also(
        0x0406,
        RealmeLink,
        Payload,
        hakimifr!("setEQStatus", 0x0406, "42"),
    ),
    // `[minimum, maximum, current]`, three signed bytes (:251-256). Both readings of the apps send
    // the range the earbuds reported, not a fixed one, so the session refuses the write where that
    // is not -5 to 5. realme-buds-control, this row's second source, always adds a fourth byte, the
    // band (:301-303): that is the three-band form, which no model we write has.
    also(
        0x041B,
        HeyMelody,
        Payload,
        studio!("BASS_WAVE_SET", 0x041B, "24"),
    ),
    also(
        0x041B,
        RealmeLink,
        Payload,
        hakimifr!("setBassEngineValue", 0x041B, "45"),
    ),
    also(
        0x041B,
        RealmeLink,
        Payload,
        pairfree_doc!("Bass", 0x041B, "255"),
    ),
    // `01 01`, then the mode's bit in the fewest bytes (:1029-1034).
    also(
        0x0404,
        HeyMelody,
        Payload,
        app_frame!("0404 01 01 04", 0x0404, "135"),
    ),
    also(
        0x0404,
        HeyMelody,
        Payload,
        studio!("set_noise", 0x0404, "1034"),
    ),
    also(
        0x0404,
        RealmeLink,
        Payload,
        hakimifr!("SetNoiseReduction", 0x0404, "41"),
    ),
    // The switch, then 0 or 1.
    also(
        0x0403,
        HeyMelody,
        Payload,
        app_frame!("0403 06 01", 0x0403, "191"),
    ),
    also(
        0x0403,
        HeyMelody,
        Payload,
        studio!("wearDetection | gameMode | bassWaveEnabled", 0x0403, "1363"),
    ),
    also(
        0x0403,
        RealmeLink,
        Payload,
        hakimifr!("setSwitchFeature", 0x0403, "40"),
    ),
    // A count, then `<bud> <button> <gesture> <function>`.
    also(
        0x0401,
        HeyMelody,
        Payload,
        app_frame!("0401 01 01 01 02 06", 0x0401, "114"),
    ),
    also(
        0x0401,
        RealmeLink,
        Payload,
        hakimifr!("setKeyFunction", 0x0401, "43"),
    ),
    also(
        0x0401,
        RealmeControl,
        IdOnly,
        rbc_bit!("bit 3", 0x0401, "108"),
    ),
    also(
        0x0400,
        RealmeControl,
        IdOnly,
        rbc_bit!("bit 5", 0x0400, "108"),
    ),
    also(
        0x0400,
        HeyMelody,
        IdOnly,
        hakimifr!("1024 find", 0x0400, "262"),
    ),
    // The reads.
    also(0x0100, HeyMelody, Payload, app_frame!("0100", 0x0100, "37")),
    also(
        0x0100,
        HeyMelody,
        Payload,
        studio!("read_basics", 0x0100, "1523"),
    ),
    also(0x0103, HeyMelody, Payload, app_frame!("0103", 0x0103, "65")),
    also(
        0x0103,
        HeyMelody,
        Payload,
        studio!("read_basics", 0x0103, "1515"),
    ),
    also(
        0x0105,
        HeyMelody,
        Payload,
        app_frame!("0105", 0x0105, "107"),
    ),
    also(
        0x0105,
        HeyMelody,
        Payload,
        studio!("read_basics", 0x0105, "1540"),
    ),
    also(0x0106, HeyMelody, Payload, app_frame!("0106", 0x0106, "51")),
    also(
        0x0106,
        HeyMelody,
        Payload,
        studio!("read_basics", 0x0106, "1546"),
    ),
    // The maker's app asks with the buttons it wants, `02 03 01`; ours is empty.
    also(
        0x0108,
        HeyMelody,
        IdOnly,
        app_frame!("0108 02 03 01", 0x0108, "128"),
    ),
    also(
        0x0108,
        Air7Pro,
        Payload,
        hakimifr!("read touch table", 0x0108, "137"),
    ),
    also(
        0x010C,
        HeyMelody,
        Payload,
        app_frame!("010c 01 01", 0x010C, "86"),
    ),
    also(
        0x010C,
        HeyMelody,
        Payload,
        studio!("query_noise", 0x010C, "1008"),
    ),
    also(
        0x010D,
        HeyMelody,
        Payload,
        app_frame!("010d 0a ...", 0x010D, "205"),
    ),
    also(
        0x010D,
        HeyMelody,
        Payload,
        studio!("switch_query", 0x010D, "1741"),
    ),
    also(
        0x010F,
        HeyMelody,
        Payload,
        app_frame!("010f", 0x010F, "184"),
    ),
    also(
        0x010F,
        HeyMelody,
        Payload,
        studio!("eqPreset", 0x010F, "1660"),
    ),
    also(
        0x0112,
        RealmeControl,
        IdOnly,
        rbc_bit!("bit 29", 0x0112, "113"),
    ),
    also(
        0x0122,
        HeyMelody,
        Payload,
        studio!("oneplusEqualizerProfiles", 0x0122, "1403"),
    ),
    also(
        0x0124,
        HeyMelody,
        Payload,
        studio!("BASS_WAVE_GET", 0x0124, "22"),
    ),
    also(
        0x0205,
        RealmeControl,
        IdOnly,
        rbc_bit!("bit 22", 0x0205, "112"),
    ),
];

/// What else gives the ids of [`SWITCHES`], besides each row's own two sources.
pub static MORE_SWITCHES: &[MoreSource] = &[
    also(
        0x04,
        HeyMelody,
        Payload,
        studio!("wearDetection", 0x04, "1350"),
    ),
    also(
        0x04,
        RealmeLink,
        Payload,
        hakimifr!("wear detect", 0x04, "47"),
    ),
    also(
        0x06,
        HeyMelody,
        Payload,
        app_frame!("0403 06 01", 0x06, "191"),
    ),
    also(
        0x06,
        RealmeLink,
        Payload,
        hakimifr!("game mode", 0x06, "47"),
    ),
    also(
        0x08,
        RealmeLink,
        Payload,
        hakimifr!("auto-answer", 0x08, "47"),
    ),
    also(
        0x09,
        RealmeLink,
        Payload,
        hakimifr!("setEnhanceVoice", 0x09, "48"),
    ),
    also(
        0x0B,
        RealmeLink,
        Payload,
        hakimifr!("switchHearIdFeature", 0x0B, "226"),
    ),
    also(
        0x11,
        RealmeLink,
        Payload,
        hakimifr!("dual connection", 0x11, "49"),
    ),
    also(
        0x1A,
        RealmeLink,
        Payload,
        hakimifr!("setControlWindNoise", 0x1A, "49"),
    ),
    also(
        0x1B,
        HeyMelody,
        Payload,
        studio!("SpatialPath::Legacy", 0x1B, "1128"),
    ),
    also(
        0x1B,
        RealmeLink,
        Payload,
        hakimifr!("set3DSoundEffect", 0x1B, "50"),
    ),
    also(
        0x1D,
        HeyMelody,
        Payload,
        studio!("bassWaveEnabled", 0x1D, "1353"),
    ),
    also(
        0x1D,
        RealmeLink,
        Payload,
        hakimifr!("setDynamicLowSound", 0x1D, "50"),
    ),
];

/// A noise cancelling mode of a level.
const fn cancelling(level: AncLevel) -> NoiseMode {
    NoiseMode::NoiseCancelling { level: Some(level) }
}

/// The noise control modes of the unconfirmed rows that an owner set on a real pair and read back, or a program for that model did
/// (`docs/oppo-id-audit.md`, "Noise control of four unconfirmed models"). The maker's own data, as `PairFree` has it, is the other source:
/// the `noise` of each entry in `data/oneplus/devices.json`, 629c134. Every other change of these models stays off. A mode is
/// added only with a record of a real pair of that model.
pub const READ_BACK: &[ReadBack] = &[
    // the light and the smart mode were not tried
    ReadBack {
        model: 0x06_0C14,
        modes: &[
            NoiseMode::Off,
            NoiseMode::Transparency,
            cancelling(AncLevel::High),
        ],
        owner: "https://github.com/GazzasaurusRex/oneplus-buds-omarchy/blob/b85229dc650b4ad78a4605d3e61c98b285dad4b7/docs/devices/oneplus-buds-pro.md#L17-L18",
        maker: "https://github.com/Omega-Destroyer/PairFree/blob/629c1344a354dc25a29b02ee1e3cf8718f97fafa/data/oneplus/devices.json#L560",
    },
    ReadBack {
        model: 0x06_7410,
        modes: ALL_LEVELS,
        owner: "https://github.com/JonathanChan-geek/EncoX3-Mac/blob/1aec5e6f66e3f0545795f84025e823a1d76d956b/docs/evidence/2026-09-23-anc-verified.md#L7-L15",
        maker: "https://github.com/Omega-Destroyer/PairFree/blob/629c1344a354dc25a29b02ee1e3cf8718f97fafa/data/oneplus/devices.json#L8340",
    },
    // the program for this model does not set Adaptive
    ReadBack {
        model: 0x06_8C10,
        modes: ALL_LEVELS,
        owner: "https://github.com/Zeno-cc/OPPO-Earbuds-Mac-Controller/blob/ba6917bfc1b4ce36fc8aecd87757577c006a03b9/docs/DEVICE_SUPPORT.md#L13",
        maker: "https://github.com/Omega-Destroyer/PairFree/blob/629c1344a354dc25a29b02ee1e3cf8718f97fafa/data/oneplus/devices.json#L10086",
    },
    ReadBack {
        model: 0x06_C010,
        modes: &[
            NoiseMode::Off,
            NoiseMode::Transparency,
            cancelling(AncLevel::Auto),
            cancelling(AncLevel::Low),
            cancelling(AncLevel::Mid),
            cancelling(AncLevel::High),
            NoiseMode::Adaptive,
        ],
        owner: "https://github.com/biu-ykxl/oppo-enco-controller/blob/4cfd9767cdf9adfdd30de1f3fefed54d248e3226/docs/VERIFIED.md#L18-L34",
        maker: "https://github.com/Omega-Destroyer/PairFree/blob/629c1344a354dc25a29b02ee1e3cf8718f97fafa/data/oneplus/devices.json#L12572",
    },
];

/// Off, transparency and the four levels.
const ALL_LEVELS: &[NoiseMode] = &[
    NoiseMode::Off,
    NoiseMode::Transparency,
    cancelling(AncLevel::Auto),
    cancelling(AncLevel::Low),
    cancelling(AncLevel::Mid),
    cancelling(AncLevel::High),
];
