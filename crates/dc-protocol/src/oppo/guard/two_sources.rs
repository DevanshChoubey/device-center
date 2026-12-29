//! What is changed on a model because two separate public sources agree on it (the owner's rule of
//! 2026-12-25, docs/engineering-rules.md H2), as data: the model, the setting with its values, and
//! both sources, each pinned to a commit and a line.
//!
//! The two sources of a row are never of one kind of origin: one is the maker's own data for the
//! model, as a public project has it, the other an owner's record or test on that model, or another
//! program that lists the model with the setting. Where the row says [`Second::TriedElsewhere`] it rests on
//! the maker's data alone, and an owner is known to have tried it. A key of the private notes is never a source.
//! [`Evidence`] says which kind each is; `docs/oppo-id-audit.md`, "Opened with two public sources",
//! has them in words, and what stays closed.

use super::super::gestures::{Gesture, GestureAction};
use super::super::models::{AncLevel, Feature, NoiseMode};

/// What kind of source a [`PublicSource`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Evidence {
    /// The maker's data for the model (`HeyMelody` or realme Link), as a public project copied it.
    /// All such copies are one source.
    MakersData,
    /// What somebody wrote down of a real pair of the model: the frames, or that the change was made.
    OwnersRecord,
    /// The owner of a real pair ran a project's test of the model, and the project says what passed.
    OwnersTest,
    /// Another program lists this model with the setting and the bytes. Nobody says it was tried.
    ModelProgram,
}

/// A public source, pinned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PublicSource {
    /// Its kind.
    pub kind: Evidence,
    /// The file and line, at a commit.
    pub url: &'static str,
}

/// What two sources open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Opened {
    /// These noise control modes.
    Noise(&'static [NoiseMode]),
    /// The equalizer presets with these ids.
    Equalizer(&'static [u8]),
    /// One feature switch, on and off.
    Switch(Feature),
    /// These feature switches, on and off.
    Switches(&'static [Feature]),
    /// These gestures, with these functions and no other: those both sources list.
    Gestures(&'static [Gesture], &'static [GestureAction]),
}

/// What stands beside the first source of a row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Second {
    /// A public source of another project.
    Public(PublicSource),
    /// Tried on a real pair of the model by an owner, in another public project. The row rests on the
    /// maker's data, which is official and enough; this only says that somebody has tried the change.
    TriedElsewhere,
}

/// A setting of a model, and what it rests on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TwoSources {
    /// The product id of the row.
    pub model: u32,
    /// The setting and its values.
    pub what: Opened,
    /// The first source.
    pub first: PublicSource,
    /// What stands beside it.
    pub second: Second,
}

impl TwoSources {
    /// Whether neither source says that somebody tried the change on this model.
    #[must_use]
    pub const fn untried(&self) -> bool {
        const fn seen(source: PublicSource) -> bool {
            matches!(source.kind, Evidence::OwnersRecord | Evidence::OwnersTest)
        }
        match self.second {
            Second::Public(second) => !seen(self.first) && !seen(second),
            Second::TriedElsewhere => false,
        }
    }
}

const fn two(model: u32, what: Opened, first: PublicSource, second: Second) -> TwoSources {
    TwoSources {
        model,
        what,
        first,
        second,
    }
}

const fn maker(url: &'static str) -> PublicSource {
    PublicSource {
        kind: Evidence::MakersData,
        url,
    }
}

const fn record(url: &'static str) -> Second {
    Second::Public(PublicSource {
        kind: Evidence::OwnersRecord,
        url,
    })
}

const fn program(url: &'static str) -> Second {
    Second::Public(PublicSource {
        kind: Evidence::ModelProgram,
        url,
    })
}

const fn cancelling(level: AncLevel) -> NoiseMode {
    NoiseMode::NoiseCancelling { level: Some(level) }
}

/// Noise cancelling on a model without levels.
const CANCELLING: NoiseMode = NoiseMode::NoiseCancelling { level: None };

/// A file and line of a project, at the commit that was read on 2026-12-25.
macro_rules! at {
    (PAIRFREE, $path:literal) => {
        concat!("https://github.com/Omega-Destroyer/PairFree/blob/629c1344a354dc25a29b02ee1e3cf8718f97fafa/", $path)
    };
    (MAC_CONTROLLER, $path:literal) => {
        concat!("https://github.com/Zeno-cc/OPPO-Earbuds-Mac-Controller/blob/ba6917bfc1b4ce36fc8aecd87757577c006a03b9/", $path)
    };
    (FREE4_CONTROL, $path:literal) => {
        concat!("https://github.com/Xocks/Enco-Free4-Control-for-macOS/blob/0a665dc0751840210928419140b45260705690c7/", $path)
    };
    (HEADBRIDGE, $path:literal) => {
        concat!("https://github.com/herenickname/HeadBridge/blob/8b38a1dfae07deb5d28c18eaa27bc091606899fc/", $path)
    };
    (OPPOPODS_NEXT, $path:literal) => {
        concat!("https://github.com/yoejian233-byte/OppoPods-Next/blob/e7787307ea36839dede67608bf7f1d8edf3062eb/", $path)
    };
    (WEB_CONTROL, $path:literal) => {
        concat!("https://github.com/DuGanTaDa/Realme-Web-Control/blob/83f89148ca042d45df088b5302422c18b41c59e9/", $path)
    };
    (OMARCHY, $path:literal) => {
        concat!("https://github.com/GazzasaurusRex/oneplus-buds-omarchy/blob/b85229dc650b4ad78a4605d3e61c98b285dad4b7/", $path)
    };
    (FLYME_EARS, $path:literal) => {
        concat!("https://github.com/cnnceart/FlymeEars/blob/c10d596839ec1bf8bdc3593a113fc84eec91d144/", $path)
    };
    (WATCH_CONTROLLER, $path:literal) => {
        concat!("https://github.com/1215chen/realme_buds_watch_controller/blob/188523b1b273228a18dd0df209880f672b1df42c/", $path)
    };
    (BUDTUNE, $path:literal) => {
        concat!("https://github.com/rorcoder999/budtune/blob/3c1c12f8d42dfbc7b398a71c33a25463e10114d4/", $path)
    };
    (SAMMY, $path:literal) => {
        concat!("https://github.com/pnagasaisamith/sammy-buds-ai/blob/8d16c0d6dda3cebd59fc3291aa49691d5ce87afb/", $path)
    };
    (MYBUDS, $path:literal) => {
        concat!("https://github.com/Vignesh150606/Mybuds/blob/b3ee419377d1c55c57f4a741e3294cbc560e3553/", $path)
    };
    (ENCO_CONTROLLER, $path:literal) => {
        concat!("https://github.com/biu-ykxl/oppo-enco-controller/blob/4cfd9767cdf9adfdd30de1f3fefed54d248e3226/", $path)
    };
    (GADGETBRIDGE, $path:literal) => {
        concat!("https://github.com/Galaxy1108/gadgetbridge-webhook/blob/05de26118b71db0f43859632f11e7b5361032f4e/", $path)
    };
}

/// The rows. A switch that also needs the link's command bitmap is on [`super::BY_LINK`] too.
pub static TWO_SOURCES: &[TwoSources] = &[
    // OPPO Enco Air2 Pro
    two(
        0x06_3810,
        Opened::Equalizer(&[0, 1, 2]),
        maker(at!(PAIRFREE, "data/oneplus/devices.json#L3435-L3452")),
        Second::TriedElsewhere,
    ),
    // OPPO Enco Air3i
    two(
        0x06_7010,
        Opened::Equalizer(&[0, 1, 2]),
        maker(at!(PAIRFREE, "data/oneplus/devices.json#L7949-L7966")),
        Second::TriedElsewhere,
    ),
    // OPPO Enco Buds2
    two(
        0x06_4810,
        Opened::Equalizer(&[0, 1, 2]),
        maker(at!(PAIRFREE, "data/oneplus/devices.json#L4847-L4864")),
        Second::TriedElsewhere,
    ),
    // OPPO Enco Buds3 Pro
    two(
        0x06_A850,
        Opened::Equalizer(&[0, 1, 2]),
        maker(at!(PAIRFREE, "data/oneplus/devices.json#L11362-L11388")),
        Second::TriedElsewhere,
    ),
    // OPPO Enco Air3 Pro
    two(
        0x06_5C10,
        Opened::Equalizer(&[0, 1, 2]),
        maker(at!(PAIRFREE, "data/oneplus/devices.json#L6508-L6525")),
        Second::TriedElsewhere,
    ),
    // OPPO Enco Free3
    two(
        0x06_6010,
        Opened::Equalizer(&[0, 1, 2]),
        maker(at!(PAIRFREE, "data/oneplus/devices.json#L6709-L6726")),
        Second::TriedElsewhere,
    ),
    // OPPO Enco Air5
    two(
        0x06_D810,
        Opened::Equalizer(&[0, 1, 2]),
        maker(at!(PAIRFREE, "data/oneplus/devices.json#L13431-L13461")),
        Second::TriedElsewhere,
    ),
    // OPPO Enco X
    two(
        0x06_1410,
        Opened::Equalizer(&[0, 1, 2]),
        maker(at!(PAIRFREE, "data/oneplus/devices.json#L900-L917")),
        Second::TriedElsewhere,
    ),
    // OPPO Enco Free2
    two(
        0x06_2010,
        Opened::Equalizer(&[0, 1, 2, 3]),
        maker(at!(PAIRFREE, "data/oneplus/devices.json#L1622-L1643")),
        Second::TriedElsewhere,
    ),
    // OPPO Enco X4
    two(
        0x06_EC10,
        Opened::Equalizer(&[0, 1, 2, 3, 7]),
        maker(at!(PAIRFREE, "data/oneplus/devices.json#L14330-L14368")),
        Second::TriedElsewhere,
    ),
    // OPPO Enco Air5 Pro
    two(
        0x06_C410,
        Opened::Equalizer(&[0, 1, 2]),
        maker(at!(PAIRFREE, "data/oneplus/devices.json#L12905-L12935")),
        record(at!(MAC_CONTROLLER, "docs/PROTOCOL.md#L36")),
    ),
    // OPPO Enco Free4
    two(
        0x06_8C10,
        Opened::Equalizer(&[0, 1, 2]),
        maker(at!(PAIRFREE, "data/oneplus/devices.json#L10142-L10168")),
        record(at!(FREE4_CONTROL, "docs/Feature_Status.md#L16")),
    ),
    // OPPO Enco Air5s
    two(
        0x06_C810,
        Opened::Equalizer(&[0, 1, 2]),
        maker(at!(PAIRFREE, "data/oneplus/devices.json#L13166-L13196")),
        record(at!(HEADBRIDGE, "docs/OppoRFCOMM.md#L197-L221")),
    ),
    // OPPO Enco Clip2
    two(
        0x06_E010,
        Opened::Equalizer(&[0, 2, 3, 4]),
        maker(at!(PAIRFREE, "data/oneplus/devices.json#L13647-L13668")),
        record(at!(
            OPPOPODS_NEXT,
            "app/src/test/resources/virtual/x3-clip2-controls.tsv#L421-L441"
        )),
    ),
    // realme Buds T200 Lite
    two(
        0x06_5052,
        Opened::Equalizer(&[0, 1, 2, 3]),
        maker(at!(PAIRFREE, "data/oneplus/realme.json#L4944-L4974")),
        Second::TriedElsewhere,
    ),
    // realme Buds Air 5 Pro
    two(
        0x06_1C12,
        Opened::Equalizer(&[0, 1, 2, 3]),
        maker(at!(PAIRFREE, "data/oneplus/realme.json#L1812-L1842")),
        record(at!(WEB_CONTROL, "src/components/EQPresetCard.tsx#L10-L13")),
    ),
    // OnePlus Buds Pro 2
    two(
        0x06_2014,
        Opened::Equalizer(&[3]),
        maker(at!(PAIRFREE, "data/oneplus/devices.json#L1803-L1833")),
        record(at!(OMARCHY, "docs/devices/oneplus-buds-pro-2.md#L28-L35")),
    ),
    // OnePlus Buds Pro 2R
    two(
        0x06_3414,
        Opened::Equalizer(&[3]),
        maker(at!(PAIRFREE, "data/oneplus/devices.json#L3238-L3268")),
        Second::TriedElsewhere,
    ),
    // OnePlus BulletsWireless Z2 ANC
    two(
        0x05_0C14,
        Opened::Equalizer(&[2]),
        maker(at!(PAIRFREE, "data/oneplus/devices.json#L146-L176")),
        Second::TriedElsewhere,
    ),
    // OnePlus Bullets Wireless Z3
    two(
        0x05_1014,
        Opened::Equalizer(&[2]),
        maker(at!(PAIRFREE, "data/oneplus/devices.json#L246-L267")),
        Second::TriedElsewhere,
    ),
    // OnePlus Nord Buds 2
    two(
        0x06_2414,
        Opened::Equalizer(&[2]),
        maker(at!(PAIRFREE, "data/oneplus/devices.json#L2100-L2130")),
        Second::TriedElsewhere,
    ),
    // OnePlus Nord Buds 2r
    two(
        0x06_2C14,
        Opened::Equalizer(&[1]),
        maker(at!(PAIRFREE, "data/oneplus/devices.json#L2576-L2602")),
        Second::TriedElsewhere,
    ),
    // OnePlus Buds Pro 3
    two(
        0x06_4014,
        Opened::Equalizer(&[1, 7]),
        maker(at!(PAIRFREE, "data/oneplus/devices.json#L4239-L4273")),
        Second::TriedElsewhere,
    ),
    // OnePlus Buds Pro 4
    two(
        0x06_7814,
        Opened::Equalizer(&[1, 7]),
        maker(at!(PAIRFREE, "data/oneplus/devices.json#L9092-L9130")),
        Second::TriedElsewhere,
    ),
    // OPPO Enco Buds2 Pro
    two(
        0x06_8010,
        Opened::Equalizer(&[1]),
        maker(at!(PAIRFREE, "data/oneplus/devices.json#L9592-L9609")),
        Second::TriedElsewhere,
    ),
    // OPPO Enco Free4
    two(
        0x06_8C10,
        Opened::Noise(&[
            NoiseMode::Off,
            NoiseMode::Transparency,
            cancelling(AncLevel::Auto),
            cancelling(AncLevel::Low),
            cancelling(AncLevel::Mid),
            cancelling(AncLevel::High),
            NoiseMode::Adaptive,
        ]),
        maker(at!(PAIRFREE, "data/oneplus/devices.json#L10093-L10141")),
        record(at!(FREE4_CONTROL, "docs/Protocol_Notes.md#L8")),
    ),
    // OPPO Enco Air5s
    two(
        0x06_C810,
        Opened::Noise(&[
            NoiseMode::Off,
            NoiseMode::Transparency,
            cancelling(AncLevel::Auto),
            cancelling(AncLevel::Low),
            cancelling(AncLevel::High),
        ]),
        maker(at!(PAIRFREE, "data/oneplus/devices.json#L13126-L13165")),
        record(at!(HEADBRIDGE, "docs/OppoRFCOMM.md#L106-L122")),
    ),
    // OPPO Enco Air4
    two(
        0x06_9010,
        Opened::Noise(&[CANCELLING, NoiseMode::Off, NoiseMode::Transparency]),
        maker(at!(PAIRFREE, "data/oneplus/devices.json#L10369-L10385")),
        record(at!(WATCH_CONTROLLER, "docs/RELEASE_NOTES_v1.2.2.md#L29")),
    ),
    // realme Buds Air 5
    two(
        0x06_2012,
        Opened::Switch(Feature::WindNoise),
        maker(at!(PAIRFREE, "data/oneplus/realme.json#L1561-L1567")),
        record(at!(BUDTUNE, "docs/protocol.md#L80")),
    ),
    // realme Buds Air 5
    two(
        0x06_2012,
        Opened::Switch(Feature::VocalEnhancement),
        maker(at!(PAIRFREE, "data/oneplus/realme.json#L1561-L1567")),
        record(at!(BUDTUNE, "docs/protocol.md#L79")),
    ),
    // realme Buds Air 5
    two(
        0x06_2012,
        Opened::Switch(Feature::AutoAnswer),
        maker(at!(PAIRFREE, "data/oneplus/realme.json#L1561-L1567")),
        record(at!(BUDTUNE, "docs/protocol.md#L78")),
    ),
    // realme Buds Air 5: `ITEM_DYNAMIC_LOW_SOUND`, the screen with a switch and one level
    two(
        0x06_2012,
        Opened::Switch(Feature::DynamicBass),
        maker(at!(PAIRFREE, "data/oneplus/realme.json#L1573")),
        record(at!(BUDTUNE, "docs/protocol.md#L81")),
    ),
    // realme Buds Air 5 Pro
    two(
        0x06_1C12,
        Opened::Switch(Feature::GameMode),
        maker(at!(PAIRFREE, "data/oneplus/realme.json#L1856-L1859")),
        record(at!(
            WEB_CONTROL,
            "src/components/SystemFeaturesCard.tsx#L13"
        )),
    ),
    // realme Buds Air 5 Pro
    two(
        0x06_1C12,
        Opened::Switch(Feature::HearingProfile),
        maker(at!(PAIRFREE, "data/oneplus/realme.json#L1843-L1853")),
        record(at!(
            WEB_CONTROL,
            "src/components/SystemFeaturesCard.tsx#L14"
        )),
    ),
    // realme Buds Air 5 Pro
    two(
        0x06_1C12,
        Opened::Switch(Feature::SpatialAudio),
        maker(at!(PAIRFREE, "data/oneplus/realme.json#L1843-L1853")),
        record(at!(
            WEB_CONTROL,
            "src/components/SystemFeaturesCard.tsx#L15"
        )),
    ),
    // realme Buds Air 5 Pro
    two(
        0x06_1C12,
        Opened::Switch(Feature::InEarDetection),
        maker(at!(PAIRFREE, "data/oneplus/realme.json#L1843-L1853")),
        record(at!(
            WEB_CONTROL,
            "src/components/SystemFeaturesCard.tsx#L16"
        )),
    ),
    // realme Buds Air 5 Pro
    two(
        0x06_1C12,
        Opened::Switch(Feature::VocalEnhancement),
        maker(at!(PAIRFREE, "data/oneplus/realme.json#L1843-L1853")),
        record(at!(WEB_CONTROL, "src/components/DynamicBassCard.tsx#L46")),
    ),
    // realme Buds Air 5 Pro
    two(
        0x06_1C12,
        Opened::Switch(Feature::WindNoise),
        maker(at!(PAIRFREE, "data/oneplus/realme.json#L1843-L1853")),
        record(at!(WEB_CONTROL, "src/components/DynamicBassCard.tsx#L47")),
    ),
    // realme Buds T310
    two(
        0x06_3C12,
        Opened::Switch(Feature::VocalEnhancement),
        maker(at!(PAIRFREE, "data/oneplus/realme.json#L7344-L7350")),
        record(at!(SAMMY, "test-runs/2026-12-15_campaign-1/REPORT.md#L72")),
    ),
    // realme Buds T310
    two(
        0x06_3C12,
        Opened::Switch(Feature::DynamicBass),
        maker(at!(PAIRFREE, "data/oneplus/realme.json#L7356")),
        record(at!(SAMMY, "test-runs/2026-12-15_campaign-1/REPORT.md#L75")),
    ),
    // OnePlus Nord Buds 3
    two(
        0x06_5014,
        Opened::Switch(Feature::DynamicBass),
        maker(at!(PAIRFREE, "data/oneplus/devices.json#L5833-L5837")),
        record(at!(MYBUDS, "PROTOCOL.md#L14")),
    ),
    // OPPO Enco Free4
    two(
        0x06_8C10,
        Opened::Switch(Feature::InEarDetection),
        maker(at!(PAIRFREE, "data/oneplus/devices.json#L10347-L10353")),
        record(at!(FREE4_CONTROL, "docs/Feature_Status.md#L20")),
    ),
    // OPPO Enco Free4
    two(
        0x06_8C10,
        Opened::Switch(Feature::GameMode),
        maker(at!(PAIRFREE, "data/oneplus/devices.json#L10335-L10346")),
        record(at!(FREE4_CONTROL, "docs/Feature_Status.md#L24")),
    ),
    // OPPO Enco Free4（丹拿版）
    two(
        0x06_C010,
        Opened::Switch(Feature::InEarDetection),
        maker(at!(PAIRFREE, "data/oneplus/devices.json#L12837-L12843")),
        record(at!(ENCO_CONTROLLER, "docs/VERIFIED.md#L76")),
    ),
    // OPPO Enco Free4（丹拿版）
    two(
        0x06_C010,
        Opened::Switch(Feature::GameMode),
        maker(at!(PAIRFREE, "data/oneplus/devices.json#L12825-L12836")),
        record(at!(ENCO_CONTROLLER, "docs/VERIFIED.md#L78")),
    ),
    // OPPO Enco Free4（丹拿版）
    two(
        0x06_C010,
        Opened::Switch(Feature::HearingProfile),
        maker(at!(PAIRFREE, "data/oneplus/devices.json#L12837-L12843")),
        record(at!(ENCO_CONTROLLER, "docs/VERIFIED.md#L79")),
    ),
    // OPPO Enco Free4（丹拿版）
    two(
        0x06_C010,
        Opened::Switch(Feature::DualConnection),
        maker(at!(PAIRFREE, "data/oneplus/devices.json#L12837-L12843")),
        record(at!(ENCO_CONTROLLER, "docs/VERIFIED.md#L80")),
    ),
    // OPPO Enco Air5s
    two(
        0x06_C810,
        Opened::Switch(Feature::InEarDetection),
        maker(at!(PAIRFREE, "data/oneplus/devices.json#L13362-L13369")),
        record(at!(HEADBRIDGE, "docs/OppoRFCOMM.md#L200")),
    ),
    // OPPO Enco Air5s
    two(
        0x06_C810,
        Opened::Switch(Feature::HearingProfile),
        maker(at!(PAIRFREE, "data/oneplus/devices.json#L13362-L13369")),
        record(at!(HEADBRIDGE, "docs/OppoRFCOMM.md#L200")),
    ),
    // OPPO Enco Air5s
    two(
        0x06_C810,
        Opened::Switch(Feature::DualConnection),
        maker(at!(PAIRFREE, "data/oneplus/devices.json#L13362-L13369")),
        record(at!(HEADBRIDGE, "docs/OppoRFCOMM.md#L200")),
    ),
    // OPPO Enco X2
    two(
        0x06_3C10,
        Opened::Switch(Feature::GameMode),
        maker(at!(PAIRFREE, "data/oneplus/devices.json#L3772-L3781")),
        record(at!(FLYME_EARS, "README.md#L106")),
    ),
    // realme Buds Air 3
    two(
        0x06_0812,
        Opened::Switch(Feature::InEarDetection),
        maker(at!(PAIRFREE, "data/oneplus/realme.json#L10879-L10885")),
        Second::TriedElsewhere,
    ),
    // realme Buds Air 3
    two(
        0x06_0812,
        Opened::Switch(Feature::HearingProfile),
        maker(at!(PAIRFREE, "data/oneplus/realme.json#L10879-L10885")),
        Second::TriedElsewhere,
    ),
    // realme Buds Air 3
    two(
        0x06_0812,
        Opened::Switch(Feature::DualConnection),
        maker(at!(PAIRFREE, "data/oneplus/realme.json#L10879-L10885")),
        Second::TriedElsewhere,
    ),
    // realme Buds Air 3
    two(
        0x06_0812,
        Opened::Switch(Feature::GameMode),
        maker(at!(PAIRFREE, "data/oneplus/realme.json#L10887-L10889")),
        Second::TriedElsewhere,
    ),
    // realme Buds Air 3 Neo
    two(
        0x06_1812,
        Opened::Switch(Feature::GameMode),
        maker(at!(PAIRFREE, "data/oneplus/realme.json#L11172-L11174")),
        Second::TriedElsewhere,
    ),
    // OnePlus Buds 4
    two(
        0x06_5414,
        Opened::Switch(Feature::HearingProfile),
        maker(at!(PAIRFREE, "data/oneplus/devices.json#L6106-L6113")),
        Second::TriedElsewhere,
    ),
    // OnePlus Buds 4
    two(
        0x06_5414,
        Opened::Switch(Feature::DualConnection),
        maker(at!(PAIRFREE, "data/oneplus/devices.json#L6106-L6113")),
        Second::TriedElsewhere,
    ),
    // realme Buds Wireless 5 ANC
    two(
        0x05_1412,
        Opened::Switch(Feature::DualConnection),
        maker(at!(PAIRFREE, "data/oneplus/realme.json#L7889-L7896")),
        Second::TriedElsewhere,
    ),
    // realme Buds T200 Lite
    two(
        0x06_5052,
        Opened::Switch(Feature::DualConnection),
        maker(at!(PAIRFREE, "data/oneplus/realme.json#L4975-L4977")),
        Second::TriedElsewhere,
    ),
    // realme Buds T200 Lite
    two(
        0x06_5052,
        Opened::Switch(Feature::GameMode),
        maker(at!(PAIRFREE, "data/oneplus/realme.json#L4978-L4980")),
        Second::TriedElsewhere,
    ),
    // OPPO Enco X3
    two(
        0x06_7410,
        Opened::Switch(Feature::DualConnection),
        maker(at!(PAIRFREE, "data/oneplus/devices.json#L8610-L8617")),
        record(at!(
            OPPOPODS_NEXT,
            "app/src/test/resources/virtual/x3-clip2-controls.tsv#L101-L106"
        )),
    ),
    // OPPO Enco Clip2
    two(
        0x06_E010,
        Opened::Switch(Feature::DualConnection),
        maker(at!(PAIRFREE, "data/oneplus/devices.json#L13811-L13817")),
        record(at!(
            OPPOPODS_NEXT,
            "app/src/test/resources/virtual/x3-clip2-controls.tsv#L446-L452"
        )),
    ),
    // realme Buds Air Pro
    two(
        0x20_0006,
        Opened::Switch(Feature::GameMode),
        maker(at!(PAIRFREE, "data/oneplus/realme.json#L10683-L10684")),
        Second::TriedElsewhere,
    ),
    // OPPO Enco Air
    two(
        0x06_1810,
        Opened::Gestures(
            &[Gesture::DoubleTap, Gesture::TripleTap, Gesture::LongPress],
            &[
                GestureAction::None,
                GestureAction::PlayPause,
                GestureAction::PreviousTrack,
                GestureAction::NextTrack,
                GestureAction::GameMode,
                GestureAction::VolumeUp,
                GestureAction::VolumeDown,
            ],
        ),
        maker(at!(PAIRFREE, "data/oneplus/devices.json#L1165-L1244")),
        program(at!(
            GADGETBRIDGE,
            "app/src/main/java/nodomain/freeyourgadget/gadgetbridge/devices/oppo/OppoEncoAirCoordinator.java#L52-L77"
        )),
    ),
    // OPPO Enco Air2
    two(
        0x06_3410,
        Opened::Gestures(
            &[Gesture::DoubleTap, Gesture::TripleTap, Gesture::LongPress],
            &[
                GestureAction::None,
                GestureAction::PlayPause,
                GestureAction::PreviousTrack,
                GestureAction::NextTrack,
                GestureAction::GameMode,
                GestureAction::VolumeUp,
                GestureAction::VolumeDown,
            ],
        ),
        maker(at!(PAIRFREE, "data/oneplus/devices.json#L3113-L3181")),
        program(at!(
            GADGETBRIDGE,
            "app/src/main/java/nodomain/freeyourgadget/gadgetbridge/devices/oppo/OppoEncoAir2Coordinator.java#L23-L32"
        )),
    ),
    // realme Buds T100
    two(
        0x06_0020,
        Opened::Gestures(
            &[Gesture::DoubleTap, Gesture::TripleTap],
            &[
                GestureAction::None,
                GestureAction::PlayPause,
                GestureAction::PreviousTrack,
                GestureAction::NextTrack,
                GestureAction::VolumeUp,
                GestureAction::VolumeDown,
            ],
        ),
        maker(at!(PAIRFREE, "data/oneplus/realme.json#L11959-L12199")),
        program(at!(
            GADGETBRIDGE,
            "app/src/main/java/nodomain/freeyourgadget/gadgetbridge/devices/realme/RealmeBudsT100Coordinator.java#L49-L72"
        )),
    ),
    // realme Buds T200 Lite
    two(
        0x06_5052,
        Opened::Gestures(
            &[Gesture::DoubleTap, Gesture::TripleTap],
            &[
                GestureAction::None,
                GestureAction::PlayPause,
                GestureAction::PreviousTrack,
                GestureAction::NextTrack,
                GestureAction::VolumeUp,
                GestureAction::VolumeDown,
            ],
        ),
        maker(at!(PAIRFREE, "data/oneplus/realme.json#L4982-L5222")),
        Second::TriedElsewhere,
    ),
    // realme Buds Air 5 Pro
    two(
        0x06_1C12,
        Opened::Gestures(
            &[Gesture::DoubleTap, Gesture::TripleTap],
            &[
                GestureAction::None,
                GestureAction::PlayPause,
                GestureAction::PreviousTrack,
                GestureAction::NextTrack,
            ],
        ),
        maker(at!(PAIRFREE, "data/oneplus/realme.json#L1863-L2038")),
        record(at!(
            WEB_CONTROL,
            "src/components/TouchControlsCard.tsx#L11-L17"
        )),
    ),
    // OPPO Enco Free4
    two(
        0x06_8C10,
        Opened::Gestures(
            &[Gesture::SingleTap, Gesture::DoubleTap, Gesture::TripleTap],
            &[
                GestureAction::None,
                GestureAction::PlayPause,
                GestureAction::PreviousTrack,
                GestureAction::NextTrack,
            ],
        ),
        maker(at!(PAIRFREE, "data/oneplus/devices.json#L10169-L10334")),
        record(at!(FREE4_CONTROL, "docs/Feature_Status.md#L18")),
    ),
];

#[cfg(test)]
pub(super) mod tests;
