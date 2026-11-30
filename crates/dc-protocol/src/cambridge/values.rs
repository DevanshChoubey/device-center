// Ported from BudsLink (https://github.com/maniacx/BudsLink), cambridgeBuds/cambridgeBudsConfig.js, cambridgeBuds/deviceConfigs/MelomaniaA100.js, commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The values a Cambridge Audio device reports and accepts, with their wire codes.
//!
//! Open device values (noise mode, voice prompt, EQ slot, battery id) keep an `Unknown(raw)`
//! variant, so a code a firmware adds later is shown as unrecognised and never guessed (rule A3).

/// Noise control mode (`NoiseControl`, cambridgeBudsConfig.js:98-102).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoiseControl {
    /// Noise control off (0x00).
    Off,
    /// Active noise cancelling (0x01).
    Anc,
    /// Transparency (0x02).
    Transparency,
    /// A code this table does not name.
    Unknown(u8),
}

impl NoiseControl {
    /// The mode for a wire code.
    pub fn from_raw(raw: u8) -> Self {
        match raw {
            0x00 => Self::Off,
            0x01 => Self::Anc,
            0x02 => Self::Transparency,
            other => Self::Unknown(other),
        }
    }

    /// The wire code.
    pub fn raw(self) -> u8 {
        match self {
            Self::Off => 0x00,
            Self::Anc => 0x01,
            Self::Transparency => 0x02,
            Self::Unknown(raw) => raw,
        }
    }
}

/// Voice prompt language or tones (`VoicePrompt`, cambridgeBudsConfig.js:108-120).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoicePrompt {
    /// Prompts off (0xFF).
    Off,
    /// Tones only (0x00).
    Tones,
    /// English (0x01).
    English,
    /// German (0x02).
    German,
    /// Spanish (0x03).
    Spanish,
    /// Italian (0x04).
    Italian,
    /// Korean (0x06).
    Korean,
    /// Cantonese (0x07).
    Cantonese,
    /// Mandarin (0x08).
    Mandarin,
    /// French (0x09).
    French,
    /// Southwark (0x0A).
    Southwark,
    /// A code this table does not name.
    Unknown(u8),
}

impl VoicePrompt {
    /// The prompt for a wire code.
    pub fn from_raw(raw: u8) -> Self {
        match raw {
            0xFF => Self::Off,
            0x00 => Self::Tones,
            0x01 => Self::English,
            0x02 => Self::German,
            0x03 => Self::Spanish,
            0x04 => Self::Italian,
            0x06 => Self::Korean,
            0x07 => Self::Cantonese,
            0x08 => Self::Mandarin,
            0x09 => Self::French,
            0x0A => Self::Southwark,
            other => Self::Unknown(other),
        }
    }

    /// The wire code.
    pub fn raw(self) -> u8 {
        match self {
            Self::Off => 0xFF,
            Self::Tones => 0x00,
            Self::English => 0x01,
            Self::German => 0x02,
            Self::Spanish => 0x03,
            Self::Italian => 0x04,
            Self::Korean => 0x06,
            Self::Cantonese => 0x07,
            Self::Mandarin => 0x08,
            Self::French => 0x09,
            Self::Southwark => 0x0A,
            Self::Unknown(raw) => raw,
        }
    }
}

/// Minutes until the buds power off by themselves; 0 means never (`AutoPowerOff`, :454-458).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PowerOffMinutes(pub u16);

impl PowerOffMinutes {
    /// The three wire bytes `[hours, minutes, 0]` (`autoPowerOffToBytes`, :460-462). Hours above
    /// 255 cannot occur for a `u16` of minutes below 15300 and saturate beyond it.
    pub fn to_bytes(self) -> [u8; 3] {
        let hours = u8::try_from(self.0 / 60).unwrap_or(u8::MAX);
        let minutes = u8::try_from(self.0 % 60).unwrap_or(0);
        [hours, minutes, 0x00]
    }

    /// The minutes in a reply: `h * 60 + m + round(s / 60)` in integers (`bytesToAutoPowerOff`,
    /// :464-469). `None` when fewer than three bytes are present.
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let [hours, minutes, seconds, ..] = *bytes else {
            return None;
        };
        // Math.round(s / 60) for s >= 0 is (s + 30) / 60 in integers.
        let rounded = (u16::from(seconds).saturating_add(30)) / 60;
        let total = u16::from(hours)
            .saturating_mul(60)
            .saturating_add(u16::from(minutes))
            .saturating_add(rounded);
        Some(Self(total))
    }
}

/// The seven user EQ band gains, each a raw `i16` in 1/60 dB as on the wire (rule A8: no floats).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EqGains(pub [i16; 7]);

/// Which EQ the buds are using (`QcUserEqPreset`, :390).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EqSlot {
    /// The user EQ bands (0x3F).
    User,
    /// A built-in preset of the device, by its raw id; the user bands are not in use.
    Builtin(u8),
}

/// The raw id of the user EQ slot.
pub const USER_EQ_SLOT: u8 = 0x3F;

impl EqSlot {
    /// The slot for a wire value.
    pub fn from_raw(raw: u8) -> Self {
        if raw == USER_EQ_SLOT {
            Self::User
        } else {
            Self::Builtin(raw)
        }
    }

    /// The wire value.
    pub fn raw(self) -> u8 {
        match self {
            Self::User => USER_EQ_SLOT,
            Self::Builtin(raw) => raw,
        }
    }
}

/// The named EQ presets of the model table (`MelomaniaA100.js:15-22`). Each is a set of user
/// band gains, written to the user slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EqPreset {
    /// All bands flat.
    Flat,
    /// Blues.
    Blues,
    /// Electronic.
    Electronic,
    /// Natural.
    Natural,
    /// Rock.
    Rock,
    /// Voice.
    Voice,
}

/// A touch gesture (`Gesture`, cambridgeBudsConfig.js:139-144).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gesture {
    /// Single tap (0x00).
    Single,
    /// Double tap (0x05).
    Double,
    /// Triple tap (0x01).
    Triple,
    /// Long press (0x06).
    Long,
}

impl Gesture {
    /// The gesture for a wire code, or `None` for a code the table does not list.
    pub fn from_raw(raw: u8) -> Option<Self> {
        match raw {
            0x00 => Some(Self::Single),
            0x05 => Some(Self::Double),
            0x01 => Some(Self::Triple),
            0x06 => Some(Self::Long),
            _ => None,
        }
    }

    /// The wire code.
    pub fn raw(self) -> u8 {
        match self {
            Self::Single => 0x00,
            Self::Double => 0x05,
            Self::Triple => 0x01,
            Self::Long => 0x06,
        }
    }
}

/// One earbud's touchpad (`Touchpad`, :146-150: right 1, left 2; 3 is both, kept in entries).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// The left earbud (touchpad 2).
    Left,
    /// The right earbud (touchpad 1).
    Right,
}

impl Side {
    /// The touchpad number the gesture entries use.
    pub fn touchpad(self) -> u8 {
        match self {
            Self::Left => 2,
            Self::Right => 1,
        }
    }
}

/// What a touch gesture does (`TouchActions`, :486-495).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TouchAction {
    /// Nothing.
    None,
    /// Play or pause.
    PlayPause,
    /// Next track.
    Next,
    /// Previous track.
    Previous,
    /// Volume up.
    VolumeUp,
    /// Volume down.
    VolumeDown,
    /// Cycle noise control (upstream `ambient`, labelled "Noise Control").
    NoiseControl,
    /// Voice assistant.
    VoiceAssistant,
    /// Entries that match no named action. It is shown, never written.
    Custom,
}

/// Which battery a level in a battery reply belongs to (`QcBatteryId`, :383-388).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BatteryId {
    /// A single battery (0x00).
    Single,
    /// The left earbud (0x01).
    Left,
    /// The right earbud (0x02).
    Right,
    /// The case (0x03).
    Case,
    /// An id this table does not name.
    Unknown(u8),
}

impl BatteryId {
    /// The battery for a wire id.
    pub fn from_raw(raw: u8) -> Self {
        match raw {
            0x00 => Self::Single,
            0x01 => Self::Left,
            0x02 => Self::Right,
            0x03 => Self::Case,
            other => Self::Unknown(other),
        }
    }

    /// The wire id.
    pub fn raw(self) -> u8 {
        match self {
            Self::Single => 0x00,
            Self::Left => 0x01,
            Self::Right => 0x02,
            Self::Case => 0x03,
            Self::Unknown(raw) => raw,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // derived-upstream: cambridgeBudsConfig.js:108-120 (VoicePrompt codes), c7d169b. 0x05 is not
    // in upstream's table.
    #[test]
    fn voice_prompt_codes_round_trip() {
        let known = [
            (0xFF, VoicePrompt::Off),
            (0x00, VoicePrompt::Tones),
            (0x01, VoicePrompt::English),
            (0x02, VoicePrompt::German),
            (0x03, VoicePrompt::Spanish),
            (0x04, VoicePrompt::Italian),
            (0x06, VoicePrompt::Korean),
            (0x07, VoicePrompt::Cantonese),
            (0x08, VoicePrompt::Mandarin),
            (0x09, VoicePrompt::French),
            (0x0A, VoicePrompt::Southwark),
        ];
        for (raw, prompt) in known {
            assert_eq!(VoicePrompt::from_raw(raw), prompt);
            assert_eq!(prompt.raw(), raw);
        }
        assert_eq!(VoicePrompt::from_raw(0x05), VoicePrompt::Unknown(0x05));
        assert_eq!(VoicePrompt::Unknown(0x05).raw(), 0x05);
    }

    // derived-upstream: cambridgeBudsConfig.js:98-102 (NoiseControl), c7d169b.
    #[test]
    fn noise_control_codes() {
        assert_eq!(NoiseControl::from_raw(0), NoiseControl::Off);
        assert_eq!(NoiseControl::from_raw(1), NoiseControl::Anc);
        assert_eq!(NoiseControl::from_raw(2), NoiseControl::Transparency);
        assert_eq!(NoiseControl::from_raw(7), NoiseControl::Unknown(7));
        assert_eq!(NoiseControl::Unknown(7).raw(), 7);
        assert_eq!(NoiseControl::Anc.raw(), 1);
    }

    // derived-upstream: cambridgeBudsConfig.js:58 (QcUserEqPreset 0x3F), c7d169b.
    #[test]
    fn eq_slot_user_is_0x3f() {
        assert_eq!(EqSlot::from_raw(0x3F), EqSlot::User);
        assert_eq!(EqSlot::from_raw(0x01), EqSlot::Builtin(0x01));
        assert_eq!(EqSlot::User.raw(), 0x3F);
        assert_eq!(EqSlot::Builtin(0x01).raw(), 0x01);
    }

    // derived-upstream: cambridgeBudsConfig.js:139-144 (Gesture 00/05/01/06) and :146-150
    // (Touchpad right 1, left 2), c7d169b.
    #[test]
    fn gesture_and_side_codes() {
        for (raw, g) in [
            (0x00, Gesture::Single),
            (0x05, Gesture::Double),
            (0x01, Gesture::Triple),
            (0x06, Gesture::Long),
        ] {
            assert_eq!(Gesture::from_raw(raw), Some(g));
            assert_eq!(g.raw(), raw);
        }
        assert_eq!(Gesture::from_raw(0x02), None);
        assert_eq!(Side::Left.touchpad(), 2);
        assert_eq!(Side::Right.touchpad(), 1);
    }

    // derived-upstream: cambridgeBudsConfig.js:51-56 (QcBatteryId), c7d169b.
    #[test]
    fn battery_ids() {
        assert_eq!(BatteryId::from_raw(0), BatteryId::Single);
        assert_eq!(BatteryId::from_raw(1), BatteryId::Left);
        assert_eq!(BatteryId::from_raw(2), BatteryId::Right);
        assert_eq!(BatteryId::from_raw(3), BatteryId::Case);
        assert_eq!(BatteryId::from_raw(9), BatteryId::Unknown(9));
        assert_eq!(BatteryId::Unknown(9).raw(), 9);
    }

    // derived-upstream: cambridgeBudsConfig.js:128-137 (`bytesToAutoPowerOff`: h*60 + m +
    // Math.round(s/60)) and :124-126 (`autoPowerOffToBytes`), c7d169b. Values worked by hand.
    #[test]
    fn power_off_bytes() {
        assert_eq!(PowerOffMinutes(30).to_bytes(), [0, 30, 0]);
        assert_eq!(PowerOffMinutes(60).to_bytes(), [1, 0, 0]);
        assert_eq!(PowerOffMinutes(0).to_bytes(), [0, 0, 0]);
        assert_eq!(
            PowerOffMinutes::from_bytes(&[1, 0, 0]),
            Some(PowerOffMinutes(60))
        );
        // s = 29 rounds down, s = 30 rounds up (Math.round(0.5) = 1)
        assert_eq!(
            PowerOffMinutes::from_bytes(&[0, 30, 29]),
            Some(PowerOffMinutes(30))
        );
        assert_eq!(
            PowerOffMinutes::from_bytes(&[0, 30, 30]),
            Some(PowerOffMinutes(31))
        );
        assert_eq!(PowerOffMinutes::from_bytes(&[0, 30]), None);
    }
}
