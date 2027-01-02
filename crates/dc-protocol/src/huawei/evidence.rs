// The facts are from the projects named beside each entry, read on 2026-12-25; `docs/huawei-id-audit.md`
// says of each source what kind it is. The table is ours.

//! What rests on something else than frames recorded from the model, with its sources beside it.
//!
//! A row or a feature of the model table without such frames is here. It has something official, a
//! reading of Huawei's own app that names the place in it, or two separate sources. Each source lists
//! the feature for the model itself, never for a sister model.

use super::models::Feature;
use crate::wire::{Basis, Source};

/// What an entry is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum What {
    /// The model answers the questions for the batteries and the firmware version.
    Batteries,
    /// The model has this feature, and takes the changes of it that its row offers.
    Has(Feature),
}

/// One thing a model answers or takes, and what says so.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Agreed {
    /// The model's name in the table.
    pub model: &'static str,
    /// What it answers or takes.
    pub what: What,
    /// The command that asks for it or changes it.
    pub command: u16,
    /// What says so.
    pub basis: Basis,
    /// Whether a project saw it work on a real pair of this model. Where none did, the app and `dcx`
    /// say so.
    pub tried: bool,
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

/// Used on the model by its owners: the project's page of the model ticks what was tried.
macro_rules! openfreebuds {
    ($at:literal, $name:literal, $id:expr) => {
        source!(
            "melianmiko/OpenFreebuds",
            "eeac9cde0a48a76f523bfa5f388c6a7c42c60bdb",
            $at,
            $name,
            $id
        )
    };
}

/// Huawei's own app, by product: `tools/import_huawei_app.py` takes these features from its files.
macro_rules! huawei_app {
    ($at:literal, $name:literal, $id:expr) => {
        source!(
            "Omega-Destroyer/PairFree",
            "629c1344a354dc25a29b02ee1e3cf8718f97fafa",
            $at,
            $name,
            $id
        )
    };
}

/// Captures of Huawei's app talking to the model.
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

/// HUAWEI Audio Connect, read by `PairFree`: the product's own file and key. `docs/huawei/PROTOCOL.md`
/// L316-L326 there names the app's classes for the commands (`Mbb`, `MbbAppLayer`).
macro_rules! audio_connect {
    ($model:literal, $what:expr, $id:expr, $place:literal, $line:literal) => {
        Agreed {
            model: $model,
            what: $what,
            command: $id,
            basis: Basis::Official {
                app: "HUAWEI Audio Connect 2.0.7.390",
                place: $place,
                read_in: source!(
                    "Omega-Destroyer/PairFree",
                    "629c1344a354dc25a29b02ee1e3cf8718f97fafa",
                    $line,
                    $place,
                    $id
                ),
            },
            tried: false,
        }
    };
}

/// AI Life's plugin, read by `PairFree`: the product and what its screens use.
macro_rules! ai_life {
    ($model:literal, $place:literal, $line:literal) => {
        Agreed {
            model: $model,
            what: Batteries,
            command: 0x0108,
            basis: Basis::Official {
                app: "HUAWEI AI Life 11.0.2.305, Smart Audio plugin",
                place: $place,
                read_in: source!(
                    "Omega-Destroyer/PairFree",
                    "629c1344a354dc25a29b02ee1e3cf8718f97fafa",
                    $line,
                    $place,
                    0x0108
                ),
            },
            tried: false,
        }
    };
}

/// Noise control in the oldest form (`2B 05`), as Huawei's own app has it for the model.
macro_rules! old_noise {
    ($model:literal, $place:literal, $line:literal) => {
        Agreed {
            model: $model,
            what: Has(Feature::NoiseControl),
            command: 0x2B05,
            basis: Basis::Official {
                app: "HUAWEI AI Life 11.0.2.305, Smart Audio plugin",
                place: $place,
                read_in: source!(
                    "Omega-Destroyer/PairFree",
                    "629c1344a354dc25a29b02ee1e3cf8718f97fafa",
                    $line,
                    $place,
                    0x2B05
                ),
            },
            tried: false,
        }
    };
}

/// HONOR AI Space, read by `PairFree`, and each used on a real pair by the owner of its report.
macro_rules! ai_space {
    ($what:expr, $id:expr, $place:literal, $line:literal) => {
        Agreed {
            model: "HONOR Earbuds 3 Pro",
            what: $what,
            command: $id,
            basis: Basis::Official {
                app: "HONOR AI Space 10.63.11.300, audioassistantplugin",
                place: $place,
                read_in: Source::Command {
                    name: $place,
                    id: $id,
                    url: concat!(
                        "https://github.com/Omega-Destroyer/PairFree/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/",
                        $line
                    ),
                    date: "2026-12-29",
                },
            },
            tried: true,
        }
    };
}

/// Honor AI Space's battery request, read by `PairFree`. Nobody is known to have tried it on the models it is named for here.
macro_rules! ai_space_battery {
    ($model:literal, $tried:literal) => {
        Agreed {
            model: $model,
            what: Batteries,
            command: 0x0108,
            basis: Basis::Official {
                app: "HONOR AI Space 10.63.11.300",
                place: "docs/honor/PROTOCOL.md section 3, Battery",
                read_in: Source::Command {
                    name: "Battery",
                    id: 0x0108,
                    url: "https://github.com/Omega-Destroyer/PairFree/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/docs/honor/PROTOCOL.md#L31",
                    date: "2027-01-02",
                },
            },
            tried: $tried,
        }
    };
}

/// Honor AI Space's noise control command, for a product its own list gives the modes 0, 1 and 2. `tried` where `OpenFreebuds`
/// changed it on a real pair of the model (the Earbuds S2, V20.0.0.117, 414ce1a; the X10 Pro, V20.0.0.144, its page there).
macro_rules! ai_space_noise {
    ($model:literal, $product:literal, $line:literal, $tried:literal) => {
        Agreed {
            model: $model,
            what: Has(NoiseControl),
            command: 0x2B04,
            basis: Basis::Official {
                app: "HONOR AI Space 10.63.11.300",
                place: concat!(
                    "data/honor/devices.json, product ",
                    $product,
                    ", noise 0, 1 and 2"
                ),
                read_in: Source::Command {
                    name: "Noise control",
                    id: 0x2B04,
                    url: concat!(
                        "https://github.com/Omega-Destroyer/PairFree/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/data/honor/devices.json#L",
                        $line
                    ),
                    date: "2027-01-02",
                },
            },
            tried: $tried,
        }
    };
}

use Feature::{AwarenessTime, CancellingLevel, Equalizer, LowLatency, NoiseControl, WearDetection};
use What::{Batteries, Has};

/// Everything that rests on such sources.
pub static AGREED: &[Agreed] = &[
    Agreed {
        model: "HUAWEI FreeBuds 5i",
        what: Has(Equalizer),
        command: 0x2B49,
        basis: Basis::Separate([
            openfreebuds!(
                "openfreebuds/driver/huawei/driver/per_model/buds_5i.py#L23",
                "presets 1, 2, 3 and 9; ticked in docs/devices/HUAWEI_FreeBuds_5i.md L23",
                0x2B49
            ),
            huaweipods!(
                "app/src/main/java/moe/chenxy/huaweipods/pods/HuaweiFreeBuds5Controller.kt#L11",
                "FreeBuds 5 and 5i, from guided captures",
                0x2B49
            ),
        ]),
        tried: true,
    },
    Agreed {
        model: "HUAWEI FreeBuds Pro 3",
        what: Has(Equalizer),
        command: 0x2B4A,
        basis: Basis::Separate([
            source!(
                "librebuds/librebuds",
                "c7b0833e73e15c427719ed2b684060a98f67cb75",
                "test-vectors/round2/equalizer.jsonl#L3",
                "captured reply: preset 5 in use; 2, 3, 5 and 9 offered",
                0x2B4A
            ),
            huawei_app!(
                "tools/import_huawei_app.py#L52",
                "the equalizer numbers of Audio Connect (EqMode): 2 bass, 3 treble, 5 default, 9 voices",
                0x2B4A
            ),
        ]),
        tried: true,
    },
    Agreed {
        model: "HUAWEI FreeBuds SE 2",
        what: Has(LowLatency),
        command: 0x2B6C,
        basis: Basis::Separate([
            openfreebuds!(
                "docs/devices/HUAWEI_FreeBuds_SE_2.md#L15",
                "low latency, ticked",
                0x2B6C
            ),
            huawei_app!(
                "data/huawei/devices.json#L632",
                "FreeBuds SE 2 (ZAAF): latency",
                0x2B6C
            ),
        ]),
        tried: true,
    },
    Agreed {
        model: "HUAWEI FreeClip",
        what: Has(LowLatency),
        command: 0x2B6C,
        basis: Basis::Separate([
            openfreebuds!(
                "docs/devices/HUAWEI_FreeClip.md#L15",
                "low latency, ticked",
                0x2B6C
            ),
            huawei_app!(
                "data/huawei/devices.json#L1490",
                "FreeClip (ZAAI): latency",
                0x2B6C
            ),
        ]),
        tried: true,
    },
    Agreed {
        model: "HUAWEI FreeClip",
        what: Has(WearDetection),
        command: 0x2B10,
        basis: Basis::Separate([
            openfreebuds!(
                "docs/devices/HUAWEI_FreeClip.md#L17",
                "auto pause, ticked",
                0x2B10
            ),
            huawei_app!(
                "data/huawei/devices.json#L1490",
                "FreeClip (ZAAI): wear",
                0x2B10
            ),
        ]),
        tried: true,
    },
    Agreed {
        model: "HUAWEI FreeLace Pro 2",
        what: Has(NoiseControl),
        command: 0x2B04,
        basis: Basis::Separate([
            openfreebuds!(
                "docs/devices/HUAWEI_FreeLace_Pro_2.md#L10",
                "noise cancellation, ticked",
                0x2B04
            ),
            huawei_app!(
                "data/huawei/devices.json#L812",
                "FreeLace Pro 2 (ZAAH): anc",
                0x2B04
            ),
        ]),
        tried: true,
    },
    Agreed {
        model: "HUAWEI FreeLace Pro 2",
        what: Has(CancellingLevel),
        command: 0x2B04,
        basis: Basis::Separate([
            openfreebuds!(
                "docs/devices/HUAWEI_FreeLace_Pro_2.md#L11",
                "level and dynamic cancellation, ticked",
                0x2B04
            ),
            huawei_app!(
                "data/huawei/devices.json#L812",
                "FreeLace Pro 2 (ZAAH): anc_levels, dynamic",
                0x2B04
            ),
        ]),
        tried: true,
    },
    Agreed {
        model: "HUAWEI FreeLace Pro 2",
        what: Has(LowLatency),
        command: 0x2B6C,
        basis: Basis::Separate([
            openfreebuds!(
                "docs/devices/HUAWEI_FreeLace_Pro_2.md#L9",
                "low latency, ticked",
                0x2B6C
            ),
            huawei_app!(
                "data/huawei/devices.json#L812",
                "FreeLace Pro 2 (ZAAH): latency",
                0x2B6C
            ),
        ]),
        tried: true,
    },
    Agreed {
        model: "HUAWEI FreeArc",
        what: Batteries,
        command: 0x0108,
        basis: Basis::Separate([
            huaweipods!(
                "app/src/test/java/moe/chenxy/huaweipods/pods/HuaweiRfcommResponseParserTest.kt#L548",
                "captured battery reply of the FreeArc",
                0x0108
            ),
            huawei_app!(
                "data/huawei/devices.json#L1432",
                "FreeArc (ZAAP), of the app's battery question",
                0x0108
            ),
        ]),
        tried: true,
    },
    Agreed {
        model: "HUAWEI FreeArc",
        what: Has(Equalizer),
        command: 0x2B49,
        basis: Basis::Separate([
            huaweipods!(
                "app/src/test/java/moe/chenxy/huaweipods/pods/HuaweiEqualizerCodecFreeArcTest.kt#L25",
                "captured preset changes of the FreeArc: 1, 10, 2, 3 and 9",
                0x2B49
            ),
            huawei_app!(
                "tools/import_huawei_app.py#L52",
                "the equalizer numbers of Audio Connect (EqMode): 1 default, 2 bass, 3 treble, 9 voices, 10 lively",
                0x2B49
            ),
        ]),
        tried: true,
    },
    Agreed {
        model: "HUAWEI FreeBuds 3",
        what: Batteries,
        command: 0x0108,
        basis: Basis::Separate([
            openfreebuds!(
                "docs/devices/HUAWEI_FreeBuds_3.md#L7",
                "device information and battery, ticked",
                0x0108
            ),
            huawei_app!(
                "docs/huawei/MODELS.md#L7",
                "FreeBuds 3 (004O): battery",
                0x0108
            ),
        ]),
        tried: true,
    },
    old_noise!(
        "HUAWEI FreeBuds 3",
        "AI Life's Smart Audio plugin, FreeBuds 3 (004O): legacy ANC",
        "docs/huawei/IMPLEMENTATION.md#L6"
    ),
    old_noise!(
        "HUAWEI FreeLace Pro",
        "AI Life's Smart Audio plugin, FreeLace Pro (ZA04, Nile): legacy ANC",
        "docs/huawei/IMPLEMENTATION.md#L6"
    ),
    Agreed {
        model: "HUAWEI FreeBuds SE 3",
        what: Batteries,
        command: 0x0108,
        basis: Basis::Separate([
            source!(
                "ncr/omarchy-headphones",
                "beb14a25716bac4aa62151943801deb31547f534",
                "docs/captures/huawei-freebuds-se-3.txt",
                "captured questions and replies of the FreeBuds SE 3",
                0x0108
            ),
            huawei_app!(
                "data/huawei/devices.json#L1593",
                "FreeBuds SE 3 (ZAAO), of the app's battery question",
                0x0108
            ),
        ]),
        tried: true,
    },
    audio_connect!(
        "HUAWEI FreeBuds 4",
        Batteries,
        0x0108,
        "config/config_ZA09.json: the product; the battery question is BatteryPercent",
        "data/huawei/devices.json#L840"
    ),
    audio_connect!(
        "HUAWEI FreeBuds 4",
        Has(NoiseControl),
        0x2B04,
        "config/config_ZA09.json: noiseControl.isSupportSimpleNoiseControl",
        "data/huawei/devices.json#L845"
    ),
    audio_connect!(
        "HUAWEI FreeBuds 4",
        Has(CancellingLevel),
        0x2B04,
        "config/config_ZA09.json: noiseControl.isSupportAncLevel",
        "data/huawei/devices.json#L847"
    ),
    audio_connect!(
        "HUAWEI FreeBuds 4",
        Has(WearDetection),
        0x2B10,
        "config/config_ZA09.json: the wear_detection card or moreSetting.wearDetection",
        "data/huawei/devices.json#L852"
    ),
    audio_connect!(
        "HUAWEI FreeBuds Pro 2+",
        Batteries,
        0x0108,
        "config/config_ZAA6.json: the product; the battery question is BatteryPercent",
        "data/huawei/devices.json#L1873"
    ),
    audio_connect!(
        "HUAWEI FreeBuds Pro 2+",
        Has(NoiseControl),
        0x2B04,
        "config/config_ZAA6.json: the noisecontrol card, noiseControl.isSupportSimpleNoiseControl not set",
        "data/huawei/devices.json#L1878"
    ),
    audio_connect!(
        "HUAWEI FreeBuds Pro 2+",
        Has(CancellingLevel),
        0x2B04,
        "config/config_ZAA6.json: noiseControl.isSupportAncLevel, isSupportAiLevel or isSupportDynamicAiLevel",
        "data/huawei/devices.json#L1879"
    ),
    audio_connect!(
        "HUAWEI FreeBuds Pro 2+",
        Has(WearDetection),
        0x2B10,
        "config/config_ZAA6.json: the wear_detection card or moreSetting.wearDetection",
        "data/huawei/devices.json#L1892"
    ),
    audio_connect!(
        "HUAWEI FreeBuds Pro 2+",
        Has(LowLatency),
        0x2B6C,
        "config/config_ZAA6.json: soundQuality.isSupportGameLow",
        "data/huawei/devices.json#L1884"
    ),
    audio_connect!(
        "HUAWEI FreeBuds SE 5 MAX",
        Batteries,
        0x0108,
        "config/config_2SFW.json: the product; the battery question is BatteryPercent",
        "data/huawei/devices.json#L1631"
    ),
    audio_connect!(
        "HUAWEI FreeBuds SE 5 MAX",
        Has(NoiseControl),
        0x2B04,
        "config/config_2SFW.json: the noisecontrol card, noiseControl.isSupportSimpleNoiseControl not set",
        "data/huawei/devices.json#L1636"
    ),
    audio_connect!(
        "HUAWEI FreeBuds SE 5 MAX",
        Has(CancellingLevel),
        0x2B04,
        "config/config_2SFW.json: noiseControl.isSupportAncLevel, isSupportAiLevel or isSupportDynamicAiLevel",
        "data/huawei/devices.json#L1637"
    ),
    audio_connect!(
        "HUAWEI FreeBuds SE 5 MAX",
        Has(LowLatency),
        0x2B6C,
        "config/config_2SFW.json: soundQuality.isSupportGameLow",
        "data/huawei/devices.json#L1646"
    ),
    audio_connect!(
        "HUAWEI FreeBuds Neo",
        Batteries,
        0x0108,
        "config/config_ZAB4.json: the product; the battery question is BatteryPercent",
        "data/huawei/devices.json#L1677"
    ),
    audio_connect!(
        "HUAWEI FreeBuds Neo",
        Has(NoiseControl),
        0x2B04,
        "config/config_ZAB4.json: the noisecontrol card, noiseControl.isSupportSimpleNoiseControl not set",
        "data/huawei/devices.json#L1683"
    ),
    audio_connect!(
        "HUAWEI FreeBuds Neo",
        Has(CancellingLevel),
        0x2B04,
        "config/config_ZAB4.json: noiseControl.isSupportAncLevel, isSupportAiLevel or isSupportDynamicAiLevel",
        "data/huawei/devices.json#L1684"
    ),
    audio_connect!(
        "HUAWEI FreeBuds Neo",
        Has(Equalizer),
        0x2B49,
        "config/config_ZAB4.json: eqModes.eqGroupList.supportEq",
        "data/huawei/devices.json#L1740"
    ),
    audio_connect!(
        "HUAWEI FreeBuds Neo",
        Has(WearDetection),
        0x2B10,
        "config/config_ZAB4.json: the wear_detection card or moreSetting.wearDetection",
        "data/huawei/devices.json#L1710"
    ),
    audio_connect!(
        "HUAWEI FreeBuds Neo",
        Has(LowLatency),
        0x2B6C,
        "config/config_ZAB4.json: soundQuality.isSupportGameLow",
        "data/huawei/devices.json#L1697"
    ),
    audio_connect!(
        "HUAWEI FreeBuds Lipstick",
        Batteries,
        0x0108,
        "config/config_ZAA0.json: the product; the battery question is BatteryPercent",
        "data/huawei/devices.json#L1779"
    ),
    audio_connect!(
        "HUAWEI FreeBuds Lipstick",
        Has(NoiseControl),
        0x2B04,
        "config/config_ZAA0.json: noiseControl.isSupportSimpleNoiseControl",
        "data/huawei/devices.json#L1784"
    ),
    audio_connect!(
        "HUAWEI FreeBuds Lipstick",
        Has(CancellingLevel),
        0x2B04,
        "config/config_ZAA0.json: noiseControl.isSupportAncLevel",
        "data/huawei/devices.json#L1785"
    ),
    audio_connect!(
        "HUAWEI FreeBuds Lipstick",
        Has(WearDetection),
        0x2B10,
        "config/config_ZAA0.json: the wear_detection card or moreSetting.wearDetection",
        "data/huawei/devices.json#L1797"
    ),
    audio_connect!(
        "HUAWEI FreeBuds Lipstick 2",
        Batteries,
        0x0108,
        "config/config_ZAAJ.json: the product; the battery question is BatteryPercent",
        "data/huawei/devices.json#L1819"
    ),
    audio_connect!(
        "HUAWEI FreeBuds Lipstick 2",
        Has(NoiseControl),
        0x2B04,
        "config/config_ZAAJ.json: noiseControl.isSupportSimpleNoiseControl",
        "data/huawei/devices.json#L1824"
    ),
    audio_connect!(
        "HUAWEI FreeBuds Lipstick 2",
        Has(CancellingLevel),
        0x2B04,
        "config/config_ZAAJ.json: noiseControl.isSupportAncLevel, isSupportAiLevel or isSupportDynamicAiLevel",
        "data/huawei/devices.json#L1825"
    ),
    audio_connect!(
        "HUAWEI FreeBuds Lipstick 2",
        Has(WearDetection),
        0x2B10,
        "config/config_ZAAJ.json: the wear_detection card or moreSetting.wearDetection",
        "data/huawei/devices.json#L1843"
    ),
    audio_connect!(
        "HUAWEI FreeBuds Lipstick 2",
        Has(LowLatency),
        0x2B6C,
        "config/config_ZAAJ.json: soundQuality.isSupportGameLow",
        "data/huawei/devices.json#L1834"
    ),
    audio_connect!(
        "HUAWEI FreeBuds SE",
        Has(WearDetection),
        0x2B10,
        "config/config_ZAA1.json: the wear_detection card or moreSetting.wearDetection",
        "data/huawei/devices.json#L615"
    ),
    audio_connect!(
        "HUAWEI FreeBuds SE 2",
        Has(WearDetection),
        0x2B10,
        "config/config_ZAAF.json: the wear_detection card or moreSetting.wearDetection",
        "data/huawei/devices.json#L642"
    ),
    audio_connect!(
        "HUAWEI FreeBuds SE 3",
        Has(LowLatency),
        0x2B6C,
        "config/config_ZAAO.json: soundQuality.isSupportGameLow",
        "data/huawei/devices.json#L1604"
    ),
    audio_connect!(
        "HUAWEI FreeArc",
        Has(LowLatency),
        0x2B6C,
        "config/config_ZAAP.json: soundQuality.isSupportGameLow",
        "data/huawei/devices.json#L1448"
    ),
    Agreed {
        model: "HUAWEI FreeBuds Studio",
        what: Has(Feature::TouchControls),
        command: 0x012C,
        basis: Basis::Official {
            app: "HUAWEI AI Life 11.0.2.305, Smart Audio plugin",
            place: "product ZA06: touch enable (studio_touch)",
            read_in: source!(
                "Omega-Destroyer/PairFree",
                "67877f47ebce79ce2893799384f36ee48eb0e36e",
                "docs/huawei/PROTOCOL.md#L123",
                "touch enable",
                0x012C
            ),
        },
        tried: false,
    },
    ai_life!(
        "HUAWEI FreeBuds 3i",
        "product ZA02 (Walrus): battery",
        "docs/huawei/MODELS.md#L8"
    ),
    ai_life!(
        "HONOR FlyPods 3",
        "product ZB02 (Walrus): battery",
        "docs/huawei/MODELS.md#L9"
    ),
    ai_life!(
        "HONOR Magic Earbuds",
        "product ZB04 (Walrus): battery",
        "docs/huawei/MODELS.md#L10"
    ),
    // Its other features have frames of their own (`models`).
    ai_space!(
        Has(WearDetection),
        0x2B10,
        "mbbconnect: wear detection, 2B 11 and 2B 10; used by the owner of data/honor/reports/IRO-T10_6.0.0.178_issue513.txt",
        "docs/honor/PROTOCOL.md#L40"
    ),
    ai_space!(
        Has(AwarenessTime),
        0x2B64,
        "mbbconnect: the time of AI awareness, 2B 63 and 2B 64, 5, 10 or 30 seconds; used by the owner of the same report",
        "docs/honor/PROTOCOL.md#L41"
    ),
    ai_space_battery!("HONOR Earbuds 2 SE", false),
    ai_space_noise!("HONOR Earbuds 2 SE", "L003", "44", false),
    ai_space_battery!("HONOR Earbuds 2 Lite", false),
    ai_space_noise!("HONOR Earbuds 2 Lite", "L003", "44", false),
    ai_space_battery!("HONOR Earbuds S2", true),
    ai_space_noise!("HONOR Earbuds S2", "XBSG", "6314", true),
    ai_space_battery!("HONOR Earbuds 4", false),
    ai_space_noise!("HONOR Earbuds 4", "JK29", "3036", false),
    ai_space_battery!("HONOR Earbuds X9", false),
    ai_space_noise!("HONOR Earbuds X9", "JJBK", "2944", false),
    ai_space_battery!("HONOR Earbuds X10 Pro", true),
    ai_space_noise!("HONOR Earbuds X10 Pro", "T19C", "5368", true),
];

/// The entry for `what` of the model of this name, if there is one.
#[must_use]
pub fn agreed(model: &str, what: What) -> Option<&'static Agreed> {
    AGREED.iter().find(|a| a.model == model && a.what == what)
}
