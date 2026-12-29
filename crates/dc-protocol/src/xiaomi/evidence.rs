// The facts are from the projects named beside each entry, read on 2026-12-25; `docs/xiaomi-id-audit.md`
// says of each source what kind it is. The table is ours.

//! What was opened since 2026-12-25, with what each entry rests on beside it.
//!
//! The changes this app took before are argued in `docs/xiaomi-id-audit.md`, "Changes per model". The
//! later ones rest on the product list of the maker's own app, which says for a model by its ids which
//! presets, actions and noise control it has. How each is written was settled on real pairs of the
//! family (`guard`), and is the same in the app: `FunctionConfigImpl.updateNoise`,
//! `DeviceConfigSoundEffect` and `GestureType` (`PairFree` docs/xiaomi/PROTOCOL.md, sections 5 and 6).

use crate::wire::{Basis, Source};

/// A change that was opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    /// The noise control mode: attribute 4 of the target info, `0`, `1` or `2`.
    NoiseControl,
    /// The equalizer preset, config `0x07`.
    EqPreset,
    /// The single, double and triple tap, config `0x02`.
    Taps,
    /// "Nothing" on the double tap, where the other actions of the taps were there before.
    NothingOnDouble,
    /// Touch and hold, config `0x02`.
    Hold,
    /// Low latency, config `0x2F`.
    LowLatency,
    /// How strong noise cancelling is, config `0x0B`.
    Strength,
    /// Automatic noise cancelling, config `0x25`.
    AutoNoise,
    /// Auto answer, config `0x03`.
    AutoAnswer,
}

impl Change {
    /// The id the sources name: the opcode of the target info change, or the config id.
    #[must_use]
    pub const fn id(self) -> u16 {
        match self {
            Self::NoiseControl => 0x08,
            Self::EqPreset => 0x07,
            Self::Taps | Self::NothingOnDouble | Self::Hold => 0x02,
            Self::LowLatency => 0x2F,
            Self::Strength => 0x0B,
            Self::AutoNoise => 0x25,
            Self::AutoAnswer => 0x03,
        }
    }
}

/// One change of one model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Opened {
    /// The model's name in the table.
    pub model: &'static str,
    /// The change.
    pub change: Change,
    /// What says that this model has it, with which values.
    pub basis: Basis,
    /// The project that made it on a real pair of this model. Where none did, the app and `dcx` say
    /// that nobody has tried it.
    pub tried: Option<Source>,
}

macro_rules! source {
    ($repo:literal, $commit:literal, $at:literal, $name:literal, $id:expr) => {
        Source::Command {
            name: $name,
            id: $id,
            url: concat!("https://github.com/", $repo, "/blob/", $commit, "/", $at),
            date: "2026-12-25",
        }
    };
}

/// The product list of the maker's app, by the app's model code and function number.
macro_rules! list {
    ($place:literal, $line:literal, $name:literal, $id:expr) => {
        Basis::Official {
            app: "Xiaomi Earbuds 1.39.0",
            place: concat!("product list, miwear.headphone.", $place),
            read_in: Source::Command {
                name: $name,
                id: $id,
                url: concat!(
                    "https://github.com/Omega-Destroyer/PairFree/blob/",
                    "629c1344a354dc25a29b02ee1e3cf8718f97fafa/data/xiaomi/products.json#L",
                    $line
                ),
                date: "2026-12-25",
            },
        }
    };
}

use Change::{
    AutoAnswer, AutoNoise, EqPreset, Hold, LowLatency, NoiseControl, NothingOnDouble, Strength,
    Taps,
};

/// Everything opened that way.
pub static OPENED: &[Opened] = &[
    Opened {
        model: "Redmi Buds 4",
        change: NoiseControl,
        basis: list!(
            "l77g, function 1002 and 1004",
            "73",
            "noise cancelling and transparency",
            0x08
        ),
        tried: None,
    },
    Opened {
        model: "Redmi Buds 4",
        change: Taps,
        basis: list!(
            "l77g, function 4001 and 4002",
            "87",
            "click_action: double 1, 2, 3; triple 2, 3, 4, 5",
            0x02
        ),
        tried: None,
    },
    Opened {
        model: "Redmi Buds 4",
        change: Hold,
        basis: list!("l77g, function 4003", "102", "click_action 0, 6", 0x02),
        tried: None,
    },
    Opened {
        model: "Redmi Buds 4 Active",
        change: LowLatency,
        basis: list!("m79arg, function 3011", "332", "low latency", 0x2F),
        tried: None,
    },
    Opened {
        model: "Redmi Buds 4 Pro",
        change: NoiseControl,
        basis: list!(
            "l76g, function 1002 and 1004",
            "11",
            "noise cancelling and transparency",
            0x08
        ),
        tried: None,
    },
    Opened {
        model: "Redmi Buds 4 Pro",
        change: EqPreset,
        basis: list!("l76g, function 2006", "25", "sound_effect 0, 6, 5, 1", 0x07),
        tried: None,
    },
    Opened {
        model: "Redmi Buds 4 Pro",
        change: Taps,
        basis: list!(
            "l76g, function 4001 and 4002",
            "36",
            "click_action: double 1, 2, 3; triple 2, 3, 4, 5",
            0x02
        ),
        tried: None,
    },
    Opened {
        model: "Redmi Buds 4 Pro",
        change: Hold,
        basis: list!("l76g, function 4003", "51", "click_action 0, 6", 0x02),
        tried: None,
    },
    Opened {
        model: "Redmi Buds 5",
        change: NoiseControl,
        basis: list!(
            "n77g, function 1002 and 1005",
            "342",
            "noise cancelling and transparency",
            0x08
        ),
        tried: Some(source!(
            "SKVhacks/Xiaomi-Buds",
            "bc2f29ef874344c77164bf94764a32fbddcdaf57",
            "src/XiaomiBuds/Devices/RedmiBuds/BudsProtocol.cs#L223",
            "SoundModePayload",
            0x08
        )),
    },
    Opened {
        model: "Redmi Buds 5",
        change: EqPreset,
        basis: list!("n77g, function 2016", "396", "effects 0, 6, 5, 1", 0x07),
        tried: Some(source!(
            "SKVhacks/Xiaomi-Buds",
            "bc2f29ef874344c77164bf94764a32fbddcdaf57",
            "src/XiaomiBuds/Devices/RedmiBuds/BudsModels.cs#L116",
            "EqPresets of the Redmi Buds 5",
            0x07
        )),
    },
    Opened {
        model: "Redmi Buds 5",
        change: Taps,
        basis: list!(
            "n77g, function 4006, 4001 and 4002",
            "350",
            "click_action: single all; double 1, 2, 3; triple 2, 3, 4, 5",
            0x02
        ),
        tried: None,
    },
    Opened {
        model: "Redmi Buds 5",
        change: Hold,
        basis: list!("n77g, function 4003", "365", "click_action 0, 6", 0x02),
        tried: None,
    },
    Opened {
        model: "Redmi Buds 5 Pro",
        change: Hold,
        basis: list!("n76g, function 4003", "565", "click_action 0, 6", 0x02),
        tried: None,
    },
    Opened {
        model: "Redmi Buds 6",
        change: NoiseControl,
        basis: list!(
            "o77g, function 1002 and 1005",
            "846",
            "noise cancelling and transparency",
            0x08
        ),
        tried: Some(source!(
            "web1n/android_packages_apps_XiaomiTWS",
            "0927e57cae772ac1016691b0930fb279fff51229",
            "README.md#L25",
            "fully tested",
            0x08
        )),
    },
    Opened {
        model: "Redmi Buds 6",
        change: EqPreset,
        basis: list!(
            "o77g, function 2016",
            "854",
            "effects 0, 6, 5, 1; 10 from firmware 1.1.5.1 only, so not offered",
            0x07
        ),
        tried: Some(source!(
            "web1n/android_packages_apps_XiaomiTWS",
            "0927e57cae772ac1016691b0930fb279fff51229",
            "README.md#L25",
            "fully tested",
            0x07
        )),
    },
    Opened {
        model: "Redmi Buds 6",
        change: Taps,
        basis: list!(
            "o77g, function 4006, 4001 and 4002",
            "865",
            "click_action, all three",
            0x02
        ),
        tried: Some(source!(
            "web1n/android_packages_apps_XiaomiTWS",
            "0927e57cae772ac1016691b0930fb279fff51229",
            "README.md#L25",
            "fully tested",
            0x02
        )),
    },
    Opened {
        model: "Redmi Buds 6",
        change: Hold,
        basis: list!(
            "o77g, function 4003",
            "896",
            "click_action 0, 6 (and 9, a photo)",
            0x02
        ),
        tried: Some(source!(
            "web1n/android_packages_apps_XiaomiTWS",
            "0927e57cae772ac1016691b0930fb279fff51229",
            "README.md#L25",
            "fully tested",
            0x02
        )),
    },
    Opened {
        model: "Redmi Buds 6 Active",
        change: EqPreset,
        basis: list!("n79g, function 2016", "625", "effects 0, 6, 5, 1, 7", 0x07),
        tried: None,
    },
    Opened {
        model: "Redmi Buds 6 Active",
        change: Taps,
        basis: list!(
            "n79g, function 4006, 4001 and 4002",
            "588",
            "click_action, all three",
            0x02
        ),
        tried: None,
    },
    Opened {
        model: "Redmi Buds 6 Lite",
        change: Taps,
        basis: list!(
            "n79ag, function 4006, 4001 and 4002",
            "655",
            "click_action, all three",
            0x02
        ),
        tried: None,
    },
    Opened {
        model: "Redmi Buds 6 Lite",
        change: Hold,
        basis: list!("n79ag, function 4003", "665", "click_action 0, 6", 0x02),
        tried: None,
    },
    Opened {
        model: "Redmi Buds 6 Play",
        change: Hold,
        basis: list!(
            "n79bg, function 4003",
            "782",
            "click_action 0, 8 (and 9, a photo)",
            0x02
        ),
        tried: Some(source!(
            "creeperkafasi/redmi-buds-linux",
            "e8a9b48b7c15cd4a9dec2fc9d1779a7a1bafad6a",
            "PROTOCOL.md#L381",
            "actions 0 to 5 and 8 work",
            0x02
        )),
    },
    Opened {
        model: "Redmi Buds 6 Pro",
        change: NothingOnDouble,
        basis: list!(
            "o76gl, function 4001",
            "1232",
            "click_action 8, 2, 3, 4, 5, 1",
            0x02
        ),
        tried: None,
    },
    Opened {
        model: "Redmi Buds 6 Pro",
        change: Hold,
        basis: list!("o76gl, function 4003", "1252", "click_action 0, 6", 0x02),
        tried: None,
    },
    Opened {
        model: "Redmi Buds 8",
        change: NoiseControl,
        basis: list!(
            "p77g, function 1002 and 1005",
            "1824",
            "noise cancelling and transparency",
            0x08
        ),
        tried: Some(source!(
            "ChristianVeneko/redmi-buds-bar",
            "8c2bedbd5e438e81e5ca07319eb513aba1c9c146",
            "Tests/BudsProtocolTests/Fixtures.swift#L19",
            "ancOff, recorded",
            0x08
        )),
    },
    Opened {
        model: "Redmi Buds 8",
        change: Taps,
        basis: list!(
            "p77g, function 4006, 4001 and 4002",
            "1854",
            "click_action, all three",
            0x02
        ),
        tried: Some(source!(
            "ChristianVeneko/redmi-buds-bar",
            "8c2bedbd5e438e81e5ca07319eb513aba1c9c146",
            "Tests/BudsProtocolTests/Fixtures.swift#L26",
            "setConfigRequest, recorded: a single tap",
            0x02
        )),
    },
    Opened {
        model: "Redmi Buds 8",
        change: Hold,
        basis: list!(
            "p77g, function 4003",
            "1874",
            "click_action 8, 0, 6 (and 9, a photo)",
            0x02
        ),
        tried: None,
    },
    Opened {
        model: "Redmi Buds 8 Active",
        change: Taps,
        basis: list!(
            "p79g, function 4006, 4001 and 4002",
            "1404",
            "click_action, all three",
            0x02
        ),
        tried: Some(source!(
            "paradox-ng/mebuds",
            "7028e23435a449fd28d52fbb9ff2031946744684",
            "mebuds/features.py#L162",
            "_TAP_ACTIONS",
            0x02
        )),
    },
    Opened {
        model: "Redmi Buds 8 Active",
        change: Hold,
        basis: list!("p79g, function 4003", "1434", "click_action 0, 8", 0x02),
        tried: Some(source!(
            "paradox-ng/mebuds",
            "7028e23435a449fd28d52fbb9ff2031946744684",
            "mebuds/features.py#L165",
            "GESTURE_LONG_PRESS",
            0x02
        )),
    },
    Opened {
        model: "Redmi Buds 8 Lite",
        change: NoiseControl,
        basis: list!(
            "p79ag, function 1002 and 1005",
            "1703",
            "noise cancelling and transparency",
            0x08
        ),
        tried: Some(source!(
            "cancng/BudsPanel",
            "7aead4c97c33462c536d04a4db04f5f6b11fbe39",
            "MiProtocol.cs#L352",
            "SetAnc",
            0x08
        )),
    },
    Opened {
        model: "Redmi Buds 8 Lite",
        change: Hold,
        basis: list!("p79ag, function 4003", "1746", "click_action 8, 0, 6", 0x02),
        tried: Some(source!(
            "cancng/BudsPanel",
            "7aead4c97c33462c536d04a4db04f5f6b11fbe39",
            "Ui.cs#L563",
            "LongOptions",
            0x02
        )),
    },
    Opened {
        model: "Redmi Buds 8 Pro",
        change: NothingOnDouble,
        basis: list!(
            "p76gl, function 4001",
            "1282",
            "click_action 8, 2, 3, 4, 5, 1",
            0x02
        ),
        tried: Some(source!(
            "Sam11112222/xiaomi-buds-watch-control",
            "c4f9e0fd3de97104ac2b341a3bc208cd4cdfe544",
            "README.md#L22",
            "every gesture changed and read back",
            0x02
        )),
    },
    Opened {
        model: "Redmi Buds 8 Pro",
        change: Hold,
        basis: list!("p76gl, function 4003", "1308", "click_action 8, 0, 6", 0x02),
        tried: Some(source!(
            "Sam11112222/xiaomi-buds-watch-control",
            "c4f9e0fd3de97104ac2b341a3bc208cd4cdfe544",
            "README.md#L22",
            "every gesture changed and read back",
            0x02
        )),
    },
    Opened {
        model: "Xiaomi Buds 3",
        change: NoiseControl,
        basis: list!(
            "k75g, function 1006 and 1004",
            "157",
            "noise cancelling and transparency",
            0x08
        ),
        tried: None,
    },
    Opened {
        model: "Xiaomi Buds 3",
        change: Taps,
        basis: list!(
            "k75g, function 4004 and 4005",
            "145",
            "click_action: double 3, 4; triple 2, 5",
            0x02
        ),
        tried: None,
    },
    Opened {
        model: "Xiaomi Buds 3",
        change: Hold,
        basis: list!("k75g, function 4003", "134", "click_action 0, 6", 0x02),
        tried: None,
    },
    Opened {
        model: "Xiaomi Buds 3T Pro",
        change: NoiseControl,
        basis: list!(
            "k73ag, function 1002 and 1004",
            "180",
            "noise cancelling and transparency",
            0x08
        ),
        tried: None,
    },
    Opened {
        model: "Xiaomi Buds 3T Pro",
        change: Taps,
        basis: list!(
            "k73ag, function 4004 and 4005",
            "201",
            "click_action: double 3, 4; triple 2, 5",
            0x02
        ),
        tried: None,
    },
    Opened {
        model: "Xiaomi Buds 3T Pro",
        change: Hold,
        basis: list!("k73ag, function 4003", "190", "click_action 0, 6", 0x02),
        tried: None,
    },
    Opened {
        model: "Xiaomi Buds 4 Pro",
        change: NoiseControl,
        basis: list!(
            "l71g, function 1003 and 1005",
            "222",
            "noise cancelling and transparency",
            0x08
        ),
        tried: None,
    },
    Opened {
        model: "Xiaomi Buds 4 Pro",
        change: Taps,
        basis: list!(
            "l71g, function 4004 and 4005",
            "249",
            "click_action: double 3, 4; triple 2, 5",
            0x02
        ),
        tried: None,
    },
    Opened {
        model: "Xiaomi Buds 4 Pro",
        change: Hold,
        basis: list!("l71g, function 4003", "232", "click_action 0, 6", 0x02),
        tried: None,
    },
    Opened {
        model: "Xiaomi Buds 5",
        change: NoiseControl,
        basis: list!(
            "n75g, function 1002, and no transparency",
            "418",
            "noise cancelling",
            0x08
        ),
        tried: None,
    },
    Opened {
        model: "Xiaomi Buds 5",
        change: Taps,
        basis: list!(
            "n75g, function 4006, 4004 and 4005",
            "432",
            "click_action, all three",
            0x02
        ),
        tried: None,
    },
    Opened {
        model: "Xiaomi Buds 5",
        change: Hold,
        basis: list!(
            "n75g, function 4003",
            "465",
            "click_action 0, 6 (and 9, a photo, and 10, a recording)",
            0x02
        ),
        tried: None,
    },
    Opened {
        model: "Xiaomi Buds 6",
        change: NoiseControl,
        basis: list!(
            "p75g, function 1002, and no transparency",
            "1534",
            "noise cancelling",
            0x08
        ),
        tried: None,
    },
    Opened {
        model: "Xiaomi Buds 6",
        change: EqPreset,
        basis: list!(
            "p75g, function 2016",
            "1611",
            "effects 21, 14, 15, 13, 1, 6, 10",
            0x07
        ),
        tried: None,
    },
    Opened {
        model: "Xiaomi Buds 6",
        change: Taps,
        basis: list!(
            "p75g, function 4006, 4004 and 4005",
            "1557",
            "click_action, all three",
            0x02
        ),
        tried: None,
    },
    Opened {
        model: "Xiaomi Buds 6",
        change: Hold,
        basis: list!(
            "p75g, function 4003",
            "1543",
            "click_action 8, 0, 6 (and 9, 10, 12)",
            0x02
        ),
        tried: None,
    },
    Opened {
        model: "Xiaomi OpenWear",
        change: EqPreset,
        basis: list!("n74ag, function 2016", "713", "effects 0, 6, 1", 0x07),
        tried: Some(source!(
            "403bug/XiaomiPods",
            "39577a9679205d4f4a6868a9ba96b0c830fbc08a",
            "app/src/main/java/io/github/xiaomipods/coloros/SettingsPanel.java#L29",
            "SOUND_MODES",
            0x07
        )),
    },
    Opened {
        model: "Xiaomi OpenWear",
        change: Taps,
        basis: list!(
            "n74ag, function 4006, 4001 and 4002",
            "720",
            "click_action, all three",
            0x02
        ),
        tried: Some(source!(
            "403bug/XiaomiPods",
            "39577a9679205d4f4a6868a9ba96b0c830fbc08a",
            "app/src/main/java/io/github/xiaomipods/coloros/XiaomiPodsClient.java#L349",
            "updateGesture",
            0x02
        )),
    },
    Opened {
        model: "Xiaomi OpenWear",
        change: Hold,
        basis: list!(
            "n74ag, function 4003",
            "751",
            "click_action 0, 6 (and 9, a photo)",
            0x02
        ),
        tried: Some(source!(
            "403bug/XiaomiPods",
            "39577a9679205d4f4a6868a9ba96b0c830fbc08a",
            "app/src/main/java/io/github/xiaomipods/coloros/SettingsPanel.java#L28",
            "LONG_PRESS_ACTIONS",
            0x02
        )),
    },
    Opened {
        model: "Xiaomi OpenWear Pro",
        change: EqPreset,
        basis: list!(
            "o74g, function 2016",
            "1516",
            "effects 21, 14, 15, 1, 6",
            0x07
        ),
        tried: Some(source!(
            "maniacx/BudsLink",
            "583a2a9ed0da6384bb8d6978ae5deb13706ebfb4",
            "src/lib/devices/redmiBuds/deviceConfigs/XiaomiOpenWearStereoPro.js#L12",
            "eqPreset, by the owner of a pair (pull request 186)",
            0x07
        )),
    },
    Opened {
        model: "Xiaomi OpenWear Pro",
        change: Hold,
        basis: list!(
            "o74g, function 4003",
            "1504",
            "click_action 0, 8 (and 10, a recording)",
            0x02
        ),
        tried: Some(source!(
            "maniacx/BudsLink",
            "583a2a9ed0da6384bb8d6978ae5deb13706ebfb4",
            "src/lib/devices/redmiBuds/deviceConfigs/XiaomiOpenWearStereoPro.js#L69",
            "action-hold, by the owner of a pair (pull request 186)",
            0x02
        )),
    },
    Opened {
        model: "Redmi Buds 4",
        change: AutoNoise,
        basis: list!(
            "l77g, function 1001",
            "72",
            "automatic noise cancelling",
            0x25
        ),
        tried: None,
    },
    Opened {
        model: "Redmi Buds 4 Pro",
        change: AutoNoise,
        basis: list!(
            "l76g, function 1001",
            "10",
            "automatic noise cancelling",
            0x25
        ),
        tried: None,
    },
    Opened {
        model: "Redmi Buds 5",
        change: AutoNoise,
        basis: list!(
            "n77g, function 1001",
            "341",
            "automatic noise cancelling",
            0x25
        ),
        tried: None,
    },
    Opened {
        model: "Redmi Buds 5 Pro",
        change: AutoNoise,
        basis: list!(
            "n76g, function 1001",
            "534",
            "automatic noise cancelling",
            0x25
        ),
        tried: None,
    },
    Opened {
        model: "Redmi Buds 6",
        change: AutoNoise,
        basis: list!(
            "o77g, function 1001",
            "845",
            "automatic noise cancelling",
            0x25
        ),
        tried: None,
    },
    Opened {
        model: "Redmi Buds 6 Pro",
        change: AutoNoise,
        basis: list!(
            "o76gl, function 1001",
            "1168",
            "automatic noise cancelling",
            0x25
        ),
        tried: None,
    },
    Opened {
        model: "Xiaomi Buds 3",
        change: AutoNoise,
        basis: list!(
            "k75g, function 1001",
            "124",
            "automatic noise cancelling",
            0x25
        ),
        tried: None,
    },
    Opened {
        model: "Xiaomi Buds 3T Pro",
        change: AutoNoise,
        basis: list!(
            "k73ag, function 1001",
            "173",
            "automatic noise cancelling",
            0x25
        ),
        tried: None,
    },
    Opened {
        model: "Xiaomi Buds 4 Pro",
        change: AutoNoise,
        basis: list!(
            "l71g, function 1001",
            "221",
            "automatic noise cancelling",
            0x25
        ),
        tried: None,
    },
    Opened {
        model: "Xiaomi Buds 5",
        change: AutoNoise,
        basis: list!(
            "n75g, function 1001",
            "417",
            "automatic noise cancelling",
            0x25
        ),
        tried: None,
    },
    Opened {
        model: "Xiaomi Buds 6",
        change: AutoNoise,
        basis: list!(
            "p75g, function 1001",
            "1533",
            "automatic noise cancelling",
            0x25
        ),
        tried: None,
    },
    Opened {
        model: "Redmi Buds 4",
        change: AutoAnswer,
        basis: list!("l77g, function 3008", "114", "auto answer", 0x03),
        tried: None,
    },
    Opened {
        model: "Redmi Buds 4 Pro",
        change: AutoAnswer,
        basis: list!("l76g, function 3008", "63", "auto answer", 0x03),
        tried: None,
    },
    Opened {
        model: "Redmi Buds 5",
        change: AutoAnswer,
        basis: list!("n77g, function 3008", "388", "auto answer", 0x03),
        tried: None,
    },
    Opened {
        model: "Redmi Buds 5 Pro",
        change: AutoAnswer,
        basis: list!("n76g, function 3008", "535", "auto answer", 0x03),
        tried: None,
    },
    Opened {
        model: "Redmi Buds 6",
        change: AutoAnswer,
        basis: list!("o77g, function 3008", "908", "auto answer", 0x03),
        tried: None,
    },
    Opened {
        model: "Redmi Buds 6 Pro",
        change: AutoAnswer,
        basis: list!("o76gl, function 3008", "1157", "auto answer", 0x03),
        tried: None,
    },
    Opened {
        model: "Redmi Buds 8",
        change: AutoAnswer,
        basis: list!("p77g, function 3008", "1842", "auto answer", 0x03),
        tried: None,
    },
    Opened {
        model: "Redmi Buds 8 Pro",
        change: AutoAnswer,
        basis: list!("p76gl, function 3008", "1391", "auto answer", 0x03),
        tried: Some(source!(
            "Sam11112222/xiaomi-buds-watch-control",
            "9bd48654e445a0627b4b3a98f59525f21b832d0e",
            "README.md#L24",
            "auto answer, written and read back",
            0x03
        )),
    },
    Opened {
        model: "Xiaomi Buds 5",
        change: AutoAnswer,
        basis: list!("n75g, function 3008", "431", "auto answer", 0x03),
        tried: None,
    },
    Opened {
        model: "Xiaomi Buds 6",
        change: AutoAnswer,
        basis: list!("p75g, function 3008", "1600", "auto answer", 0x03),
        tried: None,
    },
    Opened {
        model: "Redmi Buds 4",
        change: Strength,
        basis: list!("l77g, function 1002", "73", "levels 1, 0, 2", 0x0B),
        tried: None,
    },
    Opened {
        model: "Redmi Buds 4 Pro",
        change: Strength,
        basis: list!("l76g, function 1002", "11", "levels 1, 0, 2", 0x0B),
        tried: None,
    },
    Opened {
        model: "Redmi Buds 5",
        change: Strength,
        basis: list!("n77g, function 1002", "342", "levels 1, 0, 2", 0x0B),
        tried: None,
    },
    Opened {
        model: "Redmi Buds 5 Pro",
        change: Strength,
        basis: list!("n76g, function 1002", "527", "levels 1, 0, 2", 0x0B),
        tried: None,
    },
    Opened {
        model: "Redmi Buds 6",
        change: Strength,
        basis: list!("o77g, function 1002", "846", "levels 1, 0, 2", 0x0B),
        tried: None,
    },
    Opened {
        model: "Redmi Buds 6 Pro",
        change: Strength,
        basis: list!("o76gl, function 1003", "1169", "levels 0 to 19", 0x0B),
        tried: None,
    },
    Opened {
        model: "Redmi Buds 8",
        change: Strength,
        basis: list!("p77g, function 1002", "1824", "levels 1, 0, 2", 0x0B),
        tried: None,
    },
    Opened {
        model: "Redmi Buds 8 Pro",
        change: Strength,
        basis: list!("p76gl, function 1002", "1328", "levels 0 to 19", 0x0B),
        tried: Some(source!(
            "Sam11112222/xiaomi-buds-watch-control",
            "9bd48654e445a0627b4b3a98f59525f21b832d0e",
            "README.md#L20",
            "noise cancelling strength, written and read back",
            0x0B
        )),
    },
    Opened {
        model: "Xiaomi Buds 3T Pro",
        change: Strength,
        basis: list!("k73ag, function 1002", "180", "levels 1, 0, 2", 0x0B),
        tried: None,
    },
    Opened {
        model: "Xiaomi Buds 4 Pro",
        change: Strength,
        basis: list!("l71g, function 1003", "222", "levels 0 to 5", 0x0B),
        tried: None,
    },
    Opened {
        model: "Xiaomi Buds 5",
        change: Strength,
        basis: list!("n75g, function 1002", "418", "levels 0, 2", 0x0B),
        tried: None,
    },
    Opened {
        model: "Xiaomi Buds 6",
        change: Strength,
        basis: list!("p75g, function 1002", "1534", "levels 0, 2", 0x0B),
        tried: None,
    },
];

/// The entry for `change` of the model of this name, if it was opened that way.
#[must_use]
pub fn opened(model: &str, change: Change) -> Option<&'static Opened> {
    OPENED
        .iter()
        .find(|o| o.model == model && o.change == change)
}

#[cfg(test)]
mod tests {
    use super::super::levels::levels;
    use super::super::messages::{ConfigSet, GestureKind, Request};
    use super::super::models::XIAOMI_MODELS;
    use super::*;

    /// The switches of one byte, on and off.
    fn switches(written: &impl Fn(ConfigSet) -> String) {
        for (change, bytes) in [
            (ConfigSet::LowLatency(true), "FEDCBAC4F200050403002F01EF"),
            (ConfigSet::LowLatency(false), "FEDCBAC4F200050403002F00EF"),
            (ConfigSet::AutoNoise(true), "FEDCBAC4F200050403002501EF"),
            (ConfigSet::AutoNoise(false), "FEDCBAC4F200050403002500EF"),
            (ConfigSet::AutoAnswer(true), "FEDCBAC4F200050403000301EF"),
            (ConfigSet::AutoAnswer(false), "FEDCBAC4F200050403000300EF"),
        ] {
            assert_eq!(written(change), bytes);
        }
    }

    // Every value an entry opens, as this app writes it, against the bytes its sources write. Typed out:
    // the start `FE DC BA`, the kind and the opcode, the length, our number 4, the payload, `EF`.
    // provenance: noise control: observed by others, redmi-buds-bar Fixtures.swift:19-20 (8c2bedb), and
    // the payload in Xiaomi-Buds BudsProtocol.cs:223 (bc2f29e) and BudsPanel MiProtocol.cs:352
    // (7aead4c). Presets: Xiaomi-Buds BudsProtocol.cs:225 and XiaomiPods XiaomiPodsClient.java:361
    // (39577a9). Taps and touch and hold: XiaomiPodsClient.java:349-352 and BudsPanel MiProtocol.cs:356,
    // and the change recorded in Fixtures.swift:26 (single tap, left 2). Low latency: OpenXia
    // docs/feature-capture-findings.md:98 (f2650cf). Auto answer: the
    // official app's frame, xiaomi-buds-watch-control ProtocolSelfTest.java:42 (9bd4865); automatic noise cancelling: PairFree
    // docs/xiaomi/PROTOCOL.md:59 (629c134). The values are those of the maker's list, read
    // again 2026-12-25
    #[test]
    fn what_was_opened_is_written_as_its_sources_write_it() {
        let written = |change| {
            let bytes = Request::Set(change).encode(4).unwrap();
            let hex: Vec<String> = bytes.iter().map(|b| format!("{b:02X}")).collect();
            hex.concat()
        };
        for a in OPENED {
            let model = XIAOMI_MODELS.iter().find(|m| m.name == a.model).unwrap();
            let changes = &model.caps.changes;
            match a.change {
                Change::NoiseControl => {
                    let known = [
                        (0, "FEDCBAC408000404020400EF"),
                        (1, "FEDCBAC408000404020401EF"),
                        (2, "FEDCBAC408000404020402EF"),
                    ];
                    for mode in changes.noise_modes {
                        let (_, bytes) = known.iter().find(|(m, _)| m == mode).unwrap();
                        assert_eq!(written(ConfigSet::NoiseControl(*mode)), *bytes);
                    }
                }
                Change::EqPreset => {
                    let known = [
                        (0x00, "FEDCBAC4F200050403000700EF"),
                        (0x01, "FEDCBAC4F200050403000701EF"),
                        (0x05, "FEDCBAC4F200050403000705EF"),
                        (0x06, "FEDCBAC4F200050403000706EF"),
                        (0x07, "FEDCBAC4F200050403000707EF"),
                        (0x0A, "FEDCBAC4F20005040300070AEF"),
                        (0x0B, "FEDCBAC4F20005040300070BEF"),
                        (0x0C, "FEDCBAC4F20005040300070CEF"),
                        (0x0D, "FEDCBAC4F20005040300070DEF"),
                        (0x0E, "FEDCBAC4F20005040300070EEF"),
                        (0x0F, "FEDCBAC4F20005040300070FEF"),
                        (0x15, "FEDCBAC4F200050403000715EF"),
                    ];
                    for preset in changes.eq_presets {
                        let (_, bytes) = known.iter().find(|(p, _)| p == preset).unwrap();
                        assert_eq!(written(ConfigSet::EqPreset(*preset)), *bytes);
                    }
                }
                Change::Strength => {
                    let of = levels(a.model).and_then(|l| l.cancelling).unwrap();
                    for level in of.values() {
                        let bytes = format!("FEDCBAC4F200060404000B01{level:02X}EF");
                        assert_eq!(written(ConfigSet::Strength(level)), bytes);
                    }
                }
                Change::LowLatency | Change::AutoNoise | Change::AutoAnswer => switches(&written),
                Change::Taps | Change::NothingOnDouble | Change::Hold => {
                    for (kind, start) in [
                        (GestureKind::Single, "FEDCBAC4F200070405000204"),
                        (GestureKind::Double, "FEDCBAC4F200070405000201"),
                        (GestureKind::Triple, "FEDCBAC4F200070405000202"),
                        (GestureKind::Hold, "FEDCBAC4F200070405000203"),
                    ] {
                        for action in changes.gestures.of(kind) {
                            let left = ConfigSet::Gesture {
                                kind,
                                left: *action,
                                right: 0xFF,
                            };
                            assert_eq!(written(left), format!("{start}0{action}FFEF"));
                            let right = ConfigSet::Gesture {
                                kind,
                                left: 0xFF,
                                right: *action,
                            };
                            assert_eq!(written(right), format!("{start}FF0{action}EF"));
                        }
                    }
                }
            }
        }
    }
}
