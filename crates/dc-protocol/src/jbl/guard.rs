// The command numbers and payloads are facts from the sources each entry names, read 2026-12-20;
// `docs/jbl-id-audit.md` has the same lines with licences and what else agrees. The code is ours.

//! The JBL wire guard: which requests this app may send to which model, and which commands it
//! must never send.
//!
//! [`encode`] is the only way a session builds bytes to send. Every command it builds is on
//! [`SENT`], and a setting goes only to a model whose table entry has it.

use thiserror::Error;

use super::four;
use super::frame::{Frame, assemble, frames};
use super::messages::{
    ADAPTIVE, ANC_LEVELS, AUTO_PLAY, BALANCE, BALANCE_STEPS, BATTERY, COMPENSATION, EQUALIZER, Ear,
    FEATURE, FEATURE_POWER_OFF, FEATURE_SPATIAL, INFO_REQUEST, LOW_VOLUME_EQ, Message, NOISE,
    NoiseMode, POWER_OFF, POWER_OFF_MINUTES, PowerOff, Request, SPATIAL, STATUS_REQUEST,
    SpatialSound, TOUCH, TouchSet, VOICE_AWARE, VOICE_PROMPTS, decode, preset_payload,
};
use super::models::{Dialect, JblModel};
use crate::wire::Source;

/// A request we send.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sent {
    /// The command byte, then the sub-command (the first payload byte), or `00` when there is
    /// none.
    pub id: u16,
    /// What it does, in our words.
    pub what: &'static str,
    /// The sources that agree on the command and its payload.
    pub sources: &'static [Source],
}

/// A command that must never be sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NeverSent {
    /// The command byte.
    pub command: u8,
    /// What it does.
    pub name: &'static str,
    /// Why not.
    pub why: &'static str,
}

/// A line of `Limplom/jblcli` `src/jblcli/drivers/hp_bes.py` (Live 770NC, captured).
macro_rules! jblcli {
    ($id:literal, $line:literal, $name:literal) => {
        Source::Command {
            name: $name,
            id: $id,
            url: concat!(
                "https://github.com/Limplom/jblcli/blob/",
                "0376a543f1b874d045c5eb98abc0836fd4395139/src/jblcli/drivers/hp_bes.py#L",
                $line
            ),
            date: "2026-12-20",
        }
    };
}
/// A line of `mauricioprado00/jbl-ctl` `jbl.py` (Live 770NC, captured).
macro_rules! jbl_ctl {
    ($id:literal, $line:literal, $name:literal) => {
        Source::Command {
            name: $name,
            id: $id,
            url: concat!(
                "https://github.com/mauricioprado00/jbl-ctl/blob/",
                "0927c9ff70715cd6d4aee3cd63da87ddfe6e0c4d/jbl.py#L",
                $line
            ),
            date: "2026-12-20",
        }
    };
}
/// A line of `duskyme/jbl-tune-flex-ctrl` `TuneFlex2Commands.cs` (Tune Flex 2).
macro_rules! flex_ctrl {
    ($id:literal, $line:literal, $name:literal) => {
        Source::Command {
            name: $name,
            id: $id,
            url: concat!(
                "https://github.com/duskyme/jbl-tune-flex-ctrl/blob/",
                "b8bb0ed9081b5214e7669d7cb5204629cedba005/src/JblTuneFlexCtrl.Core/Protocol/TuneFlex2Commands.cs#L",
                $line
            ),
            date: "2026-12-20",
        }
    };
}
/// A line of `edsuuu/OpenHeadphones` `src/protocol/jbl.rs` (Tune Flex 2).
macro_rules! open_headphones {
    ($id:literal, $line:literal, $name:literal) => {
        Source::Command {
            name: $name,
            id: $id,
            url: concat!(
                "https://github.com/edsuuu/OpenHeadphones/blob/",
                "dfb48e85d3b0394705d95a4cf999607b09679f6e/src/protocol/jbl.rs#L",
                $line
            ),
            date: "2026-12-20",
        }
    };
}
/// A line of `AhmadRun/jbl-control` `bin/jbl/protocol.py` (Wave Buds 2).
macro_rules! jbl_control {
    ($id:literal, $line:literal, $name:literal) => {
        Source::Command {
            name: $name,
            id: $id,
            url: concat!(
                "https://github.com/AhmadRun/jbl-control/blob/",
                "a276b8561c15fc5a3effa76cb75500847219d750/bin/jbl/protocol.py#L",
                $line
            ),
            date: "2026-12-20",
        }
    };
}
/// A line of `ncr/omarchy-headphones` `docs/captures/jbl-wave-buds-2.txt` (Wave Buds 2, captured).
macro_rules! omarchy {
    ($id:literal, $line:literal, $name:literal) => {
        Source::Command {
            name: $name,
            id: $id,
            url: concat!(
                "https://github.com/ncr/omarchy-headphones/blob/",
                "a342576091b6c62deb84c007ad58bae988bbf7c5/docs/captures/jbl-wave-buds-2.txt#L",
                $line
            ),
            date: "2026-12-22",
        }
    };
}
/// A line of `Omega-Destroyer/PairFree` `docs/jbl/PROTOCOL.md` (the maker's app, and reports).
macro_rules! pairfree {
    ($id:literal, $line:literal, $name:literal) => {
        Source::Command {
            name: $name,
            id: $id,
            url: concat!(
                "https://github.com/Omega-Destroyer/PairFree/blob/",
                "0ebba7871fb916dfbd3cf61c94c54fe7cfde4951/docs/jbl/PROTOCOL.md#L",
                $line
            ),
            date: "2026-12-20",
        }
    };
}

/// A line of the same document as it is now, read again 2026-12-29.
macro_rules! pairfree_now {
    ($id:literal, $line:literal, $name:literal) => {
        Source::Command {
            name: $name,
            id: $id,
            url: concat!(
                "https://github.com/Omega-Destroyer/PairFree/blob/",
                "67877f47ebce79ce2893799384f36ee48eb0e36e/docs/jbl/PROTOCOL.md#L",
                $line
            ),
            date: "2026-12-29",
        }
    };
}
/// A line of `HellzYeahh/earshot`'s reading of JBL Headphones 5.37.10: the commands of the classes `u3.bes` and `u3.protocol3`, which name
/// the TUNE BUDS, Tune Buds 2, Tune Flex 2 and Wave Buds 2 (L115 and L123-L124).
macro_rules! earshot {
    ($id:literal, $line:literal, $name:literal) => {
        Source::Command {
            name: $name,
            id: $id,
            url: concat!(
                "https://github.com/HellzYeahh/earshot/blob/2da98aa09abc8e7ec567e91097d1ee654168202e/docs/research/research_notes/Top%20brand%20headset%20protocols/jbl.md#L",
                $line
            ),
            date: "2026-12-25",
        }
    };
}

/// A line of Gadgetbridge's `JblTwsSupport.java`: the Tune Buds 2 and the Tune Flex 2.
macro_rules! gadgetbridge {
    ($id:literal, $line:literal, $name:literal) => {
        Source::Command {
            name: $name,
            id: $id,
            url: concat!(
                "https://github.com/pschmitt/Gadgetbridge/blob/a96c48882117e5b9414ba6f3fc9c529e21ae6d0a/app/src/main/java/nodomain/freeyourgadget/gadgetbridge/service/devices/jbl/JblTwsSupport.java#L",
                $line
            ),
            date: "2026-12-25",
        }
    };
}

/// A line of gijogadds/JBL-Headphones' reading of JBL Headphones 5.38.2 (`LeftRightSoundBalanceCmd`).
macro_rules! gijogadds {
    ($id:literal, $line:literal, $name:literal) => {
        Source::Command {
            name: $name,
            id: $id,
            url: concat!(
                "https://github.com/gijogadds/JBL-Headphones/blob/797cb5afce7ace7bab9b6454c73e9a825fb71016/REA.md#L",
                $line
            ),
            date: "2026-12-25",
        }
    };
}

/// A line of NeoHBz/JBLProtocol4 `notes/protocol.md`: a capture of a real Tune 780NC, and what its owner changed from a computer.
macro_rules! neohbz {
    ($id:literal, $line:literal, $name:literal) => {
        Source::Command {
            name: $name,
            id: $id,
            url: concat!(
                "https://github.com/NeoHBz/JBLProtocol4/blob/e7a5a503630a3cb727ece2dbba92cf802d2e8337/notes/protocol.md#L",
                $line
            ),
            date: "2026-12-29",
        }
    };
}

/// Every request we send. Those on a model are the ones its table entry allows.
pub static SENT: &[Sent] = &[
    Sent {
        id: 0x1100,
        what: "ask for the device information",
        sources: &[
            jblcli!(0x1100, "74", "req_device_info"),
            flex_ctrl!(0x1100, "11", "GetDeviceInfo"),
            open_headphones!(0x1100, "16", "INFO_REQUEST"),
            pairfree!(0x1100, "114", "AA 11 00"),
        ],
    },
    Sent {
        id: 0x2500,
        what: "ask for the batteries",
        sources: &[
            jblcli!(0x2500, "78", "req_battery"),
            jbl_ctl!(0x2500, "177", "battery"),
            flex_ctrl!(0x2500, "13", "GetBattery"),
            open_headphones!(0x2500, "18", "BATTERY_REQUEST"),
            pairfree!(0x2500, "141", "AA 25 01 00"),
        ],
    },
    Sent {
        id: 0x9111,
        what: "ask for the noise control mode",
        sources: &[
            jblcli!(0x9111, "82", "req_anc"),
            jbl_ctl!(0x9111, "131", "noise_control"),
            flex_ctrl!(0x9111, "15", "GetNoiseMode"),
            open_headphones!(0x9111, "17", "MODE_REQUEST"),
            jbl_control!(0x9111, "134", "mode_get"),
            pairfree!(0x9111, "155", "read"),
            earshot!(0x9111, "330", "CmdGen, listening mode, query"),
            gadgetbridge!(0x9111, "84", "GET_MODES"),
        ],
    },
    Sent {
        id: 0x9121,
        what: "ask for the noise cancelling level",
        sources: &[
            flex_ctrl!(0x9121, "29", "GetAncLevel"),
            pairfree!(0x9121, "338", "AA 91 01 21"),
            earshot!(0x9121, "332", "AdvancedAncCmd, get"),
            gadgetbridge!(0x9121, "85", "GET_ADVANCED_ANC"),
        ],
    },
    Sent {
        id: 0xA201,
        what: "ask for the equalizer curve in use (`FF`)",
        sources: &[
            jblcli!(0xA201, "113", "req_eq"),
            jbl_ctl!(0xA201, "135", "eq"),
            flex_ctrl!(0xA201, "79", "GetEq"),
            open_headphones!(0xA201, "19", "EQ_REQUEST"),
            gadgetbridge!(0xA201, "89", "GET_EQ"),
        ],
    },
    Sent {
        id: 0x9D01,
        what: "ask for spatial sound",
        sources: &[
            jblcli!(0x9D01, "95", "req_spatial"),
            jbl_ctl!(0x9D01, "142", "spatial"),
        ],
    },
    Sent {
        id: 0x9E01,
        what: "ask for the low-volume equalizer",
        sources: &[
            jblcli!(0x9E01, "105", "req_lowvol_eq"),
            jbl_ctl!(0x9E01, "139", "dynamic_eq"),
        ],
    },
    Sent {
        id: 0x9110,
        what: "set noise cancelling, Ambient Aware or TalkThru (Wave Buds 2: or none, which is off)",
        sources: &[
            jblcli!(0x9110, "86", "set_anc"),
            jbl_ctl!(0x9110, "199", "anc, ambient, talkthru"),
            flex_ctrl!(0x9110, "27", "SetNoiseMode"),
            open_headphones!(0x9110, "79", "Command::Mode"),
            jbl_control!(0x9110, "138", "mode_set"),
            omarchy!(0x9110, "65", "set off"),
            pairfree!(0x9110, "156", "noise cancelling"),
            earshot!(0x9110, "330", "CmdGen, listening mode, set"),
            gadgetbridge!(0x9110, "498-505", "buildModeCommand"),
        ],
    },
    Sent {
        id: 0x9113,
        what: "switch noise control off (not the Wave Buds 2)",
        sources: &[
            jblcli!(0x9113, "88", "set_anc off"),
            jbl_ctl!(0x9113, "202", "off"),
            flex_ctrl!(0x9113, "19", "NoiseMode.Off"),
            open_headphones!(0x9113, "78", "NoiseMode::Off"),
            earshot!(0x9113, "330", "CmdGen, listening mode, all off"),
            gadgetbridge!(0x9113, "507", "buildModeCommand"),
        ],
    },
    Sent {
        id: 0x9120,
        what: "set the noise cancelling level (`04`, 1 to 7)",
        sources: &[
            flex_ctrl!(0x9120, "34", "SetAncLevel"),
            open_headphones!(0x9120, "84", "Command::AncLevel"),
            earshot!(0x9120, "332", "AdvancedAncCmd, 04"),
            gadgetbridge!(0x9120, "516-520", "buildAncLevelCommand"),
        ],
    },
    Sent {
        id: 0xA203,
        what: "choose an equalizer preset (its category and whole curve)",
        sources: &[
            jblcli!(0xA203, "118", "set_eq_curve"),
            jbl_ctl!(0xA203, "206", "eq"),
            flex_ctrl!(0xA203, "87", "SetEq"),
            open_headphones!(0xA203, "141", "encode_eq"),
            gadgetbridge!(0xA203, "548-568", "buildEqSettingsCommand"),
        ],
    },
    Sent {
        id: 0x9D00,
        what: "set spatial sound",
        sources: &[
            jblcli!(0x9D00, "99", "set_spatial"),
            jbl_ctl!(0x9D00, "214", "spatial"),
        ],
    },
    Sent {
        id: 0x9E00,
        what: "turn the low-volume equalizer on or off",
        sources: &[
            jblcli!(0x9E00, "109", "set_lowvol_eq"),
            jbl_ctl!(0x9E00, "209", "dynamic-eq"),
        ],
    },
    // The rest: jbl-ctl's owner changed each on a real Live 770NC and read it back; PairFree has them from the maker's app, and
    // lists them for this model (`data/jbl/devices.json:817-843`, 629c134).
    Sent {
        id: 0x9304,
        what: "ask whether prompts are spoken",
        sources: &[
            jbl_ctl!(0x9304, "169", "prompts"),
            pairfree!(0x9304, "211", "VoicePromptCard, read"),
            earshot!(0x9304, "347", "voice prompts, get"),
            gadgetbridge!(0x9304, "88", "GET_VOICE_PROMPTS"),
        ],
    },
    Sent {
        id: 0x9303,
        what: "turn spoken prompts on or off",
        sources: &[
            jbl_ctl!(0x9303, "266", "prompts"),
            pairfree!(0x9303, "211", "VoicePromptCard, write"),
            earshot!(0x9303, "347", "voice prompts, set"),
            gadgetbridge!(0x9303, "642-645", "buildVoicePromptsCommand"),
        ],
    },
    Sent {
        id: 0x9801,
        what: "ask for VoiceAware",
        sources: &[
            jbl_ctl!(0x9801, "149", "voice_aware"),
            pairfree!(0x9801, "213", "VoiceAwareCard, read"),
        ],
    },
    Sent {
        id: 0x9800,
        what: "set VoiceAware: the level, and on or off",
        sources: &[
            jbl_ctl!(0x9800, "222-226", "voice-aware"),
            pairfree!(0x9800, "213", "VoiceAwareCard, write"),
        ],
    },
    Sent {
        id: 0xA801,
        what: "ask for the balance",
        sources: &[
            jbl_ctl!(0xA801, "161", "balance"),
            pairfree!(0xA801, "212", "LeftRightBalanceCard, read"),
            gijogadds!(0xA801, "290", "LeftRightSoundBalanceCmd, status"),
            gadgetbridge!(0xA801, "87", "GET_BALANCE"),
        ],
    },
    Sent {
        id: 0xA800,
        what: "set the balance",
        sources: &[
            jbl_ctl!(0xA800, "254", "balance"),
            pairfree!(0xA800, "212", "LeftRightBalanceCard, write"),
            gijogadds!(0xA800, "291-296", "LeftRightSoundBalanceCmd, set"),
            gadgetbridge!(0xA800, "634-639", "buildChannelBalanceCommand"),
        ],
    },
    Sent {
        id: 0x2130,
        what: "ask for the whole status, for the automatic power off",
        sources: &[
            jbl_ctl!(0x2130, "180", "auto_off"),
            pairfree!(0x2130, "121-129", "AA 21 01 30"),
        ],
    },
    // The first byte is on or off, not a sub-command.
    Sent {
        id: 0x3301,
        what: "turn the automatic power off on, with the minutes",
        sources: &[
            jbl_ctl!(0x3301, "276", "auto-off"),
            pairfree!(0x3301, "197-198", "generateSetAutoOffCmdV2"),
        ],
    },
    Sent {
        id: 0x3300,
        what: "turn the automatic power off off",
        sources: &[
            jbl_ctl!(0x3300, "274", "auto-off off"),
            pairfree!(0x3300, "197-198", "generateSetAutoOffCmdV2"),
        ],
    },
    // Features by number, on the newer earbuds: `000B` the automatic power off, `000C` spatial sound.
    Sent {
        id: 0x0601,
        what: "ask for a feature by its number",
        sources: &[
            earshot!(0x0601, "326", "Device info TLV, get"),
            gijogadds!(0x0601, "141-143", "GenDeviceInfoCmd, 0x000B, query"),
        ],
    },
    Sent {
        id: 0x0600,
        what: "set a feature by its number",
        sources: &[
            earshot!(0x0600, "326", "Device info TLV, set"),
            gijogadds!(0x0600, "141-143", "GenDeviceInfoCmd, 0x000B, set"),
        ],
    },
    Sent {
        id: 0x2138,
        what: "ask whether wearing plays and pauses",
        sources: &[earshot!(0x2138, "327", "Status, auto play/pause")],
    },
    Sent {
        id: 0x7701,
        what: "ask what the touch controls do",
        sources: &[
            earshot!(0x7701, "345", "Gestures"),
            pairfree_now!(0x7701, "275", "Touch controls"),
        ],
    },
    Sent {
        id: 0x7700,
        what: "change what the touch controls of one earbud do",
        sources: &[
            earshot!(0x7700, "345", "Gestures"),
            pairfree_now!(0x7700, "274", "Touch controls"),
        ],
    },
    // The first byte is on or off, not a sub-command.
    Sent {
        id: 0x3501,
        what: "let wearing play and pause",
        sources: &[
            earshot!(0x3501, "341", "Auto play/pause"),
            gijogadds!(0x3501, "118", "Auto Play / Pause"),
        ],
    },
    Sent {
        id: 0x3500,
        what: "stop wearing from playing and pausing",
        sources: &[
            earshot!(0x3500, "341", "Auto play/pause"),
            gijogadds!(0x3500, "118", "Auto Play / Pause"),
        ],
    },
];

/// `PairFree` `docs/jbl/PROTOCOL.md` section 8, and the refusals of jblcli and jbl-tune-flex-ctrl.
const DANGER: &str = "PairFree docs/jbl/PROTOCOL.md section 8 (0ebba78), never sent there either";
/// One source, or a side effect.
const NOT_OFFERED: &str = "docs/jbl-id-audit.md, \"Never sent\"";

/// Every command we know and must never send.
pub static NEVER_SENT: &[NeverSent] = &[
    NeverSent {
        command: 0x95,
        name: "factory reset",
        why: DANGER,
    },
    NeverSent {
        command: 0x97,
        name: "power off",
        why: DANGER,
    },
    NeverSent {
        command: 0xF0,
        name: "firmware update",
        why: DANGER,
    },
    NeverSent {
        command: 0xAA,
        name: "preserve settings",
        why: DANGER,
    },
    NeverSent {
        command: 0x13,
        name: "read the usage statistics",
        why: DANGER,
    },
    NeverSent {
        command: 0x15,
        name: "clear the usage statistics",
        why: DANGER,
    },
    NeverSent {
        command: 0x23,
        name: "make the earbuds ring",
        why: NOT_OFFERED,
    },
    NeverSent {
        command: 0x36,
        name: "make the earbuds ring (older models)",
        why: NOT_OFFERED,
    },
    NeverSent {
        command: 0x34,
        name: "change the voice assistant (restarts the device)",
        why: NOT_OFFERED,
    },
    NeverSent {
        command: 0x80,
        name: "change the audio and video mode (drops the link)",
        why: NOT_OFFERED,
    },
    NeverSent {
        command: 0x81,
        name: "change the audio and video mode (drops the link)",
        why: NOT_OFFERED,
    },
];

/// Every tag that a model of [`Dialect::Four`] is asked for or told. Which model takes which: its table entry.
#[rustfmt::skip]
pub static TAGS: &[Sent] = &[
    Sent {
        id: 0x0004,
        what: "ask for the product id",
        sources: &[neohbz!(0x0004, "64", "ProductID"), earshot!(0x0004, "385", "ProductID")],
    },
    Sent {
        id: 0x000A,
        what: "ask for its own address",
        sources: &[neohbz!(0x000A, "67", "MACAddress"), earshot!(0x000A, "385", "MACAddress")],
    },
    Sent {
        id: 0x000C,
        what: "ask for the firmware version",
        sources: &[neohbz!(0x000C, "68", "FirmwareVersion"), earshot!(0x000C, "385", "FirmwareVersion")],
    },
    Sent {
        id: 0x000D,
        what: "ask for the left battery",
        sources: &[neohbz!(0x000D, "69", "LeftDeviceBatteryStatus"), earshot!(0x000D, "386", "LeftDeviceBatteryStatus")],
    },
    Sent { id: 0x000E, what: "ask for the right battery", sources: &[earshot!(0x000E, "386", "RightDeviceBatteryStatus")] },
    Sent { id: 0x1F03, what: "ask for the battery of the case", sources: &[earshot!(0x1F03, "386", "CaseBatteryStatus")] },
    Sent {
        id: 0x002F,
        what: "say what kind of host this is",
        sources: &[neohbz!(0x002F, "71", "HostType"), earshot!(0x002F, "385", "HostType")],
    },
    Sent {
        id: 0x0018,
        what: "noise cancelling, and off",
        sources: &[neohbz!(0x0018, "77", "ANC"), earshot!(0x0018, "387", "ANC")],
    },
    Sent {
        id: 0x0019,
        what: "Ambient Aware",
        sources: &[neohbz!(0x0019, "79", "AmbientAware"), earshot!(0x0019, "387", "AmbientAware")],
    },
    Sent {
        id: 0x001A,
        what: "TalkThru",
        sources: &[neohbz!(0x001A, "80", "TalkThru"), earshot!(0x001A, "387", "TalkThru")],
    },
    Sent {
        id: 0x0023,
        what: "VoiceAware",
        sources: &[neohbz!(0x0023, "86", "Sidetone"), earshot!(0x0023, "388", "Sidetone")],
    },
    Sent {
        id: 0x0015,
        what: "the balance",
        sources: &[neohbz!(0x0015, "87", "LRBalance"), earshot!(0x0015, "388", "LRBalance")],
    },
    Sent {
        id: 0x0022,
        what: "spatial sound",
        sources: &[neohbz!(0x0022, "88", "SpatialSoundScene"), earshot!(0x0022, "388", "SpatialSoundScene")],
    },
    Sent {
        id: 0x0012,
        what: "the automatic power off",
        sources: &[neohbz!(0x0012, "89", "AutoPowerOff"), earshot!(0x0012, "391", "AutoPowerOff")],
    },
    Sent {
        id: 0x0C40,
        what: "spoken prompts",
        sources: &[neohbz!(0x0C40, "90", "VoicePrompts"), earshot!(0x0C40, "391", "VoicePrompts")],
    },
    Sent { id: 0x001B, what: "adaptive noise cancelling", sources: &[earshot!(0x001B, "380", "Adaptive ANC")] },
    Sent { id: 0x0020, what: "automatic compensation of noise cancelling", sources: &[earshot!(0x0020, "380-381", "Auto compensation")] },
];

/// A tag that must never be sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NeverTag {
    /// The tag.
    pub tag: u16,
    /// What it does.
    pub name: &'static str,
}

/// Every tag we know and must never send (NeoHBz/JBLProtocol4 `notes/protocol.md`, "Off limits", e7a5a50; earshot `jbl.md` L513-L525, 2da98aa).
#[rustfmt::skip]
pub static NEVER_TAGS: &[NeverTag] = &[
    NeverTag { tag: 0x000F, name: "factory reset" },
    NeverTag { tag: 0x0011, name: "power off" },
    NeverTag { tag: 0x1F00, name: "firmware update" },
    NeverTag { tag: 0x0BA0, name: "LE Audio (restarts the device, which has to be paired again)" },
    NeverTag { tag: 0x0BA4, name: "connect, disconnect or forget a paired device" },
    NeverTag { tag: 0x0BA5, name: "pairing mode" },
    NeverTag { tag: 0x100F, name: "change the audio and video mode (drops the link)" },
    NeverTag { tag: 0x100A, name: "make the earbuds ring" },
    NeverTag { tag: 0x0025, name: "the highest volume" },
    NeverTag { tag: 0x0027, name: "the volume limiter" },
    NeverTag { tag: 0x1E84, name: "the code of a child's limits" },
    NeverTag { tag: 0x0032, name: "remove the notifications" },
    NeverTag { tag: 0x1F13, name: "remove the picture of the case" },
    NeverTag { tag: 0x0007, name: "who the phone is" },
    NeverTag { tag: 0x003E, name: "authentication" },
    NeverTag { tag: 0x004A, name: "authentication" },
    NeverTag { tag: 0x004B, name: "authentication" },
    NeverTag { tag: 0x0053, name: "authentication" },
    NeverTag { tag: 0x0054, name: "authentication" },
];

/// Why the guard refused a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum Refusal {
    /// The model does not have it, or it is not proven on this model.
    #[error("the request is not proven on this model")]
    NotOnModel,
    /// The value is outside what the device accepts.
    #[error("the value is not one the device accepts")]
    InvalidValue,
    /// The command is not on [`SENT`], or is on [`NEVER_SENT`]. No request this app builds is.
    #[error("the command is not one this app may send")]
    NotListed,
    /// The frame could not be built.
    #[error("the request does not fit in a frame")]
    TooLong,
}

/// Whether `model` may be sent `request`.
#[must_use]
pub fn allowed(model: &JblModel, request: Request) -> bool {
    match request {
        Request::Info | Request::Battery => true,
        Request::Hello => model.dialect == Dialect::Four,
        Request::NoiseMode => model.noise_control,
        Request::Adaptive | Request::SetAdaptive(_) => model.adaptive,
        Request::Compensation | Request::SetCompensation(_) => model.compensation,
        Request::AutoPlay | Request::SetAutoPlay(_) => model.auto_play,
        Request::Touch | Request::SetTouch(..) => model.touch.is_some(),
        Request::AncLevel | Request::SetAncLevel(_) => model.anc_level,
        Request::Equalizer | Request::SetEqualizer(_) => model.equalizer,
        Request::Spatial | Request::SetSpatial(_) => model.spatial,
        Request::LowVolumeEq | Request::SetLowVolumeEq(_) => model.low_volume_eq,
        Request::VoicePrompts | Request::SetVoicePrompts(_) => model.voice_prompts,
        Request::VoiceAware | Request::SetVoiceAware(..) => model.voice_aware,
        Request::Balance | Request::SetBalance(_) => model.balance,
        Request::Status | Request::SetPowerOff(_) => model.power_off,
        Request::SetNoiseMode(mode) => model.noise_modes.contains(&mode),
    }
}

/// The bytes of a request to `model`.
///
/// # Errors
/// [`Refusal::NotOnModel`] and [`Refusal::InvalidValue`] as their texts say;
/// [`Refusal::NotListed`] and [`Refusal::TooLong`], which no request this app builds reaches.
pub fn encode(model: &JblModel, request: Request) -> Result<Vec<u8>, Refusal> {
    if !allowed(model, request) {
        return Err(Refusal::NotOnModel);
    }
    if !in_range(request) {
        return Err(Refusal::InvalidValue);
    }
    let built = match model.dialect {
        Dialect::Four => four::encode(model, request),
        Dialect::Direct | Dialect::Feature => older(model, request),
    };
    let bytes = built.ok_or(Refusal::TooLong)?;
    if listed(&bytes) || tags_listed(&bytes) {
        Ok(bytes)
    } else {
        Err(Refusal::NotListed)
    }
}

/// Whether the value in `request` is one that some device takes.
fn in_range(request: Request) -> bool {
    match request {
        Request::SetAncLevel(level) => ANC_LEVELS.contains(&level),
        Request::SetEqualizer(preset) => preset_payload(preset).is_some(),
        Request::SetBalance(steps) => BALANCE_STEPS.contains(&steps),
        Request::SetTouch(_, keys) => keys.set() != TouchSet::Other,
        Request::SetPowerOff(PowerOff::After(minutes)) => POWER_OFF_MINUTES.contains(&minutes),
        Request::SetPowerOff(PowerOff::Never)
        | Request::Info
        | Request::Battery
        | Request::NoiseMode
        | Request::AncLevel
        | Request::Equalizer
        | Request::Spatial
        | Request::LowVolumeEq
        | Request::VoicePrompts
        | Request::VoiceAware
        | Request::Balance
        | Request::Status
        | Request::Hello
        | Request::Adaptive
        | Request::Compensation
        | Request::AutoPlay
        | Request::Touch
        | Request::SetNoiseMode(_)
        | Request::SetSpatial(_)
        | Request::SetLowVolumeEq(_)
        | Request::SetVoicePrompts(_)
        | Request::SetVoiceAware(..)
        | Request::SetAdaptive(_)
        | Request::SetCompensation(_)
        | Request::SetAutoPlay(_) => true,
    }
}

/// The bytes of a request in the frames that start with `AA`.
fn older(model: &JblModel, request: Request) -> Option<Vec<u8>> {
    let feature = model.dialect == Dialect::Feature;
    match request {
        Request::Info => assemble(INFO_REQUEST, &[]),
        Request::Battery => assemble(BATTERY, &[0x00]),
        Request::NoiseMode => assemble(NOISE, &[0x11]),
        Request::Equalizer => assemble(EQUALIZER, &[0x01, 0xFF]),
        Request::Spatial if feature => assemble(FEATURE, &[0x01, 0, FEATURE_SPATIAL]),
        Request::Spatial => assemble(SPATIAL, &[0x01]),
        Request::LowVolumeEq => assemble(LOW_VOLUME_EQ, &[0x01]),
        Request::SetNoiseMode(mode) => {
            let on = |m: NoiseMode| u8::from(mode == m);
            if mode == NoiseMode::Off && !model.off_in_pairs {
                assemble(NOISE, &[0x13])
            } else {
                let pairs = [
                    0x10,
                    1,
                    on(NoiseMode::NoiseCancelling),
                    2,
                    on(NoiseMode::AmbientAware),
                    3,
                    on(NoiseMode::TalkThru),
                ];
                assemble(NOISE, &pairs)
            }
        }
        Request::SetAncLevel(level) => assemble(NOISE, &[0x20, 0x04, level]),
        Request::SetEqualizer(preset) => assemble(EQUALIZER, &preset_payload(preset)?),
        Request::SetSpatial(sound) if feature => {
            // The kinds have other numbers here.
            let (on, kind) = match sound {
                SpatialSound::Off => (0, 1),
                SpatialSound::Movie => (1, 1),
                SpatialSound::Music => (1, 2),
                SpatialSound::Game => (1, 3),
            };
            assemble(FEATURE, &[0x00, 0, FEATURE_SPATIAL, 2, on, kind])
        }
        Request::SetSpatial(sound) => {
            // Off keeps the kind the maker's app sent with it (`00 01`).
            let (on, kind) = match sound {
                SpatialSound::Off => (0, 1),
                SpatialSound::Music => (1, 1),
                SpatialSound::Movie => (1, 2),
                SpatialSound::Game => (1, 3),
            };
            assemble(SPATIAL, &[0x00, on, kind])
        }
        Request::SetLowVolumeEq(on) => assemble(LOW_VOLUME_EQ, &[0x00, u8::from(on)]),
        Request::VoicePrompts => assemble(VOICE_PROMPTS, &[0x04]),
        Request::VoiceAware => assemble(VOICE_AWARE, &[0x01]),
        Request::Balance => assemble(BALANCE, &[0x01]),
        Request::Status if feature => assemble(FEATURE, &[0x01, 0, FEATURE_POWER_OFF]),
        Request::Status => assemble(STATUS_REQUEST, &[0x30]),
        // One answer has all three.
        Request::AncLevel | Request::Adaptive | Request::Compensation => assemble(NOISE, &[0x21]),
        Request::AutoPlay => assemble(STATUS_REQUEST, &[0x38]),
        Request::Touch => assemble(TOUCH, &[0x01, 0xFF]),
        Request::SetTouch(ear, keys) => assemble(TOUCH, &keys.change(ear)),
        Request::SetAdaptive(on) => assemble(NOISE, &[0x20, ADAPTIVE, u8::from(on)]),
        Request::SetCompensation(on) => assemble(NOISE, &[0x20, COMPENSATION, u8::from(on)]),
        Request::SetAutoPlay(on) => assemble(AUTO_PLAY, &[u8::from(on)]),
        // Only the newest frames have it.
        Request::Hello => None,
        Request::SetVoicePrompts(on) => assemble(VOICE_PROMPTS, &[0x03, u8::from(on)]),
        Request::SetVoiceAware(on, level) => {
            assemble(VOICE_AWARE, &[0x00, level.wire(), u8::from(on)])
        }
        Request::SetBalance(steps) => {
            let value = u8::try_from(i16::from(steps).saturating_add(100)).ok()?;
            assemble(BALANCE, &[0x00, 1, 1, 2, value])
        }
        Request::SetPowerOff(when) => power_off(feature, when),
    }
}

/// The automatic power off, as a feature or as a command.
fn power_off(feature: bool, when: PowerOff) -> Option<Vec<u8>> {
    let (on, minutes) = match when {
        // the minutes jbl-ctl sends with off
        PowerOff::Never => (0, 120),
        PowerOff::After(minutes) => (1, minutes),
    };
    let [low, high] = u16::to_le_bytes(minutes);
    if feature {
        assemble(FEATURE, &[0x00, 0, FEATURE_POWER_OFF, 3, on, low, high])
    } else {
        assemble(POWER_OFF, &[on, low, high])
    }
}

/// Whether every tag of the built frame is on [`TAGS`], and none on [`NEVER_TAGS`]; and, where it sets them, whether each is a setting
/// or what kind of host this is. A product id, an address, a firmware version and a battery are only asked for.
fn tags_listed(bytes: &[u8]) -> bool {
    four::asked(bytes).is_some_and(|(command, tags)| {
        !tags.is_empty()
            && tags.iter().all(|tag| {
                TAGS.iter().any(|t| t.id == *tag)
                    && !NEVER_TAGS.iter().any(|n| n.tag == *tag)
                    && (command == four::GET
                        || four::Tag::ALL.iter().any(|t| t.id() == *tag && t.is_set()))
            })
    })
}

/// Whether the command and sub-command of the built frame are on [`SENT`], and the command is not
/// on [`NEVER_SENT`]. A feature by its number is one of the two this app knows.
fn listed(bytes: &[u8]) -> bool {
    let built = frames(bytes);
    let [frame] = built.as_slice() else {
        return false;
    };
    let sub = frame.payload.first().copied().unwrap_or_default();
    // Asking for the batteries has a payload of `00`, no sub-command.
    let id = u16::from_be_bytes([frame.command, sub]);
    SENT.iter().any(|s| s.id == id)
        && !NEVER_SENT.iter().any(|n| n.command == frame.command)
        && (frame.command != FEATURE || feature_known(&frame.payload))
        && (frame.command != TOUCH || touch_known(&frame.payload))
}

/// The question for everything, or the four gestures of one earbud with a set that the maker's app has.
fn touch_known(payload: &[u8]) -> bool {
    match payload {
        [1, 0xFF] => true,
        [0, pairs @ ..] => [Ear::Left, Ear::Right].into_iter().any(|ear| {
            let Message::Touch(said) = decode(&Frame {
                command: TOUCH,
                payload: [&[2], pairs].concat(),
            }) else {
                return false;
            };
            let keys = said.into_iter().flatten().find(|k| k.pairs(ear) == *pairs);
            keys.is_some_and(|k| k.set() != TouchSet::Other)
        }),
        _ => false,
    }
}

/// Ask or set, then the number of one feature: `000B` the automatic power off, `000C` spatial sound.
fn feature_known(payload: &[u8]) -> bool {
    matches!(
        payload,
        [1, 0, FEATURE_POWER_OFF | FEATURE_SPATIAL]
            | [0, 0, FEATURE_POWER_OFF, 3, _, _, _]
            | [0, 0, FEATURE_SPATIAL, 2, _, _]
    )
}

#[cfg(test)]
mod tests {
    use super::super::bases::MORE;
    use super::super::frame::tests::hex;
    use super::super::messages::{Equalizer, TouchKeys, VoiceLevel};
    use super::super::models::{BASES, JBL_MODELS, SettingBasis};
    use super::*;

    fn model(name: &str) -> &'static JblModel {
        JBL_MODELS.iter().find(|m| m.name == name).unwrap()
    }

    /// Every request with every value, sendable or not.
    fn every_request() -> Vec<Request> {
        let mut all = vec![
            Request::Info,
            Request::Battery,
            Request::NoiseMode,
            Request::AncLevel,
            Request::Equalizer,
            Request::Spatial,
            Request::LowVolumeEq,
            Request::SetLowVolumeEq(true),
            Request::SetLowVolumeEq(false),
            Request::VoicePrompts,
            Request::VoiceAware,
            Request::Balance,
            Request::Status,
            Request::Hello,
            Request::Adaptive,
            Request::Compensation,
            Request::AutoPlay,
            Request::Touch,
            Request::SetAdaptive(true),
            Request::SetAdaptive(false),
            Request::SetCompensation(true),
            Request::SetCompensation(false),
            Request::SetAutoPlay(true),
            Request::SetAutoPlay(false),
            Request::SetTouch(
                Ear::Left,
                TouchKeys::of(
                    TouchSet::Volume,
                    [None; 2],
                    super::super::messages::TouchPage {
                        play: 0x0A,
                        cycle: None,
                    },
                )
                .unwrap(),
            ),
            Request::SetVoicePrompts(true),
            Request::SetVoicePrompts(false),
            Request::SetPowerOff(PowerOff::Never),
        ];
        all.extend((i8::MIN..=i8::MAX).map(Request::SetBalance));
        all.extend((0..=300).map(|m| Request::SetPowerOff(PowerOff::After(m))));
        for level in [VoiceLevel::Low, VoiceLevel::Mid, VoiceLevel::High] {
            all.extend([true, false].map(|on| Request::SetVoiceAware(on, level)));
        }
        all.extend((0..=u8::MAX).map(Request::SetAncLevel));
        all.extend(
            [
                NoiseMode::NoiseCancelling,
                NoiseMode::AmbientAware,
                NoiseMode::TalkThru,
                NoiseMode::Off,
            ]
            .map(Request::SetNoiseMode),
        );
        all.extend(
            [
                Equalizer::Off,
                Equalizer::Jazz,
                Equalizer::Vocal,
                Equalizer::Bass,
                Equalizer::Club,
                Equalizer::Studio,
                Equalizer::ExtremeBass,
                Equalizer::Custom,
            ]
            .map(Request::SetEqualizer),
        );
        all.extend(
            [
                SpatialSound::Off,
                SpatialSound::Music,
                SpatialSound::Movie,
                SpatialSound::Game,
            ]
            .map(Request::SetSpatial),
        );
        all
    }

    fn id(bytes: &[u8]) -> u16 {
        let frame = frames(bytes).remove(0);
        u16::from_be_bytes([
            frame.command,
            frame.payload.first().copied().unwrap_or_default(),
        ])
    }

    // Rule H2
    #[test]
    fn every_sent_request_has_two_sources_that_agree_or_the_makers_app() {
        for s in SENT.iter().chain(TAGS) {
            let official = s.sources.iter().any(
                |source| matches!(source, Source::Command { url, .. } if url.contains("earshot")),
            );
            assert!(s.sources.len() >= 2 || official, "{:04X}", s.id);
            for source in s.sources {
                assert!(source.agrees_id(s.id), "{:04X}", s.id);
            }
        }
        for s in SENT {
            assert!(
                !NEVER_SENT
                    .iter()
                    .any(|n| n.command == s.id.to_be_bytes()[0])
            );
        }
    }

    /// The ids a frame is about: a command with its sub-command, or the tags.
    fn ids(bytes: &[u8]) -> Vec<u16> {
        four::asked(bytes).map_or_else(|| vec![id(bytes)], |(_, tags)| tags)
    }

    fn bases(model: &JblModel) -> impl Iterator<Item = &'static SettingBasis> {
        let id = model.product_id;
        BASES.iter().chain(MORE).filter(move |b| b.product_id == id)
    }

    // Rule H2: a change that no owner's program or capture shows rests on the maker's app, with the place in it, and nothing on that list
    // is missing on the model.
    #[test]
    fn every_change_taken_from_the_makers_app_names_the_place_in_it() {
        for b in BASES.iter().chain(MORE) {
            let id = b.id;
            assert_eq!(b.basis.lacks(id), None, "{:04X} {id:04X}", b.product_id);
            assert!(SENT.iter().chain(TAGS).any(|s| s.id == id), "{id:04X}");
        }
        // Two owners' programs or captures have these (`SENT`); on the Tune 780NC an owner's captures have all.
        let tried = |model: &JblModel| -> &'static [u16] {
            match model.name {
                "JBL Live 770NC" => &[
                    0x9110, 0x9113, 0xA203, 0x9D00, 0x9E00, 0x9303, 0x9800, 0xA800, 0x3301, 0x3300,
                ],
                "JBL Tune Flex 2" => &[0x9110, 0x9113, 0x9120, 0xA203],
                "JBL Wave Buds 2" => &[0x9110],
                _ => &[],
            }
        };
        for model in JBL_MODELS {
            let mut based: Vec<u16> = bases(model).map(|b| b.id).collect();
            based.extend(tried(model));
            based.sort_unstable();
            based.dedup();
            let mut sent: Vec<u16> = every_request()
                .into_iter()
                .filter(|r| format!("{r:?}").starts_with("Set"))
                .filter_map(|r| encode(model, r).ok())
                .flat_map(|bytes| ids(&bytes))
                .collect();
            sent.sort_unstable();
            sent.dedup();
            assert_eq!(sent, based, "{}", model.name);
        }
        assert_eq!(JBL_MODELS.len(), 65);
    }

    // Rule H2: everything but what an owner is known to have tried says so.
    #[test]
    fn only_what_an_owner_tried_goes_without_a_word() {
        let silent: Vec<_> = JBL_MODELS
            .iter()
            .filter(|m| m.untried.is_none())
            .map(|m| m.name)
            .collect();
        assert_eq!(silent, ["JBL Tune 780NC"]);
    }

    // provenance: observed, NeoHBz/JBLProtocol4 `notes/protocol.md` L161-L191 (e7a5a50): what the maker's app wrote to a real Tune 780NC, and
    // its owner from a computer. The question about the three modes is the owner's, `mac/probe6.py`; adaptive noise cancelling is composed from the
    // layout (earshot L359-L391).
    #[test]
    fn the_newest_frames_byte_for_byte() {
        let tune = model("JBL Tune 780NC");
        for (request, bytes) in [
            (Request::Hello, "00dd0200010005002f00010001"),
            (
                Request::SetNoiseMode(NoiseMode::NoiseCancelling),
                "00dd02000100050018000100ff",
            ),
            (
                Request::SetNoiseMode(NoiseMode::Off),
                "00dd020001000500180001007f",
            ),
            (
                Request::SetNoiseMode(NoiseMode::AmbientAware),
                "00dd02000100050019000100ff",
            ),
            (
                Request::SetNoiseMode(NoiseMode::TalkThru),
                "00dd0200010005001a000100ff",
            ),
            (
                Request::SetVoiceAware(true, VoiceLevel::High),
                "00dd0200010005002300010083",
            ),
            (
                Request::SetVoiceAware(false, VoiceLevel::High),
                "00dd0200010005002300010003",
            ),
            (Request::SetBalance(0), "00dd02000100050015000100b2"),
            (
                Request::SetSpatial(SpatialSound::Music),
                "00dd0200010005002200010082",
            ),
            (
                Request::SetSpatial(SpatialSound::Movie),
                "00dd0200010005002200010081",
            ),
            (
                Request::SetPowerOff(PowerOff::After(30)),
                "00dd020001000600120002000887",
            ),
            (
                Request::SetPowerOff(PowerOff::After(60)),
                "00dd02000100060012000200108e",
            ),
            (
                Request::SetPowerOff(PowerOff::Never),
                "00dd02000100060012000200201c",
            ),
            (Request::SetVoicePrompts(true), "00dd020001000500400c0100ff"),
            (Request::Balance, "00dd0100010002001500"),
            (Request::Battery, "00dd0100010002000d00"),
            (Request::NoiseMode, "00dd01000100060018001900 1a00"),
        ] {
            assert_eq!(encode(tune, request), Ok(hex(bytes)), "{request:?}");
        }
        assert_eq!(
            encode(model("JBL Tour One M3"), Request::SetAdaptive(true)),
            Ok(hex("00dd0200010005001b000100ff"))
        );
        // Earbuds have three batteries.
        assert_eq!(
            encode(model("JBL Tune Flex 3"), Request::Battery),
            Ok(hex("00dd0100010006000d000e00031f"))
        );
        // Not in this protocol, or in a form no source has whole.
        assert_eq!(
            encode(
                model("JBL Live 780NC"),
                Request::SetNoiseMode(NoiseMode::Off)
            ),
            Err(Refusal::NotOnModel)
        );
    }

    // provenance: derived-doc, earshot `jbl.md` L326, L332, L341 (2da98aa) and gijogadds `REA.md` L141-L145, L118 (797cb5a), the maker's app
    #[test]
    fn features_adaptive_and_wearing_as_the_makers_app_sends_them() {
        let (buds, live) = (model("JBL Tune Buds 2"), model("JBL Live 670NC"));
        for (model, request, bytes) in [
            (buds, Request::Status, "aa 06 03 00 01 00 0b"),
            (
                buds,
                Request::SetPowerOff(PowerOff::After(30)),
                "aa 06 07 00 00 00 0b 03 01 1e 00",
            ),
            (buds, Request::Spatial, "aa 06 03 00 01 00 0c"),
            (
                buds,
                Request::SetSpatial(SpatialSound::Music),
                "aa 06 06 00 00 00 0c 02 01 02",
            ),
            (buds, Request::SetAdaptive(true), "aa 91 03 20 01 01"),
            (buds, Request::SetCompensation(false), "aa 91 03 20 08 00"),
            (
                buds,
                Request::SetVoiceAware(true, VoiceLevel::Low),
                "aa 98 03 00 01 01",
            ),
            (live, Request::AutoPlay, "aa 21 01 38"),
            (live, Request::SetAutoPlay(true), "aa 35 01 01"),
            (live, Request::SetAutoPlay(false), "aa 35 01 00"),
        ] {
            assert_eq!(encode(model, request), Ok(hex(bytes)), "{request:?}");
        }
    }

    #[test]
    fn no_tag_is_on_both_lists() {
        for never in NEVER_TAGS {
            assert!(!TAGS.iter().any(|t| t.id == never.tag), "{}", never.name);
            let set = [
                &[0x00, 0xDD, 2, 0, 1, 0, 5, 0][..],
                &never.tag.to_le_bytes(),
                &[1, 0, 0],
            ]
            .concat();
            assert!(!tags_listed(&set) && !listed(&set), "{}", never.name);
        }
        for tag in four::Tag::ALL {
            assert!(TAGS.iter().any(|t| t.id == tag.id()), "{tag:?}");
        }
        assert_eq!(TAGS.len(), four::Tag::ALL.len());
    }

    // provenance: derived-doc, read 2026-12-25: earshot's jbl.md L330-L347 (2da98aa, JBL Headphones 5.37.10), gijogadds' REA.md L290-L296 (797cb5a,
    // 5.38.2) and Gadgetbridge JblTwsSupport.java L498-L507, L516-L520 and L633-L645 (a96c488)
    #[test]
    fn the_earbuds_are_sent_what_the_makers_app_sends() {
        for name in ["JBL TUNE BUDS", "JBL Tune Buds 2"] {
            for (request, bytes) in [
                (Request::NoiseMode, "aa 91 01 11"),
                (
                    Request::SetNoiseMode(NoiseMode::NoiseCancelling),
                    "aa 91 07 10 01 01 02 00 03 00",
                ),
                (
                    Request::SetNoiseMode(NoiseMode::AmbientAware),
                    "aa 91 07 10 01 00 02 01 03 00",
                ),
                (
                    Request::SetNoiseMode(NoiseMode::TalkThru),
                    "aa 91 07 10 01 00 02 00 03 01",
                ),
                (Request::SetNoiseMode(NoiseMode::Off), "aa 91 01 13"),
            ] {
                assert_eq!(encode(model(name), request), Ok(hex(bytes)), "{name}");
            }
        }
        for name in [
            "JBL TUNE BUDS",
            "JBL Tune Buds 2",
            "JBL Tune Flex 2",
            "JBL Wave Buds 2",
        ] {
            for (request, bytes) in [
                (Request::VoicePrompts, "aa 93 01 04"),
                (Request::SetVoicePrompts(true), "aa 93 02 03 01"),
                (Request::Balance, "aa a8 01 01"),
                (Request::SetBalance(0), "aa a8 05 00 01 01 02 64"),
                (Request::SetBalance(-10), "aa a8 05 00 01 01 02 5a"),
            ] {
                assert_eq!(encode(model(name), request), Ok(hex(bytes)), "{name}");
            }
        }
        let buds2 = model("JBL Tune Buds 2");
        assert_eq!(
            encode(buds2, Request::SetAncLevel(7)),
            Ok(hex("aa 91 03 20 04 07"))
        );
        for preset in [Equalizer::Jazz, Equalizer::Studio, Equalizer::ExtremeBass] {
            let set = Request::SetEqualizer(preset);
            assert_eq!(encode(buds2, set), encode(model("JBL Live 770NC"), set));
        }
    }

    // Rule H1: a command on neither list, or on the denylist, is refused.
    #[test]
    fn a_command_off_the_list_is_refused() {
        for n in NEVER_SENT {
            for payload in [&[][..], &[0], &[1]] {
                let bytes = assemble(n.command, payload).unwrap();
                assert!(!listed(&bytes), "{:02X}", n.command);
            }
        }
        assert!(!listed(&hex("aa 91 02 00 05")));
        assert!(!listed(&hex("aa 77 01 01")));
        assert!(!listed(&hex("aa 91 01 11 aa 95 00")));
        assert!(listed(&hex("aa 91 01 11")));
    }

    // The guard refuses by itself what `encode` would not build either: the bytes are handed to it.
    #[test]
    fn the_guard_knows_which_features_and_tags_may_be_set() {
        for bytes in ["aa 06 03 00 01 00 0b", "aa 06 06 00 00 00 0c 02 01 02"] {
            assert!(listed(&hex(bytes)), "{bytes}");
        }
        for number in 0..=u8::MAX {
            for other in [0, 1] {
                let known = other == 0 && matches!(number, 0x0B | 0x0C);
                let ask = assemble(FEATURE, &[1, other, number]).unwrap();
                let value: &[u8] = if number == 0x0C {
                    &[2, 1, 2]
                } else {
                    &[3, 1, 30, 0]
                };
                let set = assemble(FEATURE, &[&[0, other, number], value].concat()).unwrap();
                assert_eq!(listed(&ask), known, "ask {other:02X}{number:02X}");
                assert_eq!(listed(&set), known, "set {other:02X}{number:02X}");
            }
        }
        // a frame without the whole number, or one that asks for several
        for bytes in [
            "aa 06 01 00",
            "aa 06 02 00 00",
            "aa 06 05 00 01 00 0b 00 01",
            "aa 06 05 00 00 00 0b 01 01",
        ] {
            assert!(!listed(&hex(bytes)), "{bytes}");
        }
        for tag in four::Tag::ALL {
            let id = tag.id().to_le_bytes();
            let get = [&[0x00, 0xDD, 1, 0, 1, 0, 2, 0][..], &id].concat();
            let set = [&[0x00, 0xDD, 2, 0, 1, 0, 5, 0][..], &id, &[1, 0, 1]].concat();
            let only_read = matches!(
                tag,
                four::Tag::Product
                    | four::Tag::Address
                    | four::Tag::Firmware
                    | four::Tag::Left
                    | four::Tag::Right
                    | four::Tag::Case
            );
            assert!(tags_listed(&get) || tag == four::Tag::Host, "{tag:?}");
            assert_eq!(tags_listed(&set), !only_read, "{tag:?}");
        }
    }

    #[test]
    fn nothing_outside_the_list_can_be_built() {
        for model in JBL_MODELS {
            for request in every_request() {
                if let Ok(bytes) = encode(model, request) {
                    for id in ids(&bytes) {
                        assert!(SENT.iter().chain(TAGS).any(|s| s.id == id), "{request:?}");
                    }
                }
            }
        }
    }

    // provenance: derived-doc. Reads: duskyme (b8bb0ed) ProtocolTests.cs:13-14, :175-176, jblcli
    // (0376a54) live770nc_capture.json. Noise control and level: duskyme :58-68, OpenHeadphones
    // (dfb48e8) src/protocol/jbl.rs:305-308. Spatial and low-volume: jblcli hp_bes.py:95-110.
    #[test]
    fn requests_byte_for_byte() {
        let (live, flex) = (model("JBL Live 770NC"), model("JBL Tune Flex 2"));
        for (model, request, bytes) in [
            (flex, Request::Info, "aa 11 00"),
            (flex, Request::Battery, "aa 25 01 00"),
            (flex, Request::NoiseMode, "aa 91 01 11"),
            (flex, Request::AncLevel, "aa 91 01 21"),
            (flex, Request::Equalizer, "aa a2 02 01 ff"),
            (live, Request::Spatial, "aa 9d 01 01"),
            (live, Request::LowVolumeEq, "aa 9e 01 01"),
            (
                flex,
                Request::SetNoiseMode(NoiseMode::NoiseCancelling),
                "aa 91 07 10 01 01 02 00 03 00",
            ),
            (
                flex,
                Request::SetNoiseMode(NoiseMode::AmbientAware),
                "aa 91 07 10 01 00 02 01 03 00",
            ),
            (
                flex,
                Request::SetNoiseMode(NoiseMode::TalkThru),
                "aa 91 07 10 01 00 02 00 03 01",
            ),
            (flex, Request::SetNoiseMode(NoiseMode::Off), "aa 91 01 13"),
            (flex, Request::SetAncLevel(5), "aa 91 03 20 04 05"),
            (
                live,
                Request::SetSpatial(SpatialSound::Game),
                "aa 9d 03 00 01 03",
            ),
            (
                live,
                Request::SetSpatial(SpatialSound::Off),
                "aa 9d 03 00 00 01",
            ),
            (live, Request::SetLowVolumeEq(true), "aa 9e 02 00 01"),
            // jbl-ctl (0927c9f) jbl.py:149-276 and README.md:119-136, on a Live 770NC; the same layouts in PairFree (0ebba78)
            // docs/jbl/PROTOCOL.md:119-135, :197 and :211-213
            (live, Request::VoicePrompts, "aa 93 01 04"),
            (live, Request::SetVoicePrompts(false), "aa 93 02 03 00"),
            (live, Request::VoiceAware, "aa 98 01 01"),
            (
                live,
                Request::SetVoiceAware(true, VoiceLevel::High),
                "aa 98 03 00 03 01",
            ),
            (
                live,
                Request::SetVoiceAware(false, VoiceLevel::Mid),
                "aa 98 03 00 02 00",
            ),
            (live, Request::Balance, "aa a8 01 01"),
            (live, Request::SetBalance(-15), "aa a8 05 00 01 01 02 55"),
            (live, Request::SetBalance(15), "aa a8 05 00 01 01 02 73"),
            (live, Request::Status, "aa 21 01 30"),
            (
                live,
                Request::SetPowerOff(PowerOff::After(30)),
                "aa 33 03 01 1e 00",
            ),
            (
                live,
                Request::SetPowerOff(PowerOff::After(120)),
                "aa 33 03 01 78 00",
            ),
            (
                live,
                Request::SetPowerOff(PowerOff::Never),
                "aa 33 03 00 78 00",
            ),
        ] {
            assert_eq!(encode(model, request), Ok(hex(bytes)), "{request:?}");
        }
    }

    // provenance: observed (Wave Buds 2, 2026-09-17, btgatt-client; ncr/omarchy-headphones
    // a342576 docs/captures/jbl-wave-buds-2.txt:65, "set off", which the earbuds report back at
    // 11.40 as `12 01 00 02 00 03 00`), and derived-doc AhmadRun/jbl-control (a276b85)
    // bin/jbl/protocol.py:138 `mode_set("off")`, the same bytes, tried on a Wave Buds 2.
    #[test]
    fn the_wave_buds_2_are_switched_off_with_no_mode_on() {
        assert_eq!(
            encode(
                model("JBL Wave Buds 2"),
                Request::SetNoiseMode(NoiseMode::Off)
            ),
            Ok(hex("aa 91 07 10 01 00 02 00 03 00"))
        );
        // The short form was never shown on this model.
        assert_eq!(
            encode(
                model("JBL Live 770NC"),
                Request::SetNoiseMode(NoiseMode::Off)
            ),
            Ok(hex("aa 91 01 13"))
        );
    }

    // provenance: observed (Live 770NC, the maker's app, 2026-12-14; jblcli 0376a54
    // tests/fixtures/live770nc_capture.json `eq_set`)
    #[test]
    fn presets_are_the_captured_frames() {
        for (preset, bytes) in [
            (
                Equalizer::Studio,
                "aaa274000307000000003000000000000000000a01000000c0000000420a01000080bf000080420a01000080bf0000fa420a01000000bf00007a430a01000000000000fa430a010000000000007a440a01000000000000fa440a010000000000007a450a01000000000000fa450a010000000000007a460a",
            ),
            (
                Equalizer::Bass,
                "aaa274000303000000003000000000000000000a0100008040000000420a0100008040000080420a01000040400000fa420a010000204000007a430a010000003f0000fa430a010000000000007a440a01000000000000fa440a010000000000007a450a01000000000000fa450a010000000000007a460a",
            ),
            (
                Equalizer::Club,
                "aaa274000306000000003000000000000000000a0100000040000000420a010000c03f000080420a010000803f0000fa420a010000000000007a430a01000000000000fa430a010000000000007a440a01000000000000fa440a010000803f00007a450a010000803f0000fa450a010000004000007a460a",
            ),
            (
                Equalizer::ExtremeBass,
                "aaa274000309000000003000000000000000000a0100008040000000420a0100009040000080420a01000090400000fa420a010000604000007a430a01000080bf0000fa430a010000000000007a440a01000000000000fa440a010000004000007a450a01000000400000fa450a010000000000007a460a",
            ),
            (
                Equalizer::Vocal,
                "aaa274000302000000003000000000000000000a010000c0bf000000420a01000040c0000080420a01000040c00000fa420a010000803f00007a430a01000060400000fa430a010000604000007a440a01000040400000fa440a010000c03f00007a450a01000000000000fa450a010000c0bf00007a460a",
            ),
            (
                Equalizer::Jazz,
                "aaa274000301000000003000000000000000000a0100008040000000420a0100004040000080420a010000803f0000fa420a010000204000007a430a010000c0bf0000fa430a010000c0bf00007a440a01000000000000fa440a010000803f00007a450a01000040400000fa450a010000804000007a460a",
            ),
        ] {
            for name in ["JBL Live 770NC", "JBL Tune Flex 2"] {
                assert_eq!(
                    encode(model(name), Request::SetEqualizer(preset)),
                    Ok(hex(bytes)),
                    "{preset:?}"
                );
            }
        }
    }

    #[test]
    fn what_a_model_does_not_have_is_refused() {
        let (flex, wave, tune) = (
            model("JBL Tune Flex 2"),
            model("JBL Wave Buds 2"),
            model("JBL TUNE BUDS"),
        );
        for (model, request) in [
            (wave, Request::SetSpatial(SpatialSound::Music)),
            (flex, Request::LowVolumeEq),
            (flex, Request::Hello),
            (wave, Request::SetAdaptive(true)),
            (tune, Request::AncLevel),
            (wave, Request::SetEqualizer(Equalizer::Bass)),
            (wave, Request::SetAncLevel(3)),
            (tune, Request::VoiceAware),
            (tune, Request::Equalizer),
            (flex, Request::VoiceAware),
            (wave, Request::VoiceAware),
            (tune, Request::SetPowerOff(PowerOff::Never)),
        ] {
            assert_eq!(encode(model, request), Err(Refusal::NotOnModel));
        }
        for request in [
            Request::SetAncLevel(0),
            Request::SetAncLevel(8),
            Request::SetEqualizer(Equalizer::Off),
            Request::SetEqualizer(Equalizer::Custom),
        ] {
            assert_eq!(encode(flex, request), Err(Refusal::InvalidValue));
        }
        for request in [
            Request::SetBalance(-16),
            Request::SetBalance(16),
            Request::SetPowerOff(PowerOff::After(0)),
            Request::SetPowerOff(PowerOff::After(15)),
        ] {
            assert_eq!(
                encode(model("JBL Live 770NC"), request),
                Err(Refusal::InvalidValue)
            );
        }
    }

    /// What an answer about the touch controls says.
    fn said(payload: &str) -> [Option<TouchKeys>; 2] {
        let frame = Frame {
            command: TOUCH,
            payload: hex(payload),
        };
        let Message::Touch(ears) = decode(&frame) else {
            panic!("not the touch controls");
        };
        ears
    }

    /// The bytes that put `set` on `ear` while the earbuds do `now`.
    fn change(
        ear: Ear,
        set: TouchSet,
        now: [Option<TouchKeys>; 2],
        m: &JblModel,
    ) -> Option<Vec<u8>> {
        let keys = TouchKeys::of(set, now, m.touch.unwrap())?;
        Some(encode(m, Request::SetTouch(ear, keys)).unwrap())
    }

    // provenance: observed by others, PairFree 67877f47 `data/jbl/reports/2100_2.9.0_0.24.2.txt` (a real Wave Buds 2, firmware 2.9.0) and
    // `20B9_6.1.0.txt` (a real TUNE BUDS, firmware 6.1.0): what they answered. The changes are the maker's app's sets (PROTOCOL.md L272-L302).
    #[test]
    fn the_touch_controls_of_real_earbuds_and_a_change_of_one_earbud() {
        let waves = said("02 06 0d 07 04 08 00 0c a1 09 0a 0a 05 0b 06 0e a1");
        let tune = said(
            "02 00 00 01 00 02 00 03 00 04 00 05 00 06 0d 07 04 08 00 09 0a 0a 05 0b 06 0c a1 0d 00 0e a1 0f 00",
        );
        assert_eq!(waves, tune);
        let sets = waves.map(|k| k.unwrap().set());
        assert_eq!(sets, [TouchSet::NoiseControl, TouchSet::Playback]);
        let buds = model("JBL Wave Buds 2");
        assert_eq!(encode(buds, Request::Touch).unwrap(), hex("aa 77 02 01 ff"));
        for (ear, set, bytes) in [
            (
                Ear::Left,
                TouchSet::Volume,
                "aa 77 09 00 06 01 07 02 08 00 0c a1",
            ),
            (
                Ear::Left,
                TouchSet::Playback,
                "aa 77 09 00 06 0a 07 05 08 06 0c a1",
            ),
            // The modes that a tap goes through stay the ones the other earbud has.
            (
                Ear::Right,
                TouchSet::NoiseControl,
                "aa 77 09 00 09 0d 0a 04 0b 00 0e a1",
            ),
            (
                Ear::Right,
                TouchSet::Nothing,
                "aa 77 09 00 09 00 0a 00 0b 00 0e 00",
            ),
        ] {
            assert_eq!(
                change(ear, set, waves, buds).unwrap(),
                hex(bytes),
                "{set:?}"
            );
        }
    }

    // provenance: as above; the answers here are made up.
    #[test]
    fn the_touch_controls_keep_what_the_app_keeps() {
        let buds = model("JBL Wave Buds 2");
        // Another assistant than the phone's was chosen: only the playback set has it.
        let google = said("02 06 0a 07 05 08 06 0c a4 09 01 0a 02 0b 00 0e 00");
        assert_eq!(
            google.map(|k| k.unwrap().set()),
            [TouchSet::Playback, TouchSet::Volume]
        );
        assert_eq!(
            change(Ear::Right, TouchSet::Playback, google, buds).unwrap(),
            hex("aa 77 09 00 09 0a 0a 05 0b 06 0e a4")
        );
        assert_eq!(
            change(Ear::Left, TouchSet::Volume, google, buds).unwrap(),
            hex("aa 77 09 00 06 01 07 02 08 00 0c 00")
        );
        // Neither the earbuds nor a source say which modes a tap goes through.
        let none = said("02 06 00 07 00 08 00 0c 00 09 00 0a 00 0b 00 0e 00");
        assert_eq!(
            change(
                Ear::Left,
                TouchSet::NoiseControl,
                none,
                model("JBL WAVE BUDS")
            ),
            None
        );
        assert!(
            change(
                Ear::Left,
                TouchSet::NoiseControl,
                none,
                model("JBL TUNE FLEX")
            )
            .is_some()
        );
        assert_eq!(change(Ear::Left, TouchSet::Other, none, buds), None);
        // One earbud of two, and what no set is.
        assert_eq!(said("02 06 0d 07 04 08 00 0c a1")[1], None);
        let odd = said("02 06 05 07 04 08 00 0c a1 09 0a 0a 05 0b 06 0e a1");
        assert_eq!(odd[0].unwrap().set(), TouchSet::Other);
        for refused in [
            "aa 77 09 00 06 05 07 04 08 00 0c a1",
            "aa 77 03 00 06 01",
            "aa 77 09 00 06 01 0a 02 08 00 0c a1",
            "aa 77 02 01 06",
        ] {
            assert!(!listed(&hex(refused)), "{refused}");
        }
        assert!(listed(&hex("aa 77 09 00 06 01 07 02 08 00 0c a1")));
    }
}
