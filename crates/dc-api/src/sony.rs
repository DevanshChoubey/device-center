//! What a front end may offer on a Sony device, for its settings page (gap G141): which settings
//! the model has, from the model table, and why one that is read cannot be changed.
//!
//! The model table says what a model has; whether this device can be asked for it is the
//! reading's own answer (`Unsupported` with the session's reason). What a write accepts is asked
//! of the protocol's own payload builder, so a front end never keeps a second list (rule A10).

use dc_core::{Brand, Freshness, Reading};
use dc_protocol::sony::firmware::noise_control_fault;
use dc_protocol::sony::models::SONY_MODELS;
use dc_protocol::sony::v1::{MessageError, READ_ONLY_MODEL, Request};
use dc_protocol::sony::v2;

use crate::{AutoPowerOff, DeviceSnapshot, PowerOffTime, SettingsSupport};

/// The settings of a Sony model, as its table entry lists them. A setting the model lacks has no
/// place on a page; one it has and the device did not give says why in its reading.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "one flag per setting, as the model table has them"
)]
pub struct SonySettings {
    /// Noise control or ambient sound.
    pub listening: bool,
    /// An equalizer, with six or ten bands.
    pub equalizer: bool,
    /// DSEE.
    pub dsee: bool,
    /// Speak-to-chat.
    pub speak_to_chat: bool,
    /// Its sensitivity and duration.
    pub speak_to_chat_config: bool,
    /// Pause when taken off.
    pub pause_when_taken_off: bool,
    /// Automatic power off; [`auto_power_off_choices`] says which.
    pub auto_power_off: bool,
    /// Voice notifications.
    pub voice_notifications: bool,
}

/// The settings of `model` (a [`DeviceSnapshot::model`]): `None` for any model that is not in the
/// Sony table.
#[must_use]
pub fn settings_of(model: &str) -> Option<SonySettings> {
    SONY_MODELS.iter().find(|m| m.name == model).map(|m| {
        let caps = &m.caps;
        SonySettings {
            listening: caps.ambient_sound_control,
            equalizer: caps.equalizer_six_bands || caps.equalizer_ten_bands,
            dsee: caps.audio_upsampling,
            speak_to_chat: caps.speak_to_chat,
            speak_to_chat_config: caps.speak_to_chat_config,
            pause_when_taken_off: caps.pause_when_taken_off,
            auto_power_off: caps.auto_power_off_when_taken_off || caps.auto_power_off_by_time,
            voice_notifications: caps.voice_notifications,
        }
    })
}

/// Whether `model` is a Sony model this app only reads: no second source confirms the commands that
/// change its settings (`docs/sony-id-audit.md`). `false` for a model not in the Sony table.
#[must_use]
pub fn reads_only(model: &str) -> bool {
    SONY_MODELS
        .iter()
        .any(|m| m.name == model && m.caps.read_only)
}

/// Whether the device is a Sony device the manager runs protocol v2 on. A model that is only read
/// ([`reads_only`]) is one too: every such model speaks protocol v2.
#[must_use]
pub fn is_v2(s: &DeviceSnapshot) -> bool {
    s.brand == Some(Brand::Sony)
        && match s.settings {
            SettingsSupport::CliOnly => true,
            SettingsSupport::ReadingsOnly => s.model.is_some_and(reads_only),
            SettingsSupport::Full | SettingsSupport::NotSupported => false,
        }
}

/// Why a WH-1000XM6 that reported its noise control cannot be changed: the write must send back two
/// bytes as reported, and one of them held a value no source names.
const UNKNOWN_ADAPTIVE: &str = "Changing noise control is not supported yet with the adaptive ambient setting the device reported, because Device Center does not know its value.";

/// Why the noise control of a protocol v2 device is read and cannot be changed: the model is only
/// read, its firmware confirms changes it does not make (or has not been read, on a model with
/// such a firmware), or its type is the adaptive-ambient one, which is written only on the models
/// two sources confirm. `None` when a mode can be set, when there is no value (the reading says why), or when the value is from an
/// earlier link and the device may still take a write once it reports.
#[must_use]
pub fn refuses_listening(s: &DeviceSnapshot) -> Option<&'static str> {
    // A value arrives only after the device's function list, and the session leaves the modes
    // empty only when its own write path refuses every one of them.
    let Reading::Value { freshness, .. } = &s.listening else {
        return None;
    };
    if !is_v2(s) || !s.listening_modes.is_empty() {
        return None;
    }
    if s.model.is_some_and(reads_only) {
        return Some(READ_ONLY_MODEL);
    }
    let firmware = match &s.firmware {
        Reading::Value { value, .. } => Some(value.as_str()),
        Reading::Unsupported { .. } | Reading::Error(_) => None,
    };
    let fault = s
        .model
        .and_then(noise_control_fault)
        .and_then(|fault| fault.refuses(firmware));
    if fault.is_some() {
        return fault;
    }
    let written = SONY_MODELS.iter().any(|m| {
        Some(m.name) == s.model && (m.caps.adaptive_ambient_writes || m.caps.dual_single_writes)
    });
    if !written {
        return Some(v2::ADAPTIVE_AMBIENT);
    }
    match freshness {
        Freshness::Live { .. } | Freshness::Snapshot { .. } => Some(UNKNOWN_ADAPTIVE),
        Freshness::Stale { .. } => None,
    }
}

/// Why the ten bands of `model`'s equalizer are read and cannot be changed, asked of the payload
/// builder. `None` when they can be set, and for a model without a ten-band equalizer.
#[must_use]
pub fn refuses_ten_bands(model: &str) -> Option<&'static str> {
    let entry = SONY_MODELS
        .iter()
        .find(|m| m.name == model && m.caps.equalizer_ten_bands)?;
    // The type a ten-band device lists is one of two (`docs/sony-id-audit.md`); 00 stands for both.
    // A device with any other type has no reading, so there is nothing to change.
    let context = v2::Context {
        eq_inquiry: 0x00,
        equalizer: v2::Listing::Listed,
        ten_bands: true,
        ..v2::Context::default()
    };
    match v2::payload(&Request::SetTenBands([0; 10]), &entry.caps, &context) {
        Ok(_) => None,
        Err(MessageError::NotPorted { what }) => Some(what),
        Err(_) => Some(v2::TEN_BANDS_READ_ONLY),
    }
}

/// Why a preset of `model`'s ten-band equalizer is shown and cannot be chosen. `None` when it can,
/// and for a model without a ten-band equalizer.
#[must_use]
pub fn refuses_ten_band_presets(model: &str) -> Option<&'static str> {
    SONY_MODELS
        .iter()
        .find(|m| m.name == model && m.caps.equalizer_ten_bands)
        .filter(|m| m.caps.read_only || m.caps.ten_band_preset_types.is_empty())
        .map(|_| v2::TEN_BANDS_READ_ONLY)
}

/// Why `model`'s pause when taken off is read and cannot be changed: one source has the command on
/// it. `None` when it can be set, and for a model without the setting.
#[must_use]
pub fn refuses_pause(model: &str) -> Option<&'static str> {
    SONY_MODELS
        .iter()
        .any(|m| m.name == model && m.caps.pause_read_only)
        .then_some(READ_ONLY_MODEL)
}

/// Why the automatic power off of a protocol v2 device is read and cannot be changed: it is a
/// timer, and one project alone has the command that sets it. `None` when it can be set.
#[must_use]
pub fn refuses_auto_power_off(s: &DeviceSnapshot) -> Option<&'static str> {
    let timed = SONY_MODELS
        .iter()
        .any(|m| Some(m.name) == s.model && m.caps.auto_power_off_by_time);
    (is_v2(s) && timed).then_some(v2::POWER_OFF_TIMER_READ_ONLY)
}

/// The automatic power off settings of `model`, off first: "when taken off", or the four times on
/// a model with a timer. Empty for a model without the setting. On protocol v2 a timer is only
/// read ([`refuses_auto_power_off`]).
#[must_use]
pub fn auto_power_off_choices(model: &str) -> Vec<AutoPowerOff> {
    let Some(entry) = SONY_MODELS.iter().find(|m| m.name == model) else {
        return Vec::new();
    };
    if !settings_of(model).is_some_and(|s| s.auto_power_off) {
        return Vec::new();
    }
    // The type the choices are for; both dialects take the same ones.
    let context = v2::Context {
        power_off: v2::PowerOffListing::Wearing,
        ..v2::Context::default()
    };
    [
        AutoPowerOff::Off,
        AutoPowerOff::WhenTakenOff,
        AutoPowerOff::After(PowerOffTime::Min5),
        AutoPowerOff::After(PowerOffTime::Min30),
        AutoPowerOff::After(PowerOffTime::Hour1),
        AutoPowerOff::After(PowerOffTime::Hour3),
    ]
    .into_iter()
    .filter(|choice| {
        let request = Request::SetAutoPowerOff(*choice);
        v2::payload(&request, &entry.caps, &context).is_ok()
    })
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    // derived-upstream: deviceConfigs/WH-1000XM6.js (equalizerTenBands), Sony-ULT.js (no
    // equalizer), WF-1000XM4.js (no speakToChat, no voiceNotifications), BudsLink c7d169b.
    #[test]
    fn the_model_table_says_which_settings_a_model_has() {
        let xm6 = settings_of("WH-1000XM6").unwrap();
        assert!(xm6.equalizer && xm6.speak_to_chat && xm6.dsee);
        let ult = settings_of("Sony ULT").unwrap();
        assert!(ult.listening && ult.pause_when_taken_off && !ult.equalizer && !ult.auto_power_off);
        let wf4 = settings_of("WF-1000XM4").unwrap();
        assert!(!wf4.speak_to_chat && !wf4.speak_to_chat_config && !wf4.voice_notifications);
        assert!(wf4.auto_power_off && wf4.pause_when_taken_off);
        assert_eq!(settings_of("Galaxy Buds Pro"), None);
    }

    // provenance: ours (rule H2), docs/sony-id-audit.md: the ten-band write has two sources on
    // three models, the presets on two of them (dc-protocol `sony::v2::opened_tests`).
    #[test]
    fn the_ten_bands_are_changed_where_two_sources_agree() {
        for model in ["WH-1000XM6", "WF-1000XM6", "WH-1000XM4C"] {
            assert_eq!(refuses_ten_bands(model), None, "{model}");
        }
        assert_eq!(refuses_ten_band_presets("WH-1000XM6"), None);
        assert_eq!(refuses_ten_band_presets("WF-1000XM6"), None);
        assert_eq!(refuses_ten_band_presets("WH-1000XM5"), None, "it has none");
        for model in ["WH-1000XM4C", "LinkBuds Clip"] {
            assert_eq!(
                refuses_ten_band_presets(model),
                Some(v2::TEN_BANDS_READ_ONLY)
            );
        }
        assert_eq!(refuses_pause("WH-1000XM4C"), Some(READ_ONLY_MODEL));
        assert_eq!(refuses_pause("WH-1000XM5"), None);
        assert!(refuses_ten_bands("LinkBuds Clip").is_some());
        assert_eq!(refuses_ten_bands("WH-1000XM5"), None, "it has none");
    }

    // provenance: ours (rule H2), docs/sony-id-audit.md: one source has the settings of this
    // model. It offers protocol v2 (observed, the comments of the model table).
    #[test]
    fn a_model_that_is_only_read_is_a_v2_device_and_says_why() {
        let mut s = DeviceSnapshot::not_connected(
            dc_core::DeviceId::from_bytes([1; 16]),
            None,
            Some("LinkBuds Clip"),
            None,
        );
        s.brand = Some(Brand::Sony);
        s.settings = SettingsSupport::ReadingsOnly;
        assert!(is_v2(&s));
        assert_eq!(
            refuses_listening(&s),
            None,
            "no value: the reading says why"
        );
        s.listening = Reading::Value {
            value: dc_core::WriteState::Confirmed(crate::NcAsmSetting {
                mode: crate::ListeningMode::Off,
                focus_on_voice: false,
                ambient_level: 1,
            }),
            freshness: Freshness::Live {
                received_at: dc_core::Timestamp::from_millis(1),
            },
        };
        assert_eq!(refuses_listening(&s), Some(READ_ONLY_MODEL));
        assert_eq!(refuses_ten_bands("LinkBuds Clip"), Some(READ_ONLY_MODEL));
        // The WH-1000XM4C was one until 2026-12-25.
        assert!(!reads_only("WH-1000XM4C"));
        // A model that takes changes is never `ReadingsOnly`; another brand's is not Sony's.
        s.model = Some("WH-1000XM5");
        assert!(!is_v2(&s));
        assert!(!reads_only("WH-1000XM5") && !reads_only("Galaxy Buds Pro"));
        for m in SONY_MODELS.iter().filter(|m| m.caps.read_only) {
            assert_eq!(
                dc_protocol::hint::sony_family_by_model(m),
                dc_protocol::model::Family::SonyV2,
                "{}",
                m.name
            );
        }
    }

    // derived-upstream: sonySocketV2.js setAutomaticPowerOff :920 (`28 05 state time`): the time
    // byte is used on automaticPowerOffByTime models only; WF-C700N.js has it, WH-1000XM5.js has
    // automaticPowerOffWhenTakenOff alone, WF-C510.js neither. BudsLink c7d169b.
    #[test]
    fn auto_power_off_is_a_timer_or_taken_off_never_both() {
        use AutoPowerOff::{After, Off, WhenTakenOff};
        assert_eq!(auto_power_off_choices("WH-1000XM5"), [Off, WhenTakenOff]);
        assert_eq!(
            auto_power_off_choices("WF-C700N"),
            [
                Off,
                After(PowerOffTime::Min5),
                After(PowerOffTime::Min30),
                After(PowerOffTime::Hour1),
                After(PowerOffTime::Hour3),
            ]
        );
        assert_eq!(auto_power_off_choices("WF-C510"), []);
        // No wear sensor, so never "when taken off" (docs/sony-id-audit.md, "Automatic power off").
        for model in ["WH-1000XM3", "WH-XB900N", "WH-CH720N"] {
            let choices = auto_power_off_choices(model);
            assert_eq!(choices.len(), 5, "{model}");
            assert!(!choices.contains(&WhenTakenOff), "{model}");
        }
    }

    // provenance: ours (rule H2), docs/sony-id-audit.md "Automatic power off": the command that
    // sets the v2 timer has one source.
    #[test]
    fn the_v2_timer_is_only_read() {
        let device = |model, settings| {
            let id = dc_core::DeviceId::from_bytes([1; 16]);
            let mut s = DeviceSnapshot::not_connected(id, None, Some(model), None);
            s.brand = Some(Brand::Sony);
            s.settings = settings;
            refuses_auto_power_off(&s)
        };
        let why = Some(v2::POWER_OFF_TIMER_READ_ONLY);
        assert_eq!(device("WF-C700N", SettingsSupport::CliOnly), why);
        assert_eq!(device("WH-CH720N", SettingsSupport::CliOnly), why);
        assert_eq!(device("WH-1000XM5", SettingsSupport::CliOnly), None);
        assert_eq!(device("WH-1000XM3", SettingsSupport::Full), None);
    }
}
