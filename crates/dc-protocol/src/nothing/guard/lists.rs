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
    // The timed power off rests on the maker's app alone (H2); opened by the owner on 2027-01-02. PairFree 67877f47.
    sent_on(
        kind::POWER_OFF_GET,
        "not in BudsLink",
        "GET_AUTO_POWER_OFF_TIME (Nothing X NtEarPowerTime)",
        0xC011,
        "https://github.com/Omega-Destroyer/PairFree/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/docs/nothing/PROTOCOL.md#L313",
        "2027-01-02",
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
    sent_on(
        kind::POWER_OFF_SET,
        "not in BudsLink",
        "SET_AUTO_POWER_OFF_TIME (Nothing X NtEarPowerTime)",
        0xF00B,
        "https://github.com/Omega-Destroyer/PairFree/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/docs/nothing/PROTOCOL.md#L313",
        "2027-01-02",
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

/// Why a feature is neither read nor changed on a model; the technical reason is over each use.
const NOT_SHOWN: &str = "not confirmed on this model yet, so Device Center does not show it";
/// Why a feature is read and not changed on a model.
const ONLY_SHOWN: &str = "not confirmed on this model yet, so Device Center only shows it";
/// Why one choice is not offered on a model.
const NOT_SET: &str = "not confirmed on this model yet, so Device Center does not set it";

// The sources disagree on its commands.
const NOISE_OFF: &str = NOT_SHOWN;
// The sources disagree on whether the model has it.
const PERSONAL_OFF: &str = NOT_SHOWN;
// The sources do not agree on its levels.
const BASS_OFF: &str = NOT_SHOWN;
// The sources disagree on its levels.
const BASS_READ_ONLY: &str = ONLY_SHOWN;
// The sources disagree on whether the model has it.
const IN_EAR_OFF: &str = NOT_SHOWN;
// The sources do not agree on its command.
const SPATIAL_OFF: &str = NOT_SHOWN;
// The sources disagree on the preset's number.
const DIRAC_OFF: &str = NOT_SET;

// The sources disagree on its command.
const EQ_READ_ONLY: &str = ONLY_SHOWN;
// The sources disagree on its command.
const LATENCY_READ_ONLY: &str = ONLY_SHOWN;

// The sources disagree on its frequencies.
const CUSTOM_EQ_READ_ONLY: &str = ONLY_SHOWN;
// Changing them was not checked on a real device.
const GESTURES_READ_ONLY: &str = ONLY_SHOWN;

// Not checked on the model.
const CUSTOM_EQ_UNCHECKED: &str = NOT_SHOWN;
// Not checked on the model.
const GESTURES_UNCHECKED: &str = NOT_SHOWN;
// Not checked on the model.
const PAIRED_UNCHECKED: &str = NOT_SHOWN;
/// Why a setting is not changed on a model that came after upstream's list, when nothing in [`super::RESTS_ON`] opens it.
pub(super) const NEW_MODEL: &str = ONLY_SHOWN;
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
        // A real one answers with one byte, and ezvk/nadamas (4b3b3d95, `features.py` L64-73) says that a pair written there is
        // acknowledged and ignored; FizzyGS/cmf-buds-control (b0e6ff2e) and the vendor app write two. Read 2026-12-25.
        "BudsLink and nadamas: one byte. ear-web and the vendor app: two; Gadgetbridge has none for it",
    ),
    off(
        0xB193,
        Feature::Spatial,
        SPATIAL_OFF,
        "BudsLink: one byte, and a real pair answers with one (PairFree `B193_1.0.1.69_0.24.2.txt`). kbmod/earlink: two",
    ),
    off(
        0xB189,
        Feature::Spatial,
        SPATIAL_OFF,
        "The maker's list has it. Its app writes one byte (shu-vro/openbuds) or two (lucaciuc/NothingX), and no real one is on record",
    ),
    off(
        0xB189,
        Feature::Bass,
        BASS_OFF,
        "The maker's list has it, with another scale (type 3), and the app's own code does not settle the level byte",
    ),
    off(
        0xB192,
        Feature::Spatial,
        SPATIAL_OFF,
        "The maker's list has three choices (off, on, on with head tracking); the switch has two and would lose the third",
    ),
];

/// Equalizer presets whose number is disputed. Sources: docs/nothing-id-audit.md.
// Until 2026-12-25 Voice (01) and More bass (03) were here for twelve models, and Dirac (00) for B168, B179 and B187. The vendor
// app itself sends `F010 03 00` for More bass and `F010 01 00` for Voice (Omega-Destroyer/PairFree 629c1344,
// `data/nothing/emulator_vectors.json` L36-L58, `docs/nothing/PROTOCOL.md` L146: the other order is that of its screen), as BudsLink has it. Dirac is 0 in its
// own list (the same file, L312) and in BudsLink; read back as 00 on a B179 (usamabinshahid97/cmf-companion 817e0274,
// `Protocol.swift` L113) and in an answer of a B187 (Abberate/nothing-x-app-macos 693163a9, `message.rs` L597, L656).
pub const OFF_PRESETS: &[OffPreset] = &[OffPreset {
    // The CMF Clip Pro (B189) too: its maker brought it out with the same app version, and nobody has read its presets.
    models: &[0xB193, 0xB189],
    presets: &[EqPreset::Dirac, EqPreset::Custom],
    others: "06: BudsLink has it as the custom preset, a real pair said it while the vendor app showed Immersion Boost \
            (kbmod/earlink README, commit 2748530). 00: BudsLink alone",
    reason: DIRAC_OFF,
}];

/// Writes that go only to the models where a second source uses the two bytes we send.
pub const WRITES_BY_MODEL: &[WriteByModel] = &[
    WriteByModel {
        id: kind::EQ_SET,
        // derived-doc: noctalia-plugins PROTOCOL.md L168 (B155); nothing-ear-linux
        // equalizer.rs `encode` (B171); nothing-toolbox PROTOCOL.md L115 (B170, one byte).
        // Read 2026-12-25, two bytes on real ones: B162, Louis15c/eartray `docs/PROTOCOL.md` L434, L465 (194c9384); B181,
        // Shaykhy/NothingBar `PROTOCOL.md` L3, L36 (3dada21c). The others: BudsLink's file for the model, and the vendor app, which
        // sends two bytes (PairFree 629c1344 `emulator_vectors.json` L36-L58) and lists presets for each (`devices.json`, `eq_presets`).
        // Not B190: a real one took one byte (ezvk/nadamas 4b3b3d95, `protocol.py` L52).
        models: &[
            0xB155, 0xB157, 0xB162, 0xB163, 0xB164, 0xB170, 0xB171, 0xB173, 0xB174, 0xB181, 0xB183,
            0xB186, 0xB198,
        ],
        others: "Two bytes on B155, B162, B171 and B181, in BudsLink and from the vendor app. One byte on a real B170 \
            (nothing-toolbox) and a real B190 (nadamas)",
        reason: EQ_READ_ONLY,
    },
    WriteByModel {
        id: kind::LATENCY_SET,
        // derived-doc: noctalia-plugins PROTOCOL.md L242 (B155); nothing-ear-linux switches.rs
        // L67-69 (B171); nothing-toolbox PROTOCOL.md L121 (B170, one byte). One byte, set and read
        // back in ncr/omarchy-headphones docs/captures (commit a342576): nothing-ear-3.txt L84-94
        // (B173), nothing-headphone-pro.txt L75-85 (B175), nothing-cmf-buds-2.txt L68-79 (B179);
        // lucaciuc/NothingX PROTOCOL.md L106-108 (commit 95fddec, B184). Read 2026-12-21.
        // Read 2026-12-24, two bytes: B185, abhinavbahadursingh/cmfBuds2 `Payloads.kt` L221 (commit 9772e36) and FRSRD/BudsControl
        // `src/app/capabilities.rs` L20-31 (commit 85150a0), both on real pairs; B168, YTArmen/cmf-buds-linux `README.md` L131-141
        // (commit 1e4dc03, real) and BudsLink; B193, kbmod/earlink `protocol.py` L398 (commit 2748530, real) and BudsLink. One byte: B174, the vendor
        // app itself, recorded: Omega-Destroyer/PairFree `data/nothing/reports/B174_1.0.1.28.txt` L140-142 (commit 629c1344).
        // Read 2026-12-25. Two bytes, real: B162, Louis15c/eartray `docs/PROTOCOL.md` L467 (194c9384), and BudsLink; B181,
        // Shaykhy/NothingBar `PROTOCOL.md` L3, L37 (3dada21c), and BudsLink. One byte: B190, ezvk/nadamas `features.py` L134-145
        // (4b3b3d95, the delay measured) and the vendor app (PairFree 629c1344 `docs/nothing/PROTOCOL.md` L180).
        models: &[
            0xB155, 0xB162, 0xB168, 0xB170, 0xB171, 0xB173, 0xB174, 0xB175, 0xB179, 0xB181, 0xB184,
            0xB185, 0xB190, 0xB193,
        ],
        others: "Two bytes on B155, B162, B168, B171, B181, B185 and B193. One byte on real B170, B173, B174, B175, B179, \
            B184 and B190, in Gadgetbridge and in the vendor app",
        reason: LATENCY_READ_ONLY,
    },
    WriteByModel {
        id: kind::CUSTOM_EQ_SET,
        // derived-doc: noctalia-plugins PROTOCOL.md L420-429 (B155, written and read back); nada
        // crates/protocol/src/command.rs L383-413 (B172, eight captured writes).
        // Read 2026-12-25: B175, six writes of the vendor app, recorded (vishnu-v-a/CMF-Headphones-Companion 79f88d98
        // `tests/fixtures/eq-capture-packets.json` L7-L14), and Garlics07/Nothing-Headphones afe76a41 `protocol.py` L64-L73, on a
        // real one; B185, FRSRD/BudsControl 85150a0e `src/app/commands.rs` L62-L75, `README.md` L138, on a real one, and the
        // vendor's list (PairFree `devices.json`). Not B184: its two owners' programs (lucaciuc/NothingX 95fddeca
        // `SimpleEq.cs`, WorkingRobot/buds-tray da48332e `src/protocol.rs` L479-L488) send 44 bytes, not 53, and disagree
        // on the overall gain.
        models: &[0xB155, 0xB172, 0xB175, 0xB185],
        others: "The frequencies differ by model. B184: 44 or 53 bytes. B170: nothing-toolbox read 6900 Hz back, the \
            vendor config says 3500",
        reason: CUSTOM_EQ_READ_ONLY,
    },
    WriteByModel {
        id: kind::GESTURES_SET,
        // derived-doc: nothing-toolbox PROTOCOL.md L145-162 (B170, written and read back); nada
        // VERIFIED.md L55 (B172, captured).
        // Read 2026-12-24: B174, four writes of the vendor app, recorded (Omega-Destroyer/PairFree `data/nothing/reports/B174_1.0.1.28.txt`
        // L112-130, commit 629c1344), and BudsLink `NothingEarOpen.js`; B193, kbmod/earlink `protocol.py` L380-392 and `session.py` (commit
        // 2748530, on a real pair), BudsLink `CMFBudsNeo.js` (from an owner) and the vendor's list in PairFree.
        // Read 2026-12-25, each with the vendor's list for the model (PairFree 629c1344 `devices.json`) and written to a real one
        // and read back: B162, Louis15c/eartray `docs/PROTOCOL.md` L265-L266, L460 (194c9384); B173, oneydef/EarA-linux issue 29
        // ("Verified SET ... gestures 0x03") with its two logs; B175, Kaizeur-io/simple-nothing-macos `docs/protocol.md` L81, L97
        // (617d3ff8); B179, usamabinshahid97/cmf-companion `README.md` L82, `Protocol.swift` L125-L134, L185 (817e0274);
        // B184, lucaciuc/NothingX `PROTOCOL.md` L125-L135 (95fddeca); B185, abhinavbahadursingh/cmfBuds2
        // `docs/CMF_Buds_2a_app_build_brief.md` L98, L110-L125 (9772e36b); B187, VesselWave/nothing-x `docs/investigation.md`
        // L113, L119 (f16f157a: the changed presses did what they were changed to).
        models: &[
            0xB162, 0xB170, 0xB172, 0xB173, 0xB174, 0xB175, 0xB179, 0xB184, 0xB185, 0xB187, 0xB193,
        ],
        others: "B190: a real one keeps the \
            change, reads it back and goes on doing the old thing (nadamas)",
        reason: GESTURES_READ_ONLY,
    },
];

/// Writes that are off on one model, where its sources disagree on the values. It is still read.
pub const WRITES_OFF: &[WriteOff] = &[WriteOff {
    model: 0xB193,
    id: kind::BASS_SET,
    // derived-doc, read 2026-12-24: a real pair answered `00 05` (Omega-Destroyer/PairFree
    // `data/nothing/reports/B193_1.0.1.69_0.24.2.txt`, commit 629c1344), which is no level times two.
    others: "BudsLink and kbmod/earlink: twice the level. The vendor's list: bass type 3, 05 and 0A",
    reason: BASS_READ_ONLY,
}];

/// Features read only on the models where a real reply shows the layout.
pub const READS_BY_MODEL: &[ReadByModel] = &[
    ReadByModel {
        feature: Feature::CustomEq,
        // derived-doc: noctalia-plugins PROTOCOL.md L420-429 (B155); nothing-toolbox PROTOCOL.md
        // L117 (B170); nada VERIFIED.md L51 (B172); two answers of a real B185 in Omega-Destroyer/PairFree
        // `data/nothing/reports/` (commit 629c1344, read 2026-12-24). Not B193: a real one has half decibels.
        // B175: the sources at `WRITES_BY_MODEL`; B184: the two owners' programs named there. Both read it back.
        models: &[0xB155, 0xB170, 0xB172, 0xB175, 0xB184, 0xB185],
        others: "nothing-ear-linux read a B171 (3500 Hz, where ear-web has 3400). Left out until a new \
            recording of a B171's connection can cover the request",
        reason: CUSTOM_EQ_UNCHECKED,
    },
    ReadByModel {
        feature: Feature::Gestures,
        // derived-doc: noctalia-plugins PROTOCOL.md L217-222 (B155); nothing-toolbox PROTOCOL.md
        // L145-162 (B170); nada VERIFIED.md L54 (B172); answers of real B174, B185 and B193 in
        // Omega-Destroyer/PairFree `data/nothing/reports/` (commit 629c1344, read 2026-12-24).
        // The rest: the sources at `WRITES_BY_MODEL`, which read it back.
        models: &[
            0xB155, 0xB162, 0xB170, 0xB172, 0xB173, 0xB174, 0xB175, 0xB179, 0xB184, 0xB185, 0xB187,
            0xB193,
        ],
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
    (0xB174, kind::LATENCY_SET),
    (0xB175, kind::LATENCY_SET),
    (0xB179, kind::LATENCY_SET),
    (0xB184, kind::LATENCY_SET),
    (0xB190, kind::LATENCY_SET),
    // chukfinley/nada (4e7b1a7, `docs/PROTOCOL.md` L103-109) writes one byte to it; the others take two, `01 00` and `00 00`:
    // B173 and B179, DaanHessen/earctl `src/models.rs` L95-L100, `src/types.rs` L186-L192 (e31159c7, heard on a B173);
    // B179 also usamabinshahid97/cmf-companion; B190, ezvk/nadamas `README.md` L93, `features.py` L64-L80 (4b3b3d95, heard); and the
    // vendor app (lucaciuc/NothingX 95fddeca `PROTOCOL.md` L93-L98). The B179 got one byte until 2026-12-25.
    (0xB184, kind::SPATIAL_SET),
    // `RESTS_ON`.
    (0xB187, kind::SPATIAL_SET),
    (0xB157, kind::LATENCY_SET),
    (0xB163, kind::LATENCY_SET),
    (0xB164, kind::LATENCY_SET),
    (0xB172, kind::LATENCY_SET),
    (0xB183, kind::LATENCY_SET),
    (0xB186, kind::LATENCY_SET),
    (0xB187, kind::LATENCY_SET),
    (0xB189, kind::LATENCY_SET),
    (0xB192, kind::LATENCY_SET),
    (0xB198, kind::LATENCY_SET),
];

/// The settings that can be changed on the model `id` though no real one of it was seen to take the change. Words for a sentence.
#[must_use]
pub fn not_tried(id: u16) -> &'static [&'static str] {
    match id {
        0xB155 => &["gestures of the right earbud"],
        0xB157 | 0xB163 => &["equalizer presets", "low latency", "gestures"],
        0xB164 => &["equalizer presets", "low latency"],
        0xB168 => &["the Dirac preset"],
        0xB172 => &["low latency"],
        0xB173 => &["equalizer presets"],
        0xB174 => &["equalizer presets", "multipoint"],
        0xB179 => &["in-ear detection"],
        0xB181 => &["in-ear detection", "gestures"],
        0xB183 | 0xB186 | 0xB198 => &[
            "equalizer presets",
            "low latency",
            "your own curve",
            "gestures",
        ],
        0xB187 => &["low latency", "your own curve"],
        0xB189 => &["equalizer presets", "low latency", "multipoint", "gestures"],
        0xB192 => &[
            "noise control",
            "equalizer presets",
            "your own curve",
            "in-ear detection",
            "low latency",
            "multipoint",
            "gestures",
        ],
        _ => &[],
    }
}
