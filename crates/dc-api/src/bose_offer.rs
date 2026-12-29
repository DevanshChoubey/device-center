//! What a Bose model's settings page can offer, from the tables the session refuses by, so a front
//! end neither copies a model list nor reads a reason text (rules A10, C5).
//!
//! Nothing here looks at the link: whether a value is current is in its [`dc_core::Reading`].

use dc_core::{Freshness, Reading, Timestamp};
use dc_protocol::bose::guard::{cnc_switch_off, prompts_go_by_the_device, read_off, write_off};
use dc_protocol::bose::messages::{Language, VoicePrompts, function as f};
use dc_protocol::bose::models::{BOSE_MODELS, BoseModel, BoseModelId};
use dc_protocol::bose::own::Own;

use crate::DeviceSnapshot;
use crate::bose_snapshot::{AudioMode, BoseSetting, Has, audio_mode};
use crate::session::bose::values::eq_not_pushed;

/// One reading of [`crate::bose::BoseReadings`] that has a setting, or the part of one that a model
/// can take without the other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoseFeature {
    /// Active noise reduction.
    Anr,
    /// The noise-cancelling level.
    NoiseCancelling,
    /// Noise cancelling on or off, the other part of the same reading.
    NoiseCancellingSwitch,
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
    /// One of the switches the device answered for.
    Own(Own),
    /// What a button does.
    Shortcut,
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
    /// Every feature that the table of models has.
    pub const ALL: [Self; 13] = [
        Self::Anr,
        Self::NoiseCancelling,
        Self::NoiseCancellingSwitch,
        Self::AudioMode,
        Self::Eq,
        Self::Spatial,
        Self::Multipoint,
        Self::Sidetone,
        Self::AutoAnswer,
        Self::AutoPause,
        Self::AutoTransparency,
        Self::VoicePrompts,
        Self::AutoPowerOff,
    ];

    /// The function that reads and changes it.
    pub(crate) const fn function(self) -> u16 {
        match self {
            Self::Anr => f::ANR,
            Self::NoiseCancelling | Self::NoiseCancellingSwitch => f::CNC,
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
            Self::Own(own) => own.function(),
            Self::Shortcut => f::BUTTONS,
        }
    }

    const fn on(self, has: Has) -> bool {
        match self {
            Self::Anr => has.anr,
            Self::NoiseCancelling | Self::NoiseCancellingSwitch => has.noise_cancelling,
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
            // The device says it, not the table.
            Self::Own(_) | Self::Shortcut => false,
        }
    }
}

impl BoseSetting {
    /// The feature this setting changes. One that gives both the noise-cancelling level and the
    /// switch is the switch's: a model that takes the switch takes the level.
    #[must_use]
    pub const fn feature(self) -> BoseFeature {
        match self {
            Self::Anr(_) => BoseFeature::Anr,
            Self::NoiseCancelling {
                enabled: Some(_), ..
            } => BoseFeature::NoiseCancellingSwitch,
            Self::NoiseCancelling { enabled: None, .. } => BoseFeature::NoiseCancelling,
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
            Self::Own(own, _) => BoseFeature::Own(own),
            Self::Shortcut(..) => BoseFeature::Shortcut,
        }
    }
}

/// Why `feature` is not changed on `model`, by the wire guard. The one lookup behind
/// [`bose_support`], [`bose_change_off`] and the session's own refusal.
pub(crate) fn change_off(model: &BoseModel, feature: BoseFeature) -> Option<&'static str> {
    write_off(model, feature.function()).or_else(|| match feature {
        BoseFeature::NoiseCancellingSwitch => model.caps.cnc().and_then(|_| cnc_switch_off(model)),
        BoseFeature::Anr
        | BoseFeature::NoiseCancelling
        | BoseFeature::AudioMode
        | BoseFeature::Eq
        | BoseFeature::Spatial
        | BoseFeature::Multipoint
        | BoseFeature::Sidetone
        | BoseFeature::AutoAnswer
        | BoseFeature::AutoPause
        | BoseFeature::AutoTransparency
        | BoseFeature::VoicePrompts
        | BoseFeature::AutoPowerOff
        | BoseFeature::Own(_)
        | BoseFeature::Shortcut => None,
    })
}

fn support(model: &BoseModel, feature: BoseFeature) -> BoseSupport {
    if !feature.on(Has::of(model)) || read_off(model, feature.function()).is_some() {
        return BoseSupport::Absent;
    }
    change_off(model, feature).map_or(BoseSupport::Changeable, BoseSupport::ReadOnly)
}

/// Whether the model has any setting this app can change.
pub(crate) fn has_settings(model: &BoseModel) -> bool {
    BoseFeature::ALL
        .into_iter()
        .any(|feature| support(model, feature) == BoseSupport::Changeable)
}

/// Why this app only shows a setting, and does not change it, on the Bose model with this name
/// ([`DeviceSnapshot::model`]). `None` when nothing turns the change off there.
///
/// The value of `setting` does not matter, but which parts of [`BoseSetting::NoiseCancelling`] are
/// given does: a model can take a level and not the switch (`enabled`).
#[must_use]
pub fn bose_change_off(model: &str, setting: BoseSetting) -> Option<&'static str> {
    BOSE_MODELS
        .iter()
        .find(|m| m.name == model)
        .and_then(|m| change_off(m, setting.feature()))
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
    model_of(s).map_or(BoseSupport::Absent, |model| support(model, feature))
}

/// What a front end says before it turns "two devices at once" off.
const TWO_OFF: &str = "It disconnects the other device, and that can be this computer.";
/// The same on the headphones where it happened.
// derived-doc: Jaisalrathi1829/Void-Controller ed40f91 `docs/protocol-notes.md` L983 (a real 4075), read 2026-12-25.
const TWO_OFF_4075: &str = "It disconnects the other device, and that can be this computer: with one owner's pair of \
    this model, the computer that had asked was cut off after the headphones answered.";

/// What to tell and ask the person before `setting` is sent to `s`: the effect of turning "two devices at once"
/// off, a sensitive action (rule A4). `None` for every other change, and where the model does not take this one, so
/// that nobody is asked about a change that is refused anyway.
#[must_use]
pub fn bose_asks_first(s: &DeviceSnapshot, setting: BoseSetting) -> Option<&'static str> {
    match setting {
        BoseSetting::Multipoint(false) => {}
        BoseSetting::Multipoint(true)
        | BoseSetting::Anr(_)
        | BoseSetting::NoiseCancelling { .. }
        | BoseSetting::AudioMode(_)
        | BoseSetting::Eq(_)
        | BoseSetting::Spatial(_)
        | BoseSetting::Sidetone(_)
        | BoseSetting::AutoAnswer(_)
        | BoseSetting::AutoPause(_)
        | BoseSetting::AutoTransparency(_)
        | BoseSetting::VoicePrompts { .. }
        | BoseSetting::AutoPowerOff(_)
        | BoseSetting::Own(..)
        | BoseSetting::Shortcut(..) => return None,
    }
    let model = model_of(s)?;
    (support(model, BoseFeature::Multipoint) == BoseSupport::Changeable).then_some(
        if model.id == BoseModelId::QcHeadphones {
            TWO_OFF_4075
        } else {
            TWO_OFF
        },
    )
}

/// Whether the model reports whether its earbuds are in the ear. On one that does not, nothing is
/// known about it, so a front end draws no such row.
#[must_use]
pub fn bose_reports_in_ear(s: &DeviceSnapshot) -> bool {
    model_of(s).is_some_and(|m| Has::of(m).in_ear && read_off(m, f::IN_EAR).is_none())
}

/// When the equalizer was read, on a model that does not report a change made in another app: its
/// value may have changed since. `None` on the others, and while there is no value.
#[must_use]
pub fn bose_eq_read_at(s: &DeviceSnapshot) -> Option<Timestamp> {
    if !eq_not_pushed(model_of(s)?) {
        return None;
    }
    match &s.bose.as_ref()?.eq {
        Reading::Value { freshness, .. } => Some(match *freshness {
            Freshness::Live { received_at } => received_at,
            Freshness::Snapshot { read_at } => read_at,
            Freshness::Stale { since } => since,
        }),
        Reading::Unsupported { .. } | Reading::Error(_) => None,
    }
}

/// The highest noise-cancelling level of the model (the lowest is 0, the least cancelling); `None`
/// on a model without a level.
#[must_use]
pub fn bose_highest_noise_cancelling_level(s: &DeviceSnapshot) -> Option<u8> {
    model_of(s)?.caps.cnc().map(|range| range.max)
}

/// The audio modes to offer: the model's named ones ([`bose_named_modes`]) or, on a model whose
/// modes no source names, each of them by its number.
#[must_use]
pub fn bose_offered_modes(s: &DeviceSnapshot) -> Vec<AudioMode> {
    let named = bose_named_modes(s);
    if !named.is_empty() {
        return named;
    }
    model_of(s)
        .and_then(|model| Some((model, model.caps.audio_modes?)))
        .map_or_else(Vec::new, |(model, modes)| {
            (0..modes.total_modes)
                .map(|i| audio_mode(model, i))
                .collect()
        })
}

/// The named audio modes of the model, in the device's order. The other mode slots are the user's
/// own: their names are not read, nor which of them exist, so none is offered.
#[must_use]
pub fn bose_named_modes(s: &DeviceSnapshot) -> Vec<AudioMode> {
    let Some(model) = model_of(s) else {
        return Vec::new();
    };
    model.caps.audio_modes.map_or_else(Vec::new, |m| {
        m.presets
            .iter()
            .map(|p| audio_mode(model, p.index))
            .collect()
    })
}

/// The auto-power-off times the model accepts, in minutes (0 is never).
#[must_use]
pub fn bose_auto_power_off_minutes(s: &DeviceSnapshot) -> &'static [u8] {
    model_of(s)
        .and_then(|m| m.caps.auto_power_off)
        .unwrap_or_default()
}

/// Why the voice prompts cannot be switched on and off on `model`, by what the device said in `prompts`.
pub(crate) fn prompt_switch_off(model: &BoseModel, prompts: &VoicePrompts) -> Option<&'static str> {
    (prompts_go_by_the_device(model.id) && !prompts.may_switch)
        .then_some("this model does not let its voice prompts be switched on or off")
}

/// The same for a front end; `None` while there is no value.
#[must_use]
pub fn bose_prompt_switch_off(s: &DeviceSnapshot) -> Option<&'static str> {
    let prompts = s.bose.as_ref()?.voice_prompts.value()?.shown();
    prompt_switch_off(model_of(s)?, prompts)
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

    // The coordinator's ruling of 2026-12-25 (rule A4): asked on every model that takes the change, before it is sent;
    // on the 4075 with what happened to an owner. provenance: derived-doc, at `TWO_OFF_4075`.
    #[test]
    fn turning_two_devices_off_is_asked_first_on_every_model_that_takes_it() {
        let mut asked = Vec::new();
        for model in &BOSE_MODELS {
            let s = snapshot(model.name);
            assert_eq!(bose_asks_first(&s, BoseSetting::Multipoint(true)), None);
            assert_eq!(bose_asks_first(&s, BoseSetting::AutoAnswer(false)), None);
            let effect = bose_asks_first(&s, BoseSetting::Multipoint(false));
            let takes = bose_support(&s, BoseFeature::Multipoint) == BoseSupport::Changeable;
            assert_eq!(effect.is_some(), takes, "{}", model.name);
            let Some(effect) = effect else { continue };
            assert!(effect.contains("disconnects the other device, and that can be this computer"));
            assert_eq!(
                effect.contains(
                    "the computer that had asked was cut off after the headphones answered"
                ),
                model.product_id == 0x4075,
                "{}",
                model.name
            );
            asked.push(model.product_id);
        }
        assert!(
            asked.contains(&0x4039) && asked.contains(&0x4075),
            "{asked:x?}"
        );
    }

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

    fn changeable(name: &str) -> Vec<BoseFeature> {
        let s = snapshot(name);
        BoseFeature::ALL
            .into_iter()
            .filter(|f| bose_support(&s, *f) == BoseSupport::Changeable)
            .collect()
    }

    // provenance: derived-upstream: deviceConfigs/QC35.js, QC35SE.js and QCUltraEarbuds.js (the keys
    // not commented out), BudsLink c7d169b; less the QC35 family's multipoint and the Ultra Earbuds'
    // noise cancelling level, multipoint, sidetone and voice prompts, which docs/bose-id-audit.md ("Off") turns off. The
    // other models are derived-doc: the same file, "Models" (what was changed, and by whom), less
    // "Off"; its sources are bose-rfcomm bb97860, bosectl 67386bf, libreqc df25b2d, xinutec/volume
    // db0bd5a and mzbali/quietcontrol cc9abc7, read 2026-12-21.
    #[expect(clippy::too_many_lines, reason = "one row per model")]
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
                F::Sidetone,
                F::AutoAnswer,
                F::AutoPause,
                F::AutoTransparency,
                F::VoicePrompts,
            ]
        );
        assert_eq!(
            changeable("QuietComfort Ultra Headphones"),
            [
                F::AudioMode,
                F::Eq,
                F::Spatial,
                F::Multipoint,
                F::Sidetone,
                F::AutoAnswer,
                F::AutoPause,
                F::VoicePrompts,
                F::AutoPowerOff,
            ]
        );
        assert_eq!(
            changeable("QuietComfort Ultra Headphones (2nd Gen)"),
            [
                F::AudioMode,
                F::Eq,
                F::Multipoint,
                F::Sidetone,
                F::AutoAnswer,
                F::AutoPause,
            ]
        );
        assert_eq!(
            changeable("QuietComfort Ultra Earbuds (2nd Gen)"),
            [
                F::AudioMode,
                F::Eq,
                F::Sidetone,
                F::AutoAnswer,
                F::AutoPause,
                F::VoicePrompts
            ]
        );
        assert_eq!(
            changeable("Noise Cancelling Headphones 700"),
            [
                F::NoiseCancelling,
                F::NoiseCancellingSwitch,
                F::Eq,
                F::Sidetone,
                F::AutoPowerOff
            ]
        );
        assert_eq!(
            changeable("QuietComfort 45"),
            [F::AudioMode, F::Eq, F::Multipoint, F::Sidetone]
        );
        assert_eq!(
            changeable("QuietComfort Headphones"),
            [F::AudioMode, F::Eq, F::Multipoint, F::Sidetone]
        );
        assert_eq!(
            changeable("QuietComfort Earbuds"),
            [
                F::NoiseCancelling,
                F::AudioMode,
                F::Eq,
                F::Sidetone,
                F::VoicePrompts
            ]
        );
        assert_eq!(
            changeable("Ultra Open Earbuds"),
            [F::AudioMode, F::Eq, F::VoicePrompts]
        );
        // Since 2026-12-28, by the vendor's app (`dc_protocol::bose::guard::RESTS_ON`).
        assert_eq!(
            changeable("QuietComfort Earbuds II"),
            [
                F::Eq,
                F::Sidetone,
                F::AutoAnswer,
                F::AutoPause,
                F::AutoTransparency,
                F::VoicePrompts
            ]
        );
        assert_eq!(changeable("Sport Earbuds"), [F::Eq, F::VoicePrompts]);
        // Since 2026-12-25; the sources are at the rows of `dc_protocol::bose::models`.
        assert_eq!(
            changeable("QuietComfort Headphones (2nd Gen)"),
            [F::AudioMode, F::Eq, F::Sidetone]
        );
        for name in [
            "Sport Open Earbuds",
            "Ultra Open Earbuds (2nd Gen)",
            "Sport Open Earbuds (2025)",
            "SoundSport",
            "SoundSport Pulse",
            "QuietControl 30",
            "SoundSport Free",
        ] {
            assert_eq!(changeable(name), [], "{name}");
        }
    }

    // provenance: derived-doc: rule A10: what a front end is told, what the session refuses and
    // whether a model has settings at all are one answer, on every model.
    #[test]
    fn the_page_and_the_session_get_the_same_answer() {
        let (level, on) = (Some(1), Some(true));
        let cases = [
            (None, level, BoseFeature::NoiseCancelling),
            (on, None, BoseFeature::NoiseCancellingSwitch),
            (on, level, BoseFeature::NoiseCancellingSwitch),
        ];
        for model in &BOSE_MODELS {
            let s = snapshot(model.name);
            for (enabled, level, feature) in cases {
                let setting = BoseSetting::NoiseCancelling { level, enabled };
                assert_eq!(setting.feature(), feature);
                let told = bose_change_off(model.name, setting);
                match bose_support(&s, feature) {
                    BoseSupport::Absent => {}
                    BoseSupport::ReadOnly(reason) => assert_eq!(told, Some(reason)),
                    BoseSupport::Changeable => assert_eq!(told, None, "{}", model.name),
                }
            }
            assert_eq!(has_settings(model), !changeable(model.name).is_empty());
        }
    }

    // provenance: derived-doc: docs/bose-id-audit.md, "Models" (NC 700 and QC Earbuds of 2020: 0 to
    // 10; the names of the Ultra Open Earbuds' two modes are in no source).
    #[test]
    fn levels_and_unnamed_modes_come_from_the_model_table() {
        let highest = |name| bose_highest_noise_cancelling_level(&snapshot(name));
        assert_eq!(highest("Noise Cancelling Headphones 700"), Some(10));
        assert_eq!(highest("QuietComfort Earbuds"), Some(10));
        assert_eq!(highest("Ultra Open Earbuds"), None);
        let modes = |name| {
            bose_offered_modes(&snapshot(name))
                .into_iter()
                .map(|m| (m.index, m.name))
                .collect::<Vec<_>>()
        };
        assert_eq!(modes("Ultra Open Earbuds"), [(0, None), (1, None)]);
        assert_eq!(
            modes("QuietComfort 45"),
            [(0, Some("Quiet")), (1, Some("Aware"))]
        );
        assert_eq!(modes("Noise Cancelling Headphones 700"), []);
    }

    // provenance: derived-doc: docs/bose-id-audit.md, "Off" (0x0209) and "Found": only the Ultra
    // Earbuds are read for in-ear; the QuietComfort Headphones do not push an equalizer change.
    #[test]
    fn what_a_model_does_not_report_is_told() {
        assert!(bose_reports_in_ear(&snapshot("QuietComfort Ultra Earbuds")));
        for name in [
            "QuietComfort Earbuds II",
            "QuietComfort Ultra Earbuds (2nd Gen)",
            "QuietComfort Earbuds",
            "Sport Earbuds",
            "Ultra Open Earbuds",
            "QuietComfort 45",
        ] {
            assert!(!bose_reports_in_ear(&snapshot(name)), "{name}");
        }
        let read_at = Timestamp::from_millis(5);
        let read = |name| {
            let mut s = snapshot(name);
            s.bose.as_mut().unwrap().eq = Reading::Value {
                value: dc_core::WriteState::Confirmed(Vec::new()),
                freshness: Freshness::Snapshot { read_at },
            };
            bose_eq_read_at(&s)
        };
        assert_eq!(read("QuietComfort Headphones"), Some(read_at));
        assert_eq!(read("QuietComfort Ultra Headphones"), None);
        assert_eq!(bose_eq_read_at(&snapshot("QuietComfort Headphones")), None);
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
            may_switch: false,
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
