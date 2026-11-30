// Ported from BudsLink (https://github.com/maniacx/BudsLink), cambridgeBuds/cambridgeBudsConfig.js, cambridgeBuds/cambridgeBudsDevice.js, cambridgeBuds/deviceConfigs/MelomaniaA100.js, deviceUtils.js:7, commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The Cambridge Audio model table and how a device is recognised as one.
//!
//! Recognition is exact (plan call 6): the serial port UUID and all four Qualcomm vendor UUIDs
//! must be present, then the name must match the model's anchored prefix. There is no
//! first-model fallback.

use super::values::{EqGains, EqPreset, NoiseControl, PowerOffMinutes, VoicePrompt};
use crate::model::{DeviceFacts, SPP_UUID, Uuid128};

/// The four Qualcomm vendor service UUIDs a Cambridge device advertises
/// (`cambridgeBudsDevice.js:22-27`, `0000eb04`…`0000eb07-d102-11e1-9b23-00025b00a5a5`).
pub const QUALCOMM_VENDOR_UUIDS: [Uuid128; 4] = [
    vendor_uuid(0x04),
    vendor_uuid(0x05),
    vendor_uuid(0x06),
    vendor_uuid(0x07),
];

const fn vendor_uuid(last: u8) -> Uuid128 {
    Uuid128([
        0x00, 0x00, 0xeb, last, 0xd1, 0x02, 0x11, 0xe1, 0x9b, 0x23, 0x00, 0x02, 0x5b, 0x00, 0xa5,
        0xa5,
    ])
}

/// The equalizer of a model (`eq` in its config).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EqSpec {
    /// How many bands.
    pub bands: u8,
    /// The gain range, in tenths of a dB on each side of zero (`range` 6 dB is 60).
    pub range_tenths_db: u8,
    /// The centre frequency of each band, in Hz.
    pub freqs_hz: [u16; 7],
    /// The named presets and their raw gains (1/60 dB).
    pub presets: [(EqPreset, EqGains); 6],
}

impl EqSpec {
    /// The preset whose gains equal `gains` exactly, else `None` (shown as Custom;
    /// `cambridgeBudsDevice.js:400-406`).
    pub fn preset_of(&self, gains: &EqGains) -> Option<EqPreset> {
        self.presets
            .iter()
            .find(|(_, preset)| preset == gains)
            .map(|(name, _)| *name)
    }

    /// The gains of a named preset.
    pub fn gains_of(&self, preset: EqPreset) -> Option<EqGains> {
        self.presets
            .iter()
            .find(|(name, _)| *name == preset)
            .map(|(_, gains)| *gains)
    }
}

/// Features a Cambridge model has, per its upstream config. A control is shown only if its flag
/// is set (rule A10).
#[expect(
    clippy::struct_excessive_bools,
    reason = "one flag per upstream capability; this is a capability table"
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CambridgeCaps {
    /// The case reports a battery level (`batteryCase`).
    pub battery_case: bool,
    /// The equalizer, if the model has one.
    pub eq: Option<EqSpec>,
    /// The noise control modes, in the model's order.
    pub noise_modes: &'static [NoiseControl],
    /// Dynamic EQ (`dynamicEq`).
    pub dynamic_eq: bool,
    /// Gaming mode (`gamingMode`).
    pub gaming_mode: bool,
    /// Wear detection (`wearDetection`).
    pub wear_detection: bool,
    /// Mono audio (`mono`).
    pub mono: bool,
    /// Sleep mode (`sleepMode`).
    pub sleep_mode: bool,
    /// LDAC (`ldac`).
    pub ldac: bool,
    /// The auto power off choices (`autoPowerOff`).
    pub auto_power_off: &'static [PowerOffMinutes],
    /// The voice prompt choices, in the model's order (`voicePrompts`).
    pub voice_prompts: &'static [VoicePrompt],
    /// The touch controls (`touchControls`).
    pub touch_controls: bool,
}

/// One Cambridge Audio model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CambridgeModel {
    /// The model name.
    pub name: &'static str,
    /// The advertised name must start with this (upstream `namePattern`, anchored).
    pub name_prefix: &'static str,
    /// What the model has.
    pub caps: CambridgeCaps,
}

/// Every ported Cambridge Audio model (only the Melomania A100 exists upstream).
// derived-upstream: deviceConfigs/MelomaniaA100.js:1-47, c7d169b. Preset gains are
// `Math.round(g * 60)` of the config's dB values, computed by an independent script.
pub static CAMBRIDGE_MODELS: [CambridgeModel; 1] = [CambridgeModel {
    name: "Melomania A100",
    name_prefix: "Melomania A100",
    caps: CambridgeCaps {
        battery_case: true,
        eq: Some(EqSpec {
            bands: 7,
            range_tenths_db: 60,
            freqs_hz: [60, 120, 500, 1000, 2000, 4000, 10000],
            presets: [
                (EqPreset::Flat, EqGains([0, 0, 0, 0, 0, 0, 0])),
                (
                    EqPreset::Blues,
                    EqGains([-252, -102, -60, -84, 72, 144, 168]),
                ),
                (
                    EqPreset::Electronic,
                    EqGains([54, 102, 54, -42, 12, 54, -72]),
                ),
                (EqPreset::Natural, EqGains([-18, -12, -6, 0, 0, -6, -216])),
                (EqPreset::Rock, EqGains([84, 288, 66, 24, 84, 48, -102])),
                (
                    EqPreset::Voice,
                    EqGains([-360, -276, -60, 24, 180, 228, -282]),
                ),
            ],
        }),
        noise_modes: &[
            NoiseControl::Off,
            NoiseControl::Anc,
            NoiseControl::Transparency,
        ],
        dynamic_eq: true,
        gaming_mode: true,
        wear_detection: true,
        mono: true,
        sleep_mode: true,
        ldac: true,
        auto_power_off: &[PowerOffMinutes(0), PowerOffMinutes(30), PowerOffMinutes(60)],
        voice_prompts: &[
            VoicePrompt::Off,
            VoicePrompt::Tones,
            VoicePrompt::English,
            VoicePrompt::German,
            VoicePrompt::French,
            VoicePrompt::Spanish,
            VoicePrompt::Italian,
            VoicePrompt::Mandarin,
            VoicePrompt::Cantonese,
            VoicePrompt::Korean,
            VoicePrompt::Southwark,
        ],
        touch_controls: true,
    },
}];

/// What the facts say about a device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CambridgeMatch {
    /// Not a Cambridge Audio device (or a name no model matches).
    NotCambridge,
    /// The UUIDs match but the OS has not reported a name yet (upstream's `'pending'`).
    NeedsName,
    /// A ported model.
    Model(&'static CambridgeModel),
}

/// Recognises a Cambridge Audio device from what the OS reports (plan call 6).
///
/// The serial port UUID and all four Qualcomm vendor UUIDs must be present; then the name must
/// start with a model's `name_prefix` (case-sensitive). A device with the UUIDs and no name (or an
/// empty one) is [`CambridgeMatch::NeedsName`]; with another name it is
/// [`CambridgeMatch::NotCambridge`]. There is no first-model fallback.
pub fn match_cambridge(facts: &DeviceFacts<'_>) -> CambridgeMatch {
    let has = |uuid: &Uuid128| facts.uuids.contains(uuid);
    if !has(&SPP_UUID) || !QUALCOMM_VENDOR_UUIDS.iter().all(has) {
        return CambridgeMatch::NotCambridge;
    }
    match facts.name {
        None | Some("") => CambridgeMatch::NeedsName,
        Some(name) => {
            model_for_name(name).map_or(CambridgeMatch::NotCambridge, CambridgeMatch::Model)
        }
    }
}

/// The model a device name points at, for the scan hint (before pairing the UUIDs are unknown).
pub fn model_for_name(name: &str) -> Option<&'static CambridgeModel> {
    CAMBRIDGE_MODELS
        .iter()
        .find(|m| name.starts_with(m.name_prefix))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a100() -> &'static CambridgeModel {
        &CAMBRIDGE_MODELS[0]
    }

    fn all_uuids() -> Vec<Uuid128> {
        let mut uuids = vec![SPP_UUID];
        uuids.extend(QUALCOMM_VENDOR_UUIDS);
        uuids
    }

    fn facts<'a>(name: Option<&'a str>, uuids: &'a [Uuid128]) -> DeviceFacts<'a> {
        DeviceFacts {
            name,
            modalias: None,
            uuids,
        }
    }

    // derived-upstream: deviceConfigs/MelomaniaA100.js:1-47 (the whole entry), c7d169b.
    #[test]
    fn a100_entry_is_translated() {
        let m = a100();
        assert_eq!(m.name, "Melomania A100");
        let c = &m.caps;
        assert!(c.battery_case);
        let eq = c.eq.as_ref().unwrap();
        assert_eq!(eq.bands, 7);
        assert_eq!(eq.range_tenths_db, 60);
        assert_eq!(eq.freqs_hz, [60, 120, 500, 1000, 2000, 4000, 10000]);
        assert_eq!(
            c.noise_modes,
            [
                NoiseControl::Off,
                NoiseControl::Anc,
                NoiseControl::Transparency
            ]
        );
        assert!(c.dynamic_eq && c.gaming_mode && c.wear_detection && c.mono && c.sleep_mode);
        assert!(c.ldac && c.touch_controls);
        assert_eq!(
            c.auto_power_off,
            [PowerOffMinutes(0), PowerOffMinutes(30), PowerOffMinutes(60)]
        );
        assert_eq!(
            c.voice_prompts,
            [
                VoicePrompt::Off,
                VoicePrompt::Tones,
                VoicePrompt::English,
                VoicePrompt::German,
                VoicePrompt::French,
                VoicePrompt::Spanish,
                VoicePrompt::Italian,
                VoicePrompt::Mandarin,
                VoicePrompt::Cantonese,
                VoicePrompt::Korean,
                VoicePrompt::Southwark,
            ]
        );
    }

    // derived-upstream: deviceConfigs/MelomaniaA100.js:15-22, c7d169b. Raw gains are
    // `Math.round(g * 60)`, computed with an independent node script.
    #[test]
    fn preset_gains_are_raw_sixtieths() {
        let eq = a100().caps.eq.unwrap();
        let get = |p| eq.gains_of(p).unwrap().0;
        assert_eq!(get(EqPreset::Flat), [0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(get(EqPreset::Blues), [-252, -102, -60, -84, 72, 144, 168]);
        assert_eq!(get(EqPreset::Electronic), [54, 102, 54, -42, 12, 54, -72]);
        assert_eq!(get(EqPreset::Natural), [-18, -12, -6, 0, 0, -6, -216]);
        assert_eq!(get(EqPreset::Rock), [84, 288, 66, 24, 84, 48, -102]);
        assert_eq!(get(EqPreset::Voice), [-360, -276, -60, 24, 180, 228, -282]);
    }

    // derived-upstream: cambridgeBudsDevice.js:400-406 (exact match, else 'custom'), c7d169b.
    #[test]
    fn preset_of_matches_exactly_or_none() {
        let eq = a100().caps.eq.unwrap();
        assert_eq!(
            eq.preset_of(&EqGains([84, 288, 66, 24, 84, 48, -102])),
            Some(EqPreset::Rock)
        );
        assert_eq!(
            eq.preset_of(&EqGains([85, 288, 66, 24, 84, 48, -102])),
            None
        );
    }

    // derived-upstream: cambridgeBudsDevice.js:55-73 and MelomaniaA100.js:5 (`^Melomania A100`), c7d169b.
    #[test]
    fn a100_name_with_all_uuids_matches() {
        let uuids = all_uuids();
        for name in ["Melomania A100", "Melomania A100 Desk"] {
            assert_eq!(
                match_cambridge(&facts(Some(name), &uuids)),
                CambridgeMatch::Model(a100())
            );
        }
    }

    // derived-upstream: cambridgeBudsDevice.js:64-67 (no name is 'pending'), c7d169b.
    #[test]
    fn qualcomm_uuids_without_name_need_name() {
        let uuids = all_uuids();
        assert_eq!(
            match_cambridge(&facts(None, &uuids)),
            CambridgeMatch::NeedsName
        );
        assert_eq!(
            match_cambridge(&facts(Some(""), &uuids)),
            CambridgeMatch::NeedsName
        );
    }

    // derived-upstream: MelomaniaA100.js:5, an anchored case-sensitive pattern, c7d169b. Plan
    // call 6: no first-model fallback.
    #[test]
    fn other_name_is_not_cambridge() {
        let uuids = all_uuids();
        for name in ["melomania a100", "My Melomania A100", "Melomania 1+"] {
            assert_eq!(
                match_cambridge(&facts(Some(name), &uuids)),
                CambridgeMatch::NotCambridge,
                "{name}"
            );
        }
    }

    // derived-upstream: cambridgeBudsDevice.js:55-61 (`every` over the four UUIDs), c7d169b.
    #[test]
    fn missing_one_vendor_uuid_is_not_cambridge() {
        for skip in 0..QUALCOMM_VENDOR_UUIDS.len() {
            let mut uuids = vec![SPP_UUID];
            for (i, u) in QUALCOMM_VENDOR_UUIDS.iter().enumerate() {
                if i != skip {
                    uuids.push(*u);
                }
            }
            assert_eq!(
                match_cambridge(&facts(Some("Melomania A100"), &uuids)),
                CambridgeMatch::NotCambridge
            );
            assert_eq!(
                match_cambridge(&facts(None, &uuids)),
                CambridgeMatch::NotCambridge
            );
        }
    }

    // derived-upstream: cambridgeBudsDevice.js:60-61 (SppUUid required), c7d169b.
    #[test]
    fn missing_spp_is_not_cambridge() {
        let uuids = QUALCOMM_VENDOR_UUIDS.to_vec();
        assert_eq!(
            match_cambridge(&facts(Some("Melomania A100"), &uuids)),
            CambridgeMatch::NotCambridge
        );
    }

    // derived-upstream: cambridgeBudsDevice.js:22-27 (the UUID strings), c7d169b.
    #[test]
    fn vendor_uuids_parse_from_their_text() {
        for (i, last) in ["04", "05", "06", "07"].iter().enumerate() {
            let text = format!("0000eb{last}-d102-11e1-9b23-00025b00a5a5");
            assert_eq!(Uuid128::parse(&text), QUALCOMM_VENDOR_UUIDS.get(i).copied());
        }
    }

    #[test]
    fn model_for_name_follows_the_prefix() {
        assert_eq!(model_for_name("Melomania A100 Desk"), Some(a100()));
        assert_eq!(model_for_name("Melomania 1+"), None);
    }
}
