//! What a Bose model's settings page can offer, from the tables the session refuses by, so a front
//! end neither copies a model list nor reads a reason text (rules A10, C5).
//!
//! Nothing here looks at the link: whether a value is current is in its [`dc_core::Reading`].

use dc_protocol::bose::guard::{read_off, write_off};
use dc_protocol::bose::messages::{Language, VoicePrompts, function as f};
use dc_protocol::bose::models::{BOSE_MODELS, BoseModel};

use crate::DeviceSnapshot;
use crate::bose_snapshot::{AudioMode, BoseSetting, Has, audio_mode};

/// One reading of [`crate::bose::BoseReadings`] that has a setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoseFeature {
    /// Active noise reduction.
    Anr,
    /// Noise-cancelling level and switch.
    NoiseCancelling,
    /// The audio mode.
    AudioMode,
    /// The equalizer.
    Eq,
    /// Spatial audio.
    Spatial,
    /// Multipoint.
    Multipoint,
    /// Sidetone.
    Sidetone,
    /// Auto answer.
    AutoAnswer,
    /// Auto pause.
    AutoPause,
    /// Auto transparency.
    AutoTransparency,
    /// Voice prompts.
    VoicePrompts,
    /// Auto power off.
    AutoPowerOff,
}

/// What this app does with a feature on one model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoseSupport {
    /// The model does not have it, or it is not even read there (the wire guard's `OFF` list).
    Absent,
    /// It is read and never changed, for this reason.
    ReadOnly(&'static str),
    /// It is read and can be changed.
    Changeable,
}

impl BoseFeature {
    /// The function that reads and changes it.
    pub(crate) const fn function(self) -> u16 {
        match self {
            Self::Anr => f::ANR,
            Self::NoiseCancelling => f::CNC,
            Self::AudioMode => f::AUDIO_MODE_CURRENT,
            Self::Eq => f::EQ,
            Self::Spatial => f::SPATIAL,
            Self::Multipoint => f::DUAL_CONNECTION,
            Self::Sidetone => f::SIDETONE,
            Self::AutoAnswer => f::AUTO_ANSWER,
            Self::AutoPause => f::AUTO_PAUSE,
            Self::AutoTransparency => f::AUTO_TRANSPARENCY,
            Self::VoicePrompts => f::VOICE_PROMPTS,
            Self::AutoPowerOff => f::AUTO_POWER_OFF,
        }
    }

    const fn on(self, has: Has) -> bool {
        match self {
            Self::Anr => has.anr,
            Self::NoiseCancelling => has.noise_cancelling,
            Self::AudioMode => has.audio_mode,
            Self::Eq => has.eq,
            Self::Spatial => has.spatial,
            Self::Multipoint => has.multipoint,
            Self::Sidetone => has.sidetone,
            Self::AutoAnswer => has.auto_answer,
            Self::AutoPause => has.auto_pause,
            Self::AutoTransparency => has.auto_transparency,
            Self::VoicePrompts => has.voice_prompts,
            Self::AutoPowerOff => has.auto_power_off,
        }
    }
}

impl BoseSetting {
    /// The feature this setting changes.
    #[must_use]
    pub const fn feature(self) -> BoseFeature {
        match self {
            Self::Anr(_) => BoseFeature::Anr,
            Self::NoiseCancelling { .. } => BoseFeature::NoiseCancelling,
            Self::AudioMode(_) => BoseFeature::AudioMode,
            Self::Eq(_) => BoseFeature::Eq,
            Self::Spatial(_) => BoseFeature::Spatial,
            Self::Multipoint(_) => BoseFeature::Multipoint,
            Self::Sidetone(_) => BoseFeature::Sidetone,
            Self::AutoAnswer(_) => BoseFeature::AutoAnswer,
            Self::AutoPause(_) => BoseFeature::AutoPause,
            Self::AutoTransparency(_) => BoseFeature::AutoTransparency,
            Self::VoicePrompts { .. } => BoseFeature::VoicePrompts,
            Self::AutoPowerOff(_) => BoseFeature::AutoPowerOff,
        }
    }
}

fn model_of(s: &DeviceSnapshot) -> Option<&'static BoseModel> {
    s.bose.as_ref()?;
    let name = s.model?;
    BOSE_MODELS.iter().find(|m| m.name == name)
}

/// What this app does with `feature` on the model of `s`, by the capability table and the wire
/// guard the session refuses by. [`BoseSupport::Absent`] for a device that is not a Bose one.
#[must_use]
pub fn bose_support(s: &DeviceSnapshot, feature: BoseFeature) -> BoseSupport {
    let Some(model) = model_of(s) else {
        return BoseSupport::Absent;
    };
    let function = feature.function();
    if !feature.on(Has::of(model)) || read_off(model, function).is_some() {
        return BoseSupport::Absent;
    }
    write_off(model, function).map_or(BoseSupport::Changeable, BoseSupport::ReadOnly)
}

/// The named audio modes of the model, in the device's order. The other mode slots are the user's
/// own: their names are not read, nor which of them exist, so none is offered.
#[must_use]
pub fn bose_named_modes(s: &DeviceSnapshot) -> Vec<AudioMode> {
    let Some(model) = model_of(s) else {
        return Vec::new();
    };
    model
        .caps
        .audio_modes
        .map(|m| {
            m.presets
                .iter()
                .map(|p| audio_mode(model, p.index))
                .collect()
        })
        .unwrap_or_default()
}

/// The auto-power-off times the model accepts, in minutes (0 is never).
#[must_use]
pub fn bose_auto_power_off_minutes(s: &DeviceSnapshot) -> &'static [u8] {
    model_of(s)
        .and_then(|m| m.caps.auto_power_off)
        .unwrap_or_default()
}

/// The languages the device says it has, in the order of its own codes: the ones a change is
/// accepted for. A language it lists that this app cannot name is left out.
#[must_use]
pub fn bose_languages(prompts: &VoicePrompts) -> Vec<Language> {
    Language::all()
        .iter()
        .copied()
        .filter(|l| language_listed(*l, prompts.supported))
        .collect()
}

/// Whether the device's list of languages (bit n for language code n) has `language`.
pub(crate) fn language_listed(language: Language, supported: u32) -> bool {
    1_u32
        .checked_shl(u32::from(language.code()))
        .is_some_and(|bit| supported & bit != 0)
}

#[cfg(test)]
mod tests {
    use dc_core::DeviceId;
    use dc_core::ReadError;

    use super::*;
    use crate::bose_snapshot::bose_unreadable;

    fn snapshot(name: &str) -> DeviceSnapshot {
        let model = BOSE_MODELS.iter().find(|m| m.name == name).unwrap();
        let mut s = DeviceSnapshot::not_connected(
            DeviceId::from_bytes([1; 16]),
            None,
            Some(model.name),
            Some(model.class),
        );
        bose_unreadable(&mut s, model, &ReadError::NotConnected);
        s
    }

    const FEATURES: [BoseFeature; 12] = [
        BoseFeature::Anr,
        BoseFeature::NoiseCancelling,
        BoseFeature::AudioMode,
        BoseFeature::Eq,
        BoseFeature::Spatial,
        BoseFeature::Multipoint,
        BoseFeature::Sidetone,
        BoseFeature::AutoAnswer,
        BoseFeature::AutoPause,
        BoseFeature::AutoTransparency,
        BoseFeature::VoicePrompts,
        BoseFeature::AutoPowerOff,
    ];

    fn changeable(name: &str) -> Vec<BoseFeature> {
        let s = snapshot(name);
        FEATURES
            .into_iter()
            .filter(|f| bose_support(&s, *f) == BoseSupport::Changeable)
            .collect()
    }

    // provenance: derived-upstream: deviceConfigs/QC35.js, QC35SE.js and QCUltraEarbuds.js (the keys
    // not commented out), BudsLink c7d169b; less the QC35 family's multipoint and the Ultra Earbuds'
    // noise cancelling level, which docs/bose-id-audit.md ("Off") turns off.
    #[test]
    fn each_model_offers_what_its_table_and_the_guard_allow() {
        use BoseFeature as F;
        assert_eq!(
            changeable("QuietComfort 35"),
            [F::Anr, F::VoicePrompts, F::AutoPowerOff]
        );
        assert_eq!(
            changeable("QuietComfort 35 II"),
            [F::Anr, F::Sidetone, F::VoicePrompts, F::AutoPowerOff]
        );
        assert_eq!(
            changeable("QuietComfort Ultra Earbuds"),
            [
                F::AudioMode,
                F::Eq,
                F::Spatial,
                F::Multipoint,
                F::Sidetone,
                F::AutoAnswer,
                F::AutoPause,
                F::AutoTransparency,
                F::VoicePrompts,
            ]
        );
        for name in [
            "QuietComfort Earbuds II",
            "QuietComfort Ultra Earbuds (2nd Gen)",
            "QuietComfort Ultra Headphones",
            "QuietComfort Ultra Headphones (2nd Gen)",
        ] {
            assert_eq!(changeable(name), [], "{name}");
        }
    }

    // provenance: derived-doc: docs/bose-id-audit.md, "Off": 0x0105 is read and not written on the
    // Ultra Earbuds; 0x010A is not read on the QC35 family.
    #[test]
    fn the_guard_s_off_list_is_read_only_or_absent() {
        assert!(matches!(
            bose_support(
                &snapshot("QuietComfort Ultra Earbuds"),
                BoseFeature::NoiseCancelling
            ),
            BoseSupport::ReadOnly(_)
        ));
        assert_eq!(
            bose_support(&snapshot("QuietComfort 35 II"), BoseFeature::Multipoint),
            BoseSupport::Absent
        );
    }

    // provenance: derived-upstream: QCUltraEarbuds.js audioModes.presets, QC35.js
    // automaticPowerOffTimer, BudsLink c7d169b.
    #[test]
    fn modes_and_times_come_from_the_model_table() {
        let ultra = snapshot("QuietComfort Ultra Earbuds");
        let modes: Vec<_> = bose_named_modes(&ultra)
            .into_iter()
            .map(|m| (m.index, m.name))
            .collect();
        assert_eq!(
            modes,
            [
                (0, Some("Quiet")),
                (1, Some("Aware")),
                (2, Some("Immersion"))
            ]
        );
        assert_eq!(bose_auto_power_off_minutes(&ultra), [0_u8; 0]);
        let old = snapshot("QuietComfort 35");
        assert_eq!(bose_named_modes(&old), []);
        assert_eq!(bose_auto_power_off_minutes(&old), [0, 5, 20, 40, 60, 180]);
    }

    // provenance: derived-upstream: boseBudsConfig.js VoicePrompt :103-127 (0 English UK, 1 English
    // US, 4 German), BudsLink c7d169b; bit 31 is no language this app names.
    #[test]
    fn languages_are_the_ones_the_device_lists() {
        let prompts = VoicePrompts {
            enabled: true,
            language: Language::EnglishUs,
            supported: 0x8000_0013,
            battery_announce: None,
        };
        assert_eq!(
            bose_languages(&prompts),
            [Language::EnglishUk, Language::EnglishUs, Language::German]
        );
    }

    // provenance: derived-doc: rule A10 (a device of another brand has no Bose table).
    #[test]
    fn another_brand_has_no_bose_feature() {
        let mut s = snapshot("QuietComfort 35");
        s.bose = None;
        assert_eq!(bose_support(&s, BoseFeature::Anr), BoseSupport::Absent);
        assert_eq!(bose_auto_power_off_minutes(&s), [0_u8; 0]);
    }
}
