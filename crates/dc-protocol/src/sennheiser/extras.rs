// Facts (values and layouts) from the sources named at each type, read 2026-12-29. No code taken.

//! The values of the smaller settings: prompts, tap sensitivity, the codec, and what an equalizer says it can do.

use super::messages::Raw;

/// What the device says and plays by itself: when it connects, or when a mode changes.
///
/// observed: Ariazonaa/momentum-control d838ebb `tests/CapturedPackets/2026-09-19_fw3.37.3_prompts-set.json` L13-L57, a real
/// Momentum 4: each was set, read back and listened to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Prompts {
    /// Nothing.
    Off,
    /// Tones only.
    Tones,
    /// A voice and tones.
    Voice,
}

impl Prompts {
    /// Every one.
    pub const ALL: [Self; 3] = [Self::Off, Self::Tones, Self::Voice];

    pub(super) const fn raw(self) -> u8 {
        match self {
            Self::Off => 0,
            Self::Tones => 1,
            Self::Voice => 2,
        }
    }

    pub(super) fn read(raw: u8) -> Raw<Self> {
        Self::ALL.into_iter().find(|p| p.raw() == raw).ok_or(raw)
    }
}

/// How light a tap the earbuds take for one.
///
/// derived-doc: hellzyeahh/earshot 2da98aa, notes of Smart Control 4.9.3, `sennheiser.md` L400 (`msport1.json`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum TapSensitivity {
    /// A light tap is enough.
    High,
    /// In between.
    Medium,
    /// Only a firm tap.
    Low,
}

impl TapSensitivity {
    /// Every one, the lightest tap first.
    pub const ALL: [Self; 3] = [Self::High, Self::Medium, Self::Low];

    pub(super) const fn raw(self) -> u8 {
        match self {
            Self::High => 0,
            Self::Medium => 1,
            Self::Low => 2,
        }
    }

    pub(super) fn read(raw: u8) -> Raw<Self> {
        Self::ALL.into_iter().find(|t| t.raw() == raw).ok_or(raw)
    }
}

/// How sound is packed on its way to the device. It is only read.
///
/// derived-doc: earshot 2da98aa `sennheiser.md` L391 (the numbers); observed: momentum-control d838ebb
/// `2026-09-19_fw3.38.3_codec.json` L13-L18 (`05` is aptX HD on a real Momentum 4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[allow(missing_docs, reason = "the variants are the names of the codecs")]
pub enum Codec {
    Sbc,
    Aac,
    AptX,
    AptXLowLatency,
    AptXHd,
    Lhdc,
    AptXAdaptive,
    AptXLossless,
    Lc3,
    /// `FF`: no sound is being sent, as a real Momentum 5 says (Scharkenberg/momentum5 212e009
    /// `Momentum5.Tests/Fixtures/captures/2026-10-15-session3-tier1/frames.json` L989).
    None,
}

impl Codec {
    const ALL: [(Self, u8); 10] = [
        (Self::Sbc, 0),
        (Self::Aac, 1),
        (Self::AptX, 2),
        (Self::AptXLowLatency, 3),
        (Self::AptXHd, 5),
        (Self::Lhdc, 7),
        (Self::AptXAdaptive, 8),
        (Self::AptXLossless, 9),
        (Self::Lc3, 10),
        (Self::None, 0xFF),
    ];

    /// Its name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Sbc => "SBC",
            Self::Aac => "AAC",
            Self::AptX => "aptX",
            Self::AptXLowLatency => "aptX LL",
            Self::AptXHd => "aptX HD",
            Self::Lhdc => "LHDC",
            Self::AptXAdaptive => "aptX Adaptive",
            Self::AptXLossless => "aptX Lossless",
            Self::Lc3 => "LC3",
            Self::None => "None",
        }
    }

    pub(super) fn read(raw: u8) -> Raw<Self> {
        Self::ALL
            .into_iter()
            .find_map(|(codec, id)| (id == raw).then_some(codec))
            .ok_or(raw)
    }
}
