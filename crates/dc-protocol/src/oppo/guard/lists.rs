// derived-upstream (the BudsLink names): opoBudsConfig.js `Cmd` :19-101 and `FeatureId` :118-129, commit
// c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5. The second sources and the denylist are derived-doc:
// docs/OPPO-PROTOCOL.md of spizganed/QuickBuds, read 2026-12-05 (facts only). See docs/oppo-id-audit.md.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The OPPO guard's lists. They are data; [`super`] checks them.

use super::{Answered, Feature, InitSent, NeverSent, Off, Sent, Switch};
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
        None,
    ),
    init(
        0x0201,
        "subscribe to one of battery, wearing, noise control",
        "derived-private: PN-OPPO-411",
        None,
    ),
    init(
        0x0205,
        "subscribe to the offered ones of battery, wearing, noise control, count first",
        "derived-private: PN-OPPO-411",
        Some(Source::Command {
            name: "22 | `0205`",
            id: 0x0205,
            url: "https://github.com/Omega-Destroyer/PairFree/blob/46e760b52cf5f172083491f3366afd7da3ee820b/docs/oneplus/CAPABILITIES.md#L29",
            date: "2026-12-17",
        }),
    ),
    init(
        0x012F,
        "a batch of reads this app sends one by one, in one frame",
        "derived-private: PN-OPPO-412",
        Some(Source::Command {
            name: "56 | `012F`",
            id: 0x012F,
            url: "https://github.com/Omega-Destroyer/PairFree/blob/46e760b52cf5f172083491f3366afd7da3ee820b/docs/oneplus/CAPABILITIES.md#L63",
            date: "2026-12-17",
        }),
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
    answered(Some(0x8500), "the time"),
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
        feature: None,
        reason: "nothing shows how the Buds Wireless 3 confirm a change, so this app only reads their settings",
    },
    Off {
        models: &[0x06_7014],
        feature: Some(Feature::DynamicBass),
        reason: "only the maker's model data lists BassWave on the Nord Buds 4, and nothing shows it working, so this app only reads it",
    },
    Off {
        models: &[],
        feature: Some(Feature::HighRes),
        reason: "changing high-res audio drops the connection or is refused by the earbuds; use the maker's app",
    },
    Off {
        models: &[],
        feature: Some(Feature::DualConnection),
        reason: "changing dual connection can disconnect your other device; use the maker's app",
    },
];
