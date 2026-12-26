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
use super::messages::{
    BATTERY, EQ, EQ_SET, INFO, LATENCY, NOISE, NOISE_SET, NoiseMode, Request, WEAR, WEAR_SET,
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
    /// Two sources that do not take it from each other.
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
pub fn encode(model: &HuaweiModel, request: Request) -> Result<Vec<u8>, Refusal> {
    if model.nothing_sent().is_some() {
        return Err(Refusal::NotOnModel(NAME_ONLY));
    }
    let (command, fields) = match request {
        // HONOR Earbuds 4, whose model number nobody published, were asked for the firmware alone
        // (EarLink d5102c2 android/HonorInfo.java L26).
        Request::Info if model.ids.is_empty() => (INFO, vec![7, 0]),
        Request::Info => (INFO, (0..=INFO_TAGS).flat_map(|tag| [tag, 0]).collect()),
        Request::Battery if model.old_battery_question => (BATTERY, vec![1, 0]),
        Request::Battery => (BATTERY, vec![1, 0, 2, 0, 3, 0]),
        Request::Noise => (NOISE, read(model, Feature::NoiseControl, 1)?),
        Request::WearDetection => (WEAR, read(model, Feature::WearDetection, 1)?),
        Request::LowLatency => (LATENCY, read(model, Feature::LowLatency, 2)?),
        Request::Equalizer => (EQ, read(model, Feature::Equalizer, 2)?),
        Request::SetNoise { mode, level } => {
            changes(model, Feature::NoiseControl)?;
            let second = second_byte(model, mode, level)?;
            (NOISE_SET, vec![1, 2, mode.byte(), second])
        }
        Request::SetLevel(level) => {
            changes(model, Feature::CancellingLevel)?;
            if !model.levels.contains(&level) {
                return Err(Refusal::Value("noise cancelling level"));
            }
            let cancelling = NoiseMode::NoiseCancelling.byte();
            (NOISE_SET, vec![1, 2, cancelling, level.byte()])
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
    };
    let listed = sent(model.maker).iter().any(|s| s.command == command);
    if !listed || never_sent(command) {
        return Err(Refusal::NotListed);
    }
    assemble(command, &fields).ok_or(Refusal::NotListed)
}

/// The fields of a read: one empty tag.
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
    let second = match mode {
        NoiseMode::Off => return Ok(0),
        NoiseMode::NoiseCancelling => noise.cancelling,
        NoiseMode::Awareness => noise.awareness.ok_or(no_mode)?,
    };
    match second {
        Second::Resume => Ok(0xFF),
        Second::Normal => Ok(2),
        Second::Reported => level.filter(|l| *l <= 3).ok_or(Refusal::LevelUnknown),
        Second::Level => model
            .levels
            .iter()
            .map(|l| l.byte())
            .find(|l| Some(*l) == level)
            .or_else(|| model.levels.first().map(|l| l.byte()))
            .ok_or(no_mode),
    }
}

#[cfg(test)]
mod tests;
