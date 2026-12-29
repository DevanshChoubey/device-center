// Ported from BudsLink (https://github.com/maniacx/BudsLink), sonyDevice.js, commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.
// Expressions also found in Gadgetbridge (AGPL-3.0); see NOTICE.

//! Model table types and device matching. Pure: the caller reads the facts from the OS.

use dc_core::{DeviceClass, Part};

use crate::sony::models::SONY_MODELS;

/// A 128-bit Bluetooth UUID in big-endian byte order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Uuid128(pub [u8; 16]);

impl Uuid128 {
    /// The UUID that the Bluetooth numbers' 16-bit `short` stands for: `0000xxxx-0000-1000-8000-00805f9b34fb`.
    #[must_use]
    pub const fn from_short(short: u16) -> Self {
        let [high, low] = short.to_be_bytes();
        Self([
            0, 0, high, low, 0, 0, 0x10, 0, 0x80, 0, 0, 0x80, 0x5F, 0x9B, 0x34, 0xFB,
        ])
    }

    /// Parses the canonical `8-4-4-4-12` hex form (either case). Returns `None` on anything else.
    ///
    /// This is a plain function, not a `const fn`; the Sony UUIDs are `const` byte arrays below.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let mut out = [0u8; 16];
        let mut slots = out.iter_mut();
        let mut high: Option<u8> = None;
        if text.len() != 36 {
            return None;
        }
        for (i, ch) in text.chars().enumerate() {
            if matches!(i, 8 | 13 | 18 | 23) {
                if ch != '-' {
                    return None;
                }
                continue;
            }
            let digit = u8::try_from(ch.to_digit(16)?).ok()?;
            match high.take() {
                None => high = Some(digit),
                Some(h) => *slots.next()? = (h << 4) | digit,
            }
        }
        (high.is_none() && slots.next().is_none()).then_some(Self(out))
    }
}

/// Sony v1 profile UUID (`sonyDevice.js` `SonyUUIDv1`, `96cc203e-5068-46ad-b32d-e316f5e069ba`).
pub const SONY_V1_UUID: Uuid128 = Uuid128([
    0x96, 0xcc, 0x20, 0x3e, 0x50, 0x68, 0x46, 0xad, 0xb3, 0x2d, 0xe3, 0x16, 0xf5, 0xe0, 0x69, 0xba,
]);
/// Sony v2 profile UUID (`sonyDevice.js` `SonyUUIDv2`, `956c7b26-d49a-4ba8-b03f-b17d393cb6e2`).
pub const SONY_V2_UUID: Uuid128 = Uuid128([
    0x95, 0x6c, 0x7b, 0x26, 0xd4, 0x9a, 0x4b, 0xa8, 0xb0, 0x3f, 0xb1, 0x7d, 0x39, 0x3c, 0xb6, 0xe2,
]);

/// Serial Port Profile UUID (`deviceUtils.js:7` `SppUUid`, `00001101-0000-1000-8000-00805f9b34fb`).
pub const SPP_UUID: Uuid128 = Uuid128([
    0x00, 0x00, 0x11, 0x01, 0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0x80, 0x5f, 0x9b, 0x34, 0xfb,
]);
/// Bose BMAP service UUID (`boseBudsDevice.js:20` `BoseBudsUUID`,
/// `00000000-deca-fade-deca-deafdecacaff`). Other makers list it too (`docs/bose-id-audit.md`), so it never
/// names a Bose device by itself: `bose::models::match_bose` also needs Bose's vendor id and a known product.
pub const BOSE_UUID: Uuid128 = Uuid128([
    0x00, 0x00, 0x00, 0x00, 0xde, 0xca, 0xfa, 0xde, 0xde, 0xca, 0xde, 0xaf, 0xde, 0xca, 0xca, 0xff,
]);
/// Samsung MEP service UUID (`galaxyBudsConfig.js:78` `SamsungMepSppUUID`,
/// `f8620674-a1ed-41ab-a8b9-de9ad655729d`).
pub const GALAXY_MEP_UUID: Uuid128 = Uuid128([
    0xf8, 0x62, 0x06, 0x74, 0xa1, 0xed, 0x41, 0xab, 0xa8, 0xb9, 0xde, 0x9a, 0xd6, 0x55, 0x72, 0x9d,
]);
/// Original Galaxy Buds legacy profile UUID (`galaxyBudsConfig.js:79` `BudsLegacyUUID`,
/// `00001102-0000-1000-8000-00805f9b34fd`).
pub const GALAXY_LEGACY_UUID: Uuid128 = Uuid128([
    0x00, 0x00, 0x11, 0x02, 0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0x80, 0x5f, 0x9b, 0x34, 0xfd,
]);

/// Serial service of the Galaxy Buds2 and later, `2e73a4ad-332d-41fc-90e2-16bef06523f2`.
// derived-doc: PairFree data/samsung/devices.json `service_uuid` and docs/samsung/PROTOCOL.md
// section 1, commit 46e760b, which take it from GalaxyBudsClient at 754b6fd.
pub const GALAXY_NEW_SPP_UUID: Uuid128 = Uuid128([
    0x2e, 0x73, 0xa4, 0xad, 0x33, 0x2d, 0x41, 0xfc, 0x90, 0xe2, 0x16, 0xbe, 0xf0, 0x65, 0x23, 0xf2,
]);

/// Google Fast Pair message stream UUID (`gfpsConfig.js:4` `GfpsUUID`,
/// `df21fe2c-2515-4fdb-8886-f12c4d67927c`).
pub const GFPS_UUID: Uuid128 = Uuid128([
    0xdf, 0x21, 0xfe, 0x2c, 0x25, 0x15, 0x4f, 0xdb, 0x88, 0x86, 0xf1, 0x2c, 0x4d, 0x67, 0x92, 0x7c,
]);
/// Google Pixel Buds Maestro service UUID (`gfpsDevice.js:18`,
/// `25e97ff7-24ce-4c4c-8951-f764a708f7b5`): a device that advertises it is not handled as Fast Pair.
pub const GOOGLE_MAESTRO_UUID: Uuid128 = Uuid128([
    0x25, 0xe9, 0x7f, 0xf7, 0x24, 0xce, 0x4c, 0x4c, 0x89, 0x51, 0xf7, 0x64, 0xa7, 0x08, 0xf7, 0xb5,
]);

/// The OPPO-family vendor RFCOMM service (`opoBudsDevice.js:16` `OpoBudsUUID`,
/// `0000079a-d102-11e1-9b23-00025b00a5a5`).
pub const OPPO_UUID: Uuid128 = Uuid128([
    0x00, 0x00, 0x07, 0x9a, 0xd1, 0x02, 0x11, 0xe1, 0x9b, 0x23, 0x00, 0x02, 0x5b, 0x00, 0xa5, 0xa5,
]);
/// The RFCOMM service some older OPPO-family models have instead of [`OPPO_UUID`]
/// (`00001107-d102-11e1-9b23-00025b00a5a5`). It belongs to the Bluetooth chip, not to the maker:
/// Jabra, Fairphone, Moondrop and other devices have it too, so it never names the family alone
/// (`oppo::models::on_shared_service`).
pub const OPPO_SHARED_UUID: Uuid128 = Uuid128([
    0x00, 0x00, 0x11, 0x07, 0xd1, 0x02, 0x11, 0xe1, 0x9b, 0x23, 0x00, 0x02, 0x5b, 0x00, 0xa5, 0xa5,
]);

/// What the OS tells us about a paired device before any connection.
#[derive(Debug, Clone, Copy)]
pub struct DeviceFacts<'a> {
    /// The advertised device name, if known.
    pub name: Option<&'a str>,
    /// The BlueZ-style modalias (`bluetooth:vXXXXpXXXXdXXXX`), if known.
    pub modalias: Option<&'a str>,
    /// Service UUIDs the device advertises.
    pub uuids: &'a [Uuid128],
}

/// The Sony protocol family, chosen by the UUID the device advertises.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    /// Sony protocol v1.
    SonyV1,
    /// Sony protocol v2.
    SonyV2,
}

/// How a model's name is matched.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameRule {
    /// The name contains this text (upstream `/.*X.*/`).
    Contains(&'static str),
    /// The name equals one of these (upstream `/^(A|B)$/`).
    OneOf(&'static [&'static str]),
}

impl NameRule {
    pub(crate) fn matches(&self, name: &str) -> bool {
        match self {
            Self::Contains(part) => name.contains(part),
            Self::OneOf(names) => names.contains(&name),
        }
    }
}

/// Which multipoint parts a model has (upstream `dualConnection`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DualConnection {
    /// Shows which device holds the connection (`hasRoutingIndicator`).
    pub routing_indicator: bool,
    /// Lets the user choose the routing (`hasRoutingControl`).
    pub routing_control: bool,
    /// Has the active-connection fix (`hasActiveFix`).
    pub active_fix: bool,
}

/// What a Sony earbud's touch sensor does (upstream `ButtonModes`, `sonyConfig.js` :175-182;
/// mos9527 `ProtocolV2T1.hpp` `Preset`). Sent and read as one byte per earbud.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum TouchFunction {
    /// Noise control (`AMBIENT_SOUND_CONTROL`, 0x00; upstream key `amb`).
    NoiseControl,
    /// Noise control and Quick Access (`AMBIENT_SOUND_CONTROL_QA`, 0x35; upstream key `ambqa`).
    NoiseControlQuickAccess,
    /// Volume (`VOLUME_CONTROL`, 0x10; upstream key `vol`).
    Volume,
    /// Playback (`PLAYBACK_CONTROL`, 0x20; upstream key `pb`).
    Playback,
    /// The next and the previous track (`TRACK_CONTROL`, 0x21; mos9527 alone, from Sony's app).
    Tracks,
    /// Quick Access (`QUICK_ACCESS`, 0x36; mos9527 alone, from Sony's app).
    QuickAccess,
    /// The listening mode and Quick Access (`LISTENING_MODE_QUICK_ACCESS`, 0x46; mos9527 alone, from Sony's app; a real
    /// `LinkBuds` Clip reports it).
    ListeningModeQuickAccess,
    /// Noise control and the listening mode (`AMBIENT_SOUND_CONTROL_LISTENING_MODE`, 0x47; mos9527 alone, from Sony's app).
    NoiseControlListeningMode,
    /// Nothing (`NO_FUNCTION`, 0xFF; upstream key `na`).
    Nothing,
    /// A byte this table does not name, kept as read (rule A9).
    Unknown(u8),
}

impl TouchFunction {
    /// The function a byte names.
    pub const fn from_code(code: u8) -> Self {
        match code {
            0x00 => Self::NoiseControl,
            0x35 => Self::NoiseControlQuickAccess,
            0x10 => Self::Volume,
            0x20 => Self::Playback,
            0x21 => Self::Tracks,
            0x36 => Self::QuickAccess,
            0x46 => Self::ListeningModeQuickAccess,
            0x47 => Self::NoiseControlListeningMode,
            0xFF => Self::Nothing,
            other => Self::Unknown(other),
        }
    }

    /// The byte for this function, or `None` for [`TouchFunction::Unknown`] (never sent).
    pub const fn code(self) -> Option<u8> {
        match self {
            Self::NoiseControl => Some(0x00),
            Self::NoiseControlQuickAccess => Some(0x35),
            Self::Volume => Some(0x10),
            Self::Playback => Some(0x20),
            Self::Tracks => Some(0x21),
            Self::QuickAccess => Some(0x36),
            Self::ListeningModeQuickAccess => Some(0x46),
            Self::NoiseControlListeningMode => Some(0x47),
            Self::Nothing => Some(0xFF),
            Self::Unknown(_) => None,
        }
    }
}

/// The modes a Sony noise control steps through (upstream `AmbientButtonMode`, `sonyConfig.js`
/// :184-189; mos9527 `ProtocolV2T1.hpp` `Function` 0x01-0x04).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum NcCycle {
    /// Noise cancelling, ambient sound, off (`NC_ASM_OFF`, 0x01).
    NcAmbientOff,
    /// Noise cancelling, ambient sound (`NC_ASM`, 0x02).
    NcAmbient,
    /// Noise cancelling, off (`NC_OFF`, 0x03).
    NcOff,
    /// Ambient sound, off (`ASM_OFF`, 0x04).
    AmbientOff,
    /// A byte this table does not name, kept as read (rule A9).
    Unknown(u8),
}

impl NcCycle {
    /// The cycle a byte names.
    pub const fn from_code(code: u8) -> Self {
        match code {
            0x01 => Self::NcAmbientOff,
            0x02 => Self::NcAmbient,
            0x03 => Self::NcOff,
            0x04 => Self::AmbientOff,
            other => Self::Unknown(other),
        }
    }

    /// The byte for this cycle, or `None` for [`NcCycle::Unknown`] (never sent).
    pub const fn code(self) -> Option<u8> {
        match self {
            Self::NcAmbientOff => Some(0x01),
            Self::NcAmbient => Some(0x02),
            Self::NcOff => Some(0x03),
            Self::AmbientOff => Some(0x04),
            Self::Unknown(_) => None,
        }
    }
}

/// Features a Sony model has, per its upstream config. A control is shown only if its flag is set.
#[expect(
    clippy::struct_excessive_bools,
    reason = "one flag per upstream capability; this is a capability table"
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SonyCaps {
    /// Noise-control / ambient-sound modes (`ambientSoundControl`).
    pub ambient_sound_control: bool,
    /// Wind noise reduction (`windNoiseReduction`).
    pub wind_noise_reduction: bool,
    /// Six-band equalizer (`equalizerSixBands`).
    pub equalizer_six_bands: bool,
    /// Ten-band equalizer (`equalizerTenBands`).
    pub equalizer_ten_bands: bool,
    /// Speak-to-chat (`speakToChatEnabled`).
    pub speak_to_chat: bool,
    /// Audio upsampling, DSEE (`audioUpsampling`).
    pub audio_upsampling: bool,
    /// Power off when taken off (`automaticPowerOffWhenTakenOff`).
    pub auto_power_off_when_taken_off: bool,
    /// Pause playback when taken off (`pauseWhenTakenOff`).
    pub pause_when_taken_off: bool,
    /// Voice notifications (`voiceNotifications`).
    pub voice_notifications: bool,
    /// Speak-to-chat can be configured: sensitivity and timeout (`speakToChatConfig`).
    pub speak_to_chat_config: bool,
    /// Automatic power off by a timer (`automaticPowerOffByTime`).
    pub auto_power_off_by_time: bool,
    /// Multipoint connection settings present (`dualConnection`); the flags say which parts.
    pub dual_connection: Option<DualConnection>,
    /// The model has ambient sound but no noise cancelling (`noNoiseCancelling`).
    pub no_noise_cancelling: bool,
    /// The functions each earbud's touch sensor can have, in upstream order
    /// (`buttonModesLeftRight`); empty when the model has none. Protocol v2 only.
    pub touch_functions: &'static [TouchFunction],
    /// The noise control steps through a chosen set of modes (`ambientSoundControlButtonMode`).
    /// Protocol v2 only.
    pub nc_cycle: bool,
    /// Two independent sources agree on the ten-band equalizer write for this model (ours, not an
    /// upstream flag; `docs/sony-id-audit.md`).
    pub ten_band_writes: bool,
    /// Two independent sources agree on the noise-control write of the adaptive-ambient type
    /// (`0x19`) for this model (ours, not an upstream flag; `docs/sony-id-audit.md`).
    pub adaptive_ambient_writes: bool,
    /// The equalizer types (the byte after `58`) with which two separate sources choose a preset of
    /// this model's ten-band equalizer; empty when none does (ours; `docs/sony-id-audit.md`).
    pub ten_band_preset_types: &'static [u8],
    /// Two separate sources agree on the noise-control write of type `0x16` for this model (ours;
    /// `docs/sony-id-audit.md`).
    pub dual_single_writes: bool,
    /// Two separate sources agree on the protocol v2 command of the voice notifications (`46 01`,
    /// `48 01`) for this model (ours; `docs/sony-id-audit.md`).
    pub voice_guidance: bool,
    /// Pause when taken off is only read: one source has it on this model (ours).
    pub pause_read_only: bool,
    /// The equalizer and DSEE are read and set only when the device's own function list names them
    /// (the other settings always go by it, where the list has a function for them).
    pub by_list: bool,
    /// The model is only read: nothing is changed on it, because only one source knows it (ours).
    pub read_only: bool,
}

impl SonyCaps {
    /// No capabilities; entries start here and switch on what upstream lists.
    pub const NONE: Self = Self {
        ambient_sound_control: false,
        wind_noise_reduction: false,
        equalizer_six_bands: false,
        equalizer_ten_bands: false,
        speak_to_chat: false,
        audio_upsampling: false,
        auto_power_off_when_taken_off: false,
        pause_when_taken_off: false,
        voice_notifications: false,
        speak_to_chat_config: false,
        auto_power_off_by_time: false,
        dual_connection: None,
        no_noise_cancelling: false,
        touch_functions: &[],
        nc_cycle: false,
        ten_band_writes: false,
        adaptive_ambient_writes: false,
        ten_band_preset_types: &[],
        dual_single_writes: false,
        voice_guidance: false,
        pause_read_only: false,
        by_list: false,
        read_only: false,
    };
}

/// One supported model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModelEntry {
    /// Model name (`name` in the upstream config).
    pub name: &'static str,
    /// Kind of device.
    pub class: DeviceClass,
    /// Prefix such as `v054Cp0D58` looked for inside the modalias, if upstream has one.
    pub modalias_prefix: Option<&'static str>,
    /// How the advertised name is matched.
    pub name_rule: NameRule,
    /// Parts that report a battery.
    pub parts: &'static [Part],
    /// Capability flags.
    pub caps: SonyCaps,
}

impl ModelEntry {
    fn matches(&self, facts: &DeviceFacts<'_>, modalias: &str) -> bool {
        self.modalias_prefix.is_some_and(|p| modalias.contains(p))
            || facts.name.is_some_and(|n| self.name_rule.matches(n))
    }
}

/// A matched device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModelMatch {
    /// The table entry.
    pub model: &'static ModelEntry,
    /// The protocol family.
    pub family: Family,
    /// The advertised UUID that selected the family.
    pub profile_uuid: Uuid128,
}

/// Outcome of matching a device against the model table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatchResult {
    /// A known Sony model.
    Matched(ModelMatch),
    /// Not a supported device (no Sony UUID, or no table entry matches).
    NotSupported,
    /// Sony UUID present but the OS has not reported the modalias yet.
    NeedsModalias,
}

/// Matches a device against the Sony table.
///
/// Family (as upstream `SonyDevice._initialize`): v2 if the v2 UUID is advertised, even when v1
/// is also present; v1 only when v1 alone is advertised; neither is [`MatchResult::NotSupported`].
/// Without a modalias (or an empty one) the answer is [`MatchResult::NeedsModalias`]. Otherwise
/// the first entry in table order whose modalias prefix is contained in the modalias or whose
/// name rule matches the name wins (upstream `SonyConfiguration.find`). A missing name never
/// matches by name (our choice; upstream would test the text "undefined").
#[must_use]
pub fn match_device(facts: &DeviceFacts<'_>) -> MatchResult {
    let (family, profile_uuid) = if facts.uuids.contains(&SONY_V2_UUID) {
        (Family::SonyV2, SONY_V2_UUID)
    } else if facts.uuids.contains(&SONY_V1_UUID) {
        (Family::SonyV1, SONY_V1_UUID)
    } else {
        return MatchResult::NotSupported;
    };
    let Some(modalias) = facts.modalias.filter(|m| !m.is_empty()) else {
        return MatchResult::NeedsModalias;
    };
    match SONY_MODELS.iter().find(|m| m.matches(facts, modalias)) {
        Some(model) => MatchResult::Matched(ModelMatch {
            model,
            family,
            profile_uuid,
        }),
        None => MatchResult::NotSupported,
    }
}

#[cfg(test)]
mod tests {
    // derived-upstream: opoBudsDevice.js:16 `OpoBudsUUID`, c7d169b.
    #[test]
    fn oppo_uuid_is_upstream() {
        assert_eq!(
            Uuid128::parse("0000079a-d102-11e1-9b23-00025b00a5a5"),
            Some(OPPO_UUID)
        );
    }

    // provenance: derived-upstream: Omega-Destroyer/PairFree 0ebba78,
    // data/oneplus/reports/OPPOEncoBuds2Pro_068010_0.18.1.txt: a real Enco Buds2 Pro lists this
    // service and not 0000079a.
    #[test]
    fn the_shared_uuid_is_the_one_older_models_list() {
        assert_eq!(
            Uuid128::parse("00001107-d102-11e1-9b23-00025b00a5a5"),
            Some(OPPO_SHARED_UUID)
        );
    }

    #[test]
    fn no_other_family_shares_the_uuid() {
        for other in [
            SONY_V1_UUID,
            SONY_V2_UUID,
            SPP_UUID,
            GALAXY_MEP_UUID,
            GALAXY_LEGACY_UUID,
        ] {
            assert_ne!(OPPO_UUID, other);
        }
    }

    use super::*;
    use crate::sony::models::SONY_MODELS;

    const V1: &str = "96cc203e-5068-46ad-b32d-e316f5e069ba";
    const V2: &str = "956c7b26-d49a-4ba8-b03f-b17d393cb6e2";

    fn uuid(s: &str) -> Uuid128 {
        Uuid128::parse(s).unwrap()
    }

    fn matched(r: MatchResult) -> ModelMatch {
        match r {
            MatchResult::Matched(m) => m,
            other @ (MatchResult::NotSupported | MatchResult::NeedsModalias) => {
                panic!("expected a match, got {other:?}")
            }
        }
    }

    // derived-upstream: cfg/WH-1000XM4.js modaliasPrefix 'v054Cp0D58', sonyDevice.js SonyUUIDv1, c7d169b
    #[test]
    fn xm4_matches_by_modalias_on_v1() {
        let u = [uuid(V1)];
        let r = match_device(&DeviceFacts {
            name: Some("Studio Cans"),
            modalias: Some("bluetooth:v054Cp0D58d0C00"),
            uuids: &u,
        });
        assert!(
            matches!(r, MatchResult::Matched(m) if m.model.name == "WH-1000XM4" && m.family == Family::SonyV1)
        );
    }

    // observed: on Windows the XM4's device node gives VIDSource 2 (USB-IF), VID 0x054C,
    // PID 0x0D58 and no product version (Windows 11 Pro 10.0.26300, device-center v0.1.12,
    // firmware not recorded, 2026-12-14), which the WinRT backend turns into this modalias;
    // derived-upstream: cfg/WH-1000XM4.js modaliasPrefix 'v054Cp0D58', c7d169b
    #[test]
    fn xm4_matches_by_usb_source_modalias_without_a_version() {
        let u = [uuid(V1)];
        let r = match_device(&DeviceFacts {
            name: Some("Studio Cans"),
            modalias: Some("usb:v054Cp0D58d0000"),
            uuids: &u,
        });
        assert!(
            matches!(r, MatchResult::Matched(m) if m.model.name == "WH-1000XM4" && m.family == Family::SonyV1)
        );
    }

    // derived-upstream: cfg/WH-1000XM4.js pattern /.*WH-1000XM4.*/, c7d169b
    #[test]
    fn name_match_when_modalias_unknown_prefix() {
        let u = [uuid(V1)];
        let m = matched(match_device(&DeviceFacts {
            name: Some("WH-1000XM4"),
            modalias: Some("bluetooth:v0000p0000"),
            uuids: &u,
        }));
        assert_eq!(m.model.name, "WH-1000XM4");
    }

    // derived-upstream: sonyDevice.js isSony: no Sony UUID returns supported 'no', c7d169b
    #[test]
    fn no_sony_uuid_is_not_supported() {
        let r = match_device(&DeviceFacts {
            name: Some("WH-1000XM4"),
            modalias: Some("bluetooth:v054Cp0D58d0C00"),
            uuids: &[],
        });
        assert_eq!(r, MatchResult::NotSupported);
    }

    // derived-upstream: sonyDevice.js isSony: Sony UUID without Modalias returns 'pending', c7d169b
    #[test]
    fn missing_modalias_needs_modalias() {
        let u = [uuid(V1)];
        let r = match_device(&DeviceFacts {
            name: Some("WH-1000XM4"),
            modalias: None,
            uuids: &u,
        });
        assert_eq!(r, MatchResult::NeedsModalias);
    }

    // derived-upstream: cfg/WH-1000XM5.js modaliasPrefix 'v054Cp0DF0' (v2); sonyDevice.js SonyUUIDv2, c7d169b
    #[test]
    fn v2_uuid_selects_v2_family() {
        let u = [uuid(V2)];
        let m = matched(match_device(&DeviceFacts {
            name: Some("Studio Cans"),
            modalias: Some("bluetooth:v054Cp0DF0d0100"),
            uuids: &u,
        }));
        assert_eq!(m.model.name, "WH-1000XM5");
        assert_eq!(m.family, Family::SonyV2);
        assert_eq!(m.profile_uuid, uuid(V2));
    }

    // derived-upstream: sonyDevice.js:_initialize, c7d169b
    #[test]
    fn v2_wins_when_both_uuids_advertised() {
        let u = [uuid(V2), uuid(V1)];
        let m = matched(match_device(&DeviceFacts {
            name: None,
            modalias: Some("bluetooth:v054Cp0D58d0C00"),
            uuids: &u,
        }));
        assert_eq!(m.family, Family::SonyV2);
        assert_eq!(m.profile_uuid, uuid(V2));
    }

    // derived-upstream: sonyConfig.js SonyConfiguration lists 23 configs with distinct names, c7d169b;
    // observed: plus LinkBuds Clip, which upstream does not have (mos9527 tests/WF-LC900-2.0.3, 6d6296ad)
    // plus WH-1000XM4C, which upstream does not have (duckysilicon/BudsLink 61fb995)
    // plus WH-CH520, which upstream does not have (ridhomujizat/halo-sony-mac 620d3bf)
    // plus LinkBuds Open, which upstream does not have (mos9527 docs/device-support/WF-L910.md, 04fedec)
    #[test]
    fn table_has_27_unique_names() {
        let mut names: Vec<&str> = SONY_MODELS.iter().map(|m| m.name).collect();
        assert_eq!(names.len(), 27);
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), 27);
    }

    // derived-upstream: cfg/LinkBuds.js pattern /^LinkBuds$/, cfg/LinkBudsS.js pattern /.*LinkBuds S.*/, cfg/LinkBudsFit.js pattern /.*LinkBuds Fit.*/, c7d169b
    #[test]
    fn linkbuds_names_pick_the_right_entry() {
        let u = [uuid(V2)];
        let by_name = |n: &str| {
            matched(match_device(&DeviceFacts {
                name: Some(n),
                modalias: Some("bluetooth:v0000p0000"),
                uuids: &u,
            }))
            .model
            .name
        };
        assert_eq!(by_name("LinkBuds"), "LinkBuds");
        assert_eq!(by_name("LinkBuds S"), "LinkBuds S");
        assert_eq!(by_name("LinkBuds Fit"), "LinkBuds Fit");
        // observed: mos9527 docs/device-support/WF-LC900.md L5, 6d6296ad (the name it reports).
        assert_eq!(by_name("LinkBuds Clip"), "LinkBuds Clip");
        assert_eq!(by_name("LinkBuds Open"), "LinkBuds Open");
        assert_eq!(by_name("Studio LinkBuds S"), "LinkBuds S");
        // /^LinkBuds$/ is anchored, so a longer name without a sibling suffix matches nothing.
        let r = match_device(&DeviceFacts {
            name: Some("LinkBudsX"),
            modalias: Some("bluetooth:v0000p0000"),
            uuids: &u,
        });
        assert_eq!(r, MatchResult::NotSupported);
    }

    // Which models may be written on a single-family feature is a safety decision (rule H2): each
    // needs an official source or two separate ones, at `sony::rests_on`. This pins the exact sets.
    // provenance: derived-doc, Sony-Sound-Studio docs/compatibility/evidence.md (c089ec8f) and
    // mos9527 docs/device-support (6d6296ad), both read 2026-12-21.
    #[test]
    fn only_the_models_with_a_source_are_written() {
        let names = |flag: fn(&SonyCaps) -> bool| -> Vec<&str> {
            SONY_MODELS
                .iter()
                .filter(|m| flag(&m.caps))
                .map(|m| m.name)
                .collect()
        };
        // More since 2026-12-25; the sources of each are in `sony::v2::opened_tests`.
        assert_eq!(
            names(|c| c.ten_band_writes),
            ["WF-1000XM6", "WH-1000XM4C", "WH-1000XM6", "LinkBuds Clip"]
        );
        assert_eq!(
            names(|c| c.adaptive_ambient_writes),
            ["LinkBuds Fit", "WF-1000XM6", "WH-1000XM6"]
        );
        assert_eq!(
            names(|c| !c.ten_band_preset_types.is_empty()),
            ["WF-1000XM6", "WH-1000XM6", "LinkBuds Clip"]
        );
        assert_eq!(
            names(|c| c.dual_single_writes),
            ["WH-1000XM4C", "WH-XB910N"]
        );
        assert_eq!(names(|c| c.pause_read_only), ["WH-1000XM4C"]);
        assert_eq!(
            names(|c| c.by_list),
            ["WH-1000XM4C", "WH-CH520", "LinkBuds Open"]
        );
        assert_eq!(
            names(|c| c.voice_guidance),
            [
                "LinkBuds",
                "LinkBuds S",
                "Sony ULT",
                "WF-1000XM5",
                "WF-1000XM6",
                "WF-C500",
                "WF-C510",
                "WF-C700N",
                "WH-1000XM5",
                "WH-CH720N",
                "WI-C100",
                "LinkBuds Clip",
                "LinkBuds Open"
            ]
        );
        assert_eq!(names(|c| c.read_only), [""; 0]);
    }

    // provenance: observed, the name and modalias BlueZ gives for a real WH-1000XM4C, which offers
    // the v2 service (BudsLink issue 158 and duckysilicon/BudsLink 61fb995, read 2026-12-21). It
    // is another model: its noise control is of a type the WH-1000XM4 does not have.
    #[test]
    fn xm4c_is_not_an_xm4() {
        let u = [uuid(V2)];
        let named = |name: &str, modalias: &str| {
            matched(match_device(&DeviceFacts {
                name: Some(name),
                modalias: Some(modalias),
                uuids: &u,
            }))
            .model
            .name
        };
        assert_eq!(named("WH-1000XM4C", "usb:v054Cp1020d0112"), "WH-1000XM4C");
        // By either fact alone: a renamed device, and a modalias that says nothing.
        assert_eq!(named("Studio Cans", "usb:v054Cp1020d0112"), "WH-1000XM4C");
        assert_eq!(named("WH-1000XM4C", "bluetooth:v0000p0000"), "WH-1000XM4C");
        assert_eq!(named("WH-1000XM4", "usb:v054Cp0D58d0C00"), "WH-1000XM4");
        // Only read until 2026-12-28.
        assert!(!model("LinkBuds Clip").caps.read_only);
        assert!(!model("WH-1000XM4").caps.read_only);
    }

    // derived-upstream: cfg/Sony-ULT.js pattern /^(Sony ULT|ULT WEAR)$/, c7d169b
    #[test]
    fn sony_ult_matches_exact_names_only() {
        let u = [uuid(V2)];
        for (n, ok) in [
            ("Sony ULT", true),
            ("ULT WEAR", true),
            ("Sony ULT 2", false),
        ] {
            let r = match_device(&DeviceFacts {
                name: Some(n),
                modalias: Some("bluetooth:v0000p0000"),
                uuids: &u,
            });
            assert_eq!(matches!(r, MatchResult::Matched(_)), ok, "{n}");
        }
    }

    // derived-upstream: sonyDevice.js SonyConfiguration.find: one pass in table order, each entry tried by modalias then name, c7d169b
    #[test]
    fn first_entry_in_table_order_wins() {
        let u = [uuid(V2)];
        // Modalias of WH-1000XM5 but name of WF-1000XM4: WF-1000XM4 comes first in the table.
        let m = matched(match_device(&DeviceFacts {
            name: Some("WF-1000XM4"),
            modalias: Some("bluetooth:v054Cp0DF0d0100"),
            uuids: &u,
        }));
        assert_eq!(m.model.name, "WF-1000XM4");
    }

    fn model(name: &str) -> &'static ModelEntry {
        SONY_MODELS.iter().find(|m| m.name == name).unwrap()
    }

    // derived-upstream: deviceConfigs/WH-1000XM4.js, c7d169b
    #[test]
    fn xm4_new_caps() {
        let c = model("WH-1000XM4").caps;
        assert!(c.speak_to_chat && c.speak_to_chat_config && !c.auto_power_off_by_time);
        assert_eq!(
            c.dual_connection,
            Some(DualConnection {
                routing_indicator: true,
                routing_control: false,
                active_fix: false
            })
        );
    }

    // derived-upstream: deviceConfigs/WH-1000XM3.js, c7d169b
    #[test]
    fn xm3_has_timed_power_off_and_no_speak_to_chat() {
        let c = model("WH-1000XM3").caps;
        assert!(
            c.auto_power_off_by_time
                && !c.speak_to_chat
                && !c.pause_when_taken_off
                && c.dual_connection.is_none()
        );
    }

    // derived-upstream: one deviceConfigs/<name>.js per row (speakToChatConfig,
    // automaticPowerOffByTime, dualConnection.{hasRoutingIndicator,hasRoutingControl,hasActiveFix}), c7d169b
    #[test]
    fn every_model_matches_upstream_new_caps() {
        type Dual = Option<(bool, bool, bool)>;
        const FULL: Dual = Some((true, true, true));
        const IND: Dual = Some((true, false, false));
        // (name, speakToChatConfig, automaticPowerOffByTime, dualConnection)
        let table: [(&str, bool, bool, Dual); 27] = [
            ("LinkBuds", true, false, FULL),     // LinkBuds.js
            ("LinkBuds Fit", true, false, FULL), // LinkBudsFit.js
            ("LinkBuds S", true, false, FULL),   // LinkBudsS.js
            ("Sony ULT", false, false, None),    // Sony-ULT.js
            ("WF-1000XM3", false, false, None),  // WF-1000XM3.js
            ("WF-1000XM4", false, false, FULL),  // WF-1000XM4.js
            ("WF-1000XM5", true, false, FULL),   // WF-1000XM5.js
            ("WF-1000XM6", true, false, FULL),   // WF-1000XM6.js
            ("WF-C500", false, false, None),     // WF-C500.js
            ("WF-C510", false, false, None),     // WF-C510.js
            ("WF-C700N", false, true, FULL),     // WF-C700N.js
            ("WF-C710N", false, false, None),    // WF-C710N.js
            ("WF-SP800N", false, false, None),   // WF-SP800N.js
            ("WH-1000XM2", false, false, None),  // WH-1000XM2.js
            ("WH-1000XM3", false, true, None),   // WH-1000XM3.js
            // not upstream; duckysilicon/BudsLink 61fb995 WH-1000XM4C.js (no speakToChatConfig)
            ("WH-1000XM4C", false, false, IND),
            ("WH-1000XM4", true, false, IND),  // WH-1000XM4.js
            ("WH-1000XM5", true, false, FULL), // WH-1000XM5.js
            ("WH-1000XM6", true, false, FULL), // WH-1000XM6.js
            // not upstream
            ("WH-CH520", false, false, None),
            ("WH-CH720N", false, true, IND), // WH-CH720N.js, but by time: mos9527 f918ec3
            ("WH-XB900N", false, true, None), // WH-XB900N.js
            ("WH-XB910N", false, false, IND), // WH-XB910N.js
            ("WI-C100", false, false, None), // WI-C100.js
            ("WI-SP600N", false, false, None), // WI-SP600N.js
            // observed: not upstream; mos9527 tests/WF-LC900-2.0.3, 6d6296ad (its support list has
            // neither setting; it lists the paired hosts and which one plays)
            ("LinkBuds Clip", false, false, IND),
            // not upstream; mos9527 docs/device-support/WF-L910.md, 04fedec: speak-to-chat works; "Connect to 2 Devices" in part
            ("LinkBuds Open", true, false, IND),
        ];
        assert_eq!(table.len(), SONY_MODELS.len());
        for (name, cfg, by_time, dual) in table {
            let c = model(name).caps;
            assert_eq!(c.speak_to_chat_config, cfg, "{name} speak_to_chat_config");
            assert_eq!(
                c.auto_power_off_by_time, by_time,
                "{name} auto_power_off_by_time"
            );
            let want =
                dual.map(
                    |(routing_indicator, routing_control, active_fix)| DualConnection {
                        routing_indicator,
                        routing_control,
                        active_fix,
                    },
                );
            assert_eq!(c.dual_connection, want, "{name} dual_connection");
        }
    }

    // derived-upstream: deviceConfigs/WH-1000XM4.js capability flags and batterySingle, c7d169b
    #[test]
    fn xm4_entry_is_translated() {
        let m = SONY_MODELS.iter().find(|m| m.name == "WH-1000XM4").unwrap();
        assert_eq!(m.modalias_prefix, Some("v054Cp0D58"));
        assert_eq!(m.parts, &[Part::Single]);
        assert_eq!(m.class, DeviceClass::Headphones);
        let c = &m.caps;
        assert!(c.ambient_sound_control && c.wind_noise_reduction && c.equalizer_six_bands);
        assert!(c.speak_to_chat && c.audio_upsampling && c.dual_connection.is_some());
        assert!(c.auto_power_off_when_taken_off && c.pause_when_taken_off && c.voice_notifications);
        assert!(!c.equalizer_ten_bands && !c.no_noise_cancelling);
    }

    // derived-upstream: cfg/WF-C500.js batteryDual without batteryCase; cfg/WF-1000XM4.js batteryDual+batteryCase, c7d169b
    #[test]
    fn parts_follow_battery_flags() {
        let parts = |n: &str| SONY_MODELS.iter().find(|m| m.name == n).unwrap().parts;
        assert_eq!(parts("WF-C500"), &[Part::Left, Part::Right]);
        assert_eq!(parts("WF-1000XM4"), &[Part::Left, Part::Right, Part::Case]);
    }

    // derived-upstream: cfg/WF-C510.js noNoiseCancelling, c7d169b
    #[test]
    fn wf_c510_has_no_noise_cancelling() {
        let m = SONY_MODELS.iter().find(|m| m.name == "WF-C510").unwrap();
        assert!(m.caps.no_noise_cancelling);
    }

    #[test]
    fn uuid_parse_rejects_malformed() {
        assert!(Uuid128::parse("96cc203e506846adb32de316f5e069ba").is_none());
        assert!(Uuid128::parse("96cc203e-5068-46ad-b32d-e316f5e069bz").is_none());
        assert!(Uuid128::parse("").is_none());
        assert_eq!(
            Uuid128::parse("96CC203E-5068-46AD-B32D-E316F5E069BA"),
            Uuid128::parse(V1)
        );
    }
}
