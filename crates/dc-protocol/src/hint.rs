// Ported from BudsLink (https://github.com/maniacx/BudsLink), galaxyBudsDetector.js (name rules,
// lines 82-112), sonyConfig.js and deviceConfigs/*.js, commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! A model guess from a device's advertised name alone, for a device that is not paired yet.
//!
//! This is a hint, never a recognition: the name can be anything, so the app words it as "likely"
//! and confirms the model from the UUIDs and modalias once the device is paired.

use crate::earbuds;
use crate::galaxy::buds_on;
use crate::galaxy::models::{GALAXY_MODELS, GalaxyModel, model_for_name};
use crate::huawei::models::{self as huawei, HuaweiModel};
use crate::jabra::{self, models::JabraModel};
use crate::model::{Family, ModelEntry};
use crate::nothing::models::{NothingModel, hint_by_name};
use crate::sony::models::SONY_MODELS;
use crate::vivo::{self, models::VivoModel};

/// The model a name points at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameMatch {
    /// A Sony model, by its table `name_rule`.
    Sony(&'static ModelEntry),
    /// A Galaxy Buds model, by the detector's name rules.
    Galaxy(&'static GalaxyModel),
    /// The Galaxy Buds On, which has no table entry (`galaxy::buds_on`).
    GalaxyBudsOn,
    /// A Nothing or CMF model, by the end of its name, when the name also says "Nothing" or "CMF".
    Nothing(&'static NothingModel),
    /// A vivo or iQOO model, by its exact name.
    Vivo(&'static VivoModel),
    /// A Huawei or Honor model, by its exact name.
    Huawei(&'static HuaweiModel),
    /// A Jabra model, by its whole name.
    Jabra(&'static JabraModel),
    /// A SOUNDPEATS, TRUEFREE or `EarFun` model, by its whole name.
    Earbuds(&'static earbuds::models::Model),
}

/// Sony models that upstream advertises on the protocol v2 UUID (the "advertises v2 upstream" mark
/// on their table entries). `ModelEntry` has no family field because the family is chosen at
/// match time by the UUID the device advertises; before pairing only this list is known.
// Taken from the "advertises v2 upstream" comments in `sony/models.rs` (themselves derived-upstream
// from deviceConfigs/<model>.js at c7d169b). The upstream files were not re-read for this list.
// LinkBuds Clip: observed, its protocol info reply is a v2 one (mos9527 tests/WF-LC900-2.0.3).
// WH-1000XM4C: observed, a real one offers the v2 service (duckysilicon/BudsLink 61fb995).
// WH-CH520: two owners' programs speak v2 to a real one (docs/sony-id-audit.md).
const SONY_V2_NAMES: [&str; 13] = [
    "LinkBuds Clip",
    "LinkBuds Fit",
    "LinkBuds S",
    "WF-1000XM3",
    "WF-1000XM4",
    "WF-1000XM5",
    "WF-1000XM6",
    "WF-C700N",
    "WH-1000XM4C",
    "WH-1000XM5",
    "WH-1000XM6",
    "WH-CH520",
    "WH-CH720N",
];

/// The protocol family a Sony model advertises, for a device seen only by name.
#[must_use]
pub fn sony_family_by_model(model: &ModelEntry) -> Family {
    if SONY_V2_NAMES.contains(&model.name) {
        Family::SonyV2
    } else {
        Family::SonyV1
    }
}

/// The model a device name points at, or `None`. Galaxy is tried first, and only for a name that
/// contains "galaxy" or "samsung" (so "Pixel Buds Pro" is not a Galaxy Buds Pro), then the Sony table in order,
/// then the Nothing and CMF table, then the vivo and iQOO table, then the Huawei and Honor one, then
/// the Jabra one, then those of [`crate::earbuds`].
#[must_use]
pub fn likely_model_by_name(name: &str) -> Option<NameMatch> {
    if buds_on::is_name(name) {
        return Some(NameMatch::GalaxyBudsOn);
    }
    // A Galaxy name whose model has no table row is no hint at all (never a panic, and never a
    // Sony match for a Galaxy name).
    let lower = name.to_lowercase();
    if (lower.contains("galaxy") || lower.contains("samsung"))
        && let Some(id) = model_for_name(name)
    {
        return GALAXY_MODELS
            .iter()
            .find(|m| m.id == id)
            .map(NameMatch::Galaxy);
    }
    SONY_MODELS
        .iter()
        .find(|m| m.name_rule.matches(name))
        .map(NameMatch::Sony)
        .or_else(|| hint_by_name(name).map(NameMatch::Nothing))
        .or_else(|| vivo::models::model_by_name(name).map(NameMatch::Vivo))
        .or_else(|| huawei::model_by_name(name).map(NameMatch::Huawei))
        .or_else(|| jabra::models::model_by_name(name).map(NameMatch::Jabra))
        .or_else(|| earbuds::models::model_by_name(name).map(NameMatch::Earbuds))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::galaxy::models::GalaxyModelId;

    fn galaxy_id(name: &str) -> Option<GalaxyModelId> {
        match likely_model_by_name(name) {
            Some(NameMatch::Galaxy(m)) => Some(m.id),
            Some(
                NameMatch::GalaxyBudsOn
                | NameMatch::Sony(_)
                | NameMatch::Nothing(_)
                | NameMatch::Vivo(_)
                | NameMatch::Earbuds(_)
                | NameMatch::Huawei(_)
                | NameMatch::Jabra(_),
            )
            | None => None,
        }
    }

    // derived-upstream: galaxyBudsDetector.js:82-112 (the name rules), c7d169b.
    #[test]
    fn galaxy_buds_pro_name_hints_pro() {
        assert_eq!(
            galaxy_id("Galaxy Buds Pro (A1B2)"),
            Some(GalaxyModelId::BudsPro)
        );
    }

    // derived-upstream: galaxyBudsDetector.js:82-112, "buds2 pro" is tested before "buds2", c7d169b.
    #[test]
    fn buds2_pro_before_buds2() {
        assert_eq!(
            galaxy_id("Galaxy Buds2 Pro (C3D4)"),
            Some(GalaxyModelId::Buds2Pro)
        );
        assert_eq!(galaxy_id("Galaxy Buds2 (C3D4)"), Some(GalaxyModelId::Buds2));
    }

    // derived-doc: GalaxyBudsClient DeviceSpecHelper.cs:49-53 and BudsOnDeviceSpec.cs, 9896f5e.
    #[test]
    fn the_buds_on_is_hinted_by_its_name() {
        assert_eq!(
            likely_model_by_name("Galaxy Buds On (9A2F)"),
            Some(NameMatch::GalaxyBudsOn)
        );
        assert_eq!(likely_model_by_name("Galaxy Buds One"), None);
    }

    // Review Focus 4: the Galaxy rules need "galaxy" in the name.
    #[test]
    fn other_brands_buds_pro_get_no_galaxy_hint() {
        assert_eq!(likely_model_by_name("Pixel Buds Pro"), None);
        // The Nothing family has its own "Buds Pro" (nothingBudsSocket.js:335-356, c7d169b), so
        // "Nothing Buds Pro" hints exactly that model and never a Galaxy one.
        assert!(matches!(
            likely_model_by_name("Nothing Buds Pro"),
            Some(NameMatch::Nothing(m)) if m.name == "Buds Pro"
        ));
    }

    // derived-upstream: deviceConfigs/WH-1000XM5.js, pattern /.*WH-1000XM5.*/, c7d169b.
    #[test]
    fn sony_xm5_by_name() {
        let Some(NameMatch::Sony(m)) = likely_model_by_name("WH-1000XM5") else {
            panic!("no Sony match");
        };
        assert_eq!(m.name, "WH-1000XM5");
    }

    // mock design/mock/index.html:1113 (the "Speaker 3C" row has no hint).
    #[test]
    fn speaker_gets_none() {
        assert_eq!(likely_model_by_name("Speaker 3C"), None);
    }

    // The "advertises v2 upstream" comments in sony/models.rs (upstream not re-read).
    #[test]
    fn sony_family_follows_upstream_uuid() {
        let family = |n: &str| {
            let m = SONY_MODELS.iter().find(|m| m.name == n);
            m.map(sony_family_by_model)
        };
        assert_eq!(family("WH-1000XM5"), Some(Family::SonyV2));
        assert_eq!(family("WH-1000XM4"), Some(Family::SonyV1));
        assert_eq!(family("WH-1000XM4C"), Some(Family::SonyV2));
        assert_eq!(family("WF-1000XM5"), Some(Family::SonyV2));
        assert_eq!(family("WH-CH710N"), None);
        for name in SONY_V2_NAMES {
            assert!(SONY_MODELS.iter().any(|m| m.name == name), "{name}");
        }
    }

    // derived-upstream: nothingBudsSocket.js:335-356 (the name patterns), c7d169b; the brand-word
    // rule is ours (plan call 7).
    #[test]
    fn nothing_and_cmf_names_hint_nothing() {
        let name = |n: &str| match likely_model_by_name(n) {
            Some(NameMatch::Nothing(m)) => Some(m.name),
            Some(
                NameMatch::Galaxy(_)
                | NameMatch::GalaxyBudsOn
                | NameMatch::Sony(_)
                | NameMatch::Vivo(_)
                | NameMatch::Earbuds(_)
                | NameMatch::Huawei(_)
                | NameMatch::Jabra(_),
            )
            | None => None,
        };
        assert_eq!(name("Nothing Ear (a)"), Some("Nothing Ear (a)"));
        assert_eq!(name("CMF Buds 2"), Some("CMF Buds 2"));
        assert_eq!(name("Nothing Buds Pro"), Some("Buds Pro"));
        assert_eq!(name("Pixel Buds Pro"), None);
        assert_eq!(name("Studio Cans"), None);
    }

    // provenance: derived-doc, PairFree `docs/jabra/MODELS.md` L11-L61 (0ebba78). Only the whole
    // name hints: "Elite 8 Active Gen 2" is another device than "Elite 8 Active".
    #[test]
    fn whole_jabra_names_hint_jabra() {
        let name = |n: &str| match likely_model_by_name(n) {
            Some(NameMatch::Jabra(m)) => Some(m.name),
            Some(
                NameMatch::Galaxy(_)
                | NameMatch::GalaxyBudsOn
                | NameMatch::Sony(_)
                | NameMatch::Nothing(_)
                | NameMatch::Vivo(_)
                | NameMatch::Earbuds(_)
                | NameMatch::Huawei(_),
            )
            | None => None,
        };
        assert_eq!(name("Jabra Elite 10"), Some("Jabra Elite 10"));
        assert_eq!(
            name("Jabra Elite 8 Active Gen 2"),
            Some("Jabra Elite 8 Active Gen 2")
        );
        assert_eq!(name("Jabra Elite 10 of Alice"), None);
        assert_eq!(name("Elite 10"), None);
    }

    #[test]
    fn sony_names_still_hint_sony() {
        assert!(matches!(
            likely_model_by_name("WH-1000XM5"),
            Some(NameMatch::Sony(_))
        ));
    }

    // provenance: derived-doc: the names are those of HuaweiPods bb3ffac DeviceCapabilitiesTest.kt
    // and MFBuds e5aaee3 docs/protocol.md; that a longer name is no hint is ours.
    #[test]
    fn huawei_and_honor_names_hint_their_whole_name_only() {
        let name = |n: &str| match likely_model_by_name(n) {
            Some(NameMatch::Huawei(m)) => Some(m.name),
            Some(
                NameMatch::Galaxy(_)
                | NameMatch::GalaxyBudsOn
                | NameMatch::Sony(_)
                | NameMatch::Nothing(_)
                | NameMatch::Vivo(_)
                | NameMatch::Earbuds(_)
                | NameMatch::Jabra(_),
            )
            | None => None,
        };
        for known in ["HUAWEI FreeBuds Pro 2", "HONOR CHOICE Earbuds X5 Pro"] {
            assert_eq!(name(known), Some(known));
        }
        assert_eq!(name("HUAWEI FreeBuds 5 of Demo"), None);
    }
}
