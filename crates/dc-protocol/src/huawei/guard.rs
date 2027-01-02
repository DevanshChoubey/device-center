// The command numbers are facts from the projects named beside each entry, read on 2026-12-21; see
// `docs/huawei-id-audit.md` for what each one is and which of them are independent. The code is ours.

//! The Huawei and Honor wire guard: which requests this app may send, and which it must never send.
//!
//! [`encode`] is the only way a session builds bytes to send. It takes the model, so a request is
//! built only where the model's row says that model takes it, and every command it builds is on the
//! list of that model's maker: [`SENT_HUAWEI`] or [`SENT_HONOR`]. A command proven on Huawei
//! earbuds is not proven on Honor ones: `2B 6C` changes low latency on Huawei earbuds and dual
//! connection on the Honor CHOICE X5s Pro.

use thiserror::Error;

use super::frame::assemble;
use super::gestures::Row;
use super::messages::{
    AI_AWARENESS, AI_AWARENESS_SET, AWARENESS_TIME, AWARENESS_TIME_SET, BATTERY, CancellingLevel,
    DOUBLE_TAP, DOUBLE_TAP_SET, EQ, EQ_SET, HOLD, HOLD_MODES, HOLD_MODES_SET, HOLD_SET, INFO,
    LATENCY, NOISE, NOISE_OLD, NOISE_SET, NoiseMode, PINCH, PINCH_SET, Request, SWIPE, SWIPE_SET,
    Side, TOUCH, TOUCH_SET, TRIPLE_TAP, TRIPLE_TAP_SET, WEAR, WEAR_SET,
};
use super::models::{Feature, HuaweiModel, Maker, NAME_ONLY, Second};
use crate::wire::Source;

/// A command we send.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sent {
    /// The command.
    pub command: u16,
    /// What it does, in our words.
    pub what: &'static str,
    /// Whether it changes something on the earbuds.
    pub changes: bool,
    /// Two sources that do not take it from each other; for the time of AI awareness, Honor's app
    /// and its use on a real pair.
    pub sources: [Source; 2],
}

/// Commands that must never be sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NeverSent {
    /// The first command.
    pub first: u16,
    /// The last command, the same as the first for one command.
    pub last: u16,
    /// What it does.
    pub name: &'static str,
    /// Where that is written down.
    pub why: &'static str,
}

macro_rules! source {
    ($repo:literal, $commit:literal, $at:literal, $name:literal, $id:expr) => {
        Source::Command {
            name: $name,
            id: $id,
            url: concat!("https://github.com/", $repo, "/blob/", $commit, "/", $at),
            date: "2026-12-21",
        }
    };
}

/// Captures of Huawei's app and of real earbuds.
macro_rules! huaweipods {
    ($at:literal, $name:literal, $id:expr) => {
        source!(
            "Nshpiter/HuaweiPods",
            "bb3ffacc04f0e207e4f43b75878c8138b8c8bb61",
            $at,
            $name,
            $id
        )
    };
}
/// Numbers read from Huawei's own app.
macro_rules! pairfree {
    ($line:literal, $name:literal, $id:expr) => {
        source!(
            "Omega-Destroyer/PairFree",
            "0ebba7871fb916dfbd3cf61c94c54fe7cfde4951",
            $line,
            $name,
            $id
        )
    };
}
/// Written and read back on real Honor CHOICE Earbuds X5 Pro.
macro_rules! mfbuds {
    ($line:literal, $name:literal, $id:expr) => {
        source!(
            "MrFrederic/MFBuds",
            "e5aaee31354b003411b68f89a90da771e43d2342",
            $line,
            $name,
            $id
        )
    };
}

/// Frames of Honor's own app with real HONOR Earbuds 3 Pro.
macro_rules! openfreebuds {
    ($line:literal, $name:literal, $id:expr) => {
        Source::Command {
            name: $name,
            id: $id,
            url: concat!(
                "https://github.com/melianmiko/OpenFreebuds/blob/d362277b14e5be3cebcf654e2d97cd1855717f55/",
                "openfreebuds/driver/huawei/test/test_honor_3_pro.py#",
                $line
            ),
            date: "2026-12-29",
        }
    };
}
/// Frames and commands of Huawei earbuds.
macro_rules! openfreebuds_huawei {
    ($at:literal, $name:literal, $id:expr) => {
        Source::Command {
            name: $name,
            id: $id,
            url: concat!(
                "https://github.com/melianmiko/OpenFreebuds/blob/d362277b14e5be3cebcf654e2d97cd1855717f55/",
                $at
            ),
            date: "2026-12-29",
        }
    };
}
/// Huawei's own apps, read by `PairFree`.
macro_rules! pairfree_app {
    ($at:literal, $name:literal, $id:expr) => {
        Source::Command {
            name: $name,
            id: $id,
            url: concat!(
                "https://github.com/Omega-Destroyer/PairFree/blob/629c1344a354dc25a29b02ee1e3cf8718f97fafa/",
                $at
            ),
            date: "2026-12-29",
        }
    };
}
/// Honor's own app (AI Space 10.63.11.300), read by `PairFree`.
macro_rules! ai_space {
    ($line:literal, $name:literal, $id:expr) => {
        Source::Command {
            name: $name,
            id: $id,
            url: concat!(
                "https://github.com/Omega-Destroyer/PairFree/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/",
                "docs/honor/PROTOCOL.md#",
                $line
            ),
            date: "2026-12-29",
        }
    };
}

/// Commands that rest on one official source (rule H2), a published reading of the maker's app that names the place. They are
/// kept apart from [`SENT_HUAWEI`], whose entries have two sources each.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Official {
    /// The command.
    pub command: u16,
    /// What it does.
    pub what: &'static str,
    /// The app and the place in it.
    pub place: &'static str,
    /// Where it is read.
    pub source: Source,
}

/// The commands of Huawei's app that no second source has.
pub static OFFICIAL_HUAWEI: &[Official] = &[
    Official {
        command: TOUCH,
        what: "ask whether the touch controls are on",
        place: "HUAWEI AI Life's Smart Audio plugin, touch enable of the FreeBuds Studio",
        source: pairfree_app!("docs/huawei/PROTOCOL.md#L123", "Touch enable", 0x012D),
    },
    Official {
        command: TOUCH_SET,
        what: "turn the touch controls on or lock them",
        place: "HUAWEI AI Life's Smart Audio plugin, touch enable of the FreeBuds Studio",
        source: pairfree_app!("docs/huawei/PROTOCOL.md#L123", "Touch enable", 0x012C),
    },
    Official {
        command: NOISE_OLD,
        what: "ask for noise control as the oldest models do",
        place: "HUAWEI AI Life's Smart Audio plugin, its legacy ANC switch",
        source: pairfree_app!("docs/huawei/PROTOCOL.md#L118", "Legacy ANC switch", 0x2B05),
    },
];

/// Every command sent to Huawei earbuds.
pub static SENT_HUAWEI: &[Sent] = &[
    Sent {
        command: INFO,
        what: "ask for the model and the firmware version",
        changes: false,
        sources: [
            huaweipods!(
                "app/src/test/java/moe/chenxy/huaweipods/pods/HuaweiAncPacketsTest.kt#L259",
                "device info query",
                0x0107
            ),
            pairfree!("docs/huawei/PROTOCOL.md#L113", "Version/info", 0x0107),
        ],
    },
    Sent {
        command: BATTERY,
        what: "ask for the batteries",
        changes: false,
        sources: [
            huaweipods!(
                "app/src/test/java/moe/chenxy/huaweipods/pods/HuaweiAncPacketsTest.kt#L187",
                "batteryQuery",
                0x0108
            ),
            pairfree!("docs/huawei/PROTOCOL.md#L114", "Battery", 0x0108),
        ],
    },
    Sent {
        command: NOISE,
        what: "ask for noise control",
        changes: false,
        sources: [
            huaweipods!(
                "app/src/test/java/moe/chenxy/huaweipods/pods/HuaweiAncPacketsTest.kt#L276",
                "currentStateQuery",
                0x2B2A
            ),
            pairfree!("docs/huawei/PROTOCOL.md#L145", "NOISE_READ", 0x2B2A),
        ],
    },
    Sent {
        command: NOISE_SET,
        what: "change the noise control mode or the noise cancelling level",
        changes: true,
        sources: [
            huaweipods!(
                "app/src/test/java/moe/chenxy/huaweipods/pods/HuaweiAncPacketsTest.kt#L24",
                "FreeBuds 5 mode packets match verified capture",
                0x2B04
            ),
            pairfree!("docs/huawei/PROTOCOL.md#L145", "NOISE_SET", 0x2B04),
        ],
    },
    Sent {
        command: WEAR,
        what: "ask for wearing detection",
        changes: false,
        sources: [
            huaweipods!(
                "app/src/test/java/moe/chenxy/huaweipods/pods/HuaweiWearDetectionControllerTest.kt#L25",
                "stateQueryPacket",
                0x2B11
            ),
            pairfree!("docs/huawei/PROTOCOL.md#L159", "WEAR_READ", 0x2B11),
        ],
    },
    Sent {
        command: WEAR_SET,
        what: "change wearing detection",
        changes: true,
        sources: [
            huaweipods!(
                "app/src/test/java/moe/chenxy/huaweipods/pods/HuaweiWearDetectionControllerTest.kt#L30",
                "captured models share exact wear detection packets",
                0x2B10
            ),
            pairfree!("docs/huawei/PROTOCOL.md#L159", "WEAR_SET", 0x2B10),
        ],
    },
    Sent {
        command: LATENCY,
        what: "ask for low latency (tag 2) and change it (tag 1)",
        changes: true,
        sources: [
            huaweipods!(
                "app/src/test/java/moe/chenxy/huaweipods/pods/HuaweiLowLatencyControllerTest.kt#L25",
                "low latency packets",
                0x2B6C
            ),
            pairfree!("docs/huawei/PROTOCOL.md#L159", "LOW_LATENCY", 0x2B6C),
        ],
    },
    Sent {
        command: EQ,
        what: "ask for the equalizer",
        changes: false,
        sources: [
            source!(
                "librebuds/librebuds",
                "c7b0833e73e15c427719ed2b684060a98f67cb75",
                "test-vectors/round2/equalizer.jsonl#L1",
                "equalizer, captured replies",
                0x2B4A
            ),
            pairfree!("docs/huawei/PROTOCOL.md#L151", "EQ_READ", 0x2B4A),
        ],
    },
    Sent {
        command: EQ_SET,
        what: "change the equalizer preset",
        changes: true,
        sources: [
            huaweipods!(
                "app/src/test/java/moe/chenxy/huaweipods/pods/HuaweiEqualizerCodecTest.kt#L58",
                "equalizer preset packets",
                0x2B49
            ),
            pairfree!("docs/huawei/PROTOCOL.md#L151", "EQ_SET", 0x2B49),
        ],
    },
    Sent {
        command: DOUBLE_TAP,
        what: "ask for the double taps",
        changes: false,
        sources: [
            openfreebuds_huawei!(
                "openfreebuds/driver/huawei/test/test_gestures.py#L45",
                "double tap, read from real earbuds",
                0x0120
            ),
            pairfree_app!("docs/huawei/PROTOCOL.md#L115", "Double tap", 0x0120),
        ],
    },
    Sent {
        command: DOUBLE_TAP_SET,
        what: "change the double tap of one earbud or of both",
        changes: true,
        sources: [
            openfreebuds_huawei!(
                "openfreebuds/driver/huawei/test/test_gestures.py#L47",
                "left double tap to next",
                0x011F
            ),
            pairfree_app!("docs/huawei/PROTOCOL.md#L115", "Double tap", 0x011F),
        ],
    },
    Sent {
        command: TRIPLE_TAP,
        what: "ask for the triple taps",
        changes: false,
        sources: [
            openfreebuds_huawei!(
                "openfreebuds/driver/huawei/test/test_buds_se4.py#L134",
                "triple tap, read",
                0x0126
            ),
            pairfree_app!("docs/huawei/PROTOCOL.md#L116", "Triple tap", 0x0126),
        ],
    },
    Sent {
        command: TRIPLE_TAP_SET,
        what: "change the triple tap of one earbud",
        changes: true,
        sources: [
            openfreebuds_huawei!(
                "openfreebuds/driver/huawei/test/test_buds_se4.py#L136",
                "left triple tap to next",
                0x0125
            ),
            pairfree_app!("docs/huawei/PROTOCOL.md#L116", "Triple tap", 0x0125),
        ],
    },
    Sent {
        command: HOLD,
        what: "ask what press and hold does",
        changes: false,
        sources: [
            openfreebuds_huawei!(
                "openfreebuds/driver/huawei/test/test_gestures.py#L90",
                "long tap, read from real earbuds",
                0x2B17
            ),
            pairfree_app!("docs/huawei/PROTOCOL.md#L121", "Long press", 0x2B17),
        ],
    },
    Sent {
        command: HOLD_SET,
        what: "change what press and hold does on one earbud",
        changes: true,
        sources: [
            openfreebuds_huawei!(
                "openfreebuds/driver/huawei/test/test_buds_se4.py#L161",
                "left long tap to the assistant",
                0x2B16
            ),
            pairfree_app!("docs/huawei/PROTOCOL.md#L121", "Long press", 0x2B16),
        ],
    },
    Sent {
        command: HOLD_MODES,
        what: "ask for the modes press and hold steps through",
        changes: false,
        sources: [
            openfreebuds_huawei!(
                "openfreebuds/driver/huawei/test/test_gestures.py#L92",
                "long tap modes, read from real earbuds",
                0x2B19
            ),
            pairfree_app!(
                "docs/huawei/PROTOCOL.md#L122",
                "Long-press noise cycle",
                0x2B19
            ),
        ],
    },
    Sent {
        command: HOLD_MODES_SET,
        what: "change the modes press and hold on one earbud steps through",
        changes: true,
        sources: [
            openfreebuds_huawei!(
                "openfreebuds/driver/huawei/test/test_gestures.py#L94",
                "right long tap modes to off and awareness",
                0x2B18
            ),
            pairfree_app!(
                "docs/huawei/PROTOCOL.md#L122",
                "Long-press noise cycle",
                0x2B18
            ),
        ],
    },
    Sent {
        command: SWIPE,
        what: "ask for the swipe",
        changes: false,
        sources: [
            openfreebuds_huawei!(
                "openfreebuds/driver/huawei/test/test_gestures.py#L15",
                "swipe, read from real earbuds",
                0x2B1F
            ),
            pairfree_app!("docs/huawei/PROTOCOL.md#L159", "swipe 2B 1F", 0x2B1F),
        ],
    },
    Sent {
        command: SWIPE_SET,
        what: "change the swipe",
        changes: true,
        sources: [
            openfreebuds_huawei!(
                "openfreebuds/driver/huawei/test/test_gestures.py#L17",
                "swipe off",
                0x2B1E
            ),
            pairfree_app!("docs/huawei/PROTOCOL.md#L159", "swipe 2B 1E", 0x2B1E),
        ],
    },
    Sent {
        command: PINCH,
        what: "ask for one pinch",
        changes: false,
        sources: [
            openfreebuds_huawei!(
                "openfreebuds/driver/huawei/handler/action_pinch_ext.py#L7",
                "CMD_PINCH_EXT_READ",
                0x2B93
            ),
            pairfree_app!("docs/huawei/PROTOCOL.md#L206", "Modern pinch", 0x2B93),
        ],
    },
    Sent {
        command: PINCH_SET,
        what: "change one pinch",
        changes: true,
        sources: [
            openfreebuds_huawei!(
                "openfreebuds/driver/huawei/test/test_buds7.py#L105",
                "pinch, captured from AI Life (FreeBuds 7)",
                0x2B92
            ),
            pairfree_app!("docs/huawei/PROTOCOL.md#L206", "Modern pinch", 0x2B92),
        ],
    },
];

/// Every command sent to Honor earbuds.
pub static SENT_HONOR: &[Sent] = &[
    Sent {
        command: INFO,
        what: "ask for the model and the firmware version",
        changes: false,
        sources: [
            mfbuds!("docs/protocol.md#L35", "Device info", 0x0107),
            source!(
                "UgurErdgn/EarLink",
                "d5102c2877d5e51fefa662e0bb4b189dde6b8fb8",
                "android/HonorInfo.java#L26",
                "firmware request (HONOR Earbuds 4)",
                0x0107
            ),
        ],
    },
    Sent {
        command: BATTERY,
        what: "ask for the batteries",
        changes: false,
        sources: [
            mfbuds!("docs/protocol.md#L36", "Battery", 0x0108),
            source!(
                "UgurErdgn/EarLink",
                "d5102c2877d5e51fefa662e0bb4b189dde6b8fb8",
                "android/HonorInfo.java#L17",
                "battery request (HONOR Earbuds 4)",
                0x0108
            ),
        ],
    },
    Sent {
        command: NOISE,
        what: "ask for noise control",
        changes: false,
        sources: [
            mfbuds!("docs/protocol.md#L37", "Noise control", 0x2B2A),
            source!(
                "shui-tiao/my-x5s-pro",
                "085240f6c5ba1f6769b7a824c71736a71cc6133a",
                "README.md#L69",
                "noise control mode and level (X5s Pro)",
                0x2B2A
            ),
        ],
    },
    Sent {
        command: NOISE_SET,
        what: "change the noise control mode",
        changes: true,
        sources: [
            mfbuds!("docs/protocol.md#L37", "Noise control", 0x2B04),
            source!(
                "silverpoetry/HyperEars",
                "4b5ab1ae338885933827b7eae2a53928bb3df02e",
                "docs/honor-x5s-protocol.md#L21",
                "noise control mode, captured from Honor's app (X5s Pro)",
                0x2B04
            ),
        ],
    },
    Sent {
        command: WEAR,
        what: "ask for wearing detection",
        changes: false,
        sources: [
            mfbuds!("docs/protocol.md#L47", "Auto-pause", 0x2B11),
            pairfree!(
                "docs/huawei/PROTOCOL.md#L401",
                "Smart wear detection",
                0x2B11
            ),
        ],
    },
    Sent {
        command: WEAR_SET,
        what: "change wearing detection",
        changes: true,
        sources: [
            Source::Command {
                name: "CMD_AUTO_PAUSE_WRITE, for the Earbuds 3 Pro",
                id: 0x2B10,
                url: "https://github.com/melianmiko/OpenFreebuds/blob/d362277b14e5be3cebcf654e2d97cd1855717f55/openfreebuds/driver/huawei/driver/per_model/honor_earbuds_3_pro.py#L130",
                date: "2026-12-29",
            },
            ai_space!("L40", "Wear detection", 0x2B10),
        ],
    },
    Sent {
        command: AI_AWARENESS,
        what: "ask for AI awareness",
        changes: false,
        sources: [
            openfreebuds!("L141", "conversation awareness, read", 0x2B68),
            ai_space!("L41", "AI awareness", 0x2B68),
        ],
    },
    Sent {
        command: AI_AWARENESS_SET,
        what: "change AI awareness",
        changes: true,
        sources: [
            openfreebuds!("L142", "conversation awareness, on", 0x2B69),
            ai_space!("L41", "AI awareness", 0x2B69),
        ],
    },
    Sent {
        command: AWARENESS_TIME,
        what: "ask how long AI awareness lasts",
        changes: false,
        sources: [
            Source::Command {
                name: "AI awareness and its time, used by the owner of the earbuds",
                id: 0x2B63,
                url: "https://github.com/Omega-Destroyer/PairFree/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/data/honor/reports/IRO-T10_6.0.0.178_issue513.txt#L18",
                date: "2026-12-29",
            },
            ai_space!("L41", "AI awareness, its time", 0x2B63),
        ],
    },
    Sent {
        command: AWARENESS_TIME_SET,
        what: "change how long AI awareness lasts",
        changes: true,
        sources: [
            Source::Command {
                name: "AI awareness and its time, used by the owner of the earbuds",
                id: 0x2B64,
                url: "https://github.com/Omega-Destroyer/PairFree/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/data/honor/reports/IRO-T10_6.0.0.178_issue513.txt#L18",
                date: "2026-12-29",
            },
            ai_space!("L41", "AI awareness, its time", 0x2B64),
        ],
    },
    Sent {
        command: DOUBLE_TAP,
        what: "ask for the double taps",
        changes: false,
        sources: [
            openfreebuds!("L161", "double tap, read", 0x0120),
            ai_space!("L36", "Tap twice", 0x0120),
        ],
    },
    Sent {
        command: DOUBLE_TAP_SET,
        what: "change the double tap of one earbud",
        changes: true,
        sources: [
            openfreebuds!("L162", "double tap, right to next", 0x011F),
            ai_space!("L36", "Tap twice", 0x011F),
        ],
    },
    Sent {
        command: HOLD,
        what: "ask what press and hold does",
        changes: false,
        sources: [
            openfreebuds!("L173", "long tap, read", 0x2B17),
            ai_space!("L37", "Press and hold", 0x2B17),
        ],
    },
    Sent {
        command: HOLD_SET,
        what: "change what press and hold does",
        changes: true,
        sources: [
            openfreebuds!("L175", "long tap, to noise control", 0x2B16),
            ai_space!("L37", "Press and hold", 0x2B16),
        ],
    },
    Sent {
        command: HOLD_MODES,
        what: "ask for the modes press and hold steps through",
        changes: false,
        sources: [
            openfreebuds!("L174", "noise control cycle, read", 0x2B19),
            ai_space!("L38", "Noise modes a hold goes through", 0x2B19),
        ],
    },
    Sent {
        command: HOLD_MODES_SET,
        what: "change the modes press and hold steps through",
        changes: true,
        sources: [
            openfreebuds!("L176", "noise control cycle, change", 0x2B18),
            ai_space!("L38", "Noise modes a hold goes through", 0x2B18),
        ],
    },
];

const PAIRFREE_NEVER: &str = "PairFree 0ebba78 docs/huawei/PROTOCOL.md L284";

const fn never(command: u16, name: &'static str, why: &'static str) -> NeverSent {
    NeverSent {
        first: command,
        last: command,
        name,
        why,
    }
}

/// Every command we know and must never send, to either maker's earbuds.
pub static NEVER_SENT: &[NeverSent] = &[
    never(0x010D, "factory reset", PAIRFREE_NEVER),
    never(0x0113, "connection check", PAIRFREE_NEVER),
    never(
        0x0105,
        "set the clock",
        "PairFree 0ebba78 data/huawei/commands.json, TIME",
    ),
    never(
        0x0139,
        "Honor's setting of any property by number",
        "MFBuds e5aaee3 frames/x5pro-aispace-capture.hex; EarLink d5102c2",
    ),
    NeverSent {
        first: 0x0900,
        last: 0x09FF,
        name: "firmware update",
        why: PAIRFREE_NEVER,
    },
    NeverSent {
        first: 0x0A00,
        last: 0x0AFF,
        name: "logs",
        why: PAIRFREE_NEVER,
    },
    never(
        0x2B26,
        "ear tip fit test (plays a sound)",
        "PairFree 0ebba78 docs/huawei/PROTOCOL.md L332",
    ),
    never(
        0x2B2E,
        "dual connection (drops a connection); on some Honor earbuds its read",
        "PairFree 0ebba78 docs/huawei/PROTOCOL.md L403",
    ),
    never(
        0x2B32,
        "preferred device",
        "freebuddies f5bbdef app/README.md 5.12",
    ),
    never(
        0x2B33,
        "connect, disconnect or unpair another device",
        PAIRFREE_NEVER,
    ),
    never(
        0x2B34,
        "connect, disconnect or unpair another device (Honor)",
        "PairFree 0ebba78 data/huawei/commands.json, HONOR_PEER_EXECUTE",
    ),
    never(
        0x2B5D,
        "ring an earbud",
        "PairFree 0ebba78 docs/huawei/PROTOCOL.md L211; freebuddies f5bbdef app/README.md 5.6",
    ),
    never(
        0x2B73,
        "ring an earbud (Honor)",
        "MFBuds e5aaee3 docs/protocol.md L114",
    ),
    never(
        0x2B90,
        "start pairing",
        "PairFree 0ebba78 docs/huawei/PROTOCOL.md L349",
    ),
    never(
        0x2BA2,
        "sound quality (may connect the earbuds again)",
        "HuaweiPods bb3ffac; my-x5s-pro 085240f README.md",
    ),
];

/// Whether a command must never be sent.
#[must_use]
pub fn never_sent(command: u16) -> bool {
    NEVER_SENT
        .iter()
        .any(|n| (n.first..=n.last).contains(&command))
}

/// The commands sent to this maker's earbuds.
#[must_use]
pub const fn sent(maker: Maker) -> &'static [Sent] {
    match maker {
        Maker::Huawei => SENT_HUAWEI,
        Maker::Honor => SENT_HONOR,
    }
}

/// Why the guard refused a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum Refusal {
    /// The model does not take this request, or nobody showed that it does.
    #[error("{0}")]
    NotOnModel(&'static str),
    /// The model takes the request, and not this value.
    #[error("no source shows this model taking this {0}")]
    Value(&'static str),
    /// The earbuds have not reported what this change has to repeat.
    #[error("the earbuds have not reported their noise control level")]
    LevelUnknown,
    /// The command is on no list, or on the list of those never sent.
    #[error("this command is not on the list of commands this app sends")]
    NotListed,
}

/// Every tag of the info request, in order, each empty. Answered by `FreeBuds` Pro 5
/// (hrbtnog/freebuds-client c687739 docs/PROTOCOL.md 4.1) and X5 Pro (`MFBuds` e5aaee3, probe of
/// 2026-11-02). The reply holds serial numbers too; they are never kept, and never recorded.
const INFO_TAGS: u8 = 0x1F;

/// The bytes of a request to this model.
///
/// # Errors
/// [`Refusal`] when no source shows this model taking it.
#[expect(clippy::too_many_lines, reason = "one arm for each request: a table")]
pub fn encode(model: &HuaweiModel, request: Request) -> Result<Vec<u8>, Refusal> {
    if model.nothing_sent().is_some() {
        return Err(Refusal::NotOnModel(NAME_ONLY));
    }
    let (command, fields) = match request {
        // HONOR Earbuds 4, whose model number nobody published, were asked for the firmware alone
        // (EarLink d5102c2 android/HonorInfo.java L26).
        Request::Info if !model.can_be_checked() => (INFO, vec![7, 0]),
        Request::Info => (INFO, (0..=INFO_TAGS).flat_map(|tag| [tag, 0]).collect()),
        Request::Battery if model.old_battery_question => (BATTERY, vec![1, 0]),
        Request::Battery => (BATTERY, vec![1, 0, 2, 0, 3, 0]),
        Request::Noise => (noise_ask(model), read(model, Feature::NoiseControl, 1)?),
        Request::NoiseNewer => {
            only_either(model)?;
            (NOISE, read(model, Feature::NoiseControl, 1)?)
        }
        Request::WearDetection => (WEAR, read(model, Feature::WearDetection, 1)?),
        Request::LowLatency => (LATENCY, read(model, Feature::LowLatency, 2)?),
        // The app's question declares one byte of its first tag and does not carry it (`HuaweiTalk.BARE_READS`).
        Request::TouchControls => {
            read(model, Feature::TouchControls, 1)?;
            (TOUCH, vec![1, 1])
        }
        Request::SetTouchControls(on) => {
            changes(model, Feature::TouchControls)?;
            (TOUCH_SET, vec![1, 1, u8::from(on)])
        }
        Request::Equalizer => (EQ, read(model, Feature::Equalizer, 2)?),
        Request::SetNoise { mode, level } => {
            changes(model, Feature::NoiseControl)?;
            if old_noise(model) {
                // The oldest form carries the mode alone.
                if mode == NoiseMode::Awareness && model.noise.is_none_or(|n| n.awareness.is_none())
                {
                    return Err(Refusal::Value("noise control mode"));
                }
                (NOISE_SET, vec![1, 1, mode.byte()])
            } else {
                let second = second_byte(model, mode, level)?;
                (NOISE_SET, vec![1, 2, mode.byte(), second])
            }
        }
        Request::SetNoiseResume(mode) => {
            only_either(model)?;
            changes(model, Feature::NoiseControl)?;
            let second = if mode == NoiseMode::Off { 0 } else { 0xFF };
            (NOISE_SET, vec![1, 2, mode.byte(), second])
        }
        Request::SetLevel(level) => {
            changes(model, Feature::CancellingLevel)?;
            let level = model
                .level_byte(level)
                .ok_or(Refusal::Value("noise cancelling level"))?;
            let cancelling = NoiseMode::NoiseCancelling.byte();
            (NOISE_SET, vec![1, 2, cancelling, level])
        }
        Request::SetWearDetection(on) => {
            changes(model, Feature::WearDetection)?;
            (WEAR_SET, vec![1, 1, u8::from(on)])
        }
        Request::SetLowLatency(on) => {
            changes(model, Feature::LowLatency)?;
            (LATENCY, vec![1, 1, u8::from(on)])
        }
        Request::SetEqualizer(preset) => {
            changes(model, Feature::Equalizer)?;
            let number = model
                .preset_number(preset)
                .ok_or(Refusal::Value("equalizer preset"))?;
            (EQ_SET, vec![1, 1, number])
        }
        Request::AiAwareness
        | Request::AwarenessTime
        | Request::DoubleTap
        | Request::Hold
        | Request::HoldModes
        | Request::SetAiAwareness(_)
        | Request::SetAwarenessTime(_)
        | Request::SetDoubleTap(..)
        | Request::SetHold(_)
        | Request::SetHoldModes(_) => gestures(model, request)?,
        Request::Gesture(ask) => {
            let row = own_gestures(model)?;
            if !row.asks().contains(&ask) {
                return Err(Refusal::NotOnModel(NO_GESTURE));
            }
            (ask.command(), row.fields(ask))
        }
        Request::SetGesture(slot, action) => {
            let row = own_gestures(model)?;
            if !row.slots().any(|s| s == slot) {
                return Err(Refusal::NotOnModel(NO_GESTURE));
            }
            let fields = row.change(slot, action).ok_or(Refusal::Value("gesture"))?;
            (slot.ask().set_command(), fields)
        }
    };
    let listed = sent(model.maker).iter().any(|s| s.command == command)
        || OFFICIAL_HUAWEI
            .iter()
            .any(|o| model.maker == Maker::Huawei && o.command == command);
    if !listed || never_sent(command) {
        return Err(Refusal::NotListed);
    }
    assemble(command, &fields).ok_or(Refusal::NotListed)
}

/// Why a gesture is not on a model.
const NO_GESTURE: &str = "Huawei's list does not have this gesture for this model";

fn own_gestures(model: &HuaweiModel) -> Result<&'static Row, Refusal> {
    changes(model, Feature::Gestures)?;
    model.gestures().ok_or(Refusal::NotOnModel(NO_GESTURE))
}

/// AI awareness, the double taps and press and hold, as Honor's app writes them.
fn gestures(model: &HuaweiModel, request: Request) -> Result<(u16, Vec<u8>), Refusal> {
    let ask = |command, feature, fields: &[u8]| {
        read(model, feature, 1)?;
        Ok((command, fields.to_vec()))
    };
    let change = |command, feature, what, fields: Option<Vec<u8>>| {
        changes(model, feature)?;
        Ok((command, fields.ok_or(Refusal::Value(what))?))
    };
    match request {
        Request::AiAwareness => ask(AI_AWARENESS, Feature::AiAwareness, &[1, 0]),
        Request::AwarenessTime => ask(AWARENESS_TIME, Feature::AwarenessTime, &[1, 0]),
        Request::DoubleTap => ask(DOUBLE_TAP, Feature::DoubleTap, &[1, 0, 2, 0]),
        Request::Hold => ask(HOLD, Feature::Hold, &[1, 0, 2, 0]),
        Request::HoldModes => ask(HOLD_MODES, Feature::HoldModes, &[1, 0, 2, 0]),
        Request::SetAiAwareness(on) => change(
            AI_AWARENESS_SET,
            Feature::AiAwareness,
            "AI awareness",
            Some(vec![1, 1, u8::from(on)]),
        ),
        Request::SetAwarenessTime(time) => change(
            AWARENESS_TIME_SET,
            Feature::AwarenessTime,
            "time of AI awareness",
            time.byte().map(|t| vec![1, 1, t]),
        ),
        Request::SetDoubleTap(side, action) => {
            let tag = match side {
                Side::Left => 1,
                Side::Right => 2,
            };
            change(
                DOUBLE_TAP_SET,
                Feature::DoubleTap,
                "double tap",
                action.byte().map(|a| vec![tag, 1, a]),
            )
        }
        // The first field is for both earbuds; the app sends `FF` in the second.
        Request::SetHold(action) => change(
            HOLD_SET,
            Feature::Hold,
            "press and hold",
            action.byte().map(|a| vec![1, 1, a, 2, 1, 0xFF]),
        ),
        Request::SetHoldModes(steps) => change(
            HOLD_MODES_SET,
            Feature::HoldModes,
            "choice of modes",
            steps.byte().map(|m| vec![1, 1, m, 2, 1, m]),
        ),
        Request::Info
        | Request::Battery
        | Request::Noise
        | Request::NoiseNewer
        | Request::SetNoiseResume(_)
        | Request::WearDetection
        | Request::LowLatency
        | Request::TouchControls
        | Request::SetTouchControls(_)
        | Request::Equalizer
        | Request::SetNoise { .. }
        | Request::SetLevel(_)
        | Request::SetWearDetection(_)
        | Request::SetLowLatency(_)
        | Request::SetEqualizer(_)
        | Request::Gesture(_)
        | Request::SetGesture(..) => Err(Refusal::NotListed),
    }
}

/// The fields of a read: one empty tag.
/// Refuses on a model that is not asked both ways and written to in the one it answers.
fn only_either(model: &HuaweiModel) -> Result<(), Refusal> {
    if model.noise.is_some_and(|n| n.cancelling == Second::Either) {
        Ok(())
    } else {
        Err(Refusal::NotListed)
    }
}

/// Whether the model's noise control has the oldest form.
fn old_noise(model: &HuaweiModel) -> bool {
    model
        .noise
        .is_some_and(|n| matches!(n.cancelling, Second::Scalar | Second::Either))
}

fn noise_ask(model: &HuaweiModel) -> u16 {
    if old_noise(model) { NOISE_OLD } else { NOISE }
}

fn read(model: &HuaweiModel, feature: Feature, tag: u8) -> Result<Vec<u8>, Refusal> {
    match model.lacks(feature) {
        Some(why) => Err(Refusal::NotOnModel(why)),
        None => Ok(vec![tag, 0]),
    }
}

fn changes(model: &HuaweiModel, feature: Feature) -> Result<(), Refusal> {
    match model.never_changes(feature) {
        Some(why) => Err(Refusal::NotOnModel(why)),
        None => Ok(()),
    }
}

/// The byte after the mode, as the recordings of the model have it.
fn second_byte(model: &HuaweiModel, mode: NoiseMode, level: Option<u8>) -> Result<u8, Refusal> {
    let no_mode = Refusal::Value("noise control mode");
    let noise = model.noise.ok_or(no_mode)?;
    let kept = || {
        level
            .filter(|l| model.level(*l) != CancellingLevel::Unknown(*l))
            .or_else(|| model.level_byte(CancellingLevel::Intelligent))
            .ok_or(no_mode)
    };
    let second = match mode {
        NoiseMode::Off if noise.cancelling == Second::Kept => Second::Kept,
        // The strength heard goes with off too, and 0 where none was.
        NoiseMode::Off if noise.cancelling == Second::InUse => {
            return Ok(level.filter(|l| *l <= 3).unwrap_or(0));
        }
        NoiseMode::Off => return Ok(0),
        NoiseMode::NoiseCancelling => noise.cancelling,
        NoiseMode::Awareness => noise.awareness.ok_or(no_mode)?,
    };
    match second {
        Second::Resume => Ok(0xFF),
        Second::Normal => Ok(2),
        // The oldest form has no second byte, see `encode`.
        Second::Scalar | Second::Either => Err(no_mode),
        Second::OrDynamic => Ok(level.filter(|l| *l <= 3).unwrap_or(3)),
        Second::Reported | Second::InUse => level.filter(|l| *l <= 3).ok_or(Refusal::LevelUnknown),
        Second::Kept => kept(),
        Second::Level => model
            .levels
            .iter()
            .filter_map(|l| model.level_byte(*l))
            .find(|l| Some(*l) == level)
            .or_else(|| model.levels.first().and_then(|l| model.level_byte(*l)))
            .ok_or(no_mode),
    }
}

#[cfg(test)]
mod tests;
