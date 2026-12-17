// derived-upstream (the BudsLink names): opoBudsConfig.js `Cmd` :19-101 and `FeatureId` :118-129, commit
// c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5. The second sources are derived-doc: utkarshhxd/realme-buds-control
// buds/protocol.py at e095201 and Omega-Destroyer/PairFree docs/oneplus/PROTOCOL.md and
// data/oneplus/commands.json at 46e760b, and hakimifr/realme-buds tests/test_real_capture.py at
// b8122f9 (a captured answer to the time request), read 2026-12-17 (facts only). The denylist is
// derived-private: PN-OPPO-43. See docs/oppo-id-audit.md.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The OPPO guard's lists. They are data; [`super`] checks them.

use super::{Feature, NeverSent, Off, Sent, Switch, Target};
use crate::wire::Source;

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
    sent(0x010C, "ANC", rbc!("CMD_ANC_STATE", 0x010C, "37")),
    sent(
        0x010D,
        "FEATURE_SWITCH",
        rbc!("CMD_GET_FEATURE", 0x010D, "38"),
    ),
    sent(0x010F, "EQ", rbc!("CMD_GET_EQ_PRESET", 0x010F, "39")),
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
    // The answer to the earbuds' time request. BudsLink never sends it; first source
    // derived-private: PN-OPPO-21. Second: a captured answer (Buds Air7 Pro, 2026-11-07).
    sent(
        0x8500,
        "PN-OPPO-21",
        Source::Command {
            name: "OUR_TIME_ANSWER (captured)",
            id: 0x8500,
            url: "https://github.com/hakimifr/realme-buds/blob/b8122f9f32c717f2739778e74b9f0138812c3e71/tests/test_real_capture.py#L20",
            date: "2026-12-17",
        },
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
        0x0112,
        0x0112,
        "Dual connection device list",
        "returns addresses and names of the other paired devices",
    ),
    never(
        0x0117,
        0x0117,
        "Earphone identity",
        "returns identifiers of the earbuds",
    ),
    never(0x0125, 0x0125, "Account key", "returns an account key"),
    never(0x0300, 0x03FF, "Firmware upgrade", "replaces the firmware"),
    never(
        0x0400,
        0x0400,
        "Find my earbuds",
        "rings the earbuds, which can hurt someone wearing them",
    ),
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
    never(
        0x0415,
        0x0415,
        "Golden Sound ear-scan data",
        "changes stored hearing data",
    ),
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

/// What is read but not changed, and why (`docs/oppo-id-audit.md`).
pub static OFF: &[Off] = &[
    Off {
        models: &[0x20_0005],
        what: Target::Every,
        reason: "nothing shows how the Buds Wireless 3 confirm a change, so this app only reads their settings",
    },
    Off {
        models: &[0x06_7014],
        what: Target::Switch(Feature::DynamicBass),
        reason: "only the maker's model data lists BassWave on the Nord Buds 4, and nothing shows it working, so this app only reads it",
    },
    // derived-private: PN-OPPO-6 to PN-OPPO-10 (no owner line names bass boost).
    Off {
        models: &[0x06_2014, 0x06_3C14, 0x06_4014, 0x06_4414, 0x06_5014],
        what: Target::Switch(Feature::DynamicBass),
        reason: "only the maker's model data lists bass boost on these earbuds, and nothing shows it working, so this app only reads it",
    },
    // derived-private: PN-OPPO-3, PN-OPPO-4: preset ids 3 to 5; the guard sends 0 to 3 only.
    Off {
        models: &[0x06_4414, 0x06_5014],
        what: Target::Equalizer,
        reason: "these earbuds number their presets 3 to 5, and this app does not send preset numbers above 3 yet, so it only reads the preset",
    },
    // derived-private: PN-OPPO-3, PN-OPPO-4, PN-OPPO-18: game mode is `06` on these two only by
    // inference (no game-sound flag); the bitmap that picks `06` or `28` is not read.
    Off {
        models: &[0x06_4414, 0x06_5014],
        what: Target::Switch(Feature::GameMode),
        reason: "which switch turns game mode on these earbuds is not known for sure yet, so this app only reads it",
    },
    // PN-OPPO-10: the Buds Pro 2's owner line names noise control alone among its settings, and
    // says low latency does not work yet.
    Off {
        models: &[0x06_2014],
        what: Target::Equalizer,
        reason: "nothing shows the equalizer working on the Buds Pro 2, so this app only reads it",
    },
    Off {
        models: &[0x06_2014],
        what: Target::Switch(Feature::InEarDetection),
        reason: "nothing shows in-ear detection working on the Buds Pro 2, so this app only reads it",
    },
    Off {
        models: &[0x06_2014],
        what: Target::Switch(Feature::GameMode),
        reason: "game mode is reported not to work on the Buds Pro 2 yet, so this app only reads it",
    },
    // derived-private: PN-OPPO-72 to PN-OPPO-81 (no owner line names bass boost).
    Off {
        models: &[
            0x06_2814, 0x06_7814, 0x06_3414, 0x05_0C14, 0x05_1014, 0x06_2414,
        ],
        what: Target::Switch(Feature::DynamicBass),
        reason: "only the maker's model data lists bass boost on these earbuds, and nothing shows it working, so this app only reads it",
    },
    // derived-private: PN-OPPO-75: the Buds Pro 2R's owner line names neither noise control nor
    // wear detection, and says low latency does not work yet.
    Off {
        models: &[0x06_3414],
        what: Target::NoiseControl,
        reason: "nothing shows noise control working on the Buds Pro 2R, so this app only reads it",
    },
    Off {
        models: &[0x06_3414],
        what: Target::Switch(Feature::InEarDetection),
        reason: "nothing shows in-ear detection working on the Buds Pro 2R, so this app only reads it",
    },
    Off {
        models: &[0x06_3414],
        what: Target::Switch(Feature::GameMode),
        reason: "game mode is reported not to work on the Buds Pro 2R yet, so this app only reads it",
    },
    // derived-private: PN-OPPO-18: game mode is `06` or `28` by a bitmap this app does not read;
    // these entries have no game-sound flag, so `06` is only inferred (PN-OPPO-49, PN-OPPO-50,
    // PN-OPPO-56, PN-OPPO-57, PN-OPPO-58).
    Off {
        models: &[0x06_2814, 0x06_E410, 0x06_2414, 0x06_2C14, 0x06_5854],
        what: Target::Switch(Feature::GameMode),
        reason: "which switch turns game mode on these earbuds is not known for sure yet, so this app only reads it",
    },
    // derived-private: PN-OPPO-72: the Buds Ace's owner line names noise control and low latency
    // only.
    Off {
        models: &[0x06_2814],
        what: Target::Equalizer,
        reason: "nothing shows the equalizer working on the Buds Ace, so this app only reads it",
    },
    // derived-private: PN-OPPO-51 (`spatialModes`), PN-OPPO-98: 3D audio may go through `0x0422`
    // on this model, which this app does not send.
    Off {
        models: &[0x06_7814],
        what: Target::Switch(Feature::SpatialAudio),
        reason: "these earbuds may switch 3D audio another way than this app does, so it only reads it",
    },
    // derived-private: PN-OPPO-18, PN-OPPO-91: game mode is `06` or `28` by a bitmap this app does
    // not read; these entries have no game-sound flag, so `06` is only inferred. The Enco Free2's
    // owner also says the app shows it off.
    Off {
        models: &[
            0x06_3810, 0x06_7010, 0x06_5C10, 0x06_4810, 0x06_8010, 0x06_2010, 0x06_6010,
        ],
        what: Target::Switch(Feature::GameMode),
        reason: "which switch turns game mode on these earbuds is not known for sure yet, so this app only reads it",
    },
    // derived-private: PN-OPPO-86, PN-OPPO-93 (no owner line names bass boost).
    Off {
        models: &[0x06_C410, 0x06_EC10],
        what: Target::Switch(Feature::DynamicBass),
        reason: "only the maker's model data lists bass boost on these earbuds, and nothing shows it working, so this app only reads it",
    },
    // derived-private: PN-OPPO-70 (`spatialModes`), PN-OPPO-98: 3D audio may go through `0x0422`
    // on this model, which this app does not send.
    Off {
        models: &[0x06_EC10],
        what: Target::Switch(Feature::SpatialAudio),
        reason: "these earbuds may switch 3D audio another way than this app does, so it only reads it",
    },
    // derived-private: PN-OPPO-92: the Enco Free3's owner line does not name 3D audio.
    Off {
        models: &[0x06_6010],
        what: Target::Switch(Feature::SpatialAudio),
        reason: "nothing shows 3D audio working on the Enco Free3, so this app only reads it",
    },
    // derived-private: PN-OPPO-86: the Enco Air5 Pro's owner line does not name wear detection.
    Off {
        models: &[0x06_C410],
        what: Target::Switch(Feature::InEarDetection),
        reason: "nothing shows in-ear detection working on the Enco Air5 Pro, so this app only reads it",
    },
    // derived-private: PN-OPPO-59, PN-OPPO-60, PN-OPPO-65, PN-OPPO-67, PN-OPPO-68, PN-OPPO-95: of
    // these earbuds' presets only Clear Vocals has a name of ours, so a change could not be undone
    // here. Local design.
    Off {
        models: &[0x06_3810, 0x06_7010, 0x06_4810, 0x06_A850, 0x06_2010],
        what: Target::Equalizer,
        reason: "this app knows only one of these earbuds' presets, so it only reads the preset",
    },
    // derived-private: PN-OPPO-103: on a OnePlus or OPPO model the source sends 3D audio as `0x0422`
    // where the bitmap has `0x012A`, else as switch `1B`; this app does not read the bitmap. Only the
    // Buds 4 (captured bitmap, PN-OPPO-104) and the realme `spatialToggle` rows (PN-OPPO-105) are
    // settled on `1B`. The Buds Pro 4, Enco X4 and Enco Free3 have their own rows above. The Nord
    // Buds 4 and 4 Pro are not on this row yet: their app page has no read-only wording for 3D audio
    // in the mock, so that change waits for a ruling.
    Off {
        models: &[
            0x06_3C14, 0x06_4414, 0x06_5014, 0x06_E410, 0x05_1014, 0x06_5854, 0x06_7010, 0x06_5C10,
            0x06_D810, 0x06_C410,
        ],
        what: Target::Switch(Feature::SpatialAudio),
        reason: "which way these earbuds switch 3D audio is not known for sure yet, so this app only reads it",
    },
    // derived-private: PN-OPPO-18: game mode is `06` or `28` by a bitmap this app does not read
    // (PN-OPPO-106 to PN-OPPO-123, PN-OPPO-147: none of these realme entries has a `gameId`).
    Off {
        models: &[
            0x06_1012, 0x06_2012, 0x06_1C12, 0x06_3412, 0x06_3012, 0x06_6C12, 0x06_5C12, 0x06_4412,
            0x06_0020, 0x06_2812, 0x06_5452, 0x06_5852, 0x06_5052, 0x06_2412, 0x06_3C12, 0x06_7052,
            0x06_6452, 0x05_0812,
        ],
        what: Target::Switch(Feature::GameMode),
        reason: "which switch turns game mode on these earbuds is not known for sure yet, so this app only reads it",
    },
    // derived-private: PN-OPPO-124 to PN-OPPO-141: no realme owner line names voice boost (`09`).
    Off {
        models: &[
            0x06_2012, 0x06_1C12, 0x06_3412, 0x06_3012, 0x06_6C12, 0x06_0020, 0x06_3C12, 0x06_6452,
        ],
        what: Target::Switch(Feature::VocalEnhancement),
        reason: "only the maker's model data lists voice boost on these earbuds, and nothing shows it working, so this app only reads it",
    },
    // derived-private: PN-OPPO-143 (`1D` is realme's dynamic sound); no owner line names it.
    Off {
        models: &[
            0x06_6C12, 0x06_5C12, 0x06_5452, 0x06_3C12, 0x06_7052, 0x06_6452,
        ],
        what: Target::Switch(Feature::DynamicBass),
        reason: "only the maker's model data lists dynamic sound on these earbuds, and nothing shows it working, so this app only reads it",
    },
    // derived-private: PN-OPPO-126, PN-OPPO-127, PN-OPPO-130: these lines do not name wind noise
    // reduction.
    Off {
        models: &[0x06_2012, 0x06_1C12, 0x06_6C12],
        what: Target::Switch(Feature::WindNoise),
        reason: "nothing shows wind noise reduction working on these earbuds, so this app only reads it",
    },
    // derived-private: PN-OPPO-127: the Buds Air 5 Pro's owner line names noise control, and says
    // only that the switches are read back.
    Off {
        models: &[0x06_1C12],
        what: Target::Switch(Feature::InEarDetection),
        reason: "nothing shows in-ear detection working on the Buds Air 5 Pro, so this app only reads it",
    },
    Off {
        models: &[0x06_1C12, 0x06_6C12],
        what: Target::Equalizer,
        reason: "nothing shows the equalizer working on these earbuds, so this app only reads it",
    },
    // derived-private: PN-OPPO-127, PN-OPPO-140: these lines do not name 3D audio.
    Off {
        models: &[0x06_1C12, 0x06_7052],
        what: Target::Switch(Feature::SpatialAudio),
        reason: "nothing shows 3D audio working on these earbuds, so this app only reads it",
    },
    // derived-private: PN-OPPO-140: the Buds T500's owner line does not name noise control.
    Off {
        models: &[0x06_7052],
        what: Target::NoiseControl,
        reason: "nothing shows noise control working on the Buds T500, so this app only reads it",
    },
    // derived-private: PN-OPPO-137: the Buds T200 Lite's owner line names no feature by name ("every
    // feature except find my earbuds"), so it does not name the equalizer.
    Off {
        models: &[0x06_5052],
        what: Target::Equalizer,
        reason: "nothing shows the equalizer working on the Buds T200 Lite, so this app only reads it",
    },
    // derived-private: PN-OPPO-114, PN-OPPO-132: Balanced is the Buds T01's only preset of ours, and
    // its line does not name the equalizer.
    Off {
        models: &[0x06_4412],
        what: Target::Equalizer,
        reason: "this app knows only one of these earbuds' presets, so it only reads the preset",
    },
    Off {
        models: &[],
        what: Target::Switch(Feature::HighRes),
        reason: "changing high-res audio drops the connection or is refused by the earbuds; use the maker's app",
    },
    Off {
        models: &[],
        what: Target::Switch(Feature::DualConnection),
        reason: "changing dual connection can disconnect your other device; use the maker's app",
    },
];
