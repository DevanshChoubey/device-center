//! The Cambridge Audio part of a device snapshot: the readings only a Melomania has, the settings
//! a front end can ask for, and how a Cambridge device's snapshot is filled when no session reads
//! it.
//!
//! Battery, parts and firmware live in the generic [`DeviceSnapshot`] fields, so there is no
//! second battery anywhere. Every Sony-only field of a Cambridge device is `Unsupported`, and
//! every Cambridge-only reading of any other device is absent ([`DeviceSnapshot::cambridge`] is
//! `None`).

use dc_core::{Part, PartReading, ReadError, Reading, Timestamp, WriteState};
use dc_protocol::cambridge::models::{CAMBRIDGE_MODELS, CambridgeModel};

pub use dc_protocol::cambridge::messages::Toggle;
pub use dc_protocol::cambridge::values::{
    EqGains, EqPreset, EqSlot, Gesture, NoiseControl, PowerOffMinutes, Side, TouchAction,
    VoicePrompt,
};

use crate::DeviceSnapshot;
use crate::session::reading::time_out;

/// The equalizer of a Cambridge device: which slot is selected and the user bands.
///
/// When the slot is [`EqSlot::Builtin`] the device plays one of its own presets and the user
/// bands are not in use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CambridgeEq {
    /// The selected equalizer slot.
    pub slot: EqSlot,
    /// The user bands, raw `i16` in 1/60 dB.
    pub gains: EqGains,
}

impl CambridgeEq {
    /// The named preset whose gains the user bands equal exactly, if any.
    #[must_use]
    pub fn preset(&self, model: &CambridgeModel) -> Option<EqPreset> {
        model.caps.eq.as_ref()?.preset_of(&self.gains)
    }
}

/// The named preset the user bands of `eq` equal on the Cambridge model called `model` (its name as
/// the snapshot gives it), or `None` for custom bands, an unknown model name or a model with no
/// equalizer. A front end names the preset with this, as it never sees the model table.
#[must_use]
pub fn eq_preset_of(model: &str, eq: &CambridgeEq) -> Option<EqPreset> {
    let model = CAMBRIDGE_MODELS.iter().find(|m| m.name == model)?;
    eq.preset(model)
}

/// What one touch gesture on one earbud does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TouchReading {
    /// The earbud.
    pub side: Side,
    /// The gesture.
    pub gesture: Gesture,
    /// The action it triggers.
    pub action: Reading<WriteState<TouchAction>>,
}

/// The readings only a Cambridge Audio device has. Battery, parts and firmware are in the generic
/// [`DeviceSnapshot`] fields.
///
/// Every reading says why it has no value when it has none (rule A1). A setting that can be
/// changed is a [`WriteState`]: the value shown is the last one the device confirmed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CambridgeReadings {
    /// The noise control mode.
    pub noise_control: Reading<WriteState<NoiseControl>>,
    /// The equalizer.
    pub eq: Reading<WriteState<CambridgeEq>>,
    /// Dynamic EQ on or off.
    pub dynamic_eq: Reading<WriteState<bool>>,
    /// Gaming mode on or off.
    pub gaming_mode: Reading<WriteState<bool>>,
    /// Wear detection on or off.
    pub wear_detection: Reading<WriteState<bool>>,
    /// Mono audio on or off.
    pub mono: Reading<WriteState<bool>>,
    /// Sleep mode on or off.
    pub sleep_mode: Reading<WriteState<bool>>,
    /// The voice prompt language (or tones, or off).
    pub voice_prompt: Reading<WriteState<VoicePrompt>>,
    /// Automatic power off.
    pub auto_power_off: Reading<WriteState<PowerOffMinutes>>,
    /// Whether the LDAC codec is in use. Read only.
    pub ldac: Reading<bool>,
    /// Touch controls: single, double, triple and long, left earbud then right.
    pub touch: Vec<TouchReading>,
}

/// A Cambridge Audio setting a front end can ask the device to change. One variant per writable
/// reading of [`CambridgeReadings`]. LDAC is read only and has none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CambridgeSetting {
    /// Set the noise control mode.
    NoiseControl(NoiseControl),
    /// Select a named equalizer preset (writes its bands to the user slot).
    EqPreset(EqPreset),
    /// Set the seven user band gains.
    EqBands(EqGains),
    /// Turn a toggle setting on or off.
    Toggle(Toggle, bool),
    /// Set the voice prompt.
    VoicePrompt(VoicePrompt),
    /// Set automatic power off.
    AutoPowerOff(PowerOffMinutes),
    /// Set what one gesture on one earbud does.
    Touch {
        /// The earbud.
        side: Side,
        /// The gesture.
        gesture: Gesture,
        /// The action.
        action: TouchAction,
    },
}

const PARTS_WITH_CASE: [Part; 3] = [Part::Left, Part::Right, Part::Case];
const PARTS_WITHOUT_CASE: [Part; 2] = [Part::Left, Part::Right];

/// The touch gestures in upstream's `GestureKeys` order: the four on the left, then the right.
// derived-upstream: cambridgeBudsDevice.js:37-46, c7d169b.
const TOUCH_ORDER: [(Side, Gesture); 8] = [
    (Side::Left, Gesture::Single),
    (Side::Left, Gesture::Double),
    (Side::Left, Gesture::Triple),
    (Side::Left, Gesture::Long),
    (Side::Right, Gesture::Single),
    (Side::Right, Gesture::Double),
    (Side::Right, Gesture::Triple),
    (Side::Right, Gesture::Long),
];

/// The battery parts a Cambridge model reports.
pub(crate) fn parts(model: &CambridgeModel) -> &'static [Part] {
    if model.caps.battery_case {
        &PARTS_WITH_CASE
    } else {
        &PARTS_WITHOUT_CASE
    }
}

fn unsupported<T>(model: &CambridgeModel) -> Reading<T> {
    Reading::Unsupported {
        reason: format!("not available on {}", model.name),
    }
}

fn gated<T>(has: bool, model: &CambridgeModel, error: &ReadError) -> Reading<T> {
    if has {
        Reading::Error(error.clone())
    } else {
        unsupported(model)
    }
}

impl CambridgeReadings {
    /// Every reading is `error`, except those the model lacks.
    pub(crate) fn new(model: &CambridgeModel, error: &ReadError) -> Self {
        let caps = &model.caps;
        Self {
            noise_control: gated(!caps.noise_modes.is_empty(), model, error),
            eq: gated(caps.eq.is_some(), model, error),
            dynamic_eq: gated(caps.dynamic_eq, model, error),
            gaming_mode: gated(caps.gaming_mode, model, error),
            wear_detection: gated(caps.wear_detection, model, error),
            mono: gated(caps.mono, model, error),
            sleep_mode: gated(caps.sleep_mode, model, error),
            voice_prompt: gated(!caps.voice_prompts.is_empty(), model, error),
            auto_power_off: gated(!caps.auto_power_off.is_empty(), model, error),
            ldac: gated(caps.ldac, model, error),
            touch: if caps.touch_controls {
                TOUCH_ORDER
                    .iter()
                    .map(|&(side, gesture)| TouchReading {
                        side,
                        gesture,
                        action: Reading::Error(error.clone()),
                    })
                    .collect()
            } else {
                Vec::new()
            },
        }
    }

    /// Every value turns stale as of `since`, and a pending write ends not confirmed (rule A5).
    pub fn make_stale(&mut self, since: Timestamp) {
        fn stale_write<T>(reading: &mut Reading<WriteState<T>>, since: Timestamp) {
            let old = std::mem::replace(reading, Reading::Error(ReadError::LinkDropped));
            *reading = time_out(old).make_stale(since);
        }
        stale_write(&mut self.noise_control, since);
        stale_write(&mut self.eq, since);
        stale_write(&mut self.dynamic_eq, since);
        stale_write(&mut self.gaming_mode, since);
        stale_write(&mut self.wear_detection, since);
        stale_write(&mut self.mono, since);
        stale_write(&mut self.sleep_mode, since);
        stale_write(&mut self.voice_prompt, since);
        stale_write(&mut self.auto_power_off, since);
        let old = std::mem::replace(&mut self.ldac, Reading::Error(ReadError::LinkDropped));
        self.ldac = old.make_stale(since);
        for t in &mut self.touch {
            stale_write(&mut t.action, since);
        }
    }
}

/// Every reading of a Cambridge device becomes `error`, except those the model lacks. Every Sony
/// field is `Unsupported` (plan call 12). Used while no session can run: the control channel is
/// busy, the device went away, or nothing has connected yet.
pub(crate) fn cambridge_unreadable(
    s: &mut DeviceSnapshot,
    model: &CambridgeModel,
    error: &ReadError,
) {
    s.listening = unsupported(model);
    s.equalizer = unsupported(model);
    s.speak_to_chat = unsupported(model);
    s.speak_to_chat_config = unsupported(model);
    s.dsee = unsupported(model);
    s.pause_when_taken_off = unsupported(model);
    s.auto_power_off = unsupported(model);
    s.voice_notifications = unsupported(model);
    s.paired_hosts = unsupported(model);
    s.parts = parts(model);
    s.battery = s
        .parts
        .iter()
        .map(|part| PartReading {
            part: *part,
            reading: Reading::Error(error.clone()),
        })
        .collect();
    s.firmware = Reading::Error(error.clone());
    s.cambridge = Some(CambridgeReadings::new(model, error));
}

#[cfg(test)]
mod tests {
    use dc_core::{DeviceClass, DeviceId, Freshness};
    use dc_protocol::cambridge::models::CAMBRIDGE_MODELS;

    use super::*;

    fn snapshot() -> DeviceSnapshot {
        DeviceSnapshot::not_connected(
            DeviceId::from_bytes([1; 16]),
            None,
            Some("Melomania A100"),
            Some(DeviceClass::Earbuds),
        )
    }

    #[test]
    fn unreadable_fills_every_reading_and_the_sony_fields() {
        let model = &CAMBRIDGE_MODELS[0];
        let mut s = snapshot();
        cambridge_unreadable(&mut s, model, &ReadError::NotConnected);
        assert_eq!(s.parts, &[Part::Left, Part::Right, Part::Case]);
        assert_eq!(s.battery.len(), 3);
        let c = s.cambridge.unwrap();
        assert_eq!(c.noise_control, Reading::Error(ReadError::NotConnected));
        assert_eq!(c.touch.len(), 8);
        assert_eq!(c.touch[0].side, Side::Left);
        assert_eq!(c.touch[0].gesture, Gesture::Single);
        assert_eq!(c.touch[4].side, Side::Right);
        assert_eq!(c.touch[7].gesture, Gesture::Long);
        let copy = "not available on Melomania A100";
        assert!(matches!(&s.listening, Reading::Unsupported { reason } if reason == copy));
        assert!(matches!(&s.paired_hosts, Reading::Unsupported { reason } if reason == copy));
    }

    #[test]
    fn a_model_without_a_feature_says_so() {
        let mut model = CAMBRIDGE_MODELS[0];
        model.caps.mono = false;
        model.caps.touch_controls = false;
        let c = CambridgeReadings::new(&model, &ReadError::NotConnected);
        assert!(
            matches!(&c.mono, Reading::Unsupported { reason } if reason == "not available on Melomania A100")
        );
        assert_eq!(c.touch.len(), 0);
    }

    #[test]
    fn make_stale_times_out_a_pending_write_and_marks_values() {
        let model = &CAMBRIDGE_MODELS[0];
        let mut c = CambridgeReadings::new(model, &ReadError::NotConnected);
        let live = Freshness::Live {
            received_at: Timestamp::from_millis(1),
        };
        c.mono = Reading::Value {
            value: WriteState::Pending {
                requested: true,
                last_confirmed: false,
                since: Timestamp::from_millis(2),
            },
            freshness: live,
        };
        c.ldac = Reading::Value {
            value: true,
            freshness: live,
        };
        c.make_stale(Timestamp::from_millis(9));
        let stale = Freshness::Stale {
            since: Timestamp::from_millis(9),
        };
        assert_eq!(
            c.mono,
            Reading::Value {
                value: WriteState::NotConfirmed {
                    requested: true,
                    last_confirmed: false
                },
                freshness: stale
            }
        );
        assert_eq!(
            c.ldac,
            Reading::Value {
                value: true,
                freshness: stale
            }
        );
        assert_eq!(c.eq, Reading::Error(ReadError::NotConnected));
    }

    #[test]
    fn eq_preset_is_named_only_on_an_exact_match() {
        let model = &CAMBRIDGE_MODELS[0];
        let flat = CambridgeEq {
            slot: EqSlot::User,
            gains: EqGains([0; 7]),
        };
        assert_eq!(flat.preset(model), Some(EqPreset::Flat));
        let off = CambridgeEq {
            slot: EqSlot::User,
            gains: EqGains([1, 0, 0, 0, 0, 0, 0]),
        };
        assert_eq!(off.preset(model), None);
    }

    // derived-upstream: MelomaniaA100.js :15-22 (Rock, dB x 60), c7d169b.
    #[test]
    fn eq_preset_of_looks_the_model_up_by_name() {
        let rock = CambridgeEq {
            slot: EqSlot::User,
            gains: EqGains([84, 288, 66, 24, 84, 48, -102]),
        };
        assert_eq!(eq_preset_of("Melomania A100", &rock), Some(EqPreset::Rock));
        assert_eq!(eq_preset_of("Melomania A200", &rock), None);
    }
}
