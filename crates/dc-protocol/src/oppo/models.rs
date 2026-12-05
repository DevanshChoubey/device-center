// Ported from BudsLink (https://github.com/maniacx/BudsLink), opoBuds/opoBudsConfig.js (model list
// :10-17, feature ids :118-129, FEATURE_CONFIG_MAP :132-143), opoBuds/deviceConfigs/*.js and
// preferences/devices/opoBuds/configureWindow.js (preset labels :314-326), commit
// c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The OPPO-family model table: one row per model, as data (rule A10).
//!
//! The service UUID names the family, not the model; the model comes from the product id the
//! earbuds report. No OPPO-branded model is in upstream's table.

use dc_core::Brand;

/// What an OPPO-family device that has not told us its model is called (plan call 1).
pub const FAMILY_LABEL: &str = "OPPO, OnePlus or Realme earbuds";

/// An ANC strength.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum AncLevel {
    /// Chosen by the earbuds.
    Auto,
    /// Low.
    Low,
    /// Medium.
    Mid,
    /// High.
    High,
}

/// A noise control mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum NoiseMode {
    /// Noise control off.
    Off,
    /// Transparency (ambient sound).
    Transparency,
    /// Noise cancelling; `level` is `None` on a model with no levels.
    NoiseCancelling {
        /// The strength, on a model that has levels.
        level: Option<AncLevel>,
    },
    /// Adaptive noise control (Buds 4).
    Adaptive,
}

/// An equaliser preset. The ids are the model's own (`eqPreset` in each config).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum OppoEqPreset {
    /// `originalSound` ("Balanced").
    Balanced,
    /// `deepBass`.
    DeepBass,
    /// `serenade` ("Vocal").
    Vocal,
    /// `clearBass`.
    ClearBass,
    /// `bass` (Buds 4).
    Bass,
    /// An id the model's table does not list (a custom EQ, for example).
    Unknown(u8),
}

/// An on/off feature switch (`FeatureId`, opoBudsConfig.js:118-129).
///
/// `FindMyPhone` (`0x26`) is not here: it makes the phone ring, so it is a sensitive action and
/// is left out of this port (owner ruling 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Feature {
    /// In-ear detection (`04`).
    InEarDetection,
    /// Low-latency game mode (`06`).
    GameMode,
    /// Dual connection (`11`).
    DualConnection,
    /// Wind noise reduction (`1A`).
    WindNoise,
    /// Vocal enhancement (`09`).
    VocalEnhancement,
    /// Spatial audio (`1B`).
    SpatialAudio,
    /// High-res audio, LHDC (`18`).
    HighRes,
    /// Dynamic bass (`1D`).
    DynamicBass,
    /// Auto answer (`08`).
    AutoAnswer,
}

impl Feature {
    /// Every feature, in upstream's `FEATURE_CONFIG_MAP` order.
    pub const ALL: [Feature; 9] = [
        Feature::InEarDetection,
        Feature::GameMode,
        Feature::DualConnection,
        Feature::WindNoise,
        Feature::VocalEnhancement,
        Feature::SpatialAudio,
        Feature::HighRes,
        Feature::DynamicBass,
        Feature::AutoAnswer,
    ];

    /// The id byte on the wire.
    #[must_use]
    pub const fn id(self) -> u8 {
        match self {
            Feature::InEarDetection => 0x04,
            Feature::GameMode => 0x06,
            Feature::AutoAnswer => 0x08,
            Feature::VocalEnhancement => 0x09,
            Feature::DualConnection => 0x11,
            Feature::HighRes => 0x18,
            Feature::WindNoise => 0x1A,
            Feature::SpatialAudio => 0x1B,
            Feature::DynamicBass => 0x1D,
        }
    }

    /// The feature with this id byte, if it is one we handle.
    #[must_use]
    pub fn from_id(id: u8) -> Option<Feature> {
        Feature::ALL.into_iter().find(|f| f.id() == id)
    }

    /// The feature's name, lower case, for sentences.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Feature::InEarDetection => "in-ear detection",
            Feature::GameMode => "game mode",
            Feature::DualConnection => "dual connection",
            Feature::WindNoise => "wind noise reduction",
            Feature::VocalEnhancement => "vocal enhancement",
            Feature::SpatialAudio => "spatial audio",
            Feature::HighRes => "high-res audio",
            Feature::DynamicBass => "dynamic bass",
            Feature::AutoAnswer => "auto answer",
        }
    }
}

/// The bytes of one noise mode: what we send and what the earbuds report.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoiseBytes {
    /// The mode.
    pub mode: NoiseMode,
    /// The bytes after `[01 01]` in a SET (`set`).
    pub set: &'static [u8],
    /// The bytes the earbuds report (`event`); they differ from `set` on Buds 4.
    pub event: &'static [u8],
}

/// One OPPO-family model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OppoModel {
    /// The 3-byte product id the earbuds report.
    pub product_id: u32,
    /// The name without the brand (`config.name` minus its first word).
    pub name: &'static str,
    /// The maker.
    pub brand: Brand,
    /// Left and right buds and a case (`batteryLR`, `batteryCase`); false is one battery.
    pub left_right_case: bool,
    /// The noise modes, with their bytes.
    pub noise: &'static [NoiseBytes],
    /// The EQ presets and their ids.
    pub eq_presets: &'static [(OppoEqPreset, u8)],
    /// The feature switches, in `FEATURE_CONFIG_MAP` order.
    pub features: &'static [Feature],
    /// The model has the bass level control (`dynamicBassOpo`).
    pub bass_level: bool,
}

impl OppoModel {
    /// The model's name with its brand, as upstream writes it.
    #[must_use]
    pub fn label(&self) -> String {
        let brand = match self.brand {
            Brand::OnePlus => "OnePlus",
            Brand::Realme => "Realme",
            Brand::Sony => "Sony",
            Brand::Samsung => "Samsung",
            Brand::Google => "Google",
            Brand::Nothing => "Nothing",
            Brand::Soundcore => "Soundcore",
            Brand::Bose => "Bose",
            Brand::CambridgeAudio => "Cambridge Audio",
            Brand::Xiaomi => "Xiaomi",
            Brand::Sennheiser => "Sennheiser",
            Brand::Apple => "Apple",
            Brand::Edifier => "Edifier",
        };
        format!("{brand} {}", self.name)
    }

    /// Whether the model has this feature switch.
    #[must_use]
    pub fn has(&self, feature: Feature) -> bool {
        self.features.contains(&feature)
    }

    /// The noise mode a reported event byte string means, if the table has it.
    #[must_use]
    pub fn mode_of_event(&self, event: &[u8]) -> Option<NoiseMode> {
        self.noise.iter().find(|n| n.event == event).map(|n| n.mode)
    }

    /// The row of a noise mode, if the model has it.
    #[must_use]
    pub fn noise_of(&self, mode: NoiseMode) -> Option<&'static NoiseBytes> {
        self.noise.iter().find(|n| n.mode == mode)
    }

    /// The wire id of an EQ preset, if the model lists it.
    #[must_use]
    pub fn preset_id(&self, preset: OppoEqPreset) -> Option<u8> {
        self.eq_presets
            .iter()
            .find(|(p, _)| *p == preset)
            .map(|(_, id)| *id)
    }

    /// The preset a reported id means: the table's, else `Unknown(raw)`.
    #[must_use]
    pub fn preset_of(&self, id: u8) -> OppoEqPreset {
        self.eq_presets
            .iter()
            .find(|(_, i)| *i == id)
            .map_or(OppoEqPreset::Unknown(id), |(p, _)| *p)
    }
}

use AncLevel::{Auto, High, Low, Mid};
use NoiseMode::{Adaptive, NoiseCancelling, Off, Transparency};

const fn nc(level: AncLevel, set: &'static [u8], event: &'static [u8]) -> NoiseBytes {
    NoiseBytes {
        mode: NoiseCancelling { level: Some(level) },
        set,
        event,
    }
}

/// Air 7, Air 7 Pro, Air 8 and Wireless 5 ANC: set equals event.
const NOISE_LEVELS: [NoiseBytes; 6] = [
    NoiseBytes {
        mode: Off,
        set: &[0x01],
        event: &[0x01],
    },
    NoiseBytes {
        mode: Transparency,
        set: &[0x02],
        event: &[0x02],
    },
    nc(Auto, &[0x20], &[0x20]),
    nc(Low, &[0x04], &[0x04]),
    nc(Mid, &[0x10], &[0x10]),
    nc(High, &[0x08], &[0x08]),
];

/// Buds 4: the set bytes and the event bytes differ.
const NOISE_BUDS4: [NoiseBytes; 7] = [
    NoiseBytes {
        mode: Off,
        set: &[0x01],
        event: &[0x08, 0x00],
    },
    NoiseBytes {
        mode: Transparency,
        set: &[0x04],
        event: &[0x00, 0x01],
    },
    nc(Auto, &[0x80], &[0x80, 0x00]),
    nc(Low, &[0x40], &[0x40, 0x00]),
    nc(Mid, &[0x20], &[0x20, 0x00]),
    nc(High, &[0x10], &[0x10, 0x00]),
    NoiseBytes {
        mode: Adaptive,
        set: &[0x00, 0x08],
        event: &[0x00, 0x08],
    },
];

/// Wireless 3: noise cancelling has no levels.
const NOISE_NO_LEVELS: [NoiseBytes; 3] = [
    NoiseBytes {
        mode: Off,
        set: &[0x01],
        event: &[0x01],
    },
    NoiseBytes {
        mode: Transparency,
        set: &[0x02],
        event: &[0x02],
    },
    NoiseBytes {
        mode: NoiseCancelling { level: None },
        set: &[0x08],
        event: &[0x08],
    },
];

const PRESETS_REALME: [(OppoEqPreset, u8); 4] = [
    (OppoEqPreset::Balanced, 0x00),
    (OppoEqPreset::DeepBass, 0x01),
    (OppoEqPreset::Vocal, 0x02),
    (OppoEqPreset::ClearBass, 0x03),
];
const PRESETS_BUDS4: [(OppoEqPreset, u8); 3] = [
    (OppoEqPreset::Balanced, 0x00),
    (OppoEqPreset::Vocal, 0x01),
    (OppoEqPreset::Bass, 0x02),
];

use Feature::{
    AutoAnswer, DualConnection, DynamicBass, GameMode, HighRes, InEarDetection, SpatialAudio,
    VocalEnhancement, WindNoise,
};

/// The six models upstream lists.
pub const OPPO_MODELS: [OppoModel; 6] = [
    // deviceConfigs/RealmeBudsAir7.js
    OppoModel {
        product_id: 0x06_4812,
        name: "Buds Air 7",
        brand: Brand::Realme,
        left_right_case: true,
        noise: &NOISE_LEVELS,
        eq_presets: &PRESETS_REALME,
        features: &[
            InEarDetection,
            GameMode,
            DualConnection,
            WindNoise,
            VocalEnhancement,
            SpatialAudio,
            HighRes,
            DynamicBass,
            AutoAnswer,
        ],
        bass_level: false,
    },
    // deviceConfigs/RealmeBudsAir7Pro.js
    OppoModel {
        product_id: 0x06_4C12,
        name: "Buds Air 7 Pro",
        brand: Brand::Realme,
        left_right_case: true,
        noise: &NOISE_LEVELS,
        eq_presets: &PRESETS_REALME,
        features: &[
            InEarDetection,
            GameMode,
            DualConnection,
            WindNoise,
            VocalEnhancement,
            SpatialAudio,
            HighRes,
            DynamicBass,
            AutoAnswer,
        ],
        bass_level: false,
    },
    // deviceConfigs/RealmeBudsAir8.js: `volumeEnhancer: false`, no `dynamicBass`.
    OppoModel {
        product_id: 0x06_6812,
        name: "Buds Air 8",
        brand: Brand::Realme,
        left_right_case: true,
        noise: &NOISE_LEVELS,
        eq_presets: &PRESETS_REALME,
        features: &[
            InEarDetection,
            GameMode,
            DualConnection,
            WindNoise,
            SpatialAudio,
            HighRes,
            AutoAnswer,
        ],
        bass_level: false,
    },
    // deviceConfigs/RealmeBudsWireless3.js
    OppoModel {
        product_id: 0x20_0005,
        name: "Buds Wireless 3",
        brand: Brand::Realme,
        left_right_case: false,
        noise: &NOISE_NO_LEVELS,
        eq_presets: &PRESETS_REALME,
        features: &[GameMode, SpatialAudio, DynamicBass],
        bass_level: true,
    },
    // deviceConfigs/RealmeBudsWireless5ANC.js
    OppoModel {
        product_id: 0x05_1412,
        name: "Buds Wireless 5 ANC",
        brand: Brand::Realme,
        left_right_case: false,
        noise: &NOISE_LEVELS,
        eq_presets: &PRESETS_REALME,
        features: &[
            GameMode,
            DualConnection,
            WindNoise,
            VocalEnhancement,
            SpatialAudio,
            DynamicBass,
            AutoAnswer,
        ],
        bass_level: false,
    },
    // deviceConfigs/OnePlusBuds4.js
    OppoModel {
        product_id: 0x06_5414,
        name: "Buds 4",
        brand: Brand::OnePlus,
        left_right_case: true,
        noise: &NOISE_BUDS4,
        eq_presets: &PRESETS_BUDS4,
        features: &[
            InEarDetection,
            GameMode,
            DualConnection,
            SpatialAudio,
            HighRes,
            DynamicBass,
        ],
        bass_level: true,
    },
];

/// The model with this product id.
#[must_use]
pub fn model_by_product_id(id: u32) -> Option<&'static OppoModel> {
    OPPO_MODELS.iter().find(|m| m.product_id == id)
}

/// The model with this brand and name (the snapshot's `brand` and `model`).
#[must_use]
pub fn model_by_label(brand: Brand, name: &str) -> Option<&'static OppoModel> {
    OPPO_MODELS
        .iter()
        .find(|m| m.brand == brand && m.name == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model(id: u32) -> &'static OppoModel {
        model_by_product_id(id).unwrap()
    }

    fn ids(m: &OppoModel) -> Vec<u8> {
        m.features.iter().map(|f| f.id()).collect()
    }

    // derived-upstream: opoBuds/deviceConfigs/<file>.js `modelId`, c7d169b (RealmeBudsAir7.js:4
    // '064812', RealmeBudsAir7Pro.js '064C12', RealmeBudsAir8.js '066812',
    // RealmeBudsWireless3.js '200005', RealmeBudsWireless5ANC.js '051412', OnePlusBuds4.js
    // '065414').
    #[test]
    fn product_ids_match_upstream() {
        let want = [
            (0x06_4812, Brand::Realme, "Buds Air 7"),
            (0x06_4C12, Brand::Realme, "Buds Air 7 Pro"),
            (0x06_6812, Brand::Realme, "Buds Air 8"),
            (0x20_0005, Brand::Realme, "Buds Wireless 3"),
            (0x05_1412, Brand::Realme, "Buds Wireless 5 ANC"),
            (0x06_5414, Brand::OnePlus, "Buds 4"),
        ];
        assert_eq!(OPPO_MODELS.len(), want.len());
        for (id, brand, name) in want {
            let m = model(id);
            assert_eq!((m.brand, m.name), (brand, name));
        }
        assert!(model_by_product_id(0x12_3456).is_none());
    }

    // derived-upstream: opoBudsConfig.js FEATURE_CONFIG_MAP (:132-143) order and FeatureId
    // (:118-129), RealmeBudsAir7.js / RealmeBudsAir7Pro.js feature flags, c7d169b. Find my phone
    // (0x26) is left out on purpose (owner ruling 3).
    #[test]
    fn air7_features_in_upstream_order() {
        let want = vec![0x04, 0x06, 0x11, 0x1a, 0x09, 0x1b, 0x18, 0x1d, 0x08];
        assert_eq!(ids(model(0x06_4812)), want);
        assert_eq!(ids(model(0x06_4C12)), want);
    }

    // derived-upstream: deviceConfigs/RealmeBudsAir8.js (`volumeEnhancer: false`, no
    // `dynamicBass`), c7d169b.
    #[test]
    fn air8_features() {
        assert_eq!(
            ids(model(0x06_6812)),
            vec![0x04, 0x06, 0x11, 0x1a, 0x1b, 0x18, 0x08]
        );
    }

    // derived-upstream: deviceConfigs/RealmeBudsWireless5ANC.js :52-58, c7d169b.
    #[test]
    fn wireless5_features() {
        assert_eq!(
            ids(model(0x05_1412)),
            vec![0x06, 0x11, 0x1a, 0x09, 0x1b, 0x1d, 0x08]
        );
    }

    // derived-upstream: deviceConfigs/RealmeBudsWireless3.js :33-37, c7d169b.
    #[test]
    fn wireless3_features() {
        assert_eq!(ids(model(0x20_0005)), vec![0x06, 0x1b, 0x1d]);
    }

    // derived-upstream: deviceConfigs/RealmeBudsWireless3.js noiseControl (:19-31), c7d169b.
    #[test]
    fn wireless3_noise_has_no_levels() {
        let m = model(0x20_0005);
        assert_eq!(m.noise.len(), 3);
        let nc = m
            .noise_of(NoiseMode::NoiseCancelling { level: None })
            .unwrap();
        assert_eq!((nc.set, nc.event), (&[0x08][..], &[0x08][..]));
        assert_eq!(m.noise_of(Off).unwrap().set, &[0x01]);
        assert_eq!(m.noise_of(Transparency).unwrap().set, &[0x02]);
    }

    // derived-upstream: deviceConfigs/OnePlusBuds4.js `dynamicBass`, `highResAudio`,
    // `spatialAudio`, `dualConnection`, `lowLatencyMode`, `inEarDetection`, c7d169b.
    #[test]
    fn buds4_features() {
        assert_eq!(
            ids(model(0x06_5414)),
            vec![0x04, 0x06, 0x11, 0x1b, 0x18, 0x1d]
        );
    }

    // derived-upstream: deviceConfigs/RealmeBudsAir7.js noiseControl (:25-55), c7d169b.
    #[test]
    fn air7_noise_bytes() {
        let m = model(0x06_4812);
        let row = |mode| {
            let n = m.noise_of(mode).unwrap();
            (n.set.to_vec(), n.event.to_vec())
        };
        let level = |l| NoiseMode::NoiseCancelling { level: Some(l) };
        assert_eq!(row(Off), (vec![0x01], vec![0x01]));
        assert_eq!(row(Transparency), (vec![0x02], vec![0x02]));
        assert_eq!(row(level(Auto)), (vec![0x20], vec![0x20]));
        assert_eq!(row(level(Low)), (vec![0x04], vec![0x04]));
        assert_eq!(row(level(Mid)), (vec![0x10], vec![0x10]));
        assert_eq!(row(level(High)), (vec![0x08], vec![0x08]));
        assert!(m.noise_of(Adaptive).is_none());
    }

    // derived-upstream: deviceConfigs/OnePlusBuds4.js noiseControl (:26-61), c7d169b.
    #[test]
    fn buds4_noise_bytes() {
        let m = model(0x06_5414);
        let row = |mode| {
            let n = m.noise_of(mode).unwrap();
            (n.set.to_vec(), n.event.to_vec())
        };
        let level = |l| NoiseMode::NoiseCancelling { level: Some(l) };
        assert_eq!(row(Off), (vec![0x01], vec![0x08, 0x00]));
        assert_eq!(row(Transparency), (vec![0x04], vec![0x00, 0x01]));
        assert_eq!(row(level(Auto)), (vec![0x80], vec![0x80, 0x00]));
        assert_eq!(row(level(Low)), (vec![0x40], vec![0x40, 0x00]));
        assert_eq!(row(level(Mid)), (vec![0x20], vec![0x20, 0x00]));
        assert_eq!(row(level(High)), (vec![0x10], vec![0x10, 0x00]));
        assert_eq!(row(Adaptive), (vec![0x00, 0x08], vec![0x00, 0x08]));
    }

    // derived-upstream: deviceConfigs/*.js `eqPreset` and configureWindow.js presetLabels
    // (:314-326: originalSound Balanced, deepBass Deep Bass, serenade Vocal, clearBass Clear
    // Bass, bass Bass), c7d169b.
    #[test]
    fn realme_presets() {
        for id in [0x06_4812, 0x06_4C12, 0x06_6812, 0x20_0005, 0x05_1412] {
            let m = model(id);
            assert_eq!(m.preset_id(OppoEqPreset::Balanced), Some(0));
            assert_eq!(m.preset_id(OppoEqPreset::DeepBass), Some(1));
            assert_eq!(m.preset_id(OppoEqPreset::Vocal), Some(2));
            assert_eq!(m.preset_id(OppoEqPreset::ClearBass), Some(3));
            assert_eq!(m.preset_id(OppoEqPreset::Bass), None);
        }
    }

    #[test]
    fn buds4_presets() {
        let m = model(0x06_5414);
        assert_eq!(m.preset_id(OppoEqPreset::Balanced), Some(0));
        assert_eq!(m.preset_id(OppoEqPreset::Vocal), Some(1));
        assert_eq!(m.preset_id(OppoEqPreset::Bass), Some(2));
        assert_eq!(m.preset_id(OppoEqPreset::DeepBass), None);
        assert_eq!(m.preset_of(2), OppoEqPreset::Bass);
        assert_eq!(m.preset_of(9), OppoEqPreset::Unknown(9));
    }

    // derived-upstream: `dynamicBassOpo: true` in OnePlusBuds4.js:65 and RealmeBudsWireless3.js:37,
    // c7d169b; no other config sets it.
    #[test]
    fn bass_level_models() {
        let with: Vec<u32> = OPPO_MODELS
            .iter()
            .filter(|m| m.bass_level)
            .map(|m| m.product_id)
            .collect();
        assert_eq!(with, vec![0x20_0005, 0x06_5414]);
    }

    // derived-upstream: `batteryLR` and `batteryCase` in each config, c7d169b.
    #[test]
    fn lr_case_models() {
        let with: Vec<&str> = OPPO_MODELS
            .iter()
            .filter(|m| m.left_right_case)
            .map(|m| m.name)
            .collect();
        assert_eq!(
            with,
            vec!["Buds Air 7", "Buds Air 7 Pro", "Buds Air 8", "Buds 4"]
        );
    }

    #[test]
    fn feature_ids_round_trip_and_find_my_phone_is_not_one() {
        for f in Feature::ALL {
            assert_eq!(Feature::from_id(f.id()), Some(f));
        }
        assert_eq!(Feature::from_id(0x26), None);
    }

    #[test]
    fn labels_carry_the_brand() {
        assert_eq!(model(0x06_4812).label(), "Realme Buds Air 7");
        assert_eq!(model(0x06_5414).label(), "OnePlus Buds 4");
        assert_eq!(
            model_by_label(Brand::Realme, "Buds Air 8").map(|m| m.product_id),
            Some(0x06_6812)
        );
        assert!(model_by_label(Brand::OnePlus, "Buds Air 8").is_none());
    }

    #[test]
    fn event_bytes_map_back_to_modes() {
        let m = model(0x06_5414);
        assert_eq!(m.mode_of_event(&[0x00, 0x01]), Some(Transparency));
        assert_eq!(m.mode_of_event(&[0x04]), None);
    }
}
