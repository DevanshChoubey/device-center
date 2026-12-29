// derived-upstream (SENT_IDS): BudsLink galaxyBudsConfig.js `GalaxyBudsMsgIds`, commit
// c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5, cross-checked against GalaxyBudsClient (see
// docs/galaxy-id-audit.md). derived-doc (OTHER_SENT_IDS, NEVER_SENT_IDS): see each list.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The wire guard: which message ids this app may send, and which it must never send.
//!
//! The lists are checked in production, not only in tests: [`super::messages::Request::frame`]
//! refuses an id that is not in [`SENT_IDS`], [`OTHER_SENT_IDS`] or [`OFFICIAL_SENT_IDS`], and [`super::frame::encode`] refuses an id in
//! [`NEVER_SENT_IDS`]. In v0.1.3 an id taken from BudsLink for the equalizer (0x56) was Samsung's
//! RF test command and renamed and disconnected real earbuds.

use crate::wire::Source;

/// One message id we deliberately send: its BudsLink name and the second source that agrees on
/// the same value (rule "Wire safety": no id is sent on one source alone).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SentId {
    /// The id.
    pub id: u8,
    /// BudsLink's name for it (`GalaxyBudsMsgIds`, `galaxyBudsConfig.js`, first source).
    pub budslink: &'static str,
    /// The second source.
    pub second: Source,
}

const fn gbc(id: u8, budslink: &'static str, name: &'static str, value: u16) -> SentId {
    SentId {
        id,
        budslink,
        second: Source::GalaxyBudsClient { name, value },
    }
}

/// Message ids we deliberately send, each with its BudsLink name (`GalaxyBudsMsgIds`,
/// `galaxyBudsConfig.js:82-112`) and its `GalaxyBudsClient` name and value (`MsgIds`,
/// `SppMessageEnums.cs`, commit da9da27, read 2026-12-01, decimal values). Adding an id here is a
/// safety decision: it needs a second source or a hardware capture (`docs/galaxy-id-audit.md`).
pub const SENT_IDS: [SentId; 19] = [
    gbc(
        0x61,
        "EXTENDED_STATUS_UPDATED",
        "EXTENDED_STATUS_UPDATED",
        97,
    ),
    gbc(0x88, "MANAGER_INFO", "MANAGER_INFO", 136),
    gbc(0x78, "NOISE_CONTROLS", "NOISE_CONTROLS", 120),
    gbc(0x84, "AMBIENT_VOLUME", "AMBIENT_VOLUME", 132),
    gbc(0x83, "NOISE_REDUCTION_LEVEL", "NOISE_REDUCTION_LEVEL", 131),
    gbc(0x90, "LOCK_TOUCHPAD", "LOCK_TOUCHPAD", 144),
    gbc(0x92, "SET_TOUCHPAD_OPTION", "SET_TOUCHPAD_OPTION", 146),
    gbc(
        0x79,
        "SET_TOUCH_AND_HOLD_NOISE_CONTROLS",
        "SET_TOUCH_AND_HOLD_NOISE_CONTROLS",
        121,
    ),
    gbc(
        0x7A,
        "SET_DETECT_CONVERSATIONS",
        "SET_DETECT_CONVERSATIONS",
        122,
    ),
    gbc(
        0x7B,
        "SET_DETECT_CONVERSATIONS_DURATION",
        "SET_DETECT_CONVERSATIONS_DURATION",
        123,
    ),
    // Stereo balance: BudsLink's use of the id; both upstreams name it SET_HEARING_ENHANCEMENTS.
    gbc(
        0x8F,
        "SET_HEARING_ENHANCEMENTS",
        "SET_HEARING_ENHANCEMENTS",
        143,
    ),
    gbc(0x8B, "SET_SIDETONE", "SET_SIDETONE", 139),
    gbc(
        0x6F,
        "SET_ANC_WITH_ONE_EARBUD",
        "SET_ANC_WITH_ONE_EARBUD",
        111,
    ),
    gbc(0x95, "OUTSIDE_DOUBLE_TAP", "OUTSIDE_DOUBLE_TAP", 149),
    gbc(
        0x82,
        "CUSTOMIZE_AMBIENT_SOUND",
        "CUSTOMIZE_AMBIENT_SOUND",
        130,
    ),
    // The next two are the on/off forms of noise control for the Buds, Buds+ (0x80) and Buds Live
    // (0x98). BudsLink: `galaxyBudsConfig.js:93` (`SET_AMBIENT_MODE: 0x80`) and `:105`
    // (`SET_NOISE_REDUCTION: 0x98`). Second source: GalaxyBudsClient is not on disk, so the name
    // and value are read from PairFree (`sources/PairFree`, commit 46e760b)
    // `data/samsung/messages.json:37` (`set_ambient_mode`, `"number": 128`) and `:56`
    // (`set_noise_reduction`, `"number": 152`), whose `source` block says its names and decimal
    // numbers are GalaxyBudsClient's (`SppMessageEnums.cs`, PairFree cites commit 754b6fd, not
    // da9da27 as above); the names below are PairFree's ids in upper case. Read 2026-12-18.
    // `docs/samsung/PROTOCOL.md:201-202` (section 8) gives the same two ids and values (`1 on,
    // 0 off`). Neither id is on `NEVER_SENT_IDS`.
    gbc(0x80, "SET_AMBIENT_MODE", "SET_AMBIENT_MODE", 128),
    gbc(0x98, "SET_NOISE_REDUCTION", "SET_NOISE_REDUCTION", 152),
    // Find my earbuds, both with an empty payload. Off `NEVER_SENT_IDS` since 2026-12-21: a start is
    // sent only after a confirmation (rule A4), and only to the models `messages/find.rs` lists.
    // BudsLink a7fce99: `galaxyBudsConfig.js:108-109`, `galaxyBudsSocket.js:889-899`.
    // GalaxyBudsClient 9896f5e: `SppMessageEnums.cs:190-191`, `FindMyBudsPageViewModel.cs:39-53`.
    // BudsLink's Galaxy table is partly taken from GalaxyBudsClient, so a third client was read,
    // which names no other: Gadgetbridge a0948ee `GalaxyBudsProtocol.java:68-69`, `:321-324`
    // (0xa0 and 0xa1, no payload). docs/galaxy-id-audit.md, section "Find my earbuds".
    gbc(0xA0, "FIND_MY_EARBUDS_START", "FIND_MY_EARBUDS_START", 160),
    gbc(0xA1, "FIND_MY_EARBUDS_STOP", "FIND_MY_EARBUDS_STOP", 161),
];

/// One message id we send that BudsLink does not have for this use, or has under another value: two
/// other sources that agree on the value, and why it is safe to send.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OtherSentId {
    /// The id.
    pub id: u8,
    /// Its name in the second source.
    pub name: &'static str,
    /// The second source: `GalaxyBudsClient` or a capture.
    pub second: Source,
    /// The third source, independent of the second.
    pub third: Source,
    /// Why sending it is safe.
    pub why: &'static str,
}

/// Message ids we send that BudsLink does not have for this use. Each needs two sources besides
/// BudsLink that agree on the value, one of them `GalaxyBudsClient` or a capture
/// (`docs/galaxy-id-audit.md`).
///
/// The equalizer is here because BudsLink's id for it, 0x56, is the RF test command: BudsLink is not
/// a source for 0x86. The id alone lets no model through: `messages/send_gate.rs` `equalizer` lists
/// the models the write is shown to work on.
// derived-doc: timschneeb/GalaxyBudsClient, `GalaxyBudsClient/Message/SppMessageEnums.cs:68`
// (`DEBUG_GET_ALL_DATA = 38`) and `Interface/ViewModels/Pages/HomePageViewModel.cs:31-46` (sent
// on every connect, every 12 s and after each status update), commit
// 591e7243a676065677c948d85ba343ebeaeeb2a6; vedatkilic/galaxy-buds-mac (Budsy),
// `Sources/Bluetooth/MessageId.swift:7` (`debugGetAllData = 38`) and `BluetoothManager.swift:875`
// (sent for the About screen), commit c2b4ebb50638daa320a05261831a57be6744d37e; both read
// 2026-12-09.
// derived-doc (0x86): GalaxyBudsClient `SppMessageEnums.cs:164` (`EQUALIZER = 134`) and
// `Encoder/SetEqualizerEncoder.cs:17-36`, commit 9896f5eac3bee0a45e4e29f1fceb265dce0935f7, read
// 2026-12-21. observed (0x86): the two files in `galaxy/captures`, real Galaxy Buds2 and Buds4 Pro.
//
// 0x85, low latency (read 2026-12-21). BudsLink knows the id only as the 2019 Buds' voice focus
// (`LegacyMsgIds.AMBIENT_VOICE_FOCUS`, galaxyBudsConfig.js:117, a7fce99), so it is no source here.
// Second: GalaxyBudsClient commit 9896f5e, `SppMessageEnums.cs:163` (`ADJUST_SOUND_SYNC = 133`),
// written as one boolean byte in `AdvancedPageViewModel.cs:104-105`. Third: PairFree commit 0ebba78,
// `docs/samsung/PROTOCOL.md:410-422`: Samsung's own app of each model "writes message 133 with 1 or
// 0". PairFree's name and number in messages.json come from GalaxyBudsClient; that section does
// not: it was read from the Samsung apps, which GalaxyBudsClient's lists do not match model for model.
pub const OTHER_SENT_IDS: [OtherSentId; 3] = [
    OtherSentId {
        id: 0x26,
        name: "DEBUG_GET_ALL_DATA",
        second: Source::GalaxyBudsClient {
            name: "DEBUG_GET_ALL_DATA",
            value: 38,
        },
        third: Source::Command {
            name: "debugGetAllData = 38",
            id: 38,
            url: "https://github.com/vedatkilic/galaxy-buds-mac/blob/c2b4ebb50638daa320a05261831a57be6744d37e/Sources/Bluetooth/MessageId.swift#L7",
            date: "2026-12-09",
        },
        why: "a read with an empty payload: both clients send it as an ordinary request on connect; \
          the reply carries the firmware version (and the earbuds' addresses, which we drop)",
    },
    OtherSentId {
        id: 0x85,
        name: "ADJUST_SOUND_SYNC",
        second: Source::GalaxyBudsClient {
            name: "ADJUST_SOUND_SYNC",
            value: 133,
        },
        third: Source::Command {
            name: "Gaming mode: message 133 with 1 or 0 (Samsung's own apps)",
            id: 133,
            url: "https://github.com/Omega-Destroyer/PairFree/blob/0ebba7871fb916dfbd3cf61c94c54fe7cfde4951/docs/samsung/PROTOCOL.md#L410",
            date: "2026-12-21",
        },
        why: "a reversible on/off setting, one byte, that the earbuds keep and report in their status; \
              never sent to the 2019 Buds, where the id is the voice focus",
    },
    OtherSentId {
        id: 0x86,
        name: "EQUALIZER",
        second: Source::GalaxyBudsClient {
            name: "EQUALIZER",
            value: 134,
        },
        third: Source::Observed {
            capture: "crates/dc-protocol/src/galaxy/captures/buds2_equalizer.txt",
        },
        why: "a preset number, 0 to 5: real Galaxy Buds2 and Buds4 Pro answered each one with an \
          acknowledgement that names it, and it is undone by sending another",
    },
];

/// Message ids we send because Samsung's own app sends them or a real pair was seen to take them (the owner's rule of 2026-12-25). The id
/// alone lets no model through: `messages/more.rs` `BASES` has the models, each with its place in the app that covers it.
pub const OFFICIAL_SENT_IDS: [(u8, &str); 9] = [
    // seen on a real Buds2 Pro (`BudsSwitch`), not only in the app
    (0x48, "clearer calls, 1 or 0"),
    (0x69, "ask for the equalizer curves, no payload"),
    (0x6A, "voice boost and even volume, 1 or 0 each"),
    (0x6C, "pause when an earbud is taken out, 1 or 0"),
    (0x6E, "calls in the earbuds when worn, 0 on and 1 off"),
    (0x89, "the own equalizer curve, nine gains of -10 to 10"),
    (0xD9, "adaptive volume, 1 or 0"),
    // 2 and 4 drive a measurement with sounds in the ear on the Buds3 Pro (openbuds L195): never sent, and no model of it is
    // in `BASES`.
    (0xDA, "sound fitted to the ear, 1 or 0"),
    (0xDE, "siren detection, 1 or 0"),
];

/// Message ids that must never be sent: test, power, reset, factory, debug, log, firmware-update,
/// ringing earbuds that are worn, and similar. Values and names are copied exactly.
// derived-doc: timschneeb/GalaxyBudsClient, `GalaxyBudsClient/Message/SppMessageEnums.cs`
// (`MsgIds`, decimal values written here in hex) and `GalaxyBudsClient/Message/HiddenCmds.cs`
// (`HiddenCmds.Commands`), commit da9da2783f865b97c560e78c5153bc0228c72674, read 2026-12-01.
pub const NEVER_SENT_IDS: &[(u8, &str)] = &[
    (15, "HOT_COMMAND_MANAGE"),
    (16, "SET_MODE_CHANGE"),
    (18, "HIDDEN_CMD_MODE"),
    (19, "HIDDEN_CMD_DATA"),
    (21, "HIDDEN_FACTORYINFO_MODE1"),
    (22, "HIDDEN_FACTORYINFO_MODE2"),
    (23, "HIDDEN_FACTORYINFO_MODE3"),
    (32, "SET_DEBUG_MODE"),
    (33, "DEBUG_MODE_LOG"),
    (34, "DEBUG_SKU"),
    (36, "DEBUG_GET_VERSION"),
    // 38 (DEBUG_GET_ALL_DATA) is not here: it is a read, sent on every connect by both clients
    // (see `OTHER_SENT_IDS`).
    (39, "UNKNOWN_39"), // upstream comment: Buds+ disconnects device
    (40, "DEBUG_BUILD_INFO"),
    (41, "DEBUG_SERIAL_NUMBER"),
    (42, "ACC_SENSOR_LOGGING"),
    (48, "LOG_COREDUMP_COMMIT_SUICIDE"),
    (49, "LOG_COREDUMP_DATA_SIZE"),
    (50, "LOG_COREDUMP_DATA"),
    (51, "LOG_COREDUMP_COMPLETE"),
    (52, "LOG_TRACE_START"),
    (53, "LOG_TRACE_DATA"),
    (54, "LOG_TRACE_COMPLETE"),
    (55, "LOG_TRACE_ROLE_SWITCH"),
    (56, "LOG_COREDUMP_DATA_DONE"),
    (57, "LOG_TRACE_DATA_DONE"),
    (58, "LOG_SESSION_OPEN"),
    (59, "LOG_SESSION_CLOSE"),
    (60, "LOG_GET_CONFIG"),
    (61, "LOG_SET_CONFIG"),
    (67, "WRITE_PROPERTY"),
    (74, "AGING_TEST_REPORT"),
    (75, "ACT_TEST_CMD"),
    (80, "RESET"),
    (82, "REBOOT"),
    (83, "POWEROFF"),
    (86, "RFTESTMODE"),
    (100, "SET_HOT_COMMAND"),
    (103, "SET_HEARING_TEST_RESULT"),
    (114, "PAIRING_MODE"),
    (141, "TAP_TEST_MODE"),
    // 160 and 161 (find my earbuds, start and stop) are not here: see `SENT_IDS`. 166 stays: it
    // rings earbuds that are in someone's ears, whatever they report (hearing risk, rule A4).
    (166, "FIND_MY_EARBUDS_ON_WEARING_START"),
    (169, "COUPLING_HELPER_READ"),
    (170, "COUPLING_HELPER_WRITE"),
    (171, "SELF_TEST"),
    (172, "SET_FMM_CONFIG"),
    (173, "GET_FMM_CONFIG"),
    (176, "FOTA_V1_SESSION"),
    (177, "FOTA_V1_CONTROL"),
    (178, "FOTA_V1_DOWNLOAD_DATA"),
    (179, "FOTA_V1_UPDATED"),
    (180, "FOTA_DEVICE_INFO_SW_VERSION"),
    (181, "FOTA_BACKGROUND_NEED"),
    (182, "FOTA_BACKGROUND_READY"),
    (183, "FOTA_CHANGE_HALL_IC_STATUS"),
    (185, "FOTA_RESULT"),
    (186, "FOTA_EMERGENCY"),
    (187, "FOTA_OPEN"),
    (188, "FOTA_CONTROL"),
    (189, "FOTA_DOWNLOAD_DATA"),
    (190, "FOTA_UPDATE"),
    (195, "SPATIAL_AUDIO_CONTROL"),
    (207, "RESET_BATTERY_SOC_CYCLE"),
    (211, "GET_PERSONAL_NAME"),
    (212, "UNK_DUMP_BONDED_DEVICES"),
    (214, "UNK_BONDED_DEVICES"),
    (241, "DEBUG_ERROR_CODE"),
    (242, "DEBUG_EVENT"),
    // `HiddenCmds.Commands` ids that fit in one byte. They travel inside HIDDEN_CMD_DATA, not as
    // SPP message ids, but a frame must not carry them as an id either.
    (0x4A, "TWU_AT_CMD_ID_SLEEP_MODE_SET"),
    (0x55, "TWU_AT_CMD_ID_FACTORY_RESET"),
    (0x56, "TWU_AT_CMD_ID_RF_TEST"),
    (0x5B, "TWU_AT_CMD_ID_POWER_OFF"),
    (0x5C, "TWU_AT_CMD_ID_SHIP_MODE_SET"),
    (0x74, "TWU_AT_CMD_ID_PGM_LOG"),
    (0x75, "TWU_AT_CMD_ID_POWER_OFF_TIMER_THREE_MIN"),
    (0xCB, "TWU_AT_CMD_ID_POWER_OFF_TIMER"),
    (0xFF, "TWU_AT_CMD_ID_BT_RF_TEST"),
];

/// The name of a never-sent id, or `None` when the id is not on the list.
#[must_use]
pub fn never_sent(id: u8) -> Option<&'static str> {
    NEVER_SENT_IDS
        .iter()
        .find(|(listed, _)| *listed == id)
        .map(|(_, name)| *name)
}

/// Whether `id` is one we deliberately send.
#[must_use]
pub fn is_sent(id: u8) -> bool {
    SENT_IDS.iter().any(|sent| sent.id == id)
        || OTHER_SENT_IDS.iter().any(|sent| sent.id == id)
        || OFFICIAL_SENT_IDS.iter().any(|(sent, _)| *sent == id)
}
