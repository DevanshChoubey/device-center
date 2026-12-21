// derived-upstream (the BudsLink names): nothingBuds/nothingBudsConfig.js `PayloadType`, commit
// c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5. Second sources and the denylist are derived-doc: each
// row has its URL and the date it was read. See docs/nothing-id-audit.md.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The Nothing guard's lists. They are data; [`super`] checks them.

use super::{
    Feature, NeverSentRange, OffOnModel, OffPreset, ReadByModel, SentId, WriteByModel, WriteOff,
};
use crate::nothing::message::kind;
use crate::nothing::models::EqPreset;
use crate::wire::Source;

const fn sent(
    id: u16,
    budslink: &'static str,
    name: &'static str,
    theirs: u16,
    url: &'static str,
) -> SentId {
    sent_on(id, budslink, name, theirs, url, "2026-12-05")
}

const fn sent_on(
    id: u16,
    budslink: &'static str,
    name: &'static str,
    theirs: u16,
    url: &'static str,
    date: &'static str,
) -> SentId {
    SentId {
        id,
        budslink,
        second: Source::Command {
            name,
            id: theirs,
            url,
            date,
        },
    }
}

/// Every command id this app sends, with BudsLink's name and a second source that gives the same
/// id (`theirs` is copied from that source, not from our constant). Adding one is a safety
/// decision (`docs/engineering-rules.md`, "Wire safety").
pub const SENT_IDS: &[SentId] = &[
    sent(
        kind::PROTOCOL_GET,
        "PROTOCOL_GET",
        "_CMD_PROTO_VERSION",
        0xC001,
        "https://github.com/SoaOaoS/something-x/blob/b9fa63eba739f56064bce7e4ab664279795ae17f/nothing_app/protocol.py#L38",
    ),
    sent(
        kind::PROTOCOL_SET,
        "PROTOCOL_SET",
        "_CMD_SET_ACTIVATED",
        0xF001,
        "https://github.com/SoaOaoS/something-x/blob/b9fa63eba739f56064bce7e4ab664279795ae17f/nothing_app/protocol.py#L47",
    ),
    sent(
        kind::MODEL_GET,
        "DEVICE_MODEL_GET",
        "C01C model",
        0xC01C,
        "https://github.com/marc-alexis-com/nothing-toolbox/blob/eaa27f1872b46c3b0fae73d0ec5f3d0f8a339180/docs/PROTOCOL.md#L97",
    ),
    sent(
        kind::BATTERY_GET,
        "BATTERY_GET",
        "C007",
        0xC007,
        "https://github.com/marc-alexis-com/nothing-toolbox/blob/eaa27f1872b46c3b0fae73d0ec5f3d0f8a339180/docs/PROTOCOL.md#L85",
    ),
    sent(
        kind::FIRMWARE_GET,
        "FIRMWARE_GET",
        "C042 firmware",
        0xC042,
        "https://github.com/marc-alexis-com/nothing-toolbox/blob/eaa27f1872b46c3b0fae73d0ec5f3d0f8a339180/docs/PROTOCOL.md#L98",
    ),
    sent(
        kind::ANC_GET,
        "ANC_GET",
        "C01E",
        0xC01E,
        "https://github.com/marc-alexis-com/nothing-toolbox/blob/eaa27f1872b46c3b0fae73d0ec5f3d0f8a339180/docs/PROTOCOL.md#L73",
    ),
    sent(
        kind::PERSONALIZED_ANC_GET,
        "PERSONALIZED_ANC_GET",
        "Personalized ANC 0xC020",
        0xC020,
        "https://github.com/Zyrecx/noctalia-plugins/blob/3018710d9118389eae96754216f5030395ea8744/nothing-ear/PROTOCOL.md#L108",
    ),
    sent(
        kind::EQ_GET,
        "EQ_GET",
        "EQ preset C01F",
        0xC01F,
        "https://github.com/marc-alexis-com/nothing-toolbox/blob/eaa27f1872b46c3b0fae73d0ec5f3d0f8a339180/docs/PROTOCOL.md#L115",
    ),
    sent(
        kind::LISTENING_MODE_GET,
        "LISTENING_MODE_GET",
        "QUERY_DIRAC_OPTEO_EQ",
        0xC050,
        "https://github.com/LikelyLucid/nothing-headphone-cli/blob/e72aa20ddf476fb48a46984a0a52b2d113ab002d/src/nothing_cli/commands.py#L88",
    ),
    sent(
        kind::BASS_GET,
        "ENHANCED_BASS_GET",
        "Bass boost C04E",
        0xC04E,
        "https://github.com/marc-alexis-com/nothing-toolbox/blob/eaa27f1872b46c3b0fae73d0ec5f3d0f8a339180/docs/PROTOCOL.md#L119",
    ),
    sent(
        kind::LATENCY_GET,
        "LATENCY_GET",
        "Low latency C041",
        0xC041,
        "https://github.com/marc-alexis-com/nothing-toolbox/blob/eaa27f1872b46c3b0fae73d0ec5f3d0f8a339180/docs/PROTOCOL.md#L121",
    ),
    sent(
        kind::IN_EAR_GET,
        "IN_EAR_GET",
        "Extra features C00E",
        0xC00E,
        "https://github.com/marc-alexis-com/nothing-toolbox/blob/eaa27f1872b46c3b0fae73d0ec5f3d0f8a339180/docs/PROTOCOL.md#L123",
    ),
    sent(
        kind::SPATIAL_GET,
        "SPATIAL_AUDIO_GET",
        "QUERY_SPATIAL_AUDIO",
        0xC04F,
        "https://github.com/LikelyLucid/nothing-headphone-cli/blob/e72aa20ddf476fb48a46984a0a52b2d113ab002d/src/nothing_cli/commands.py#L87",
    ),
    sent(
        kind::DUAL_GET,
        "DUAL_CONNECTION_GET",
        "Multipoint C027",
        0xC027,
        "https://github.com/marc-alexis-com/nothing-toolbox/blob/eaa27f1872b46c3b0fae73d0ec5f3d0f8a339180/docs/PROTOCOL.md#L122",
    ),
    sent(
        kind::ANC_SET,
        "ANC_SET",
        "F00F",
        0xF00F,
        "https://github.com/marc-alexis-com/nothing-toolbox/blob/eaa27f1872b46c3b0fae73d0ec5f3d0f8a339180/docs/PROTOCOL.md#L74",
    ),
    sent(
        kind::PERSONALIZED_ANC_SET,
        "PERSONALIZED_ANC_SET",
        "Personalized ANC 0xF011",
        0xF011,
        "https://github.com/Zyrecx/noctalia-plugins/blob/3018710d9118389eae96754216f5030395ea8744/nothing-ear/PROTOCOL.md#L108",
    ),
    sent(
        kind::EQ_SET,
        "EQ_SET",
        "EQ preset 0xF010",
        0xF010,
        "https://github.com/Zyrecx/noctalia-plugins/blob/3018710d9118389eae96754216f5030395ea8744/nothing-ear/PROTOCOL.md#L103",
    ),
    sent(
        kind::LISTENING_MODE_SET,
        "LISTENING_MODE_SET",
        "Set EQ preset 0xF01D",
        0xF01D,
        "https://github.com/arslanovngc/nada/blob/415eb848461126d9576febfbf8bd11ddcdc83b44/VERIFIED.md#L48",
    ),
    sent(
        kind::BASS_SET,
        "ENHANCED_BASS_SET",
        "Bass boost F051",
        0xF051,
        "https://github.com/marc-alexis-com/nothing-toolbox/blob/eaa27f1872b46c3b0fae73d0ec5f3d0f8a339180/docs/PROTOCOL.md#L119",
    ),
    sent(
        kind::LATENCY_SET,
        "LATENCY_SET",
        "Low latency F040",
        0xF040,
        "https://github.com/marc-alexis-com/nothing-toolbox/blob/eaa27f1872b46c3b0fae73d0ec5f3d0f8a339180/docs/PROTOCOL.md#L121",
    ),
    sent(
        kind::IN_EAR_SET,
        "IN_EAR_SET",
        "Extra features F004",
        0xF004,
        "https://github.com/marc-alexis-com/nothing-toolbox/blob/eaa27f1872b46c3b0fae73d0ec5f3d0f8a339180/docs/PROTOCOL.md#L123",
    ),
    sent(
        kind::SPATIAL_SET,
        "SPATIAL_AUDIO_SET",
        "SET_SPATIAL_AUDIO",
        0xF052,
        "https://github.com/LikelyLucid/nothing-headphone-cli/blob/e72aa20ddf476fb48a46984a0a52b2d113ab002d/src/nothing_cli/commands.py#L166",
    ),
    sent(
        kind::DUAL_SET,
        "DUAL_CONNECTION_SET",
        "Multipoint F01A",
        0xF01A,
        "https://github.com/marc-alexis-com/nothing-toolbox/blob/eaa27f1872b46c3b0fae73d0ec5f3d0f8a339180/docs/PROTOCOL.md#L122",
    ),
    sent_on(
        kind::CUSTOM_EQ_GET,
        "CUSTOM_EQ_GET",
        "Custom EQ (3 bands) C044",
        0xC044,
        "https://github.com/marc-alexis-com/nothing-toolbox/blob/eaa27f1872b46c3b0fae73d0ec5f3d0f8a339180/docs/PROTOCOL.md#L117",
        "2026-12-21",
    ),
    sent_on(
        kind::GESTURES_GET,
        "GESTURES_GET",
        "C018",
        0xC018,
        "https://github.com/marc-alexis-com/nothing-toolbox/blob/eaa27f1872b46c3b0fae73d0ec5f3d0f8a339180/docs/PROTOCOL.md#L147",
        "2026-12-21",
    ),
    sent_on(
        kind::DUAL_DEVICES_GET,
        "DUAL_CONNECTION_DEVICES_GET",
        "C028 <packet> paired devices",
        0xC028,
        "https://github.com/marc-alexis-com/nothing-toolbox/blob/eaa27f1872b46c3b0fae73d0ec5f3d0f8a339180/docs/PROTOCOL.md#L102",
        "2026-12-21",
    ),
    sent_on(
        kind::CUSTOM_EQ_SET,
        "CUSTOM_EQ_SET",
        "Custom EQ 0xF041",
        0xF041,
        "https://github.com/arslanovngc/nada/blob/415eb848461126d9576febfbf8bd11ddcdc83b44/VERIFIED.md#L51",
        "2026-12-21",
    ),
    sent_on(
        kind::GESTURES_SET,
        "GESTURES_SET",
        "Set gestures 0xF003",
        0xF003,
        "https://github.com/arslanovngc/nada/blob/415eb848461126d9576febfbf8bd11ddcdc83b44/VERIFIED.md#L55",
        "2026-12-21",
    ),
];

const fn never(id: u16, name: &'static str, what: &'static str) -> NeverSentRange {
    NeverSentRange {
        first: id,
        last: id,
        name,
        what,
    }
}

/// Command ids that must never be sent.
// derived-doc: LikelyLucid/nothing-headphone-cli `src/nothing_cli/commands.py` L123-284, commit
// e72aa20ddf476fb48a46984a0a52b2d113ab002d (MIT), read 2026-12-05. Its names and values come from
// the vendor app (Nothing X 3.6.0). The two ranges hold every id listed there in `F8xx` and `FCxx`
// and the unlisted ones between them.
pub const NEVER_SENT: &[NeverSentRange] = &[
    never(0xF002, "SET_FIND_DEVICE", "rings the buds"),
    never(
        0xF008,
        "SET_HIGH_VOLUME_GAIN_LEVEL",
        "raises the volume limit",
    ),
    never(
        0xF00A,
        "SET_UTC_TIME",
        "sets the device clock (owner ruling 3)",
    ),
    never(
        0xF00B,
        "SET_AUTO_POWER_OFF_TIME",
        "powers the device off after a time",
    ),
    never(
        0xF00E,
        "SET_NOISE_REDUCTION_CONFIGURATION",
        "noise cancelling tuning",
    ),
    never(0xF012, "SET_CALIBRATION", "calibration"),
    never(0xF013, "SET_CALIBRATION_FORCE", "calibration"),
    never(0xF014, "SET_LEAK_DETECT", "ear tip test tone"),
    never(
        0xF01B,
        "SET_CONNECT_DEVICE",
        "connects or disconnects a paired device",
    ),
    never(
        0xF01C,
        "SET_HIGH_QUALITY_AUDIO",
        "changes the codec and restarts the device",
    ),
    never(0xF03D, "SET_RESTORE_FACTORY_SETTING", "factory reset"),
    never(0xF044, "SET_OTA_FIND_NEW_VERSION", "firmware update"),
    never(0xF045, "SET_OTA_DOWNLOADED_NEW_VERSION", "firmware update"),
    never(0xF046, "SET_OTA_STOP_ERROR", "firmware update"),
    never(
        0xF066,
        "SET_DUAL_DEVICE_DELETE_ITEMS",
        "unpairs a paired device",
    ),
    never(0xF068, "SET_LONG_POWER_MODE", "restarts the device"),
    never(0xF06F, "SET_DCCALIB_TRIGGER", "calibration"),
    NeverSentRange {
        first: 0xF800,
        last: 0xF8FF,
        name: "FIRMWARE_*",
        what: "firmware update",
    },
    NeverSentRange {
        first: 0xFC00,
        last: 0xFCFF,
        name: "DEBUG_*, RECORDING_*, ALERT_TONE_*",
        what: "test modes, logs, recordings and file transfer",
    },
];

const NOISE_OFF: &str = "noise control is turned off for this model until it is checked on a real \
    device: the sources we have disagree on its commands";
const PERSONAL_OFF: &str = "personalised noise cancelling is turned off for this model until it is \
    checked on a real device: the sources we have disagree on whether it has it";
const EQ_OFF: &str = "the equalizer is turned off for this model until it is checked on a real \
    device: we have no second source for its command";
const BASS_OFF: &str = "enhanced bass is turned off for this model until it is checked on a real \
    device: the sources we have do not agree on its levels";
const BASS_READ_ONLY: &str = "enhanced bass can only be read on this model until it is checked on a \
    real device: the sources we have disagree on its levels";
const IN_EAR_OFF: &str = "in-ear detection is turned off for this model until it is checked on a \
    real device: the sources we have disagree on whether it has it";
const SPATIAL_OFF: &str = "spatial audio is turned off for this model until it is checked on a real \
    device: the sources we have do not agree on its command";
const MULTIPOINT_OFF: &str = "multipoint is turned off for this model until it is checked on a real \
    device: changing it may restart the device";
const DIRAC_OFF: &str = "the Dirac preset is turned off for this model until it is checked on a real \
    device: the sources we have disagree on its number";

const PRESET_OFF: &str = "this preset is turned off for this model until it is checked on a real \
    device: the sources we have disagree on its number";
const EQ_READ_ONLY: &str = "the equalizer can only be read on this model until it is checked on a \
    real device: the sources we have disagree on its command";
const LATENCY_READ_ONLY: &str = "low latency mode can only be read on this model until it is \
    checked on a real device: the sources we have disagree on its command";

const CUSTOM_EQ_READ_ONLY: &str = "the custom equalizer curve can only be read on this model until \
    it is checked on a real device: the sources we have disagree on its frequencies";
const GESTURES_READ_ONLY: &str = "gestures can only be read on this model until changing them is \
    checked on a real device";

const CUSTOM_EQ_UNCHECKED: &str = "the custom equalizer curve is not supported on this model yet: we \
    have not checked it there";
const GESTURES_UNCHECKED: &str = "gestures are not supported on this model yet: we have not checked \
    them there";
const PAIRED_UNCHECKED: &str = "the list of paired devices is not supported on this model yet: we have \
    not checked it there";
/// Why nothing but the battery and the firmware is read on [`EXTRA_MODELS`].
///
/// [`EXTRA_MODELS`]: crate::nothing::models::EXTRA_MODELS
pub(super) const NEW_MODEL: &str = "the settings of this model are not supported yet: we have no \
    checked source for its commands";
/// Why a value the model was never seen to take is refused.
pub(super) const VALUE_OFF: &str = "this value is not one that was checked on this model";

const fn off(
    model: u16,
    feature: Feature,
    reason: &'static str,
    others: &'static str,
) -> OffOnModel {
    OffOnModel {
        model,
        feature,
        others,
        reason,
    }
}

/// Features BudsLink lists for a model and we neither read nor write there, because a second
/// source disagrees on the bytes or on whether the model has it, or because no source but BudsLink
/// knows the model. Sources: docs/nothing-id-audit.md.
pub const OFF_ON_MODEL: &[OffOnModel] = &[
    off(
        0xB157,
        Feature::Noise,
        NOISE_OFF,
        "BudsLink: off 01, noise cancelling 04. ear-web: off 05, noise cancelling 01",
    ),
    off(
        0xB168,
        Feature::Noise,
        NOISE_OFF,
        "BudsLink: noise cancelling 04. ear-web and the vendor mask (49): 01",
    ),
    off(
        0xB193,
        Feature::Noise,
        NOISE_OFF,
        "No second source for this model; its BudsLink table has the 04 disputed on B168 and wrong on B185",
    ),
    off(
        0xB171,
        Feature::PersonalizedAnc,
        PERSONAL_OFF,
        "BudsLink lists it. The vendor config does not, and a real one does not answer C020 (SebastienDuruz/nothing-ear-linux)",
    ),
    off(
        0xB173,
        Feature::PersonalizedAnc,
        PERSONAL_OFF,
        "BudsLink lists it. The vendor config does not",
    ),
    off(
        0xB193,
        Feature::Eq,
        EQ_OFF,
        "No second source for this model",
    ),
    off(
        0xB175,
        Feature::Bass,
        BASS_OFF,
        "BudsLink lists five levels. The vendor config has no bass enhancement for it",
    ),
    off(
        0xB186,
        Feature::Bass,
        BASS_OFF,
        "BudsLink: twice the level (02, 04, 06). ear-web: 00, 05, 0A",
    ),
    off(
        0xB198,
        Feature::Bass,
        BASS_OFF,
        "As B186: the vendor config gives both bass type 3",
    ),
    off(
        0xB193,
        Feature::Bass,
        BASS_OFF,
        "No second source for this model; models next to it use bass type 3",
    ),
    off(
        0xB175,
        Feature::InEar,
        IN_EAR_OFF,
        "BudsLink lists it. The vendor config says the model has none",
    ),
    off(
        0xB164,
        Feature::Spatial,
        SPATIAL_OFF,
        "BudsLink: one byte. ear-web: two",
    ),
    off(
        0xB172,
        Feature::Spatial,
        SPATIAL_OFF,
        "BudsLink: one byte. ear-web: two; Gadgetbridge has none for it",
    ),
    off(
        0xB173,
        Feature::Spatial,
        SPATIAL_OFF,
        "BudsLink: one byte. ear-web: two",
    ),
    off(
        0xB187,
        Feature::Spatial,
        SPATIAL_OFF,
        "BudsLink: one byte. ear-web: two",
    ),
    off(
        0xB190,
        Feature::Spatial,
        SPATIAL_OFF,
        "BudsLink: one byte. ear-web: two",
    ),
    off(
        0xB193,
        Feature::Spatial,
        SPATIAL_OFF,
        "No second source for this model",
    ),
    off(
        0xB193,
        Feature::Multipoint,
        MULTIPOINT_OFF,
        "No second source says whether changing it restarts this model",
    ),
];

/// Equalizer presets whose number is disputed. Sources: docs/nothing-id-audit.md.
pub const OFF_PRESETS: &[OffPreset] = &[
    OffPreset {
        models: &[0xB179, 0xB187],
        presets: &[EqPreset::Dirac],
        others: "BudsLink and ear-web: 00. Gadgetbridge: 07. A capture settles 00 for B172 only",
        reason: DIRAC_OFF,
    },
    OffPreset {
        models: &[0xB168],
        presets: &[EqPreset::Dirac],
        others: "BudsLink: 00 is Dirac. something-x: 00 is Balanced",
        reason: DIRAC_OFF,
    },
    OffPreset {
        models: &[
            0xB157, 0xB162, 0xB163, 0xB164, 0xB171, 0xB173, 0xB174, 0xB181, 0xB183, 0xB186, 0xB190,
            0xB198,
        ],
        presets: &[EqPreset::Voice, EqPreset::MoreBass],
        others: "BudsLink: 01 voice, 03 more bass. something-x (and nothing-ear-linux for B171): \
            01 more bass, 03 voice. Real devices settle BudsLink's order for B155 and B170 only",
        reason: PRESET_OFF,
    },
];

/// Writes that go only to the models where a second source uses the two bytes we send.
pub const WRITES_BY_MODEL: &[WriteByModel] = &[
    WriteByModel {
        id: kind::EQ_SET,
        // derived-doc: noctalia-plugins PROTOCOL.md L168 (B155); nothing-ear-linux
        // equalizer.rs `encode` (B171); nothing-toolbox PROTOCOL.md L115 (B170, one byte).
        models: &[0xB155, 0xB170, 0xB171],
        others: "Two bytes on B155 and B171. One byte on a real B170 (nothing-toolbox) and in the \
            vendor app",
        reason: EQ_READ_ONLY,
    },
    WriteByModel {
        id: kind::LATENCY_SET,
        // derived-doc: noctalia-plugins PROTOCOL.md L242 (B155); nothing-ear-linux switches.rs
        // L67-69 (B171); nothing-toolbox PROTOCOL.md L121 (B170, one byte). One byte, set and read
        // back in ncr/omarchy-headphones docs/captures (commit a342576): nothing-ear-3.txt L84-94
        // (B173), nothing-headphone-pro.txt L75-85 (B175), nothing-cmf-buds-2.txt L68-79 (B179);
        // lucaciuc/NothingX PROTOCOL.md L106-108 (commit 95fddec, B184). Read 2026-12-21.
        models: &[0xB155, 0xB170, 0xB171, 0xB173, 0xB175, 0xB179, 0xB184],
        others: "Two bytes on B155 and B171. One byte on real B170, B173, B175, B179 and B184, in \
            Gadgetbridge and in the vendor app",
        reason: LATENCY_READ_ONLY,
    },
    WriteByModel {
        id: kind::CUSTOM_EQ_SET,
        // derived-doc: noctalia-plugins PROTOCOL.md L420-429 (B155, written and read back); nada
        // crates/protocol/src/command.rs L383-413 (B172, eight captured writes).
        models: &[0xB155, 0xB172],
        others: "The frequencies differ by model. B170: nothing-toolbox read 6900 Hz back, the \
            vendor config says 3500",
        reason: CUSTOM_EQ_READ_ONLY,
    },
    WriteByModel {
        id: kind::GESTURES_SET,
        // derived-doc: nothing-toolbox PROTOCOL.md L145-162 (B170, written and read back); nada
        // VERIFIED.md L55 (B172, captured).
        models: &[0xB170, 0xB172],
        others: "noctalia-plugins read the table on a B155 and never wrote it",
        reason: GESTURES_READ_ONLY,
    },
];

/// Writes that are off on one model, where its sources disagree on the values. It is still read.
pub const WRITES_OFF: &[WriteOff] = &[WriteOff {
    model: 0xB185,
    id: kind::BASS_SET,
    // derived-doc, read 2026-12-21, each run on real buds: abhinavbahadursingh/cmfBuds2
    // `Payloads.kt` L218 (commit 9772e36, firmware 1.0.1.60); goesbyabhi/cmf_buds_control
    // `README.md` (commit a0b81ea); howsillyistoosilly/nothingBluetooth (commit 6896903). All read
    // the first byte as 01 on and 00 off; no level byte means the same level in the three.
    others: "BudsLink and cmfBuds2: twice the level. cmf_buds_control: 00, 05, 0A. \
        nothingBluetooth: the level itself",
    reason: BASS_READ_ONLY,
}];

/// Features read only on the models where a real reply shows the layout.
pub const READS_BY_MODEL: &[ReadByModel] = &[
    ReadByModel {
        feature: Feature::CustomEq,
        // derived-doc: noctalia-plugins PROTOCOL.md L420-429 (B155); nothing-toolbox PROTOCOL.md
        // L117 (B170); nada VERIFIED.md L51 (B172).
        models: &[0xB155, 0xB170, 0xB172],
        others: "nothing-ear-linux read a B171 (3500 Hz, where ear-web has 3400). Left out until a new \
            recording of a B171's connection can cover the request",
        reason: CUSTOM_EQ_UNCHECKED,
    },
    ReadByModel {
        feature: Feature::Gestures,
        // derived-doc: noctalia-plugins PROTOCOL.md L217-222 (B155); nothing-toolbox PROTOCOL.md
        // L145-162 (B170); nada VERIFIED.md L54 (B172).
        models: &[0xB155, 0xB170, 0xB172],
        others: "nothing-ear-linux read a B171. Left out until a new recording of a B171's connection \
            can cover the request",
        reason: GESTURES_UNCHECKED,
    },
    ReadByModel {
        feature: Feature::PairedDevices,
        // derived-doc: nothing-toolbox PROTOCOL.md L102 (B170); nada VERIFIED.md L66 (B172).
        models: &[0xB170, 0xB172],
        others: "No reply from another model; the two we have already differ on the flags",
        reason: PAIRED_UNCHECKED,
    },
];

/// Writes a model takes as one byte, where the others take that byte and a zero.
// derived-doc: nothing-toolbox PROTOCOL.md L115 (`F010 [p]`) and L121 (`F040 [s]`), confirmed on a
// B170, commit eaa27f1; the vendor app sends the same (chukfinley/nada, commit 4e7b1a7); read
// 2026-12-21. The captures of the four other models are at `WRITES_BY_MODEL`; the vendor app is the
// second source (LikelyLucid/nothing-headphone-cli commands.py, chukfinley/nada docs/PROTOCOL.md L55).
pub const ONE_BYTE: &[(u16, u16)] = &[
    (0xB170, kind::EQ_SET),
    (0xB170, kind::LATENCY_SET),
    (0xB173, kind::LATENCY_SET),
    (0xB175, kind::LATENCY_SET),
    (0xB179, kind::LATENCY_SET),
    (0xB184, kind::LATENCY_SET),
];
