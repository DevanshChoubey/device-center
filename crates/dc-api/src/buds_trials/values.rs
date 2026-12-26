//! What a trial on earbuds can send, what the device has now, and the words for both.

use dc_core::{Freshness, Reading, Timestamp, WriteState};
use dc_protocol::buds_trial::{BudsTrial, Tried};
use dc_protocol::soundcore::messages::AmbientMode;
use dc_protocol::{edifier, huawei, jabra};

use crate::edifier::EdifierSetting;
use crate::huawei::HuaweiSetting;
use crate::jabra::JabraSetting;
use crate::nothing::{NothingNoise, NothingSetting};
use crate::soundcore::SoundcoreSetting;
use crate::{DeviceSnapshot, Setting};

/// A value of a setting that a trial can change or put back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum BudsValue {
    /// Noise control of a Nothing or CMF model.
    Nothing(NothingNoise),
    /// The noise mode of a Jabra model.
    Jabra(jabra::messages::NoiseMode),
    /// The noise control mode of a Soundcore model.
    Soundcore(AmbientMode),
    /// The equalizer preset of a Huawei model.
    Huawei(huawei::messages::EqPreset),
    /// The equalizer preset of an Edifier model.
    Edifier(edifier::messages::EqPreset),
}

impl BudsValue {
    /// The change that sets it.
    #[must_use]
    pub const fn setting(self) -> Setting {
        match self {
            Self::Nothing(mode) => Setting::Nothing(NothingSetting::NoiseControl(mode)),
            Self::Jabra(mode) => Setting::Jabra(JabraSetting::NoiseMode(mode)),
            Self::Soundcore(mode) => Setting::Soundcore(SoundcoreSetting::Ambient(mode)),
            Self::Huawei(preset) => Setting::Huawei(HuaweiSetting::Equalizer(preset)),
            Self::Edifier(preset) => Setting::Edifier(EdifierSetting::Equalizer(preset)),
        }
    }

    /// It in a word.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Nothing(mode) => match mode {
                NothingNoise::Off => "off",
                NothingNoise::Transparency => "transparency",
                NothingNoise::NoiseCancelling | NothingNoise::AncHigh => "strong",
                NothingNoise::AncMid => "medium",
                NothingNoise::AncLow => "weak",
                NothingNoise::AncAdaptive => "adaptive",
            },
            Self::Jabra(mode) => match mode {
                jabra::messages::NoiseMode::Off => "off",
                jabra::messages::NoiseMode::HearThrough => "HearThrough",
                jabra::messages::NoiseMode::Anc => "noise cancelling",
            },
            Self::Soundcore(mode) => match mode {
                AmbientMode::NoiseCancelling => "noise cancelling",
                AmbientMode::Transparency => "transparency",
                AmbientMode::Normal => "off",
                AmbientMode::Unknown(_) => OTHER,
            },
            Self::Huawei(preset) => huawei_word(preset),
            Self::Edifier(preset) => edifier_word(preset),
        }
    }

    /// Whether it cancels noise.
    const fn cancels(self) -> bool {
        match self {
            Self::Nothing(mode) => !matches!(mode, NothingNoise::Off | NothingNoise::Transparency),
            Self::Jabra(mode) => matches!(mode, jabra::messages::NoiseMode::Anc),
            Self::Soundcore(mode) => matches!(mode, AmbientMode::NoiseCancelling),
            Self::Huawei(_) | Self::Edifier(_) => false,
        }
    }
}

/// What a trial is called and asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BudsTrialWords {
    /// The name of the setting.
    pub title: &'static str,
    /// What the sources leave open.
    pub unsure: &'static str,
    /// What is sent.
    pub change: &'static str,
    /// What the person is asked.
    pub question: &'static str,
    /// What a yes opens.
    pub then: &'static str,
}

/// The words of `trial`.
#[must_use]
pub fn buds_trial_words(trial: BudsTrial) -> BudsTrialWords {
    match trial {
        BudsTrial::WeakerCancelling => BudsTrialWords {
            title: "Weaker noise cancelling",
            unsure: "One project, made with a real pair, says that this model has two weaker strengths of noise cancelling. The \
                     maker's own list has one strength. No second source confirms the weaker ones.",
            change: "Noise cancelling is to go on at the medium strength.",
            question: "Is noise cancelling on now, and weaker than you know it?",
            then: "You can now choose the strength on the page of this device.",
        },
        BudsTrial::NoiseMode => BudsTrialWords {
            title: "Noise control",
            unsure: "Only one project shows how to change noise control on this model, and nobody is known to have seen it work.",
            change: "Noise cancelling is to go on.",
            question: "Is noise cancelling on now?",
            then: "You can now change noise control on the page of this device.",
        },
        BudsTrial::Equalizer => BudsTrialWords {
            title: "Equalizer",
            unsure: "Only one project shows how to choose the equalizer presets of this model. No second source confirms it.",
            change: "Another of the device's own presets is to be chosen. Turn the volume down first: another equalizer preset can sound \
                     louder. Then play some music, so that you can hear it.",
            question: "Does your music sound different now?",
            then: "You can now choose a preset on the page of this device.",
        },
    }
}

/// Every value that a yes opens, in the order to show them.
pub(super) fn every(tried: &Tried) -> Vec<BudsValue> {
    use huawei::messages::EqPreset as Huawei;
    use jabra::messages::NoiseMode as Jabra;
    match tried.trial {
        BudsTrial::WeakerCancelling => [
            NothingNoise::NoiseCancelling,
            NothingNoise::AncMid,
            NothingNoise::AncLow,
            NothingNoise::Transparency,
            NothingNoise::Off,
        ]
        .map(BudsValue::Nothing)
        .to_vec(),
        BudsTrial::NoiseMode if tried.model.starts_with("Jabra") => {
            [Jabra::Anc, Jabra::Off].map(BudsValue::Jabra).to_vec()
        }
        BudsTrial::NoiseMode => [
            AmbientMode::NoiseCancelling,
            AmbientMode::Transparency,
            AmbientMode::Normal,
        ]
        .map(BudsValue::Soundcore)
        .to_vec(),
        BudsTrial::Equalizer if tried.model.starts_with("HUAWEI") => {
            [Huawei::Default, Huawei::Bass, Huawei::Treble, Huawei::Voice]
                .map(BudsValue::Huawei)
                .to_vec()
        }
        BudsTrial::Equalizer => {
            let row = edifier::catalog::row(tried.model, true);
            let presets = row.and_then(|m| m.protocol.equalizer);
            let presets = presets.map_or(&[][..], |c| c.settable);
            presets.iter().copied().map(BudsValue::Edifier).collect()
        }
    }
}

/// The values a trial can send, as in [`Tried::sends`]: the first one that the device does not have already. No preset that boosts
/// bass or treble, which could be louder.
pub(super) fn ways(tried: &Tried) -> Vec<BudsValue> {
    use edifier::messages::EqPreset as Edifier;
    use huawei::messages::EqPreset as Huawei;
    match tried.trial {
        BudsTrial::WeakerCancelling => [NothingNoise::AncMid, NothingNoise::AncLow]
            .map(BudsValue::Nothing)
            .to_vec(),
        BudsTrial::NoiseMode => every(tried).into_iter().take(1).collect(),
        BudsTrial::Equalizer if tried.model.starts_with("HUAWEI") => {
            [Huawei::Voice, Huawei::Default]
                .map(BudsValue::Huawei)
                .to_vec()
        }
        BudsTrial::Equalizer => [Edifier::Classical, Edifier::Classic]
            .map(BudsValue::Edifier)
            .to_vec(),
    }
}

/// Why a trial of noise control does not start from `old`: it only ever makes it quieter (the owner's rule for trials: never louder
/// than before).
pub(super) const fn not_from(old: BudsValue) -> Option<&'static str> {
    if !old.cancels() {
        return None;
    }
    Some(match old {
        // This app changes noise control of the CMF Buds itself.
        BudsValue::Nothing(_) => {
            "noise cancelling is on already. Turn it off first, then try again: a trial only ever makes it quieter. Nothing was sent"
        }
        BudsValue::Jabra(_)
        | BudsValue::Soundcore(_)
        | BudsValue::Huawei(_)
        | BudsValue::Edifier(_) => {
            "noise cancelling is on already. Turn it off on the earbuds first, then try again: a trial only ever makes it quieter. \
             Nothing was sent"
        }
    })
}

/// What the device said it has, and when. `None` while it is not known, or not a value that can be set again.
pub(super) fn now(tried: &Tried, s: &DeviceSnapshot) -> Option<(BudsValue, Timestamp)> {
    let every = every(tried);
    let of = match tried.trial {
        BudsTrial::WeakerCancelling => {
            let noise = &s.nothing.as_ref()?.noise_control;
            said(noise, BudsValue::Nothing)
        }
        BudsTrial::NoiseMode => match (&s.jabra, &s.soundcore) {
            (Some(j), _) => said(&j.noise_mode, BudsValue::Jabra),
            (None, Some(c)) => said(&c.ambient, BudsValue::Soundcore),
            (None, None) => None,
        },
        BudsTrial::Equalizer => match (&s.huawei, &s.edifier) {
            (Some(h), _) => said(&h.eq_preset, BudsValue::Huawei),
            (None, Some(e)) => said(&e.equalizer, BudsValue::Edifier),
            (None, None) => None,
        },
    };
    of.filter(|(value, _)| every.contains(value))
}

fn said<T: Copy>(
    reading: &Reading<WriteState<T>>,
    value_of: impl Fn(T) -> BudsValue,
) -> Option<(BudsValue, Timestamp)> {
    let Reading::Value { value, freshness } = reading else {
        return None;
    };
    let at = match freshness {
        Freshness::Live { received_at } => *received_at,
        Freshness::Snapshot { read_at } => *read_at,
        Freshness::Stale { .. } => return None,
    };
    Some((value_of(*value.shown()), at))
}

const OTHER: &str = "another value";

const fn huawei_word(preset: huawei::messages::EqPreset) -> &'static str {
    use huawei::messages::EqPreset;
    match preset {
        EqPreset::Default => "default",
        EqPreset::Bass => "bass",
        EqPreset::Treble => "treble",
        EqPreset::Voice => "voices",
        EqPreset::Sport => "sport",
        EqPreset::Movie => "films",
        EqPreset::Game => "games",
        EqPreset::Podcast => "podcasts",
        EqPreset::Adaptive => "adaptive",
        EqPreset::Unknown(_) => OTHER,
    }
}

const fn edifier_word(preset: edifier::messages::EqPreset) -> &'static str {
    use edifier::messages::EqPreset;
    match preset {
        EqPreset::Classic => "classic",
        EqPreset::Pop => "pop",
        EqPreset::Classical => "classical",
        EqPreset::Rock => "rock",
        EqPreset::Dynamic => "dynamic",
        EqPreset::Vocal => "vocals",
        EqPreset::Bass => "bass",
        EqPreset::Treble => "treble",
        EqPreset::Custom => "your own",
    }
}
