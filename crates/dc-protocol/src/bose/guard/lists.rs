// derived-upstream (the BudsLink names): boseBudsConfig.js `CommandType` :38-77, commit
// c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5. The second sources and the denylist are derived-doc: the function table
// of the vendor's app 13.3.4 as published by earshot, read 2026-12-05 (facts only). See docs/bose-id-audit.md.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The Bose guard's lists. They are data; [`super`] checks them.

use super::{NeverSentRange, NotRead, Off, Sent};
use crate::bose::frame::Operator;
use crate::bose::models::BoseModelId;
use crate::wire::Source;

/// A line of the vendor's function table, as published by earshot.
macro_rules! earshot {
    ($line:literal) => {
        concat!(
            "https://github.com/HellzYeahh/earshot/blob/2da98aa09abc8e7ec567e91097d1ee654168202e/",
            "docs/bmap-tables/functions-bose-app-13.3.4.json#L",
            $line
        )
    };
}

const READ: &[Operator] = &[Operator::Get];
const CHANGE: &[Operator] = &[Operator::SetGet];
const READ_AND_CHANGE: &[Operator] = &[Operator::Get, Operator::SetGet];
const READ_AND_START: &[Operator] = &[Operator::Get, Operator::Start];

/// `theirs` is the vendor's block and function number, as printed in the table.
const fn sent(
    function: u16,
    operators: &'static [Operator],
    budslink: &'static str,
    name: &'static str,
    theirs: [u8; 2],
    url: &'static str,
) -> Sent {
    Sent {
        function,
        operators,
        budslink,
        second: Source::Command {
            name,
            id: u16::from_be_bytes(theirs),
            url,
            date: "2026-12-05",
        },
    }
}

const fn never(first: u16, last: u16, name: &'static str, what: &'static str) -> NeverSentRange {
    NeverSentRange {
        first,
        last,
        name,
        what,
    }
}

/// Every function we send, with its operators. The plain `SET` operator is never used: the device
/// answers `SETGET` with the value it now holds, which is what confirms a write.
pub static SENT: &[Sent] = &[
    sent(0x0001, READ, "INIT", "BmapVersion", [0, 1], earshot!(19)),
    sent(
        0x0005,
        READ,
        "FIRMWARE",
        "FirmwareVersion",
        [0, 5],
        earshot!(23),
    ),
    sent(
        0x0103,
        READ_AND_CHANGE,
        "VOICE_PROMPTS",
        "VoicePrompts",
        [1, 3],
        earshot!(51),
    ),
    sent(
        0x0104,
        READ_AND_CHANGE,
        "AUTO_POWER_OFF_TIME",
        "StandbyTimer",
        [1, 4],
        earshot!(52),
    ),
    sent(0x0105, READ_AND_CHANGE, "CNC", "Cnc", [1, 5], earshot!(53)),
    sent(0x0106, READ_AND_CHANGE, "ANR", "Anr", [1, 6], earshot!(54)),
    sent(
        0x0107,
        READ_AND_CHANGE,
        "EQ",
        "RangeControl",
        [1, 7],
        earshot!(55),
    ),
    sent(
        0x010A,
        READ_AND_CHANGE,
        "DUALCONNECTION",
        "Multipoint",
        [1, 10],
        earshot!(58),
    ),
    sent(
        0x010B,
        READ_AND_CHANGE,
        "SIDETONE",
        "Sidetone",
        [1, 11],
        earshot!(59),
    ),
    sent(
        0x0118,
        READ_AND_CHANGE,
        "AUTO_PAUSE",
        "AutoPlayPause",
        [1, 24],
        earshot!(68),
    ),
    sent(
        0x011B,
        READ_AND_CHANGE,
        "AUTO_ANSWER",
        "AutoAnswer",
        [1, 27],
        earshot!(70),
    ),
    sent(
        0x011D,
        READ_AND_CHANGE,
        "AUTO_TRANSP",
        "AutoAwareMode",
        [1, 29],
        earshot!(72),
    ),
    sent(
        0x0202,
        READ,
        "BATTERY",
        "BatteryLevel",
        [2, 2],
        earshot!(90),
    ),
    sent(
        0x0205,
        READ,
        "CHARGING_STATE",
        "ChargerDetect",
        [2, 5],
        earshot!(93),
    ),
    sent(0x0209, READ, "INEAR_STATE", "InEar", [2, 9], earshot!(97)),
    sent(
        0x050F,
        READ_AND_CHANGE,
        "SPATIAL_AUDIO",
        "SpatialAudioMode",
        [5, 15],
        earshot!(178),
    ),
    sent(
        0x0902,
        CHANGE,
        "NOTIFICATION_BY_BLOCK",
        "ByFblock",
        [9, 2],
        earshot!(221),
    ),
    sent(
        0x1F03,
        READ_AND_START,
        "AUDIOMODE_CURRENT",
        "CurrentMode",
        [31, 3],
        earshot!(424),
    ),
];

/// Functions that must never be sent, by any request. A function on no list is refused too.
pub static NEVER_SENT: &[NeverSentRange] = &[
    never(0x0007, 0x0007, "SerialNumber", "reads the serial number"),
    never(0x0102, 0x0102, "ProductName", "renames the device"),
    never(
        0x0300,
        0x03FF,
        "FirmwareUpdate",
        "updates or resets the firmware",
    ),
    never(
        0x0400,
        0x04FF,
        "DeviceManagement",
        "connects, disconnects or forgets the paired devices, starts pairing, and reads their addresses",
    ),
    never(
        0x0700,
        0x07FF,
        "Control",
        "turns it off, plays a sound to find it, factory resets it, or puts it in shipping mode",
    ),
    never(0x0800, 0x08FF, "Debug", "vendor debugging"),
    never(
        0x0901,
        0x0901,
        "Notification Reset",
        "drops what other apps subscribed to",
    ),
    never(
        0x0C00,
        0x0CFF,
        "HearingAssistance",
        "hearing aid settings, a safety feature",
    ),
    never(
        0x0D00,
        0x0DFF,
        "DataCollection",
        "reads or deletes usage records and crash logs",
    ),
    never(0x0E00, 0x0EFF, "HeartRate", "heart rate and workout data"),
    never(0x1100, 0x11FF, "Wifi", "Wi-Fi networks and their passwords"),
    never(0x1200, 0x12FF, "Authentication", "keys and activation"),
    never(0x1400, 0x14FF, "Cloud", "activation and cloud updates"),
    never(
        0x1600,
        0x1BFF,
        "Print and other diagnostics",
        "vendor diagnostics",
    ),
    never(
        0x1F05,
        0x1F0A,
        "AudioModes Persistence to SettingsConfig",
        "changes, reorders or resets the saved modes",
    ),
];

/// Why a setting is shown and not changed on a model: two independent sources, one of them a real
/// device's, do not show it accepting the change.
pub const NOT_CONFIRMED: &str = "not confirmed on this model yet, so Device Center only shows it";

/// Why the voice prompts are not changed on models that apply the change without answering it.
const NOT_ANSWERED: &str =
    "the headphones do not confirm a change to this setting, so Device Center only shows it";

/// Why an earbud's in-ear state is not read.
const IN_EAR_UNKNOWN: &str =
    "no source shows how this model reports whether an earbud is in the ear";

/// What is turned off on some models, with the reason shown. A model is listed once per function.
pub static OFF: &[Off] = &[
    Off {
        function: 0x0105,
        models: &[
            BoseModelId::QcUltraEarbuds,
            BoseModelId::QcUltraEarbuds2,
            BoseModelId::QcUltraHeadphones2,
            BoseModelId::QcUltraHeadphones,
            BoseModelId::Qc45,
            BoseModelId::QcHeadphones,
        ],
        read_only: true,
        others: "BudsLink writes it on the QC Ultra Earbuds, whose owner reports that it changes nothing \
                 in any mode (BudsLink issue 36). The vendor's app makes the level part of a mode, and \
                 bosectl and libreqc are refused with an authentication error on the 4039, 4075 and 4082.",
        reason: "the mode sets the noise cancelling level on this model; choose a mode instead",
    },
    Off {
        function: 0x0105,
        models: &[BoseModelId::QcEarbudsIi],
        read_only: true,
        others: "The vendor's app makes the level part of a mode. No source writes it on this model, nor \
                 switches its mode.",
        reason: "the mode sets the noise cancelling level on this model",
    },
    Off {
        function: 0x010A,
        models: &[BoseModelId::Qc35, BoseModelId::Qc35Ii],
        read_only: false,
        others: "BudsLink enables it. A QC35 refuses the request with error 4 (bose-rfcomm's own \
                 capture), and bosectl lists it as not supported on the QC35 and QC35 II.",
        reason: "this model has no multipoint switch",
    },
    Off {
        function: 0x010A,
        models: &[BoseModelId::QcEarbudsIi, BoseModelId::SportEarbuds],
        read_only: false,
        others: "Both answered 00 (bose-rfcomm, its own hardware). The vendor's app reads bit 1 of that \
                 as 'supported', and it is clear, so 'off' would be the wrong thing to show.",
        reason: "this model reports that it has no multipoint",
    },
    Off {
        function: 0x010A,
        models: &[BoseModelId::Nc700],
        read_only: true,
        others: "It reports 03, on and supported, with the bit for 'can be turned off' clear; the \
                 vendor's app shows no switch then (bosectl, its own hardware).",
        reason: "this model does not let multipoint be switched",
    },
    Off {
        function: 0x010A,
        models: &[BoseModelId::QcUltraEarbuds, BoseModelId::QcUltraEarbuds2],
        read_only: true,
        others: "The vendor's app sends 0 or 1. An owner of the second generation reports that this does \
                 nothing and that the byte must keep its bits 1 and 2 (depau/bosectl-android). No \
                 source shows either form accepted on the first generation.",
        reason: NOT_CONFIRMED,
    },
    Off {
        function: 0x010A,
        // Not the QC45 since 2026-12-25: xinutec/volume f4b8631 `docs/bose-settings.md` L62-73 (its own, on and off, read
        // back: 07 and 06), and the vendor's app, which sends 0 or 1 (earshot `docs/bmap-from-bose-app-13.3.4.md` L142).
        models: &[BoseModelId::QcEarbuds, BoseModelId::UltraOpen],
        read_only: true,
        others: "Read on real devices (bosectl). Nothing shows a change on these two.",
        reason: NOT_CONFIRMED,
    },
    Off {
        function: 0x0107,
        // Read 2026-12-25, `value band`, both ends of the range or several values, read back. Not the QC45: xinutec/volume
        // f4b8631 `docs/bose-settings.md` L25-41, airvzxf/audiovek e8ec809 `docs/protocol.md` L564 (the error 6 bosectl met was its
        // own two bytes the other way round). Not the QC Ultra Earbuds of the second generation: guilleml/BoseMenuBar 1c4dd40
        // `docs/protocol.md` L140-156 (a capture of the vendor's app, then its own), depau/bosectl-android 1ece0cd `README.md` L39, L54.
        models: &[
            BoseModelId::QcEarbudsIi,
            BoseModelId::QcEarbuds,
            BoseModelId::SportEarbuds,
        ],
        read_only: true,
        others: "Read on real devices (bose-rfcomm, bosectl). No source changed it.",
        reason: NOT_CONFIRMED,
    },
    Off {
        function: 0x010B,
        models: &[
            BoseModelId::QcEarbudsIi,
            BoseModelId::QcUltraEarbuds2,
            BoseModelId::QcEarbuds,
        ],
        read_only: true,
        others: "Read on real devices (bose-rfcomm, bosectl). No source changed it on these models.",
        reason: NOT_CONFIRMED,
    },
    Off {
        function: 0x010B,
        models: &[BoseModelId::QcUltraEarbuds],
        read_only: true,
        others: "BudsLink and the vendor's app agree on the bytes. No source shows a pair accepting them: \
                 an owner's report names other settings only (BudsLink issue 36).",
        reason: NOT_CONFIRMED,
    },
    Off {
        function: 0x0118,
        models: &[BoseModelId::QcEarbudsIi, BoseModelId::QcUltraEarbuds2],
        read_only: true,
        others: "As sidetone.",
        reason: NOT_CONFIRMED,
    },
    Off {
        function: 0x011B,
        models: &[BoseModelId::QcEarbudsIi, BoseModelId::QcUltraEarbuds2],
        read_only: true,
        others: "As sidetone.",
        reason: NOT_CONFIRMED,
    },
    Off {
        function: 0x011D,
        models: &[BoseModelId::QcEarbudsIi],
        read_only: true,
        others: "Read by bose-rfcomm. No source changed it on this model.",
        reason: NOT_CONFIRMED,
    },
    Off {
        function: 0x0103,
        models: &[BoseModelId::QcUltraHeadphones2],
        read_only: true,
        others: "It reports 41, with the bit for 'the user may switch them' clear (PairFree's report and \
                 bosectl).",
        reason: "this model does not let its voice prompts be changed",
    },
    Off {
        function: 0x0103,
        models: &[
            BoseModelId::QcEarbudsIi,
            BoseModelId::QcUltraEarbuds2,
            BoseModelId::QcEarbuds,
            BoseModelId::SportEarbuds,
            BoseModelId::UltraOpen,
        ],
        read_only: true,
        others: "Read on real devices (bose-rfcomm, bosectl). No source changed it on these models.",
        reason: NOT_CONFIRMED,
    },
    Off {
        function: 0x0103,
        models: &[BoseModelId::QcUltraEarbuds],
        read_only: true,
        others: "As sidetone on this model. A QC45 and a 4075 apply such a change without answering it.",
        reason: NOT_CONFIRMED,
    },
    Off {
        function: 0x0103,
        models: &[BoseModelId::Qc45, BoseModelId::QcHeadphones],
        read_only: true,
        others: "A change is applied and never answered, and only a later read shows it (xinutec/volume on \
                 a QC45, mzbali/quietcontrol on a 4075). On the QC45 the first one also cleared bit 6 \
                 for good.",
        reason: NOT_ANSWERED,
    },
    Off {
        function: 0x0104,
        // Not the NC 700 since 2026-12-25: airvzxf/audiovek e8ec809 `docs/protocol.md` L2160-2161 (20 minutes and never written) and
        // xarmaq/airbose 1f55708 `README.md` L78 with `Commands.kt` L104 (its own; Gadgetbridge's format).
        models: &[BoseModelId::QcHeadphones],
        read_only: true,
        others: "Two owners of a 4075 changed it and read it back (kristoferlund/omarchy-bose-headphones c534c7e, \
                 mzbali/quietcontrol cc9abc7). The second one's went away 38 seconds after a short time was set and \
                 taken back; the cause is not known, and that author asks not to repeat it.",
        reason: NOT_CONFIRMED,
    },
    Off {
        function: 0x1F03,
        models: &[BoseModelId::QcEarbudsIi],
        read_only: true,
        others: "bose-rfcomm read it. No source switched the mode on this model.",
        reason: NOT_CONFIRMED,
    },
    Off {
        function: 0x0205,
        models: &[
            BoseModelId::Qc35,
            BoseModelId::Qc35Ii,
            BoseModelId::QcEarbudsIi,
            BoseModelId::QcUltraEarbuds2,
            BoseModelId::QcUltraEarbuds,
            BoseModelId::QcEarbuds,
            BoseModelId::SportEarbuds,
            BoseModelId::UltraOpen,
            BoseModelId::SportOpen,
            BoseModelId::UltraOpen2,
            BoseModelId::SportOpen2,
        ],
        read_only: false,
        others: "BudsLink asks every model and shows it as the case charging. The QC35 and QC35 II refuse \
                 it with error 4 (captures), and on earbuds it follows the earbuds being in the case, not \
                 the case charging (bosectl; bose-rfcomm on the Sport Earbuds).",
        reason: "this model does not report whether it is charging",
    },
    Off {
        function: 0x0209,
        models: &[BoseModelId::SportEarbuds],
        read_only: false,
        others: "It follows the right earbud being in the case, not in the ear (bose-rfcomm, thirteen \
                 labelled moves).",
        reason: "this model reports whether an earbud is in the case, not in the ear",
    },
    Off {
        function: 0x0209,
        models: &[
            BoseModelId::QcEarbudsIi,
            BoseModelId::QcUltraEarbuds2,
            BoseModelId::QcEarbuds,
            BoseModelId::UltraOpen,
            BoseModelId::SportOpen,
            BoseModelId::UltraOpen2,
            BoseModelId::SportOpen2,
        ],
        read_only: false,
        others: "In no source for these models, and on the Sport Earbuds it means something else.",
        reason: IN_EAR_UNKNOWN,
    },
    Off {
        function: 0x0902,
        models: &[BoseModelId::Qc35, BoseModelId::Qc35Ii],
        read_only: false,
        others: "BudsLink sends four bytes. The QC35 keeps a two-byte list (bose-rfcomm's own capture), \
                 and a captured QC35 II reports its changes without being asked.",
        reason: "this model reports its changes without being asked",
    },
];

/// Models whose noise cancelling (`0x0105`) is switched on and off. Switching on takes the same
/// request twice, seen only on a Noise Cancelling Headphones 700 (bosectl `NOTES.md`, 67386bf).
pub static CNC_SWITCHED: &[BoseModelId] = &[BoseModelId::Nc700];

/// Models that are recognised and sent nothing at all, reads included.
pub static NOT_READ: &[NotRead] = &[NotRead {
    models: &[
        BoseModelId::SoundSport,
        BoseModelId::SoundSportPulse,
        BoseModelId::QuietControl30,
        BoseModelId::SoundSportFree,
    ],
    others: "The vendor's app 13.3.4 names their product ids and does not support them. No public \
                 source shows what one of them answers.",
    reason: "this app recognises this model and cannot read it yet: no public source shows what it answers",
}];
