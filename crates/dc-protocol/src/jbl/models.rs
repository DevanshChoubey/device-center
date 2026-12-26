// The characteristics are facts from Limplom/jblcli `src/jblcli/frames.py` (0376a54), duskyme/
// jbl-tune-flex-ctrl (b8bb0ed), edsuuu/OpenHeadphones `src/protocol/jbl.rs:12-14` (dfb48e8) and
// mauricioprado00/jbl-ctl `jbl.py:17-18` (0927c9f); the product ids from device information frames
// of the devices themselves; read 2026-12-20. `docs/jbl-id-audit.md` has the evidence of every
// entry. The code is ours.

//! The JBL models whose control protocol is proven, and where their control link is.
//!
//! A model is recognised by its whole Bluetooth name, which is only a hint: the session goes on
//! only once the device has reported the model's product id and the paired device's own address.
//! JBL sells models with several other protocols, so a name that is not in the table says nothing
//! about a control link, and such a device is never sent anything of this protocol.

use dc_core::{DeviceClass, Part};

use super::messages::NoiseMode;
use crate::model::{DeviceFacts, Uuid128};
use crate::wire::{Basis, Source};

/// The characteristic the device notifies frames on.
pub const NOTIFY: Uuid128 = Uuid128(*b"excelpoint.com\x00\x01");

/// The characteristic frames are written to, with response.
pub const WRITE: Uuid128 = Uuid128(*b"excelpoint.com\x00\x02");

/// What the control link's LE address adds to the classic device's name in its own name.
pub const PEER_NAME_SUFFIX: &str = "-LE";

/// A JBL model.
#[derive(Debug, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "a capability table: one independent flag per setting (rule A10)"
)]
pub struct JblModel {
    /// The Bluetooth name, which is also the name shown.
    pub name: &'static str,
    /// The product id the device reports.
    pub product_id: u16,
    /// The kind of device.
    pub class: DeviceClass,
    /// The battery parts.
    pub parts: &'static [Part],
    /// The noise control modes that may be set. Every model reports its mode.
    pub noise_modes: &'static [NoiseMode],
    /// Whether noise control is switched off by the request that sets a mode, with none of them on.
    /// The other models have a request of its own for off.
    pub off_in_pairs: bool,
    /// Whether the noise cancelling level (1 to 7) is read and set.
    pub anc_level: bool,
    /// Whether the equalizer presets are read and set.
    pub equalizer: bool,
    /// Whether spatial sound is read and set.
    pub spatial: bool,
    /// Whether the low-volume equalizer is read and set.
    pub low_volume_eq: bool,
    /// Whether spoken prompts are read and switched.
    pub voice_prompts: bool,
    /// Whether `VoiceAware` is read and set.
    pub voice_aware: bool,
    /// Whether the balance is read and set.
    pub balance: bool,
    /// Whether the automatic power off is read and set.
    pub power_off: bool,
    /// The changes offered that nobody is known to have tried on the model, for a sentence.
    pub untried: Option<&'static str>,
}

const BUDS: &[Part] = &[Part::Left, Part::Right, Part::Case];
const ALL_MODES: &[NoiseMode] = &[
    NoiseMode::NoiseCancelling,
    NoiseMode::AmbientAware,
    NoiseMode::TalkThru,
    NoiseMode::Off,
];

/// Every model, with its evidence.
pub static JBL_MODELS: &[JblModel] = &[
    // A capture of the maker's app and two owners' programs (jblcli, jbl-ctl).
    JblModel {
        name: "JBL Live 770NC",
        product_id: 0x20CE,
        class: DeviceClass::Headphones,
        parts: &[Part::Single],
        noise_modes: ALL_MODES,
        off_in_pairs: false,
        anc_level: false,
        equalizer: true,
        spatial: true,
        low_volume_eq: true,
        voice_prompts: true,
        voice_aware: true,
        balance: true,
        power_off: true,
        untried: None,
    },
    // Two owners' programs (jbl-tune-flex-ctrl, OpenHeadphones) with frames of their earbuds.
    JblModel {
        name: "JBL Tune Flex 2",
        product_id: 0x210E,
        class: DeviceClass::Earbuds,
        parts: BUDS,
        noise_modes: ALL_MODES,
        off_in_pairs: false,
        anc_level: true,
        equalizer: true,
        spatial: false,
        low_volume_eq: false,
        voice_prompts: true,
        voice_aware: false,
        balance: true,
        power_off: false,
        untried: Some("the voice prompts and the balance"),
    },
    // One owner's program with frames of the earbuds (AhmadRun/jbl-control), another owner's
    // capture (ncr/omarchy-headphones) and PairFree's reading of the maker's app. Both owners switch
    // noise control off with no mode on; the app's `13` was never shown on these earbuds.
    JblModel {
        name: "JBL Wave Buds 2",
        product_id: 0x2100,
        class: DeviceClass::Earbuds,
        parts: BUDS,
        noise_modes: ALL_MODES,
        off_in_pairs: true,
        anc_level: false,
        equalizer: false,
        spatial: false,
        low_volume_eq: false,
        voice_prompts: true,
        voice_aware: false,
        balance: true,
        power_off: false,
        untried: Some("the balance"),
    },
    // One device report (PairFree `data/jbl/reports`) for what is read; the changes are the maker's app's ([`BASES`]).
    JblModel {
        name: "JBL TUNE BUDS",
        product_id: 0x20B9,
        class: DeviceClass::Earbuds,
        parts: BUDS,
        noise_modes: ALL_MODES,
        off_in_pairs: false,
        anc_level: false,
        equalizer: false,
        spatial: false,
        low_volume_eq: false,
        voice_prompts: true,
        voice_aware: false,
        balance: true,
        power_off: false,
        untried: Some("a change"),
    },
    // The maker's app ([`BASES`]). An owner changed the modes, the equalizer and the balance (gijogadds/JBL-Headphones
    // `docs/model-compatibility.md:118`, 797cb5a), and Gadgetbridge has the model (a96c488).
    JblModel {
        name: "JBL Tune Buds 2",
        product_id: 0x210C,
        class: DeviceClass::Earbuds,
        parts: BUDS,
        noise_modes: ALL_MODES,
        off_in_pairs: false,
        anc_level: true,
        equalizer: true,
        spatial: false,
        low_volume_eq: false,
        voice_prompts: true,
        voice_aware: false,
        balance: true,
        power_off: false,
        untried: Some("the noise cancelling level and the voice prompts"),
    },
];

/// What a change of a model rests on, where the maker's app is the source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SettingBasis {
    /// The product id.
    pub product_id: u16,
    /// The id of the change on [`super::guard::SENT`].
    pub id: u16,
    /// The app and the place in it.
    pub basis: Basis,
}

/// A card of the maker's app: its file for the model, which says that the model has the setting. The commands of the card are in the classes that
/// `earshot` names (`guard::SENT`).
macro_rules! card {
    ($product:literal, $id:literal, $file:literal, $line:literal, $card:literal) => {
        SettingBasis {
            product_id: $product,
            id: $id,
            basis: Basis::Official {
                app: "JBL Headphones 5.38.2",
                place: concat!($file, ", ", $card),
                read_in: Source::Command {
                    name: $card,
                    id: $id,
                    url: concat!(
                        "https://github.com/gijogadds/JBL-Headphones/blob/797cb5afce7ace7bab9b6454c73e9a825fb71016/data/",
                        $file,
                        "#L",
                        $line
                    ),
                    date: "2026-12-25",
                },
            },
        }
    };
}

/// The changes that rest on the maker's app. The others have two owners' programs or captures (`docs/jbl-id-audit.md`, "Evidence by model").
pub static BASES: &[SettingBasis] = &[
    card!(
        0x210E,
        0x9303,
        "models/jbl_tune_flex_2.json",
        "19",
        "VoicePromptCard"
    ),
    card!(
        0x210E,
        0xA800,
        "models/jbl_tune_flex_2.json",
        "25",
        "LeftRightBalanceCard"
    ),
    card!(
        0x2100,
        0x9303,
        "models/jbl_wave_buds_2.json",
        "14",
        "VoicePromptCard"
    ),
    card!(
        0x2100,
        0xA800,
        "models/jbl_wave_buds_2.json",
        "18",
        "LeftRightBalanceCard"
    ),
    card!(
        0x20B9,
        0x9110,
        "models/jbl_tune_buds.json",
        "6-8",
        "ANC, AA and TT"
    ),
    card!(
        0x20B9,
        0x9113,
        "models/jbl_tune_buds.json",
        "6-8",
        "ANC, AA and TT"
    ),
    card!(
        0x20B9,
        0x9303,
        "models/jbl_tune_buds.json",
        "19",
        "VoicePromptCard"
    ),
    card!(
        0x20B9,
        0xA800,
        "models/jbl_tune_buds.json",
        "17",
        "LeftRightBalanceCard"
    ),
    card!(
        0x210C,
        0x9110,
        "models/jbl_tune_buds_2.json",
        "7-9",
        "ANC, AA and TT"
    ),
    card!(
        0x210C,
        0x9113,
        "models/jbl_tune_buds_2.json",
        "7-9",
        "ANC, AA and TT"
    ),
    card!(
        0x210C,
        0x9120,
        "models/jbl_tune_buds_2.json",
        "15",
        "AscHaveAncLevelCard"
    ),
    card!(0x210C, 0xA203, "product_feature.json", "57-61", "eq_preset"),
    card!(
        0x210C,
        0x9303,
        "models/jbl_tune_buds_2.json",
        "19",
        "VoicePromptCard"
    ),
    card!(
        0x210C,
        0xA800,
        "models/jbl_tune_buds_2.json",
        "25",
        "LeftRightBalanceCard"
    ),
];

/// The model a device's name points at. The device can have called itself by its LE address's name
/// ([`PEER_NAME_SUFFIX`]; `docs/jbl-id-audit.md`, "Recognition"), so one such ending is left out.
#[must_use]
pub fn match_jbl(facts: &DeviceFacts<'_>) -> Option<&'static JblModel> {
    let name = facts.name?;
    let name = name.strip_suffix(PEER_NAME_SUFFIX).unwrap_or(name);
    JBL_MODELS.iter().find(|m| m.name == name)
}

impl JblModel {
    /// Whether any setting of this model may be changed.
    #[must_use]
    pub fn has_settings(&self) -> bool {
        !self.noise_modes.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(name: &str) -> Option<&'static str> {
        match_jbl(&DeviceFacts {
            name: Some(name),
            modalias: None,
            uuids: &[],
        })
        .map(|m| m.name)
    }

    // provenance: derived-doc, jblcli frames.py:18-19 (0376a54), jbl.py:17-18 (0927c9f):
    // 65786365-6c70-6f69-6e74-2e636f6d0001 and ...0002
    #[test]
    fn the_characteristics_are_those_of_the_sources() {
        let mut want = [
            0x65, 0x78, 0x63, 0x65, 0x6c, 0x70, 0x6f, 0x69, 0x6e, 0x74, 0x2e, 0x63, 0x6f, 0x6d, 0,
            1,
        ];
        assert_eq!(NOTIFY.0, want);
        want[15] = 2;
        assert_eq!(WRITE.0, want);
    }

    // A name that only looks like one of ours is another model, with another protocol
    // (docs/jbl-id-audit.md, "Not supported").
    // provenance: derived-doc, emperorbug46/JblTray `src/Startup.cs:35-49` (5ccf929), read
    // 2026-12-22: a Tune Flex 2 once called itself by its name with "-LE" at the end, so one such
    // ending is the same device. Until then this test wanted "JBL Live 770NC-LE" refused.
    #[test]
    fn only_a_name_of_the_table_is_recognised_with_or_without_one_le_ending() {
        for model in JBL_MODELS {
            assert_eq!(named(model.name), Some(model.name));
            assert_eq!(named(&format!("{}-LE", model.name)), Some(model.name));
        }
        for other in [
            "JBL Live 770NC-LE-LE",
            "JBL Live 770NC-le",
            "JBL Live 770NC LE",
            "JBL Tune 780NC-LE",
            "-LE",
            "JBL Live 770",
            "JBL Tune Flex",
            "JBL TUNE BUDS 2",
            "JBL Tune Buds 3",
            "JBL Tune 780NC",
            "JBL Live Buds 3",
            "JBL",
            "",
        ] {
            assert_eq!(named(other), None, "{other}");
        }
    }

    #[test]
    fn names_and_product_ids_are_unique() {
        for (i, a) in JBL_MODELS.iter().enumerate() {
            for b in &JBL_MODELS[..i] {
                assert!(a.name != b.name && a.product_id != b.product_id);
            }
        }
    }
}
