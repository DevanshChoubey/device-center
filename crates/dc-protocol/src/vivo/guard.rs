// The command numbers and payloads are facts from the projects named on each entry; what each project
// is and how independent they are is in `docs/vivo-id-audit.md`. Read 2026-12-21.

//! The vivo wire guard: which requests this app may send to which model, and which it must never
//! send.
//!
//! [`encode`] and [`encode_named`] are the only ways a session builds bytes to send. They refuse a
//! command that is not on [`SENT`] and a payload that the model does not take. A model that no project
//! here was built for gets nothing but the greeting until its own greeting has named a message version
//! ([`Named`]). Every change they let through has its evidence on [`writes`].

use thiserror::Error;

mod listed;

use super::frame::{GREETING_VENDOR, VENDOR, assemble};
use super::models::{Body, Profile, VivoModel};
use crate::wire::{Basis, Source};

/// A command we send.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sent {
    /// The command.
    pub command: u16,
    /// What it does, in our words.
    pub what: &'static str,
    /// Two projects that used the number on real earbuds, each on its own.
    pub sources: [Source; 2],
}

/// Why a change may be sent to a model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WriteEvidence {
    /// The model name.
    pub model: &'static str,
    /// The command.
    pub command: u16,
    /// The payloads, in our words.
    pub payload: &'static str,
    /// What it rests on: the maker's own app and list, or two separate projects.
    pub basis: Basis,
    /// What of it no project says it ran on a real pair of this model, in the words of the page, or
    /// `None`. It comes from the maker's own app then.
    pub untried: Option<&'static str>,
}

/// A command that must never be sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NeverSent {
    /// The command.
    pub command: u16,
    /// What it does.
    pub name: &'static str,
    /// Why not.
    pub why: &'static str,
}

/// A line of a public project's notes or source, at the commit it was read at.
macro_rules! at {
    ($name:literal, $id:literal, $repo:literal, $commit:literal, $file:literal, $line:literal) => {
        Source::Command {
            name: $name,
            id: $id,
            url: concat!(
                "https://github.com/",
                $repo,
                "/blob/",
                $commit,
                "/",
                $file,
                "#L",
                $line
            ),
            date: "2026-12-21",
        }
    };
}

/// The same for the entries read on 2026-12-25, when a second source for one model opened them.
macro_rules! later {
    ($name:literal, $id:literal, $repo:literal, $commit:literal, $file:literal, $line:literal) => {
        Source::Command {
            name: $name,
            id: $id,
            url: concat!(
                "https://github.com/",
                $repo,
                "/blob/",
                $commit,
                "/",
                $file,
                "#L",
                $line
            ),
            date: "2026-12-25",
        }
    };
}

/// The app whose model list (`tws_config.json`) and code the official entries name.
const MAKERS_APP: &str = "the vivo TWS app for Android";

/// The four values every equalizer table of the app has, for the models of the list.
const AUDIO_EFFECTS: Source = Source::Command {
    name: "tws_audio_effect_click_entries_values in every res/values/arrays.xml: 0 to 3; set_audio_effect is 280",
    id: 0x0118,
    url: "https://github.com/Omega-Destroyer/PairFree/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/data/vivo/commands.json#L188",
    date: "2026-12-30",
};

/// The noise control change in the app: its number, 304, and its three bytes.
const NOISE_SET: Source = Source::Command {
    name: "set_noise_mode 304; HomePresenter.g: noiseModeConfig, reduceNoiseModelConfig, transparentEffectConfig",
    id: 0x0130,
    url: "https://github.com/2643189158/vivo-tws3pro-ksu/blob/144941a3daa490e1553bfe3918c9f8d819d9c8fb/docs/%E9%80%86%E5%90%91/%E5%8D%8F%E8%AE%AE%E4%B8%93%E7%AB%A0/45-GAIA%E5%91%BD%E4%BB%A4Opcode%E5%85%A8%E8%A1%A8.md#L171",
    date: "2026-12-30",
};

/// That the answer to the greeting names the message version (GAIA's "get API version": a status,
/// then the version), seen on a real TWS 3 Pro by two projects.
pub static VERSION_SOURCES: [Source; 2] = [
    Source::Command {
        name: "Get API Version: Payload[1] = negotiated GAIA version",
        id: 0x0300,
        url: "https://github.com/champlus/vivo-tws-mac/blob/1069d8427affb2dd10076905cc9159f73b0f7076/docs/PROTOCOL.md#L52-L54",
        date: "2026-12-30",
    },
    Source::Command {
        name: "vendor 0x000A 768: 00 03 03 01, from a real TWS 3 Pro",
        id: 0x0300,
        url: "https://github.com/2643189158/vivo-tws3pro-ksu/blob/144941a3daa490e1553bfe3918c9f8d819d9c8fb/docs/%E9%80%86%E5%90%91/%E5%8D%8F%E8%AE%AE%E4%B8%93%E7%AB%A0/45-GAIA%E5%91%BD%E4%BB%A4Opcode%E5%85%A8%E8%A1%A8.md#L234",
        date: "2026-12-30",
    },
];

/// The equalizer's values by the number the app's list gives a model: 4 and 12 are 0, 1, 2, 3 and 5.
/// The app's own frames with these values: Zhaoyi-ya/OppoPodsManager 96eddba VivoConstants.cs L138-L141,
/// the same family of projects.
const AUDIO_EFFECT: Source = later!(
    "AudioEffectIds: 4 or 12 => 0, 1, 2, 3, 5",
    0x0118,
    "TIANLI0/EncoDeck",
    "8ee8018ef345a6be8336767aeee561ef5e34c926",
    "src/EncoDeck.Protocol/Brands/Vivo/VivoModel.cs",
    "64-L68"
);
/// Wear detection, from the app's code.
const WEAR_MONITOR: Source = later!(
    "set_wear_monitor -> 259",
    0x0103,
    "flexd1/HyperVivoPods",
    "7333ff2a326f7a463f3981d398e17322d9ec7ed4",
    "app/src/main/java/dev/hypervivopods/panel/pods/VivoProtocol.kt",
    "304-L308"
);
/// Game mode, from the app's code.
const LOW_LATENCY: Source = later!(
    "set_low_latency_gaming -> 337",
    0x0151,
    "flexd1/HyperVivoPods",
    "7333ff2a326f7a463f3981d398e17322d9ec7ed4",
    "app/src/main/java/dev/hypervivopods/panel/pods/VivoProtocol.kt",
    "88-L97"
);

/// Every command we send.
pub static SENT: &[Sent] = &[
    Sent {
        command: 0x0300,
        what: "greet the earbuds",
        sources: [
            at!(
                "握手 0x0300",
                0x0300,
                "Zhaoyi-ya/TWS-Pods-PC",
                "3350f424c1ab69c4bc6cff92dd7b603fb0025db2",
                "vivo/PROTOCOL.md",
                "80"
            ),
            at!(
                "handshake",
                0x0300,
                "ex1side/vivo-tws",
                "1394938514ae2ed951d70a19c25d6af69fa483df",
                "crates/proto/src/commands.rs",
                "172"
            ),
        ],
    },
    Sent {
        command: 0x0202,
        what: "ask for reports, first of five",
        sources: [
            at!(
                "注册通知链",
                0x0202,
                "Zhaoyi-ya/TWS-Pods-PC",
                "3350f424c1ab69c4bc6cff92dd7b603fb0025db2",
                "vivo/PROTOCOL.md",
                "111"
            ),
            at!(
                "register_notifications",
                0x0202,
                "ex1side/vivo-tws",
                "1394938514ae2ed951d70a19c25d6af69fa483df",
                "crates/proto/src/commands.rs",
                "176"
            ),
        ],
    },
    Sent {
        command: 0x0203,
        what: "ask for reports, second of five, and whether wear detection is on",
        sources: [
            at!(
                "佩戴检测开关 QUERY",
                0x0203,
                "Zhaoyi-ya/TWS-Pods-PC",
                "3350f424c1ab69c4bc6cff92dd7b603fb0025db2",
                "vivo/PROTOCOL.md",
                "118"
            ),
            at!(
                "WearDetection query",
                0x0203,
                "ex1side/vivo-tws",
                "1394938514ae2ed951d70a19c25d6af69fa483df",
                "crates/proto/src/commands.rs",
                "155"
            ),
        ],
    },
    Sent {
        command: 0x0204,
        what: "ask for reports, third of five",
        sources: [
            at!(
                "注册通知链",
                0x0204,
                "Zhaoyi-ya/TWS-Pods-PC",
                "3350f424c1ab69c4bc6cff92dd7b603fb0025db2",
                "vivo/PROTOCOL.md",
                "111"
            ),
            at!(
                "register_notifications",
                0x0204,
                "ex1side/vivo-tws",
                "1394938514ae2ed951d70a19c25d6af69fa483df",
                "crates/proto/src/commands.rs",
                "176"
            ),
        ],
    },
    Sent {
        command: 0x0205,
        what: "ask for reports, fourth of five",
        sources: [
            at!(
                "注册通知链",
                0x0205,
                "Zhaoyi-ya/TWS-Pods-PC",
                "3350f424c1ab69c4bc6cff92dd7b603fb0025db2",
                "vivo/PROTOCOL.md",
                "111"
            ),
            at!(
                "register_notifications",
                0x0205,
                "ex1side/vivo-tws",
                "1394938514ae2ed951d70a19c25d6af69fa483df",
                "crates/proto/src/commands.rs",
                "176"
            ),
        ],
    },
    Sent {
        command: 0x0206,
        what: "ask for reports, fifth of five",
        sources: [
            at!(
                "注册通知链",
                0x0206,
                "Zhaoyi-ya/TWS-Pods-PC",
                "3350f424c1ab69c4bc6cff92dd7b603fb0025db2",
                "vivo/PROTOCOL.md",
                "111"
            ),
            at!(
                "register_notifications",
                0x0206,
                "ex1side/vivo-tws",
                "1394938514ae2ed951d70a19c25d6af69fa483df",
                "crates/proto/src/commands.rs",
                "176"
            ),
        ],
    },
    Sent {
        command: 0x021B,
        what: "ask the model code",
        sources: [
            at!(
                "型号",
                0x021B,
                "Zhaoyi-ya/TWS-Pods-PC",
                "3350f424c1ab69c4bc6cff92dd7b603fb0025db2",
                "vivo/PROTOCOL.md",
                "122"
            ),
            at!(
                "Model / chip",
                0x021B,
                "ex1side/vivo-tws",
                "1394938514ae2ed951d70a19c25d6af69fa483df",
                "docs/superpowers/specs/2026-12-07-vivo-tws-design.md",
                "79"
            ),
        ],
    },
    Sent {
        command: 0x0207,
        what: "ask the batteries",
        sources: [
            at!(
                "查询电量",
                0x0207,
                "silverpoetry/HyperEars",
                "4b5ab1ae338885933827b7eae2a53928bb3df02e",
                "docs/vivo-tws-air3-pro-protocol.md",
                "21"
            ),
            at!(
                "battery_query",
                0x0207,
                "ex1side/vivo-tws",
                "1394938514ae2ed951d70a19c25d6af69fa483df",
                "crates/proto/src/commands.rs",
                "180"
            ),
        ],
    },
    Sent {
        command: 0x0230,
        what: "ask the noise control state",
        sources: [
            at!(
                "查询降噪",
                0x0230,
                "silverpoetry/HyperEars",
                "4b5ab1ae338885933827b7eae2a53928bb3df02e",
                "docs/vivo-tws-air3-pro-protocol.md",
                "20"
            ),
            at!(
                "Mode query",
                0x0230,
                "ex1side/vivo-tws",
                "1394938514ae2ed951d70a19c25d6af69fa483df",
                "crates/proto/src/commands.rs",
                "152"
            ),
        ],
    },
    Sent {
        command: 0x0130,
        what: "change noise control",
        sources: [
            at!(
                "设置降噪",
                0x0130,
                "silverpoetry/HyperEars",
                "4b5ab1ae338885933827b7eae2a53928bb3df02e",
                "docs/vivo-tws-air3-pro-protocol.md",
                "22"
            ),
            at!(
                "Mode",
                0x0130,
                "ex1side/vivo-tws",
                "1394938514ae2ed951d70a19c25d6af69fa483df",
                "crates/proto/src/commands.rs",
                "133"
            ),
        ],
    },
    Sent {
        command: 0x0218,
        what: "ask the equalizer preset",
        sources: [
            at!(
                "音效 / EQ QUERY",
                0x0218,
                "Zhaoyi-ya/TWS-Pods-PC",
                "3350f424c1ab69c4bc6cff92dd7b603fb0025db2",
                "vivo/PROTOCOL.md",
                "120"
            ),
            at!(
                "Eq query",
                0x0218,
                "ex1side/vivo-tws",
                "1394938514ae2ed951d70a19c25d6af69fa483df",
                "crates/proto/src/commands.rs",
                "153"
            ),
        ],
    },
    Sent {
        command: 0x0118,
        what: "choose an equalizer preset",
        sources: [
            at!(
                "deepXEffect",
                0x0118,
                "moculll/ScrewVivoTWS",
                "81beeef0aaca22c7018ba03863c4f0ef759fde9f",
                "VivoController/VivoController.h",
                "234"
            ),
            at!(
                "Eq",
                0x0118,
                "ex1side/vivo-tws",
                "1394938514ae2ed951d70a19c25d6af69fa483df",
                "crates/proto/src/commands.rs",
                "136"
            ),
        ],
    },
    Sent {
        command: 0x0251,
        what: "ask whether game mode is on",
        sources: [
            at!(
                "kCmdQueryLowLatency",
                0x0251,
                "p4radigma/kalm",
                "394e3e9943ae408e65d4cf0a6cc06590391c5f9e",
                "src/protocol.hpp",
                "78"
            ),
            at!(
                "Game query",
                0x0251,
                "ex1side/vivo-tws",
                "1394938514ae2ed951d70a19c25d6af69fa483df",
                "crates/proto/src/commands.rs",
                "154"
            ),
        ],
    },
    Sent {
        command: 0x0151,
        what: "turn game mode on or off",
        sources: [
            at!(
                "kCmdSetLowLatency",
                0x0151,
                "p4radigma/kalm",
                "394e3e9943ae408e65d4cf0a6cc06590391c5f9e",
                "src/protocol.hpp",
                "77"
            ),
            at!(
                "Game",
                0x0151,
                "ex1side/vivo-tws",
                "1394938514ae2ed951d70a19c25d6af69fa483df",
                "crates/proto/src/commands.rs",
                "137"
            ),
        ],
    },
    Sent {
        command: 0x0103,
        what: "turn wear detection on or off",
        sources: [
            at!(
                "wearDetection",
                0x0103,
                "moculll/ScrewVivoTWS",
                "81beeef0aaca22c7018ba03863c4f0ef759fde9f",
                "VivoController/VivoController.h",
                "235"
            ),
            at!(
                "WearDetection",
                0x0103,
                "ex1side/vivo-tws",
                "1394938514ae2ed951d70a19c25d6af69fa483df",
                "crates/proto/src/commands.rs",
                "138"
            ),
        ],
    },
    Sent {
        command: 0x020D,
        what: "ask where the earbuds are",
        sources: [
            at!(
                "实时佩戴状态",
                0x020D,
                "Zhaoyi-ya/TWS-Pods-PC",
                "3350f424c1ab69c4bc6cff92dd7b603fb0025db2",
                "vivo/PROTOCOL.md",
                "119"
            ),
            at!(
                "Wear",
                0x020D,
                "ex1side/vivo-tws",
                "1394938514ae2ed951d70a19c25d6af69fa483df",
                "docs/superpowers/specs/2026-12-07-vivo-tws-design.md",
                "73"
            ),
        ],
    },
];

/// The evidence of every change, per model.
pub fn writes() -> impl Iterator<Item = &'static WriteEvidence> {
    WRITES.iter().chain(listed::LISTED)
}

/// The evidence of every change of the five models tried on real earbuds.
pub static WRITES: &[WriteEvidence] = &[
    WriteEvidence {
        model: "vivo TWS Air3 Pro",
        command: 0x0130,
        payload: "mode 0 to 2, then 04 00",
        basis: Basis::Separate([
            at!(
                "设置降噪, 设置关闭, 设置通透",
                0x0130,
                "silverpoetry/HyperEars",
                "4b5ab1ae338885933827b7eae2a53928bb3df02e",
                "docs/vivo-tws-air3-pro-protocol.md",
                "22-L24"
            ),
            at!(
                "降噪 SET",
                0x0130,
                "hdzw1155/vivo-tws-watch-control",
                "28445b740a9a7f5a8e41cdfb9e2345da30a63e4f",
                "docs/AI_CONTEXT.md",
                "62-L63"
            ),
        ]),
        untried: None,
    },
    WriteEvidence {
        model: "vivo TWS Air3 Pro",
        command: 0x0118,
        payload: "00, 01, 02, 03 or 05",
        // Run on a real pair: hdzw1155/WearEars 10857e8 VivoGaiaClient.java L46.
        basis: Basis::Official {
            app: MAKERS_APP,
            place: "tws_config: vivo TWS Air3 Pro, audio_effect 4 (CurryPods 0eaa22f DeviceModels.json L2292); the values: \
                    the app switching each effect, in a Bluetooth log",
            read_in: AUDIO_EFFECT,
        },
        untried: None,
    },
    WriteEvidence {
        model: "vivo TWS Air3 Pro",
        command: 0x0103,
        payload: "00 or 01",
        basis: Basis::Official {
            app: MAKERS_APP,
            place: "tws_config: vivo TWS Air3 Pro, earphone_monitor 1 (CurryPods 0eaa22f DeviceModels.json L2290); \
                    EarbudSettingsFetcher: set_wear_monitor is 259",
            read_in: WEAR_MONITOR,
        },
        untried: Some("in-ear detection"),
    },
    WriteEvidence {
        model: "vivo TWS Air3 Pro",
        command: 0x0151,
        payload: "00 or 01",
        basis: Basis::Separate([
            later!(
                "游戏低延迟; README L106: 低延迟回执实测 on a TWS Air3 Pro",
                0x0151,
                "hdzw1155/WearEars",
                "10857e83bed948f9f355eb8c93e97113e4ee02e0",
                "drivers/vivo/src/com/hdz/wearcontrol/vivo/VivoGaiaClient.java",
                "61"
            ),
            later!(
                "set_low_latency_gaming in the maker's app; the app's own table gives it to this model",
                0x0151,
                "flexd1/HyperVivoPods",
                "7333ff2a326f7a463f3981d398e17322d9ec7ed4",
                "app/src/main/java/dev/hypervivopods/panel/pods/VivoProtocol.kt",
                "97"
            ),
        ]),
        untried: None,
    },
    WriteEvidence {
        model: "vivo TWS 3e",
        command: 0x0130,
        payload: "mode 0 to 2, then 03",
        basis: Basis::Separate([
            at!(
                "SET 0x0130",
                0x0130,
                "Zhaoyi-ya/TWS-Pods-PC",
                "3350f424c1ab69c4bc6cff92dd7b603fb0025db2",
                "vivo/PROTOCOL.md",
                "158-L161"
            ),
            at!(
                "setNoise",
                0x0130,
                "moculll/ScrewVivoTWS",
                "81beeef0aaca22c7018ba03863c4f0ef759fde9f",
                "VivoController/VivoController.h",
                "230"
            ),
        ]),
        untried: None,
    },
    WriteEvidence {
        model: "vivo TWS 3e",
        command: 0x0118,
        payload: "00, 01, 02, 03 or 05",
        basis: Basis::Separate([
            at!(
                "音效 / EQ",
                0x0118,
                "Zhaoyi-ya/TWS-Pods-PC",
                "3350f424c1ab69c4bc6cff92dd7b603fb0025db2",
                "vivo/PROTOCOL.md",
                "250-L253"
            ),
            at!(
                "deepXEffect",
                0x0118,
                "moculll/ScrewVivoTWS",
                "81beeef0aaca22c7018ba03863c4f0ef759fde9f",
                "VivoController/VivoController.h",
                "234"
            ),
        ]),
        untried: None,
    },
    WriteEvidence {
        model: "vivo TWS 3e",
        command: 0x0103,
        payload: "00 or 01",
        basis: Basis::Separate([
            at!(
                "佩戴检测开关",
                0x0103,
                "Zhaoyi-ya/TWS-Pods-PC",
                "3350f424c1ab69c4bc6cff92dd7b603fb0025db2",
                "vivo/PROTOCOL.md",
                "118"
            ),
            at!(
                "wearDetection",
                0x0103,
                "moculll/ScrewVivoTWS",
                "81beeef0aaca22c7018ba03863c4f0ef759fde9f",
                "VivoController/VivoController.h",
                "235"
            ),
        ]),
        untried: None,
    },
    WriteEvidence {
        model: "vivo TWS 4",
        command: 0x0130,
        payload: "mode 0 to 2, the level, the kind of transparency",
        basis: Basis::Separate([
            at!(
                "Noise",
                0x0130,
                "ex1side/vivo-tws",
                "1394938514ae2ed951d70a19c25d6af69fa483df",
                "docs/superpowers/specs/2026-12-07-vivo-tws-design.md",
                "69-L71"
            ),
            at!(
                "SET 0x0130",
                0x0130,
                "Zhaoyi-ya/OppoPodsManager",
                "96eddba02a666907e8583613cfc3461206808fba",
                "Control/Brands/Vivo/VivoConstants.cs",
                "49-L50"
            ),
        ]),
        untried: None,
    },
    WriteEvidence {
        model: "vivo TWS 4",
        command: 0x0118,
        payload: "00, 01, 02, 03 or 05",
        basis: Basis::Separate([
            at!(
                "EQ",
                0x0118,
                "ex1side/vivo-tws",
                "1394938514ae2ed951d70a19c25d6af69fa483df",
                "docs/superpowers/specs/2026-12-07-vivo-tws-design.md",
                "74"
            ),
            at!(
                "音效 / EQ",
                0x0118,
                "Zhaoyi-ya/TWS-Pods-PC",
                "3350f424c1ab69c4bc6cff92dd7b603fb0025db2",
                "vivo/PROTOCOL.md",
                "250-L253"
            ),
        ]),
        untried: None,
    },
    WriteEvidence {
        model: "vivo TWS 4",
        command: 0x0151,
        payload: "00 or 01",
        basis: Basis::Separate([
            at!(
                "Game mode",
                0x0151,
                "ex1side/vivo-tws",
                "1394938514ae2ed951d70a19c25d6af69fa483df",
                "docs/superpowers/specs/2026-12-07-vivo-tws-design.md",
                "75"
            ),
            at!(
                "kCmdSetLowLatency",
                0x0151,
                "p4radigma/kalm",
                "394e3e9943ae408e65d4cf0a6cc06590391c5f9e",
                "src/protocol.hpp",
                "77"
            ),
        ]),
        untried: None,
    },
    WriteEvidence {
        model: "vivo TWS 4",
        command: 0x0103,
        payload: "00 or 01",
        basis: Basis::Separate([
            at!(
                "Wear detection",
                0x0103,
                "ex1side/vivo-tws",
                "1394938514ae2ed951d70a19c25d6af69fa483df",
                "docs/superpowers/specs/2026-12-07-vivo-tws-design.md",
                "76"
            ),
            at!(
                "wearDetection",
                0x0103,
                "moculll/ScrewVivoTWS",
                "81beeef0aaca22c7018ba03863c4f0ef759fde9f",
                "VivoController/VivoController.h",
                "235"
            ),
        ]),
        untried: None,
    },
    WriteEvidence {
        model: "vivo TWS 5",
        command: 0x0130,
        payload: "mode 0 to 2, the level, the kind of transparency",
        // The mode with 03 01 also in FxRayHughes/vivopods-mac be25133 README.md L106 and Star-ZER0
        // 7c5c566 handmade/vivo-Protocol.txt L13-L17.
        basis: Basis::Separate([
            later!(
                "Effect: every level and kind read back on a TWS 5, firmware 2.10.5 (pull request 31)",
                0x0130,
                "AIXINJUELUOAI/NativeComplements",
                "bfd9958ee067d358df202966dc613ffaaddf776b",
                "app/src/full/java/dev/local/sunwindowdemo/features/bluetooth/VivoEarbuds.java",
                "24-L34"
            ),
            later!(
                "noise_reduction 5 in the maker's own table, the class of the TWS 4 and the 5 Hi-Fi",
                0x0130,
                "Kyocius/CurryPods",
                "0eaa22fe12033ba1b5083b9b97cbfc12ce7ed18b",
                "Assets/Vivo/Data/DeviceModels.json",
                "2520-L2531"
            ),
        ]),
        untried: None,
    },
    WriteEvidence {
        model: "vivo TWS 5",
        command: 0x0118,
        payload: "00, 01, 02, 03 or 05",
        basis: Basis::Official {
            app: MAKERS_APP,
            place: "tws_config: vivo TWS 5, audio_effect 12 (CurryPods 0eaa22f DeviceModels.json L2534); the values: the \
                    app switching each effect, in a Bluetooth log",
            read_in: AUDIO_EFFECT,
        },
        untried: Some("EQ preset"),
    },
    WriteEvidence {
        model: "vivo TWS 5",
        command: 0x0151,
        payload: "00 or 01",
        basis: Basis::Official {
            app: MAKERS_APP,
            place: "tws_config: vivo TWS 5, low_latency_gaming 1 (CurryPods 0eaa22f DeviceModels.json L2544); \
                    EarbudSettingsFetcher: set_low_latency_gaming is 337",
            read_in: LOW_LATENCY,
        },
        untried: Some("game mode"),
    },
    WriteEvidence {
        model: "vivo TWS 5",
        command: 0x0103,
        payload: "00 or 01",
        basis: Basis::Official {
            app: MAKERS_APP,
            place: "tws_config: vivo TWS 5, earphone_monitor 1 (CurryPods 0eaa22f DeviceModels.json L2532); \
                    EarbudSettingsFetcher: set_wear_monitor is 259",
            read_in: WEAR_MONITOR,
        },
        untried: Some("in-ear detection"),
    },
    WriteEvidence {
        model: "vivo TWS 5 Hi-Fi",
        command: 0x0130,
        payload: "mode 0 to 2, the level, the kind of transparency",
        basis: Basis::Separate([
            at!(
                "buildSetNoiseMode",
                0x0130,
                "p4radigma/kalm",
                "394e3e9943ae408e65d4cf0a6cc06590391c5f9e",
                "tests/test_kalm.cpp",
                "84-L93"
            ),
            at!(
                "Noise",
                0x0130,
                "ex1side/vivo-tws",
                "1394938514ae2ed951d70a19c25d6af69fa483df",
                "docs/superpowers/specs/2026-12-07-vivo-tws-design.md",
                "69-L71"
            ),
        ]),
        untried: None,
    },
    WriteEvidence {
        model: "vivo TWS 5 Hi-Fi",
        command: 0x0118,
        payload: "00, 01, 02, 03, 05 or 0B",
        basis: Basis::Separate([
            at!(
                "kCmdSetAudioEffect",
                0x0118,
                "p4radigma/kalm",
                "394e3e9943ae408e65d4cf0a6cc06590391c5f9e",
                "src/protocol.hpp",
                "54"
            ),
            at!(
                "音效",
                0x0118,
                "HXHGTS/vivo-buds-web",
                "f0474bc1bf00ebe301516e002721fff052df26bf",
                "README.md",
                "131"
            ),
        ]),
        untried: None,
    },
    WriteEvidence {
        model: "vivo TWS 5 Hi-Fi",
        command: 0x0151,
        payload: "00 or 01",
        basis: Basis::Separate([
            at!(
                "kCmdSetLowLatency",
                0x0151,
                "p4radigma/kalm",
                "394e3e9943ae408e65d4cf0a6cc06590391c5f9e",
                "src/protocol.hpp",
                "77"
            ),
            at!(
                "Game mode",
                0x0151,
                "ex1side/vivo-tws",
                "1394938514ae2ed951d70a19c25d6af69fa483df",
                "docs/superpowers/specs/2026-12-07-vivo-tws-design.md",
                "75"
            ),
        ]),
        untried: None,
    },
    WriteEvidence {
        model: "vivo TWS 5 Hi-Fi",
        command: 0x0103,
        payload: "00 or 01",
        basis: Basis::Separate([
            at!(
                "kCmdSetWearDetection",
                0x0103,
                "p4radigma/kalm",
                "394e3e9943ae408e65d4cf0a6cc06590391c5f9e",
                "src/protocol.hpp",
                "43"
            ),
            at!(
                "Wear detection",
                0x0103,
                "ex1side/vivo-tws",
                "1394938514ae2ed951d70a19c25d6af69fa483df",
                "docs/superpowers/specs/2026-12-07-vivo-tws-design.md",
                "76"
            ),
        ]),
        untried: None,
    },
];

/// Every command we know and must never send. A reset, a firmware update and a rename are not in any
/// source read; they are refused like every number that is not on [`SENT`].
pub static NEVER_SENT: &[NeverSent] = &[
    NeverSent {
        command: 0x0102,
        name: "change the double tap",
        why: "the TWS 4 ignores it, and the double tap is not read",
    },
    NeverSent {
        command: 0x010C,
        name: "set the noise cancelling configuration",
        why: "it is acknowledged and changes nothing that can be heard",
    },
    NeverSent {
        command: 0x0120,
        name: "ring the earbuds",
        why: "it plays a very loud tone, and this app does not offer it for these earbuds",
    },
    NeverSent {
        command: 0x0131,
        name: "change what a long press steps through",
        why: "this app does not offer it, and FF turns the press off",
    },
    NeverSent {
        command: 0x0139,
        name: "change spatial audio",
        why: "the sources disagree about its values",
    },
    NeverSent {
        command: 0x013E,
        name: "choose a spatial audio preset",
        why: "the earbuds of the project that tried it did not answer",
    },
    NeverSent {
        command: 0x014A,
        name: "change which paired devices are connected",
        why: "changes the connections of the earbuds",
    },
    NeverSent {
        command: 0x014C,
        name: "turn connecting to two devices on or off",
        why: "carries a Bluetooth address and changes the connections",
    },
    NeverSent {
        command: 0x014D,
        name: "remove a paired device",
        why: "deletes data on the earbuds",
    },
    NeverSent {
        command: 0x0150,
        name: "change the touch buttons",
        why: "what its values mean is disputed",
    },
    NeverSent {
        command: 0x0152,
        name: "change hearing protection",
        why: "a safety feature",
    },
    NeverSent {
        command: 0x0153,
        name: "change the hearing warning tone",
        why: "a safety feature",
    },
    NeverSent {
        command: 0x0157,
        name: "change the audio codec",
        why: "drops the audio connection",
    },
    NeverSent {
        command: 0x0215,
        name: "ask the serial number",
        why: "personal data this app does not need",
    },
    NeverSent {
        command: 0x021C,
        name: "ask the firmware version",
        why: "one sample exists and its layout is a guess",
    },
    NeverSent {
        command: 0x0220,
        name: "an unknown question",
        why: "no source knows what it does",
    },
    NeverSent {
        command: 0x0249,
        name: "ask for the paired devices",
        why: "the answer holds Bluetooth addresses and names",
    },
    NeverSent {
        command: 0x0509,
        name: "tell the earbuds the time",
        why: "the earbuds work without the answer",
    },
];

/// Why the guard refused a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum Refusal {
    /// The command is on [`NEVER_SENT`].
    #[error("{0} is never sent")]
    NeverSent(&'static str),
    /// The command is not on [`SENT`].
    #[error("command {0:#06x} is not one this app sends")]
    NotListed(u16),
    /// The earbuds have not named a message version, and no project here was built for this model.
    #[error("only the greeting is sent to {0} until it names a message version")]
    Version(&'static str),
    /// The payload was not seen on this model.
    #[error("payload of command {0:#06x} is not one this app sends to this model")]
    Payload(u16),
}

/// The message version that the answer to the greeting named. It can only be made from that answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Named(u8);

impl Named {
    /// The version of a greeting answer's payload (status, version, API version), if the status is
    /// success and the version is 3 or 4, the two this app can frame and that real earbuds take.
    #[must_use]
    pub fn from_greeting(payload: &[u8]) -> Option<Self> {
        match *payload {
            [0, version @ (3 | 4), ..] => Some(Self(version)),
            _ => None,
        }
    }
}

/// The frame of a request to `model`, if it may be sent without knowing what its greeting named.
/// `registration` tells the request for reports `0203` from the wear detection question, which has
/// the same number and another frame version.
///
/// # Errors
/// [`Refusal`] for anything that is not a request we send to this model.
pub fn encode(
    model: &VivoModel,
    command: u16,
    payload: &[u8],
    registration: bool,
) -> Result<Vec<u8>, Refusal> {
    frame(model, None, command, payload, registration)
}

/// As [`encode`], for earbuds whose greeting named `version`. A model tried on real earbuds keeps the
/// versions seen on it.
///
/// # Errors
/// [`Refusal`] for anything that is not a request we send to this model.
pub fn encode_named(
    model: &VivoModel,
    version: Option<Named>,
    command: u16,
    payload: &[u8],
    registration: bool,
) -> Result<Vec<u8>, Refusal> {
    frame(model, version, command, payload, registration)
}

fn frame(
    model: &VivoModel,
    named: Option<Named>,
    command: u16,
    payload: &[u8],
    registration: bool,
) -> Result<Vec<u8>, Refusal> {
    if let Some(never) = NEVER_SENT.iter().find(|n| n.command == command) {
        return Err(Refusal::NeverSent(never.name));
    }
    if !SENT.iter().any(|s| s.command == command) {
        return Err(Refusal::NotListed(command));
    }
    let profile = model.profile;
    let allowed = if registration {
        profile.registers && matches!((command, payload), (0x0202..=0x0206, []))
    } else {
        // Which value of a headband's one battery to show is not known, and it has no earbuds.
        let one_piece = model.body == Body::Headband && matches!(command, 0x0207 | 0x020D);
        !one_piece && allowed(&profile, command, payload)
    };
    if !allowed {
        return Err(Refusal::Payload(command));
    }
    let tried = profile.generation.control_version();
    let (version, vendor) = match (command, tried) {
        (0x0300, _) => (4, GREETING_VENDOR),
        (0x0207, Some(_)) => (4, VENDOR),
        (_, Some(_)) if registration => (4, VENDOR),
        (_, Some(version)) => (version, VENDOR),
        (_, None) => (named.ok_or(Refusal::Version(model.name))?.0, VENDOR),
    };
    assemble(version, vendor, command, payload).ok_or(Refusal::Payload(command))
}

/// Whether the model takes this payload.
fn allowed(profile: &Profile, command: u16, payload: &[u8]) -> bool {
    match (command, payload) {
        (0x0300 | 0x021B | 0x0207, []) => true,
        (0x0230, question) => profile.noise && question == profile.generation.noise_question(),
        (0x0130, [0..=2, tail @ ..]) => profile.noise && noise_tail(profile, tail),
        (0x0218, []) => !profile.presets.is_empty(),
        (0x0118, [preset]) => profile.presets.iter().any(|p| p.byte() == *preset),
        (0x0251, []) | (0x0151, [0 | 1]) => profile.game_mode,
        (0x0203 | 0x020D, []) | (0x0103, [0 | 1]) => profile.wear,
        _ => false,
    }
}

/// The bytes after the mode of a noise control change.
fn noise_tail(profile: &Profile, tail: &[u8]) -> bool {
    if let Some(fixed) = profile.generation.fixed_noise_tail() {
        return tail == fixed;
    }
    match profile.generation.control_version() {
        Some(_) => matches!(tail, [0..=3 | 5..=7, 1 | 2]),
        // What the earbuds reported goes back: every level and kind a source has seen.
        None => matches!(tail, [0..=7, 0..=3]),
    }
}

#[cfg(test)]
mod tests;
