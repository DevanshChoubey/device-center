// Facts (service UUID, product ids, batteries and features per model) from BudsLink
// (https://github.com/maniacx/BudsLink), airpods/airpodsDevice.js (:21-44) and
// airpods/deviceConfigs/*.js (:3-15), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5. Every
// product id is also in steam3d/MagicPodsCore (GPL-3.0) src/sdk/aap/enums/AapModelIds.h (:9-38),
// commit 31714b419cd9b93368105d0dfb27f4b321a25818, read 2026-12-05; see
// `docs/airpods-id-audit.md`. Beats 360, the noise control of the Powerbeats Pro 2, the conversational
// awareness of the AirPods Max 2 and which models report ear detection are from MagicPodsCore and
// d4rken-org/capod (GPL-3.0) `PodModel.kt`, commit 1c2bb94924bb742c25064cff54807483cf4c772b, read
// 2026-12-21. The code is ours.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Recognising Apple AirPods and Beats: the accessory service and the Apple product id in the
//! modalias. Unlike most families the model is known before the link opens.

use super::messages::NoiseMode;
use super::send::OneWayKind;
use super::tune::TuneKind;
use crate::model::{DeviceFacts, Uuid128};

/// The Apple accessory service AirPods and Beats list. It only marks the family: the link itself is
/// an L2CAP channel on [`AAP_PSM`].
pub const AIRPODS_UUID: Uuid128 = Uuid128([
    0x74, 0xec, 0x21, 0x72, 0x0b, 0xad, 0x4d, 0x01, 0x8f, 0x77, 0x99, 0x7b, 0x2b, 0xe0, 0x72, 0x2a,
]);

/// The L2CAP PSM of the accessory protocol (`0x1001`), the same in every source.
pub const AAP_PSM: u16 = 0x1001;

/// How a model reports its batteries, and what it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Body {
    /// Over-ear or on-ear headphones: one battery.
    Headphones,
    /// Earphones joined by a cable or band: one battery.
    Neckband,
    /// True wireless earbuds: left, right and the case.
    Earbuds,
}

/// Whether a model offers noise control off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Off {
    /// Off is one of its modes.
    Offered,
    /// Off is a mode only while a listening mode setting is on, which this app cannot read, so off
    /// is never sent to it.
    NeedsListeningMode,
}

/// A model this app knows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AirpodsModel {
    /// The model name.
    pub name: &'static str,
    /// The Apple product id in its modalias.
    pub product_id: u16,
    /// What it is, and so its batteries.
    pub body: Body,
    /// Whether this app reads its noise control, and whether off is one of its modes. `None`: it has
    /// none, or how it works on this model is not confirmed ([`Self::unread_noise_control`]).
    pub noise_control: Option<Off>,
    /// Whether it reports conversational awareness.
    pub conversational_awareness: bool,
    /// Whether it reports where its two earbuds are (in the ear, out of it, in the case). Only for
    /// true wireless earbuds: what the report's two bytes mean on headphones is not known.
    pub ear_detection: bool,
}

/// Models that have noise control although no source shows a change of the mode working over this
/// link. Only feature lists name it, except that a pair of Studio Buds (0x2011) was seen reporting
/// modes 02 and 03 (librepods #376); its owner says that Transparency turns noise cancelling off.
const UNREAD_NOISE_CONTROL: [u16; 4] = [0x2009, 0x200C, 0x2011, 0x2038];

impl AirpodsModel {
    /// Whether it has noise control that this app cannot read, for want of evidence. Such a model
    /// must not be said to have none.
    #[must_use]
    pub fn unread_noise_control(&self) -> bool {
        UNREAD_NOISE_CONTROL.contains(&self.product_id)
    }
}

/// The product ids of the models two sources say have the adaptive mode: BudsLink
/// `deviceConfigs/*.js` (`adaptiveSupported: true`, a7fce99) and `CAPod`
/// (`d4rken-org/capod`, GPL-3.0) `PodModel.kt` (`hasAdaptiveAnc`, 1c2bb94), read 2026-12-21. `AirPods`
/// Max 2 (`202D`) is left out: `CAPod` says it has it, BudsLink that it does not.
const ADAPTIVE: [u16; 6] = [0x201B, 0x2036, 0x2030, 0x2014, 0x2024, 0x2027];

/// The product ids of the models both `CAPod` `PodModel.kt` (`hasPersonalizedVolume`, 60e5603) and
/// librepods `data/AirPods.kt` (`ADAPTIVE_VOLUME`, 89356c0) say have personalized volume, read
/// 2026-12-30: `AirPods` 4 with ANC, Pro 2 (both) and Pro 3.
const PERSONALIZED_VOLUME: [u16; 4] = [0x201B, 0x2014, 0x2024, 0x2027];

/// The same two projects, for volume swipe (`hasVolumeSwipe`, `SWIPE_FOR_VOLUME`): `AirPods` 5 with
/// wireless charging case, Pro 2 (both) and Pro 3.
const VOLUME_SWIPE: [u16; 4] = [0x2030, 0x2014, 0x2024, 0x2027];

/// The models both `CAPod` `PodModel.kt` (`hasNcOneAirpod`, 60e5603) and `thisisgm/omarchy-pods`
/// `daemon/enums.h` (`supportsOneBudANC`, 70cbdee) name, read 2026-12-30.
const ONE_BUD: [u16; 5] = [0x201B, 0x200E, 0x2014, 0x2024, 0x2027];

/// The models both `CAPod` (`hasPressSpeed`) and BudsLink (`pressSpeedDurationSupported`, c7d169b)
/// name, read 2026-12-30.
const PRESS_SPEED: [u16; 12] = [
    0x2013, 0x2019, 0x201B, 0x2036, 0x2030, 0x200E, 0x2014, 0x2024, 0x2027, 0x200A, 0x201F, 0x202D,
];

/// The models both `CAPod` (`hasListeningModeCycle`) and BudsLink (`longPressCycleSupported`) name,
/// read 2026-12-30.
const PRESS_AND_HOLD: [u16; 10] = [
    0x201B, 0x2036, 0x2030, 0x200E, 0x2014, 0x2024, 0x2027, 0x200A, 0x201F, 0x202D,
];

/// The models `CAPod` (`hasEarDetectionToggle`) names and a second source agrees on, read
/// 2026-12-30: librepods' supported `AirPods` (`data/AirPods.kt`, 89356c0) and, for the three Beats,
/// PairFree `data/apple/devices.json` (`InEarDetection`, 67877f4, from Apple's product list).
/// The `AirPods` Max are named by `CAPod` alone, and `CAPod` does not name `AirPods` 5.
const EAR_DETECTION_SWITCH: [u16; 12] = [
    0x2002, 0x200F, 0x2013, 0x2019, 0x201B, 0x200E, 0x2014, 0x2024, 0x2027, 0x200B, 0x201D, 0x2012,
];

impl AirpodsModel {
    /// Whether two sources say the model has this setting.
    #[must_use]
    pub fn has(&self, kind: TuneKind) -> bool {
        match kind {
            TuneKind::ConversationalAwareness => self.conversational_awareness,
            TuneKind::OneBudNoiseCancelling => ONE_BUD.contains(&self.product_id),
            TuneKind::PressSpeed => PRESS_SPEED.contains(&self.product_id),
            TuneKind::PersonalizedVolume => PERSONALIZED_VOLUME.contains(&self.product_id),
            TuneKind::VolumeSwipe | TuneKind::VolumeSwipeLength => {
                VOLUME_SWIPE.contains(&self.product_id)
            }
        }
    }
}

impl AirpodsModel {
    /// Whether two sources say the model takes this setting, which it never says back.
    #[must_use]
    pub fn has_one_way(&self, kind: OneWayKind) -> bool {
        match kind {
            OneWayKind::PressAndHold => PRESS_AND_HOLD.contains(&self.product_id),
            OneWayKind::EarDetection => EAR_DETECTION_SWITCH.contains(&self.product_id),
        }
    }

    /// The modes press and hold can step through on this model, empty when it cannot be chosen.
    /// Off only where it is a mode of its own, adaptive only where two sources say the model has it.
    #[must_use]
    pub fn cycle_modes(&self) -> Vec<NoiseMode> {
        if !self.has_one_way(OneWayKind::PressAndHold) {
            return Vec::new();
        }
        let has = |mode| match mode {
            NoiseMode::Off => self.noise_control == Some(Off::Offered),
            NoiseMode::Adaptive => self.has_adaptive(),
            NoiseMode::NoiseCancelling | NoiseMode::Transparency => true,
        };
        let all = [
            NoiseMode::Off,
            NoiseMode::Transparency,
            NoiseMode::NoiseCancelling,
            NoiseMode::Adaptive,
        ];
        all.into_iter().filter(|mode| has(*mode)).collect()
    }

    /// Whether the model is known to have the adaptive noise control mode. The mode is read on every
    /// model with noise control, and set on none (`docs/airpods-id-audit.md`, "Never sent").
    #[must_use]
    pub fn has_adaptive(&self) -> bool {
        ADAPTIVE.contains(&self.product_id)
    }
}

/// Every model this app knows.
pub static AIRPODS_MODELS: &[AirpodsModel] = &[
    AirpodsModel {
        name: "AirPods 1st Gen",
        product_id: 0x2002,
        body: Body::Earbuds,
        noise_control: None,
        conversational_awareness: false,
        ear_detection: true,
    },
    AirpodsModel {
        name: "AirPods 2nd Gen",
        product_id: 0x200F,
        body: Body::Earbuds,
        noise_control: None,
        conversational_awareness: false,
        ear_detection: true,
    },
    AirpodsModel {
        name: "AirPods 3rd Gen",
        product_id: 0x2013,
        body: Body::Earbuds,
        noise_control: None,
        conversational_awareness: false,
        ear_detection: true,
    },
    AirpodsModel {
        name: "AirPods 4th Gen",
        product_id: 0x2019,
        body: Body::Earbuds,
        noise_control: None,
        conversational_awareness: false,
        ear_detection: true,
    },
    AirpodsModel {
        name: "AirPods 4th Gen with ANC",
        product_id: 0x201B,
        body: Body::Earbuds,
        noise_control: Some(Off::Offered),
        conversational_awareness: true,
        ear_detection: true,
    },
    AirpodsModel {
        name: "AirPods 5th Gen",
        product_id: 0x2036,
        body: Body::Earbuds,
        noise_control: Some(Off::NeedsListeningMode),
        conversational_awareness: true,
        ear_detection: true,
    },
    AirpodsModel {
        name: "AirPods 5th Gen with Wireless Charging Case",
        product_id: 0x2030,
        body: Body::Earbuds,
        noise_control: Some(Off::NeedsListeningMode),
        conversational_awareness: true,
        ear_detection: true,
    },
    AirpodsModel {
        name: "AirPods Pro",
        product_id: 0x200E,
        body: Body::Earbuds,
        noise_control: Some(Off::Offered),
        conversational_awareness: false,
        ear_detection: true,
    },
    AirpodsModel {
        name: "AirPods Pro 2nd Gen",
        product_id: 0x2014,
        body: Body::Earbuds,
        noise_control: Some(Off::NeedsListeningMode),
        conversational_awareness: true,
        ear_detection: true,
    },
    AirpodsModel {
        name: "AirPods Pro 2nd Gen USB-C",
        product_id: 0x2024,
        body: Body::Earbuds,
        noise_control: Some(Off::NeedsListeningMode),
        conversational_awareness: true,
        ear_detection: true,
    },
    AirpodsModel {
        name: "AirPods Pro 3rd Gen",
        product_id: 0x2027,
        body: Body::Earbuds,
        noise_control: Some(Off::NeedsListeningMode),
        conversational_awareness: true,
        ear_detection: true,
    },
    AirpodsModel {
        name: "AirPods Max",
        product_id: 0x200A,
        body: Body::Headphones,
        noise_control: Some(Off::Offered),
        conversational_awareness: false,
        ear_detection: false,
    },
    AirpodsModel {
        name: "AirPods Max USB-C",
        product_id: 0x201F,
        body: Body::Headphones,
        noise_control: Some(Off::Offered),
        conversational_awareness: false,
        ear_detection: false,
    },
    AirpodsModel {
        name: "AirPods Max 2",
        product_id: 0x202D,
        body: Body::Headphones,
        noise_control: Some(Off::Offered),
        conversational_awareness: true,
        ear_detection: false,
    },
    AirpodsModel {
        name: "Beats 360",
        product_id: 0x2038,
        body: Body::Headphones,
        noise_control: None,
        conversational_awareness: false,
        ear_detection: false,
    },
    AirpodsModel {
        name: "Beats Fit Pro",
        product_id: 0x2012,
        body: Body::Earbuds,
        noise_control: Some(Off::Offered),
        conversational_awareness: false,
        ear_detection: true,
    },
    AirpodsModel {
        name: "Beats Flex",
        product_id: 0x2010,
        body: Body::Neckband,
        noise_control: None,
        conversational_awareness: false,
        ear_detection: false,
    },
    AirpodsModel {
        name: "Beats Solo 3",
        product_id: 0x2006,
        body: Body::Headphones,
        noise_control: None,
        conversational_awareness: false,
        ear_detection: false,
    },
    AirpodsModel {
        name: "Beats Solo 4",
        product_id: 0x2025,
        body: Body::Headphones,
        noise_control: None,
        conversational_awareness: false,
        ear_detection: false,
    },
    AirpodsModel {
        name: "Beats Solo Buds",
        product_id: 0x2026,
        body: Body::Earbuds,
        noise_control: None,
        conversational_awareness: false,
        ear_detection: false,
    },
    AirpodsModel {
        name: "Beats Solo Pro",
        product_id: 0x200C,
        body: Body::Headphones,
        noise_control: None,
        conversational_awareness: false,
        ear_detection: false,
    },
    AirpodsModel {
        name: "Beats Studio 3",
        product_id: 0x2009,
        body: Body::Headphones,
        noise_control: None,
        conversational_awareness: false,
        ear_detection: false,
    },
    AirpodsModel {
        name: "Beats Studio Buds",
        product_id: 0x2011,
        body: Body::Earbuds,
        noise_control: None,
        conversational_awareness: false,
        ear_detection: false,
    },
    AirpodsModel {
        name: "Beats Studio Buds Plus",
        product_id: 0x2016,
        body: Body::Earbuds,
        noise_control: Some(Off::Offered),
        conversational_awareness: false,
        ear_detection: false,
    },
    AirpodsModel {
        name: "Beats Studio Pro",
        product_id: 0x2017,
        body: Body::Headphones,
        noise_control: Some(Off::Offered),
        conversational_awareness: false,
        ear_detection: false,
    },
    AirpodsModel {
        name: "Beats X",
        product_id: 0x2005,
        body: Body::Neckband,
        noise_control: None,
        conversational_awareness: false,
        ear_detection: false,
    },
    AirpodsModel {
        name: "Powerbeats 3",
        product_id: 0x2003,
        body: Body::Neckband,
        noise_control: None,
        conversational_awareness: false,
        ear_detection: false,
    },
    AirpodsModel {
        name: "Powerbeats 4",
        product_id: 0x200D,
        body: Body::Neckband,
        noise_control: None,
        conversational_awareness: false,
        ear_detection: false,
    },
    AirpodsModel {
        name: "Powerbeats Fit",
        product_id: 0x202F,
        body: Body::Earbuds,
        noise_control: Some(Off::Offered),
        conversational_awareness: false,
        ear_detection: false,
    },
    AirpodsModel {
        name: "Powerbeats Pro",
        product_id: 0x200B,
        body: Body::Earbuds,
        noise_control: None,
        conversational_awareness: false,
        ear_detection: true,
    },
    AirpodsModel {
        name: "Powerbeats Pro 2",
        product_id: 0x201D,
        body: Body::Earbuds,
        noise_control: Some(Off::Offered),
        conversational_awareness: false,
        ear_detection: true,
    },
];

/// What detection decided.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AirpodsMatch {
    /// A known model.
    Model(&'static AirpodsModel),
    /// The accessory service but no modalias yet: check again later.
    NeedsModalias,
}

/// Decides whether a device is AirPods or Beats: the accessory service, and an Apple (`004C`)
/// product id of the table in the modalias. Another vendor or product id is not this family.
#[must_use]
pub fn match_airpods(facts: &DeviceFacts<'_>) -> Option<AirpodsMatch> {
    if !facts.uuids.contains(&AIRPODS_UUID) {
        return None;
    }
    let modalias = match facts.modalias {
        None | Some("") => return Some(AirpodsMatch::NeedsModalias),
        Some(m) => m,
    };
    let product = product_id(modalias)?;
    AIRPODS_MODELS
        .iter()
        .find(|m| m.product_id == product)
        .map(AirpodsMatch::Model)
}

const VENDOR: &str = "v004Cp";

/// The product id after the first `v004Cp` that four hex digits and a `d` follow.
pub(crate) fn product_id(modalias: &str) -> Option<u16> {
    let mut rest = modalias;
    while let Some(at) = rest.find(VENDOR) {
        let after = rest.get(at.saturating_add(VENDOR.len())..)?;
        let digits = after.get(..4)?;
        let tail = after.get(4..)?;
        if digits.bytes().all(|b| b.is_ascii_hexdigit()) && tail.starts_with('d') {
            return u16::from_str_radix(digits, 16).ok();
        }
        rest = after;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts<'a>(modalias: Option<&'a str>, uuids: &'a [Uuid128]) -> DeviceFacts<'a> {
        DeviceFacts {
            name: None,
            modalias,
            uuids,
        }
    }

    #[test]
    fn the_models_with_each_setting_are_those_two_projects_name() {
        let with = |kind| -> Vec<u16> {
            let has = AIRPODS_MODELS.iter().filter(|m| m.has(kind));
            has.map(|m| m.product_id).collect()
        };
        assert_eq!(
            with(TuneKind::PersonalizedVolume),
            [0x201B, 0x2014, 0x2024, 0x2027]
        );
        assert_eq!(
            with(TuneKind::VolumeSwipe),
            [0x2030, 0x2014, 0x2024, 0x2027]
        );
        assert_eq!(
            with(TuneKind::VolumeSwipeLength),
            with(TuneKind::VolumeSwipe)
        );
    }

    #[test]
    fn the_models_with_each_setting_the_owner_opened() {
        let with = |has: fn(&AirpodsModel) -> bool| -> Vec<u16> {
            let has = AIRPODS_MODELS.iter().filter(|m| has(m));
            let mut ids: Vec<u16> = has.map(|m| m.product_id).collect();
            ids.sort_unstable();
            ids
        };
        assert_eq!(
            with(|m| m.has(TuneKind::ConversationalAwareness)),
            [0x2014, 0x201B, 0x2024, 0x2027, 0x202D, 0x2030, 0x2036]
        );
        assert_eq!(
            with(|m| m.has(TuneKind::OneBudNoiseCancelling)),
            [0x200E, 0x2014, 0x201B, 0x2024, 0x2027]
        );
        assert_eq!(
            with(|m| m.has(TuneKind::PressSpeed)),
            [
                0x200A, 0x200E, 0x2013, 0x2014, 0x2019, 0x201B, 0x201F, 0x2024, 0x2027, 0x202D,
                0x2030, 0x2036
            ]
        );
        assert_eq!(
            with(|m| m.has_one_way(OneWayKind::PressAndHold)),
            [
                0x200A, 0x200E, 0x2014, 0x201B, 0x201F, 0x2024, 0x2027, 0x202D, 0x2030, 0x2036
            ]
        );
        assert_eq!(
            with(|m| m.has_one_way(OneWayKind::EarDetection)),
            [
                0x2002, 0x200B, 0x200E, 0x200F, 0x2012, 0x2013, 0x2014, 0x2019, 0x201B, 0x201D,
                0x2024, 0x2027
            ]
        );
    }

    // Only the modes the model has, and Off only where it is free.
    #[test]
    fn the_modes_press_and_hold_can_step_through() {
        use NoiseMode::{Adaptive, NoiseCancelling, Off, Transparency};
        let modes = |id: u16| {
            let m = AIRPODS_MODELS.iter().find(|m| m.product_id == id).unwrap();
            m.cycle_modes()
        };
        assert_eq!(modes(0x200A), [Off, Transparency, NoiseCancelling]);
        assert_eq!(
            modes(0x201B),
            [Off, Transparency, NoiseCancelling, Adaptive]
        );
        assert_eq!(modes(0x2027), [Transparency, NoiseCancelling, Adaptive]);
        // The sources disagree on Adaptive for the Max 2.
        assert_eq!(modes(0x202D), [Off, Transparency, NoiseCancelling]);
        assert_eq!(modes(0x2013), []);
    }

    #[test]
    fn a_model_is_found_by_its_product_id() {
        let uuids = [AIRPODS_UUID];
        // derived-upstream: AirPodsPro2ndGen.js:4, AapModelIds.h:17
        let m = match_airpods(&facts(Some("bluetooth:v004Cp2014d0B87"), &uuids));
        assert!(matches!(m, Some(AirpodsMatch::Model(m)) if m.name == "AirPods Pro 2nd Gen"));
        let m = match_airpods(&facts(Some("bluetooth:v004Cp200ad0001"), &uuids));
        assert!(matches!(m, Some(AirpodsMatch::Model(m)) if m.body == Body::Headphones));
    }

    #[test]
    fn no_service_another_vendor_or_an_unknown_product_is_not_this_family() {
        let uuids = [AIRPODS_UUID];
        assert_eq!(
            match_airpods(&facts(Some("bluetooth:v004Cp2014d0001"), &[])),
            None
        );
        assert_eq!(
            match_airpods(&facts(Some("bluetooth:v004Dp2014d0001"), &uuids)),
            None
        );
        // provenance: derived-upstream, no source lists the product id 20FF.
        assert_eq!(
            match_airpods(&facts(Some("bluetooth:v004Cp20ffd0001"), &uuids)),
            None
        );
        assert_eq!(
            match_airpods(&facts(Some("bluetooth:v004Cp20"), &uuids)),
            None
        );
    }

    #[test]
    fn without_a_modalias_it_is_asked_again() {
        let uuids = [AIRPODS_UUID];
        assert_eq!(
            match_airpods(&facts(None, &uuids)),
            Some(AirpodsMatch::NeedsModalias)
        );
        assert_eq!(
            match_airpods(&facts(Some(""), &uuids)),
            Some(AirpodsMatch::NeedsModalias)
        );
    }

    #[test]
    fn the_table_has_thirty_one_models_with_unique_product_ids() {
        // provenance: derived-upstream, MagicPodsCore AapModelIds.h:9-39 (30 shared with BudsLink, and
        // Beats 360).
        assert_eq!(AIRPODS_MODELS.len(), 31);
        for (i, a) in AIRPODS_MODELS.iter().enumerate() {
            assert!(
                AIRPODS_MODELS
                    .iter()
                    .skip(i + 1)
                    .all(|b| b.product_id != a.product_id)
            );
            // Conversational awareness only where there is noise control.
            assert!(!a.conversational_awareness || a.noise_control.is_some());
            // Two placements only where there are two earbuds.
            assert!(!a.ear_detection || a.body == Body::Earbuds);
            // A mode is either read or not.
            assert!(!a.unread_noise_control() || a.noise_control.is_none());
        }
        for id in UNREAD_NOISE_CONTROL {
            assert!(AIRPODS_MODELS.iter().any(|m| m.product_id == id));
        }
    }

    #[test]
    fn six_models_have_adaptive() {
        // provenance: derived-upstream: BudsLink a7fce99 deviceConfigs/{AirPods4thGenANC,
        // AirPods5thGen, AirPods5thGenWirelessCase, AirPodsPro2ndGen, AirPodsPro2ndGenUsbC,
        // AirPodsPro3rdGen}.js:8, and CAPod 1c2bb94 PodModel.kt:121, :157, :184, :239, :277, :315.
        let adaptive: Vec<_> = AIRPODS_MODELS
            .iter()
            .filter(|m| m.has_adaptive())
            .map(|m| m.name)
            .collect();
        assert_eq!(
            adaptive,
            [
                "AirPods 4th Gen with ANC",
                "AirPods 5th Gen",
                "AirPods 5th Gen with Wireless Charging Case",
                "AirPods Pro 2nd Gen",
                "AirPods Pro 2nd Gen USB-C",
                "AirPods Pro 3rd Gen",
            ]
        );
        assert!(
            AIRPODS_MODELS
                .iter()
                .all(|m| !m.has_adaptive() || m.noise_control.is_some())
        );
    }

    // provenance: derived-upstream, MagicPodsCore AapModelIds.h:39 and CAPod Beats360.kt:66.
    #[test]
    fn beats_360_is_known() {
        let uuids = [AIRPODS_UUID];
        let m = match_airpods(&facts(Some("bluetooth:v004Cp2038d0001"), &uuids));
        assert!(matches!(m, Some(AirpodsMatch::Model(m))
            if m.name == "Beats 360" && m.body == Body::Headphones && m.unread_noise_control()));
    }

    // provenance: derived-upstream, CAPod PodModel.kt:538-545 and MagicPodsCore
    // AapPressAndHoldAirPodModeAncCapability.cpp:123 (Powerbeats Pro 2), CAPod PodModel.kt:381-388
    // and MagicPodsCore AapInitExt.cpp:27 (AirPods Max 2).
    #[test]
    fn features_two_sources_give_that_the_first_one_lacks() {
        let of = |id| AIRPODS_MODELS.iter().find(|m| m.product_id == id).unwrap();
        assert_eq!(of(0x201D).noise_control, Some(Off::Offered));
        assert!(!of(0x201D).conversational_awareness);
        assert!(of(0x202D).conversational_awareness);
    }
}
