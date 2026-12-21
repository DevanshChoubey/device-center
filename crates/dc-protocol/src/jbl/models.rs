// The characteristics are facts from Limplom/jblcli `src/jblcli/frames.py` (0376a54), duskyme/
// jbl-tune-flex-ctrl (b8bb0ed), edsuuu/OpenHeadphones `src/protocol/jbl.rs:12-14` (dfb48e8) and
// mauricioprado00/jbl-ctl `jbl.py:17-18` (0927c9f); the product ids from device information frames
// of the devices themselves; read 2026-12-20. `docs/jbl-id-audit.md` has the evidence of every
// entry. The code is ours.

//! The JBL models whose control protocol is proven, and where their control link is.
//!
//! A model is recognised by its exact Bluetooth name, which is only a hint: the session goes on
//! only once the device has reported the model's product id and the paired device's own address.
//! JBL sells models with several other protocols, so a name that is not in the table says nothing
//! about a control link, and such a device is never sent anything of this protocol.

use dc_core::{DeviceClass, Part};

use super::messages::NoiseMode;
use crate::model::{DeviceFacts, Uuid128};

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
    /// Whether the noise cancelling level (1 to 7) is read and set.
    pub anc_level: bool,
    /// Whether the equalizer presets are read and set.
    pub equalizer: bool,
    /// Whether spatial sound is read and set.
    pub spatial: bool,
    /// Whether the low-volume equalizer is read and set.
    pub low_volume_eq: bool,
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
        anc_level: false,
        equalizer: true,
        spatial: true,
        low_volume_eq: true,
    },
    // Two owners' programs (jbl-tune-flex-ctrl, OpenHeadphones) with frames of their earbuds.
    JblModel {
        name: "JBL Tune Flex 2",
        product_id: 0x210E,
        class: DeviceClass::Earbuds,
        parts: BUDS,
        noise_modes: ALL_MODES,
        anc_level: true,
        equalizer: true,
        spatial: false,
        low_volume_eq: false,
    },
    // One owner's program with frames of the earbuds (AhmadRun/jbl-control) and PairFree's reading
    // of the maker's app. The two disagree on how noise control is switched off, so off is not set.
    JblModel {
        name: "JBL Wave Buds 2",
        product_id: 0x2100,
        class: DeviceClass::Earbuds,
        parts: BUDS,
        noise_modes: &[
            NoiseMode::NoiseCancelling,
            NoiseMode::AmbientAware,
            NoiseMode::TalkThru,
        ],
        anc_level: false,
        equalizer: false,
        spatial: false,
        low_volume_eq: false,
    },
    // One device report (PairFree `data/jbl/reports`): read only.
    JblModel {
        name: "JBL TUNE BUDS",
        product_id: 0x20B9,
        class: DeviceClass::Earbuds,
        parts: BUDS,
        noise_modes: &[],
        anc_level: false,
        equalizer: false,
        spatial: false,
        low_volume_eq: false,
    },
];

/// The model a device's name points at.
#[must_use]
pub fn match_jbl(facts: &DeviceFacts<'_>) -> Option<&'static JblModel> {
    let name = facts.name?;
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
    #[test]
    fn only_an_exact_name_of_the_table_is_recognised() {
        for model in JBL_MODELS {
            assert_eq!(named(model.name), Some(model.name));
        }
        for other in [
            "JBL Live 770NC-LE",
            "JBL Live 770",
            "JBL Tune Flex",
            "JBL TUNE BUDS 2",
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
