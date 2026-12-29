// Ported from BudsLink (https://github.com/maniacx/BudsLink), googleBuds/googleBudsDevice.js
// (isGoogleBuds :18-26, the name :92, the parts :67-69) and googleBuds/googleBudsConfig.js
// (MaestroUUID :5), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The Pixel Buds model entry and how a device is recognised as one.
//!
//! A device is a Pixel Buds exactly when it advertises the Maestro service UUID, as upstream. Upstream
//! names every such device "Pixel Buds" and has no model table. Here the product id in the modalias
//! then says which model it is, and so which of the settings beyond `BudsLink` are read and written. A
//! device without a product id of the table is still a "Pixel Buds", with upstream's settings only.
//! The name is never used.
//!
//! Product ids: derived-doc, `src/sdk/pbp/enums/PixelBudsModelIds.h` of steam3d/MagicPodsCore at
//! `31714b4` (vendor 0x00E0). The Pixel Buds Pro's is also in an owner's report (issue 24 of
//! qzed/pbpctrl); the other two have this one source. Both read 2026-12-21.

use dc_core::{DeviceClass, Part};

use super::messages::{PixelSwitch, SettingId};
use crate::model::{DeviceFacts, GOOGLE_MAESTRO_UUID};
use crate::wire::{Basis, Source};

/// A Pixel Buds model entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PixelModel {
    /// The name shown.
    pub name: &'static str,
    /// The kind of device.
    pub class: DeviceClass,
    /// The battery parts the buds report, in order.
    pub parts: &'static [Part],
    /// The product id in the modalias; `None` for the generic entry.
    pub product_id: Option<u16>,
    /// The settings read after the five every Pixel Buds is asked for.
    pub more_reads: &'static [SettingId],
    /// The settings beyond `BudsLink`'s three that may be written (`docs/pixel-id-audit.md` has the
    /// evidence for each model).
    pub more_writes: &'static [SettingId],
    /// A press-and-hold write names both buds. That is the form shown to work on a Pixel Buds Pro;
    /// on a Pixel Buds Pro 2 it is one bud at a time.
    pub hold_names_both: bool,
}

const PARTS: &[Part] = &[Part::Left, Part::Right, Part::Case];

/// Every setting beyond `BudsLink`'s five.
const MORE_READS: &[SettingId] = &[
    SettingId::Switch(PixelSwitch::InEarDetection),
    SettingId::Switch(PixelSwitch::TouchControls),
    SettingId::HoldActions,
    SettingId::Switch(PixelSwitch::Multipoint),
    SettingId::Balance,
    SettingId::Switch(PixelSwitch::Mono),
    SettingId::Switch(PixelSwitch::VolumeNotifications),
    SettingId::Switch(PixelSwitch::ConversationDetection),
    SettingId::Switch(PixelSwitch::CaseAlerts),
    SettingId::Switch(PixelSwitch::CaseReturnSound),
    SettingId::Switch(PixelSwitch::HeadGestures),
];

/// Every setting beyond `BudsLink`'s three that a Pixel Buds Pro 2 was seen to take.
const PRO_2_WRITES: &[SettingId] = &[
    SettingId::AncGestureLoop,
    SettingId::Switch(PixelSwitch::InEarDetection),
    SettingId::Switch(PixelSwitch::TouchControls),
    SettingId::HoldActions,
    SettingId::Switch(PixelSwitch::Multipoint),
    SettingId::Balance,
    SettingId::Switch(PixelSwitch::Mono),
    SettingId::Switch(PixelSwitch::ConversationDetection),
    SettingId::Switch(PixelSwitch::CaseAlerts),
    SettingId::Switch(PixelSwitch::CaseReturnSound),
    SettingId::Switch(PixelSwitch::HeadGestures),
];

/// The generic Pixel Buds entry (`googleBudsDevice.js:92`, parts `:67-69`).
pub static PIXEL_BUDS: PixelModel = PixelModel {
    name: "Pixel Buds",
    class: DeviceClass::Earbuds,
    parts: PARTS,
    product_id: None,
    more_reads: &[],
    more_writes: &[],
    hold_names_both: false,
};

/// The models told apart by product id.
pub static PIXEL_MODELS: &[PixelModel] = &[
    PixelModel {
        name: "Pixel Buds Pro",
        class: DeviceClass::Earbuds,
        parts: PARTS,
        product_id: Some(0x3004),
        more_reads: MORE_READS,
        // The case sounds and head gestures are answered with "unknown" by its firmware 575, and
        // the press-and-hold modes were only written with four flags, one it does not report.
        more_writes: &[
            SettingId::Switch(PixelSwitch::InEarDetection),
            SettingId::Switch(PixelSwitch::TouchControls),
            SettingId::HoldActions,
            SettingId::Switch(PixelSwitch::Multipoint),
            SettingId::Balance,
            SettingId::Switch(PixelSwitch::Mono),
            SettingId::Switch(PixelSwitch::ConversationDetection),
        ],
        hold_names_both: true,
    },
    PixelModel {
        name: "Pixel Buds Pro 2",
        class: DeviceClass::Earbuds,
        parts: PARTS,
        product_id: Some(0x3005),
        more_reads: MORE_READS,
        more_writes: PRO_2_WRITES,
        hold_names_both: false,
    },
    // What Google's app writes on all three models ([`BUDS_2A_BASIS`]). Nobody is known to have tried it on one. One side of the
    // press and hold at a time, as that app does.
    PixelModel {
        name: "Pixel Buds 2a",
        class: DeviceClass::Earbuds,
        parts: PARTS,
        product_id: Some(0x3006),
        more_reads: MORE_READS,
        more_writes: PRO_2_WRITES,
        hold_names_both: false,
    },
];

/// What the changes on a Pixel Buds 2a rest on, by setting number: Google's own app, whose table is one for the Pro, Pro 2 and 2a.
/// The earbuds answer a read of a setting they lack with an error, and one without a value is never written.
pub const BUDS_2A_BASIS: [(u32, Basis); 11] = [
    googles_app(2, "in-ear detection"),
    googles_app(4, "gestures"),
    googles_app(7, "press and hold"),
    googles_app(11, "multipoint"),
    googles_app(12, "the modes press and hold steps through"),
    googles_app(17, "balance"),
    googles_app(19, "mono audio"),
    googles_app(22, "conversation detection"),
    googles_app(27, "case sounds: other alerts"),
    googles_app(28, "case sounds: earbud returned"),
    googles_app(29, "head gestures"),
];

// derived-doc: Omega-Destroyer/PairFree (GPL-3.0, facts only) 67877f47ebce79ce2893799384f36ee48eb0e36e, `docs/pixel/PROTOCOL.md`
// L131-L161, read from Google's Pixel Buds app 1.0.990706425; shu-vro/openbuds db6d2ca3c7af44f338b02e59b01de439dbe02b14,
// `re/vendors/pixel/PROTOCOL.md` L194-L239 reads the same app the same way. Both read 2026-12-29.
const fn googles_app(id: u16, name: &'static str) -> (u32, Basis) {
    (
        id as u32,
        Basis::Official {
            app: "Google's Pixel Buds app 1.0.990706425",
            place: "the Allegro settings (`sff`), one table for the Pro, Pro 2 and 2a",
            read_in: Source::Command {
                name,
                id,
                url: "https://github.com/Omega-Destroyer/PairFree/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/docs/pixel/PROTOCOL.md#L131",
                date: "2026-12-29",
            },
        },
    )
}

impl PixelModel {
    /// The settings that can be changed on this model though nobody is known to have tried it on one.
    #[must_use]
    pub fn not_tried(&self) -> &'static [&'static str] {
        if self.product_id == Some(0x3006) {
            &["every setting"]
        } else {
            &[]
        }
    }
}

const VENDOR: &str = "v00E0p";

/// The product id of a modalias such as `bluetooth:v00E0p3004d0001`.
fn product_id(modalias: &str) -> Option<u16> {
    let at = modalias.find(VENDOR)?;
    let after = modalias.get(at.checked_add(VENDOR.len())?..)?;
    let digits = after.get(..4)?;
    let whole = digits.bytes().all(|b| b.is_ascii_hexdigit()) && after.get(4..)?.starts_with('d');
    if whole {
        u16::from_str_radix(digits, 16).ok()
    } else {
        None
    }
}

/// The Pixel Buds entry for a device, if it advertises the Maestro service
/// (`googleBudsDevice.js:18-26`): the model of its product id, else the generic entry. The name is
/// not used.
#[must_use]
pub fn match_pixel(facts: &DeviceFacts<'_>) -> Option<&'static PixelModel> {
    if !facts.uuids.contains(&GOOGLE_MAESTRO_UUID) {
        return None;
    }
    let product = facts.modalias.and_then(product_id);
    let model = PIXEL_MODELS
        .iter()
        .find(|m| product.is_some() && m.product_id == product);
    Some(model.unwrap_or(&PIXEL_BUDS))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{SPP_UUID, Uuid128};

    fn facts<'a>(
        uuids: &'a [Uuid128],
        name: Option<&'a str>,
        modalias: Option<&'a str>,
    ) -> DeviceFacts<'a> {
        DeviceFacts {
            name,
            modalias,
            uuids,
        }
    }

    // derived-upstream: googleBuds/googleBudsConfig.js:5 (MaestroUUID), c7d169b
    #[test]
    fn maestro_uuid_bytes() {
        assert_eq!(
            Some(GOOGLE_MAESTRO_UUID),
            Uuid128::parse("25e97ff7-24ce-4c4c-8951-f764a708f7b5")
        );
    }

    // derived-upstream: googleBuds/googleBudsDevice.js:18-26 (isGoogleBuds: the UUID alone), c7d169b
    #[test]
    fn maestro_uuid_matches_pixel_buds() {
        let uuids = [GOOGLE_MAESTRO_UUID];
        assert_eq!(match_pixel(&facts(&uuids, None, None)), Some(&PIXEL_BUDS));
    }

    // derived-upstream: googleBuds/googleBudsDevice.js:18-26, c7d169b: other UUIDs do not matter;
    // the Fast Pair message-stream UUID is gfpsConfig.js:4.
    #[test]
    fn maestro_with_other_uuids_matches() {
        let fast_pair = Uuid128::parse("df21fe2c-2515-4fdb-8886-f12c4d67927c").unwrap();
        let uuids = [SPP_UUID, fast_pair, GOOGLE_MAESTRO_UUID];
        assert_eq!(match_pixel(&facts(&uuids, None, None)), Some(&PIXEL_BUDS));
    }

    // derived-upstream: googleBuds/googleBudsDevice.js:18-26, c7d169b: `uuids.includes(MaestroUUID)`
    // is the only test; a name is never looked at.
    #[test]
    fn no_maestro_is_none() {
        let uuids = [SPP_UUID];
        assert_eq!(
            match_pixel(&facts(&uuids, Some("Pixel Buds Pro"), None)),
            None
        );
    }

    // provenance: derived-doc: steam3d/MagicPodsCore 31714b4, src/sdk/pbp/enums/PixelBudsModelIds.h
    // (vendor 0x00E0; 12292, 12293, 12294), read 2026-12-21. The first modalias is an owner's, from
    // issue 24 of github.com/qzed/pbpctrl; the versions of the others are test input.
    #[test]
    fn the_product_id_names_the_model() {
        let uuids = [GOOGLE_MAESTRO_UUID];
        for (modalias, name) in [
            ("bluetooth:v00E0p3004d0001", "Pixel Buds Pro"),
            ("bluetooth:v00E0p3005d0001", "Pixel Buds Pro 2"),
            ("bluetooth:v00E0p3006d0001", "Pixel Buds 2a"),
            // not in the table, another vendor, or cut short
            ("bluetooth:v00E0p3009d0001", "Pixel Buds"),
            ("bluetooth:v054Cp3004d0001", "Pixel Buds"),
            ("bluetooth:v00E0p300", "Pixel Buds"),
        ] {
            let model = match_pixel(&facts(&uuids, None, Some(modalias)));
            assert_eq!(model.map(|m| m.name), Some(name), "{modalias}");
        }
        // The product id alone is not enough: the A-Series has no Maestro service.
        let other = [SPP_UUID];
        let modalias = Some("bluetooth:v00E0p3004d0001");
        assert_eq!(match_pixel(&facts(&other, None, modalias)), None);
    }

    // docs/engineering-rules.md, H2: an entry without a source fails, and so does a change on a 2a without an entry.
    #[test]
    fn every_change_on_a_2a_names_its_source() {
        for (id, basis) in &BUDS_2A_BASIS {
            let id = u16::try_from(*id).unwrap();
            assert_eq!(basis.lacks(id), None, "{id}");
        }
        let two_a = PIXEL_MODELS
            .iter()
            .find(|m| m.name == "Pixel Buds 2a")
            .unwrap();
        let written: Vec<u32> = two_a.more_writes.iter().map(|s| s.id()).collect();
        for id in &written {
            assert!(BUDS_2A_BASIS.iter().any(|(b, _)| b == id), "{id}");
        }
        assert_eq!(written.len(), BUDS_2A_BASIS.len());
        assert_eq!(two_a.not_tried(), ["every setting"]);
        assert!(!two_a.hold_names_both);
    }

    #[test]
    fn only_settings_that_are_read_are_written() {
        for m in PIXEL_MODELS {
            for id in m.more_writes {
                let read = m.more_reads.contains(id) || *id == SettingId::AncGestureLoop;
                assert!(read, "{}: {id:?}", m.name);
            }
            // Turning this one off would silence a hearing-safety notice.
            let loud = SettingId::Switch(PixelSwitch::VolumeNotifications);
            assert!(!m.more_writes.contains(&loud), "{}", m.name);
        }
        assert!(PIXEL_BUDS.more_reads.is_empty() && PIXEL_BUDS.more_writes.is_empty());
    }

    // derived-upstream: googleBuds/googleBudsDevice.js:92 (name 'Pixel Buds'), :67-69 (battery
    // slots 1 left, 2 right, 3 case), :62 (earbuds icon), c7d169b
    #[test]
    fn pixel_entry_is_translated() {
        assert_eq!(PIXEL_BUDS.name, "Pixel Buds");
        assert_eq!(PIXEL_BUDS.class, DeviceClass::Earbuds);
        assert_eq!(PIXEL_BUDS.parts, &[Part::Left, Part::Right, Part::Case]);
    }
}
