//! The Bose part of a device snapshot: the readings only Bose devices have, the settings a front
//! end can ask for, and how a Bose device's snapshot is filled when no session reads it.
//!
//! Battery, parts and firmware of a Bose device live in the generic [`DeviceSnapshot`] fields,
//! so there is no second battery anywhere. Every Sony-only field of a Bose device is
//! `Unsupported`, and every Bose-only reading of any other device is absent
//! ([`DeviceSnapshot::bose`] is `None`).

use dc_core::{Part, PartReading, ReadError, Reading, Timestamp, WriteState};
use dc_protocol::bose::guard::{cnc_switch_off, nothing_sent, read_off, write_off};
use dc_protocol::bose::messages::function as f;
use dc_protocol::bose::models::{BOSE_MODELS, BoseModel, BoseModelId, model_by_id};

pub use dc_protocol::bose::models::EqPreset as BoseEqPreset;

pub use dc_protocol::bose::messages::{
    AnrMode, Cnc, EqBand, Language, Sidetone, SpatialMode, VoicePrompts,
};

use crate::DeviceSnapshot;
use crate::session::reading::{time_out, update};

/// The audio mode in use: its index, and its name when the model's presets name it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AudioMode {
    /// The mode index (0 is the first preset; [`AudioMode::NONE_ACTIVE`] is no mode).
    pub index: u8,
    /// The preset's name (Quiet, Aware, Immersion on the `QuietComfort` Ultra Earbuds); `None` for
    /// a mode the model's table does not name (a user mode: its name is not read).
    #[serde(deserialize_with = "dc_core::constants::optional_text")]
    pub name: Option<dc_core::constants::Text>,
}

impl AudioMode {
    /// The index a device reports when none of its modes is active, for example after a setting of
    /// the active mode was changed (docs/bose-id-audit.md).
    pub const NONE_ACTIVE: u8 = 0xFF;
}

/// The readings only Bose devices have. Battery, parts and firmware are in the generic
/// [`DeviceSnapshot`] fields.
///
/// Every reading says why it has no value when it has none (rule A1); a feature the model lacks
/// is `Unsupported { reason: "not available on <model>" }`. A setting that can be changed is a
/// [`WriteState`]: the value shown is the last one the device confirmed.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct BoseReadings {
    /// Whether each earbud is in the ear, in the order left, right. Empty on a model with a
    /// single battery (headphones), which has no such state.
    pub in_ear: Vec<PartReading<bool>>,
    /// Active noise reduction (`QuietComfort` 35 family).
    pub anr: Reading<WriteState<AnrMode>>,
    /// Noise-cancelling level and switch. On most models the audio mode sets it and it is only
    /// read; [`bose_change_off`] says so.
    pub noise_cancelling: Reading<WriteState<Cnc>>,
    /// The current audio mode.
    pub audio_mode: Reading<WriteState<AudioMode>>,
    /// The three equalizer bands: bass, mid, treble.
    pub eq: Reading<WriteState<Vec<EqBand>>>,
    /// Spatial audio.
    pub spatial: Reading<WriteState<SpatialMode>>,
    /// Multipoint on or off.
    pub multipoint: Reading<WriteState<bool>>,
    /// Auto answer on or off.
    pub auto_answer: Reading<WriteState<bool>>,
    /// Auto pause on or off.
    pub auto_pause: Reading<WriteState<bool>>,
    /// Auto transparency on or off.
    pub auto_transparency: Reading<WriteState<bool>>,
    /// Sidetone.
    pub sidetone: Reading<WriteState<Sidetone>>,
    /// Voice prompts.
    pub voice_prompts: Reading<WriteState<VoicePrompts>>,
    /// Auto power off, in minutes (0 is never).
    pub auto_power_off: Reading<WriteState<u8>>,
}

/// A Bose setting a front end can ask the device to change. One variant per writable reading of
/// [`BoseReadings`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum BoseSetting {
    /// Set active noise reduction.
    Anr(AnrMode),
    /// Set the noise-cancelling level and/or switch. A part left `None` keeps what the device
    /// last reported; that is taken from a `Live` or `Snapshot` value only, and the write is
    /// refused if there is none.
    NoiseCancelling {
        /// The level, or `None` to keep it.
        level: Option<u8>,
        /// On or off, or `None` to keep it.
        enabled: Option<bool>,
    },
    /// Select the audio mode with this index.
    AudioMode(u8),
    /// Set the equalizer: bass, mid, treble. A band left `None` keeps what the device last
    /// reported (a `Live` or `Snapshot` value only).
    Eq([Option<i8>; 3]),
    /// Set spatial audio.
    Spatial(SpatialMode),
    /// Turn multipoint on or off.
    Multipoint(bool),
    /// Set sidetone.
    Sidetone(Sidetone),
    /// Turn auto answer on or off.
    AutoAnswer(bool),
    /// Turn auto pause on or off.
    AutoPause(bool),
    /// Turn auto transparency on or off.
    AutoTransparency(bool),
    /// Set voice prompts. A part left `None` keeps what the device last reported (a `Live` or
    /// `Snapshot` value only).
    VoicePrompts {
        /// On or off, or `None` to keep it.
        enabled: Option<bool>,
        /// The language, or `None` to keep it.
        language: Option<Language>,
        /// The battery announcement, or `None` to keep it.
        battery_announce: Option<bool>,
    },
    /// Set auto power off, in minutes (0 is never).
    AutoPowerOff(u8),
}

impl BoseSetting {
    /// The function that changes this setting.
    pub(crate) const fn function(self) -> u16 {
        match self {
            Self::Anr(_) => f::ANR,
            Self::NoiseCancelling { .. } => f::CNC,
            Self::AudioMode(_) => f::AUDIO_MODE_CURRENT,
            Self::Eq(_) => f::EQ,
            Self::Spatial(_) => f::SPATIAL,
            Self::Multipoint(_) => f::DUAL_CONNECTION,
            Self::Sidetone(_) => f::SIDETONE,
            Self::AutoAnswer(_) => f::AUTO_ANSWER,
            Self::AutoPause(_) => f::AUTO_PAUSE,
            Self::AutoTransparency(_) => f::AUTO_TRANSPARENCY,
            Self::VoicePrompts { .. } => f::VOICE_PROMPTS,
            Self::AutoPowerOff(_) => f::AUTO_POWER_OFF,
        }
    }
}

/// Why this app only shows a setting, and does not change it, on the Bose model with this name
/// ([`DeviceSnapshot::model`]). `None` when nothing turns the change off there. A front end uses it
/// to draw a reading instead of a control.
///
/// The value of `setting` does not matter, but which parts of [`BoseSetting::NoiseCancelling`] are
/// given does: a model can take a level and not the switch (`enabled`).
#[must_use]
pub fn bose_change_off(model: &str, setting: BoseSetting) -> Option<&'static str> {
    BOSE_MODELS.iter().find(|m| m.name == model).and_then(|m| {
        write_off(m, setting.function()).or_else(|| match setting {
            BoseSetting::NoiseCancelling {
                enabled: Some(_), ..
            } => cnc_switch_off(m),
            BoseSetting::NoiseCancelling { enabled: None, .. }
            | BoseSetting::Anr(_)
            | BoseSetting::AudioMode(_)
            | BoseSetting::Eq(_)
            | BoseSetting::Spatial(_)
            | BoseSetting::Multipoint(_)
            | BoseSetting::Sidetone(_)
            | BoseSetting::AutoAnswer(_)
            | BoseSetting::AutoPause(_)
            | BoseSetting::AutoTransparency(_)
            | BoseSetting::VoicePrompts { .. }
            | BoseSetting::AutoPowerOff(_) => None,
        })
    })
}

/// The highest audio mode number any Bose model has. A model may have fewer: a number it lacks is
/// refused with [`crate::ApiError::InvalidValue`] before anything is sent.
#[must_use]
pub fn bose_highest_mode() -> u8 {
    BOSE_MODELS
        .iter()
        .filter_map(|m| m.caps.audio_modes)
        .map(|m| m.total_modes.saturating_sub(1))
        .max()
        .unwrap_or(0)
}

/// The band gains (bass, mid, treble) of a named equalizer preset. Presets are client-side band
/// sets (never sent as such); one table serves every model that has an equalizer, so no model is
/// needed to expand one. `None` only if that table lacked the preset (a test checks it does not).
#[must_use]
pub fn bose_eq_preset_gains(preset: BoseEqPreset) -> Option<[i8; 3]> {
    model_by_id(BoseModelId::QcUltraEarbuds)
        .caps
        .eq
        .and_then(|eq| eq.presets.iter().find(|(p, _)| *p == preset))
        .map(|(_, gains)| *gains)
}

const EARBUDS: [Part; 2] = [Part::Left, Part::Right];

/// The audio mode for an index, named from the model's presets only (plan call 10).
pub(crate) fn audio_mode(model: &BoseModel, index: u8) -> AudioMode {
    let name = model
        .caps
        .audio_modes
        .and_then(|m| m.presets.iter().find(|p| p.index == index))
        .map(|p| p.name);
    AudioMode { index, name }
}

fn unsupported<T>(model: &BoseModel) -> Reading<T> {
    Reading::Unsupported {
        reason: format!("not available on {}", model.name),
    }
}

/// `Error(error)`, unless the model lacks the feature or the wire guard turns it off there. What a
/// model that is sent nothing lacks is not known, so it gives that reason instead (rule A1).
fn gated<T>(has: bool, model: &BoseModel, function: u16, error: &ReadError) -> Reading<T> {
    if !has && nothing_sent(model).is_none() {
        return unsupported(model);
    }
    match read_off(model, function) {
        Some(reason) => Reading::Unsupported {
            reason: reason.to_owned(),
        },
        None => Reading::Error(error.clone()),
    }
}

/// Which Bose-only readings a model has, from its capability table. One definition for the
/// snapshot a model starts from and for the session that fills it, so the two cannot drift.
#[expect(
    clippy::struct_excessive_bools,
    reason = "one flag per reading; this is a capability table"
)]
#[derive(Debug, Clone, Copy)]
pub(crate) struct Has {
    pub(crate) in_ear: bool,
    pub(crate) anr: bool,
    pub(crate) noise_cancelling: bool,
    pub(crate) audio_mode: bool,
    pub(crate) eq: bool,
    pub(crate) spatial: bool,
    pub(crate) multipoint: bool,
    pub(crate) auto_answer: bool,
    pub(crate) auto_pause: bool,
    pub(crate) auto_transparency: bool,
    pub(crate) sidetone: bool,
    pub(crate) voice_prompts: bool,
    pub(crate) auto_power_off: bool,
}

impl Has {
    pub(crate) fn of(model: &BoseModel) -> Self {
        let caps = &model.caps;
        let audio = caps.audio_modes;
        Self {
            in_ear: model.parts.len() > 1,
            anr: caps.anr.is_some(),
            noise_cancelling: caps.cnc().is_some(),
            audio_mode: audio.is_some(),
            eq: caps.eq.is_some(),
            spatial: audio.is_some_and(|m| m.spatial),
            multipoint: caps.dual_connection,
            auto_answer: caps.auto_answer,
            auto_pause: caps.auto_pause,
            auto_transparency: caps.auto_transparency,
            sidetone: caps.sidetone.is_some(),
            voice_prompts: caps.voice_prompt,
            auto_power_off: caps.auto_power_off.is_some(),
        }
    }
}

/// Whether the model has any setting the CLI can change: one it has and the wire guard does not turn
/// off there.
pub(crate) fn has_settings(model: &BoseModel) -> bool {
    let has = Has::of(model);
    [
        (has.anr, f::ANR),
        (has.noise_cancelling, f::CNC),
        (has.audio_mode, f::AUDIO_MODE_CURRENT),
        (has.eq, f::EQ),
        (has.spatial, f::SPATIAL),
        (has.multipoint, f::DUAL_CONNECTION),
        (has.sidetone, f::SIDETONE),
        (has.auto_answer, f::AUTO_ANSWER),
        (has.auto_pause, f::AUTO_PAUSE),
        (has.auto_transparency, f::AUTO_TRANSPARENCY),
        (has.voice_prompts, f::VOICE_PROMPTS),
        (has.auto_power_off, f::AUTO_POWER_OFF),
    ]
    .into_iter()
    .any(|(on_model, function)| on_model && write_off(model, function).is_none())
}

impl BoseReadings {
    /// Every reading is `error`, except those the model lacks (rule A1).
    fn for_model(model: &BoseModel, error: &ReadError) -> Self {
        let has = Has::of(model);
        Self {
            in_ear: if has.in_ear {
                EARBUDS
                    .iter()
                    .map(|part| PartReading {
                        part: *part,
                        reading: gated(true, model, f::IN_EAR, error),
                    })
                    .collect()
            } else {
                Vec::new()
            },
            anr: gated(has.anr, model, f::ANR, error),
            noise_cancelling: gated(has.noise_cancelling, model, f::CNC, error),
            audio_mode: gated(has.audio_mode, model, f::AUDIO_MODE_CURRENT, error),
            eq: gated(has.eq, model, f::EQ, error),
            spatial: gated(has.spatial, model, f::SPATIAL, error),
            multipoint: gated(has.multipoint, model, f::DUAL_CONNECTION, error),
            auto_answer: gated(has.auto_answer, model, f::AUTO_ANSWER, error),
            auto_pause: gated(has.auto_pause, model, f::AUTO_PAUSE, error),
            auto_transparency: gated(has.auto_transparency, model, f::AUTO_TRANSPARENCY, error),
            sidetone: gated(has.sidetone, model, f::SIDETONE, error),
            voice_prompts: gated(has.voice_prompts, model, f::VOICE_PROMPTS, error),
            auto_power_off: gated(has.auto_power_off, model, f::AUTO_POWER_OFF, error),
        }
    }

    /// Every value becomes stale as of `since`. With `end_writes` (the link dropped) a pending
    /// write is not confirmed; without it (the device is only silent) it stays pending.
    pub(crate) fn make_stale(&mut self, since: Timestamp, end_writes: bool) {
        fn reading<T>(r: &mut Reading<T>, since: Timestamp) {
            update(r, |old| old.make_stale(since));
        }
        let write = StaleWrite { since, end_writes };
        // Every field is named, so a reading added to `BoseReadings` cannot be missed.
        let Self {
            in_ear,
            anr,
            noise_cancelling,
            audio_mode,
            eq,
            spatial,
            multipoint,
            auto_answer,
            auto_pause,
            auto_transparency,
            sidetone,
            voice_prompts,
            auto_power_off,
        } = self;
        for part in in_ear {
            reading(&mut part.reading, since);
        }
        write.apply(anr);
        write.apply(noise_cancelling);
        write.apply(audio_mode);
        write.apply(eq);
        write.apply(spatial);
        write.apply(multipoint);
        write.apply(auto_answer);
        write.apply(auto_pause);
        write.apply(auto_transparency);
        write.apply(sidetone);
        write.apply(voice_prompts);
        write.apply(auto_power_off);
    }
}

/// Makes a setting stale, with its pending write ended or kept.
#[derive(Clone, Copy)]
struct StaleWrite {
    since: Timestamp,
    end_writes: bool,
}

impl StaleWrite {
    fn apply<T>(self, reading: &mut Reading<WriteState<T>>) {
        if self.end_writes {
            update(reading, time_out);
        }
        update(reading, |old| old.make_stale(self.since));
    }
}

/// Fills the snapshot of a Bose device that no session is reading: its parts and battery, the
/// firmware, the Bose readings and the Sony fields.
pub(crate) fn apply(s: &mut DeviceSnapshot, model: &BoseModel, error: &ReadError) {
    s.listening = unsupported(model);
    s.equalizer = unsupported(model);
    s.speak_to_chat = unsupported(model);
    s.speak_to_chat_config = unsupported(model);
    s.touch_functions = unsupported(model);
    s.nc_cycle = unsupported(model);
    s.dsee = unsupported(model);
    s.pause_when_taken_off = unsupported(model);
    s.auto_power_off = unsupported(model);
    s.voice_notifications = unsupported(model);
    s.paired_hosts = unsupported(model);
    s.parts = model.parts;
    s.battery = s
        .parts
        .iter()
        .map(|part| PartReading {
            part: *part,
            reading: gated(true, model, f::BATTERY, error),
        })
        .collect();
    s.firmware = gated(true, model, f::FIRMWARE, error);
    s.bose = Some(BoseReadings::for_model(model, error));
}

/// Every reading of a Bose device becomes `error`, except those the model lacks. Used while no
/// session can run: the device went away, or nothing has connected yet.
pub(crate) fn bose_unreadable(s: &mut DeviceSnapshot, model: &BoseModel, error: &ReadError) {
    apply(s, model, error);
}

#[cfg(test)]
mod tests {
    use dc_core::{DeviceId, Freshness, LinkState};
    use dc_protocol::bose::models::{BoseModelId, model_by_id};

    use super::*;

    fn snapshot(model: &BoseModel) -> DeviceSnapshot {
        DeviceSnapshot::not_connected(
            DeviceId::from_bytes([1; 16]),
            None,
            Some(model.name),
            Some(model.class),
        )
    }

    fn want<T>() -> Reading<T> {
        Reading::Unsupported {
            reason: "not available on QuietComfort Headphones (2nd Gen)".to_owned(),
        }
    }

    // derived-upstream: QCUltraEarbuds.js eq.presets (flat, bassBoost, bassReducer, trebleBoost,
    // trebleReducer as bass, mid, treble gains), c7d169b.
    #[test]
    fn eq_presets_expand_to_bands() {
        let got: Vec<_> = [
            BoseEqPreset::Flat,
            BoseEqPreset::BassBoost,
            BoseEqPreset::BassReducer,
            BoseEqPreset::TrebleBoost,
            BoseEqPreset::TrebleReducer,
        ]
        .into_iter()
        .map(bose_eq_preset_gains)
        .collect();
        assert_eq!(
            got,
            vec![
                Some([0, 0, 0]),
                Some([8, 0, 0]),
                Some([-8, -2, 0]),
                Some([0, 0, 6]),
                Some([0, -2, -6]),
            ]
        );
    }

    // derived-doc: plan Task 6 (a feature the model lacks is Unsupported, naming the model).
    #[test]
    fn features_not_on_model_are_unsupported() {
        let m = model_by_id(BoseModelId::QcHeadphones2);
        let mut s = snapshot(m);
        bose_unreadable(&mut s, m, &ReadError::NotConnected);
        let b = s.bose.unwrap();
        assert_eq!(b.in_ear, Vec::new());
        assert_eq!(b.anr, want());
        assert_eq!(b.noise_cancelling, want());
        assert_eq!(b.audio_mode, want());
        assert_eq!(b.eq, want());
        assert_eq!(b.spatial, want());
        assert_eq!(b.multipoint, want());
        assert_eq!(b.auto_answer, want());
        assert_eq!(b.auto_pause, want());
        assert_eq!(b.auto_transparency, want());
        assert_eq!(b.sidetone, want());
        assert_eq!(b.voice_prompts, want());
        assert_eq!(b.auto_power_off, want());
        assert_eq!(s.parts, &[Part::Single]);
        assert_eq!(s.firmware, Reading::Error(ReadError::NotConnected));
    }

    // derived-doc: plan Task 6 (a feature the model has carries the error).
    #[test]
    fn features_on_model_carry_the_error() {
        let m = model_by_id(BoseModelId::QcUltraEarbuds);
        let mut s = snapshot(m);
        bose_unreadable(&mut s, m, &ReadError::NotConnected);
        let b = s.bose.unwrap();
        assert_eq!(b.in_ear.len(), 2);
        assert_eq!(b.eq, Reading::Error(ReadError::NotConnected));
        assert_eq!(b.noise_cancelling, Reading::Error(ReadError::NotConnected));
        assert!(matches!(b.anr, Reading::Unsupported { .. }));
        assert!(matches!(b.auto_power_off, Reading::Unsupported { .. }));
        assert_eq!(s.parts, &[Part::Left, Part::Right, Part::Case]);
        assert_eq!(s.link, LinkState::NotConnected { last_seen: None });
    }

    // our rule A1: a model that is sent nothing says so in every reading, never "not available": what
    // it has is not known.
    #[test]
    fn a_model_that_is_only_recognised_says_why() {
        let m = model_by_id(BoseModelId::QuietControl30);
        let mut s = snapshot(m);
        bose_unreadable(&mut s, m, &ReadError::NotConnected);
        let reason = nothing_sent(m).unwrap();
        let says = |r: &Reading<WriteState<bool>>| matches!(r, Reading::Unsupported { reason: got } if got == reason);
        let b = s.bose.as_ref().unwrap();
        assert!(says(&b.multipoint) && says(&b.auto_pause));
        assert!(matches!(&s.firmware, Reading::Unsupported { reason: got } if got == reason));
        assert!(
            matches!(&s.battery[0].reading, Reading::Unsupported { reason: got } if got == reason)
        );
        assert!(!has_settings(m));
    }

    // derived-doc: docs/bose-id-audit.md, "Off": what the Sport Earbuds report is not in-ear.
    #[test]
    fn an_in_ear_state_that_means_something_else_is_not_shown() {
        let m = model_by_id(BoseModelId::SportEarbuds);
        let mut s = snapshot(m);
        bose_unreadable(&mut s, m, &ReadError::NotConnected);
        let b = s.bose.unwrap();
        assert_eq!(b.in_ear.len(), 2);
        assert!(
            b.in_ear
                .iter()
                .all(|p| matches!(p.reading, Reading::Unsupported { .. }))
        );
        assert_eq!(
            b.eq,
            Reading::Error(ReadError::NotConnected),
            "read, not changed"
        );
        assert!(!has_settings(m));
    }

    // derived-doc: docs/bose-id-audit.md, "Models".
    #[test]
    fn a_front_end_can_ask_whether_a_setting_is_only_shown() {
        let level = BoseSetting::NoiseCancelling {
            level: Some(5),
            enabled: None,
        };
        let off = |id: BoseModelId, setting| bose_change_off(model_by_id(id).name, setting);
        assert!(off(BoseModelId::QcUltraHeadphones, level).is_some());
        assert_eq!(off(BoseModelId::Nc700, level), None);
        assert!(off(BoseModelId::Qc45, BoseSetting::Multipoint(true)).is_some());
        assert_eq!(
            off(BoseModelId::QcHeadphones, BoseSetting::Multipoint(true)),
            None
        );
        assert_eq!(bose_change_off("another device", level), None);
        // The switch is seen on the NC 700 only; the 2020 earbuds take a level.
        let switch = BoseSetting::NoiseCancelling {
            level: None,
            enabled: Some(true),
        };
        assert_eq!(off(BoseModelId::Nc700, switch), None);
        assert_eq!(off(BoseModelId::QcEarbuds, level), None);
        assert!(off(BoseModelId::QcEarbuds, switch).is_some());
    }

    // derived-doc: plan call 10: names come from the model's presets only.
    #[test]
    fn audio_mode_names_come_from_presets() {
        let m = model_by_id(BoseModelId::QcUltraEarbuds);
        assert_eq!(audio_mode(m, 0).name, Some("Quiet"));
        assert_eq!(audio_mode(m, 2).name, Some("Immersion"));
        assert_eq!(audio_mode(m, 4).name, None);
    }

    // derived-doc: rule A2 (a dropped link makes values stale, a pending write is not confirmed).
    #[test]
    fn make_stale_marks_bose_readings() {
        let m = model_by_id(BoseModelId::QcUltraEarbuds);
        let mut s = snapshot(m);
        bose_unreadable(&mut s, m, &ReadError::NotConnected);
        let then = Timestamp::from_millis(1_000);
        let live = Freshness::Live { received_at: then };
        let mut b = s.bose.take().unwrap();
        b.multipoint = Reading::Value {
            value: WriteState::Pending {
                requested: false,
                last_confirmed: true,
                since: then,
            },
            freshness: live,
        };
        b.make_stale(Timestamp::from_millis(2_000), true);
        match &b.multipoint {
            Reading::Value { value, freshness } => {
                assert_eq!(
                    *value,
                    WriteState::NotConfirmed {
                        requested: false,
                        last_confirmed: true
                    }
                );
                assert!(matches!(freshness, Freshness::Stale { .. }));
            }
            other @ (Reading::Unsupported { .. } | Reading::Error(_)) => panic!("{other:?}"),
        }
    }
}
