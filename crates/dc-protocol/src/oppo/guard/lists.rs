// derived-upstream (the BudsLink names): opoBudsConfig.js `Cmd` :19-101 and `FeatureId` :118-129, commit
// c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5. The second sources and the denylist are derived-doc:
// docs/OPPO-PROTOCOL.md of spizganed/QuickBuds, read 2026-12-05 (facts only). See docs/oppo-id-audit.md.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The OPPO guard's lists. They are data; [`super`] checks them.

use super::{Feature, NeverSent, Off, Sent, Switch, Target};
use crate::wire::Source;

/// A row of the command or switch tables in the protocol notes of `QuickBuds`.
macro_rules! second {
    ($name:literal, $id:literal, $line:literal) => {
        Source::Command {
            name: $name,
            id: $id,
            url: concat!(
                "https://github.com/spizganed/QuickBuds/blob/3f8e25c1fc953fd3683fa88a00d6a5ba7d28bf08/",
                "docs/OPPO-PROTOCOL.md#L",
                $line
            ),
            date: "2026-12-05",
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
    sent(0x0100, "HANDSHAKE", second!("Handshake", 0x0100, "339")),
    sent(0x0103, "PRODUCT_ID", second!("Product id", 0x0103, "342")),
    sent(
        0x0105,
        "VERSION",
        second!("Firmware version", 0x0105, "344"),
    ),
    sent(0x0106, "BATTERY", second!("Battery", 0x0106, "345")),
    sent(
        0x010C,
        "ANC",
        second!("ANC state / hold cycle", 0x010C, "352"),
    ),
    sent(
        0x010D,
        "FEATURE_SWITCH",
        second!("Feature switches", 0x010D, "353"),
    ),
    sent(0x010F, "EQ", second!("Current EQ", 0x010F, "354")),
    sent(
        0x0124,
        "GET_BASS_ENGINE",
        second!("BassWave level", 0x0124, "368"),
    ),
    sent(
        0x0205,
        "REGISTER_NOTIFICATION",
        second!("Subscribe", 0x0205, "397"),
    ),
    sent(
        0x0403,
        "SET_FEATURE_SWITCH",
        second!("Feature switch", 0x0403, "417"),
    ),
    sent(
        0x0404,
        "SET_ANC",
        second!("ANC mode / hold cycle", 0x0404, "418"),
    ),
    sent(
        0x0406,
        "SET_EQ",
        second!("Select built-in EQ", 0x0406, "420"),
    ),
    sent(
        0x041B,
        "SET_BASS_ENGINE",
        second!("BassWave level", 0x041B, "439"),
    ),
];

/// Every switch we change.
pub static SWITCHES: &[Switch] = &[
    switch(
        Feature::InEarDetection,
        "IN_EAR",
        second!("Wear detection (auto play/pause)", 0x04, "845"),
    ),
    switch(
        Feature::GameMode,
        "GAME_MODE",
        second!("Game mode, low latency", 0x06, "847"),
    ),
    switch(
        Feature::AutoAnswer,
        "AUTO_ANSWER",
        second!("Auto-answer calls", 0x08, "849"),
    ),
    switch(
        Feature::VocalEnhancement,
        "VOLUME_ENHANCER",
        second!(
            "Vocal enhancement; realme Link calls it Enhance voices",
            0x09,
            "850"
        ),
    ),
    switch(
        Feature::WindNoise,
        "WIND_NOISE",
        second!("Wind noise reduction", 0x1A, "859"),
    ),
    switch(
        Feature::SpatialAudio,
        "SPATIAL",
        second!("Spatial sound", 0x1B, "860"),
    ),
    switch(
        Feature::DynamicBass,
        "DYNAMIC_BASS",
        second!("BassWave", 0x1D, "862"),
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
