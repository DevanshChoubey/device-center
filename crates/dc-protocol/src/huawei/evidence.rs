// The facts are from the projects named beside each entry, read on 2026-12-25; `docs/huawei-id-audit.md`
// says of each source what kind it is. The table is ours.

//! What was opened because two separate sources agree on it, with both sources beside it.
//!
//! The other rows of the model table rest on frames recorded from that model. A row or a feature that
//! does not is here: each source lists the feature for the model itself, never for a sister model, and
//! neither takes it from the other.

use super::models::Feature;
use crate::wire::Source;

/// What two sources agree on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum What {
    /// The model answers the questions for the batteries and the firmware version.
    Batteries,
    /// The model has this feature, and takes the changes of it that its row offers.
    Has(Feature),
}

/// One thing a model answers or takes, and the two sources that say so.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Agreed {
    /// The model's name in the table.
    pub model: &'static str,
    /// What they agree on.
    pub what: What,
    /// The command that asks for it or changes it.
    pub command: u16,
    /// Two sources that do not take it from each other.
    pub sources: [Source; 2],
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

use Feature::{CancellingLevel, Equalizer, LowLatency, NoiseControl, WearDetection};
use What::{Batteries, Has};

/// Everything opened that way.
pub static AGREED: &[Agreed] = &[
    Agreed {
        model: "HUAWEI FreeBuds 5i",
        what: Has(Equalizer),
        command: 0x2B49,
        sources: [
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
        ],
    },
    Agreed {
        model: "HUAWEI FreeBuds Pro 3",
        what: Has(Equalizer),
        command: 0x2B4A,
        sources: [
            source!(
                "librebuds/librebuds",
                "c7b0833e73e15c427719ed2b684060a98f67cb75",
                "test-vectors/round2/equalizer.jsonl#L3",
                "captured reply: preset 5 in use; 2, 3, 5 and 9 offered",
                0x2B4A
            ),
            huawei_app!(
                "data/huawei/devices.json#L416",
                "FreeBuds Pro 3 (ZAAG): 2 bass, 3 treble, 5 default, 9 voices",
                0x2B4A
            ),
        ],
    },
    Agreed {
        model: "HUAWEI FreeBuds SE 2",
        what: Has(LowLatency),
        command: 0x2B6C,
        sources: [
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
        ],
    },
    Agreed {
        model: "HUAWEI FreeClip",
        what: Has(LowLatency),
        command: 0x2B6C,
        sources: [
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
        ],
    },
    Agreed {
        model: "HUAWEI FreeClip",
        what: Has(WearDetection),
        command: 0x2B10,
        sources: [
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
        ],
    },
    Agreed {
        model: "HUAWEI FreeLace Pro 2",
        what: Has(NoiseControl),
        command: 0x2B04,
        sources: [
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
        ],
    },
    Agreed {
        model: "HUAWEI FreeLace Pro 2",
        what: Has(CancellingLevel),
        command: 0x2B04,
        sources: [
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
        ],
    },
    Agreed {
        model: "HUAWEI FreeLace Pro 2",
        what: Has(LowLatency),
        command: 0x2B6C,
        sources: [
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
        ],
    },
    Agreed {
        model: "HUAWEI FreeArc",
        what: Batteries,
        command: 0x0108,
        sources: [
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
        ],
    },
    Agreed {
        model: "HUAWEI FreeArc",
        what: Has(Equalizer),
        command: 0x2B49,
        sources: [
            huaweipods!(
                "app/src/test/java/moe/chenxy/huaweipods/pods/HuaweiEqualizerCodecFreeArcTest.kt#L25",
                "captured preset changes of the FreeArc: 1, 10, 2, 3 and 9",
                0x2B49
            ),
            huawei_app!(
                "data/huawei/devices.json#L1432",
                "FreeArc (ZAAP): 1 default, 2 bass, 3 treble, 9 voices, 10 lively",
                0x2B49
            ),
        ],
    },
    Agreed {
        model: "HUAWEI FreeBuds 3",
        what: Batteries,
        command: 0x0108,
        sources: [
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
        ],
    },
    Agreed {
        model: "HUAWEI FreeBuds SE 3",
        what: Batteries,
        command: 0x0108,
        sources: [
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
        ],
    },
];

/// The entry for `what` of the model of this name, if it was opened because two sources agree.
#[must_use]
pub fn agreed(model: &str, what: What) -> Option<&'static Agreed> {
    AGREED.iter().find(|a| a.model == model && a.what == what)
}
