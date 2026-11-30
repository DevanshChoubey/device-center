// Ported from BudsLink src/lib/devices/senhBuds/senhBudsConfig.js and senhBudsSocket.js (c7d169b),
// GPL-3.0-or-later.

//! Typed values carried by Sennheiser messages. Open enums keep the raw byte in `Unknown`.

pub use super::model::{AudioMode, AutoPowerOff};

/// Where a bud or the headset is, from the in-ear state reply (`senhBudsSocket.js:678-695`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wear {
    /// The device says it does not know (0).
    Unknown,
    /// In the charging case (1).
    InCase,
    /// Out of the case, not on a head (2).
    NotOnHead,
    /// On a head (3).
    OnHead,
    /// A state number this table does not know (the raw byte).
    Other(u8),
}

/// The anti-wind setting (`deviceConfigs/MomentumWireless4.js:39-43`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AntiWind {
    /// Off (0).
    Off,
    /// Maximum (1).
    Max,
    /// Automatic (2).
    Auto,
    /// A value this table does not know (the raw byte).
    Unknown(u8),
}

/// The crossfeed level (`deviceConfigs/HDB630.js:53-57`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Crossfeed {
    /// Low (0).
    Low,
    /// High (1).
    High,
    /// Off (2).
    Off,
    /// A value this table does not know (the raw byte).
    Unknown(u8),
}

/// What a battery status byte says about charging.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChargeState {
    /// Charging (1, `senhBudsSocket.js:657`).
    Charging,
    /// Not charging (0). Upstream calls every value other than 1 "discharging"; we only name 0.
    NotCharging,
    /// A value we cannot name (the raw byte).
    Unknown(u8),
}

/// The active audio codec (`senhBudsConfig.js:211-224` `CodecMap`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Codec {
    /// SBC (0).
    Sbc,
    /// AAC (1).
    Aac,
    /// aptX (2).
    AptX,
    /// aptX Low Latency (3).
    AptXLowLatency,
    /// MP3 (4).
    Mp3,
    /// aptX HD (5).
    AptXHd,
    /// Faststream (6).
    Faststream,
    /// LHDC (7).
    Lhdc,
    /// aptX Adaptive (8).
    AptXAdaptive,
    /// aptX Lossless (9).
    AptXLossless,
    /// LC3 (10).
    Lc3,
    /// No codec active (255).
    None,
    /// A value this table does not know (the raw byte).
    Unknown(u8),
}

impl Wear {
    /// Reads the wire byte.
    #[must_use]
    pub const fn from_byte(byte: u8) -> Self {
        match byte {
            0 => Self::Unknown,
            1 => Self::InCase,
            2 => Self::NotOnHead,
            3 => Self::OnHead,
            other => Self::Other(other),
        }
    }
}

impl AntiWind {
    /// Reads the wire byte.
    #[must_use]
    pub const fn from_byte(byte: u8) -> Self {
        match byte {
            0 => Self::Off,
            1 => Self::Max,
            2 => Self::Auto,
            other => Self::Unknown(other),
        }
    }

    /// The wire byte, or `None` for [`AntiWind::Unknown`].
    #[must_use]
    pub const fn to_byte(self) -> Option<u8> {
        match self {
            Self::Off => Some(0),
            Self::Max => Some(1),
            Self::Auto => Some(2),
            Self::Unknown(_) => None,
        }
    }
}

impl Crossfeed {
    /// Reads the wire byte.
    #[must_use]
    pub const fn from_byte(byte: u8) -> Self {
        match byte {
            0 => Self::Low,
            1 => Self::High,
            2 => Self::Off,
            other => Self::Unknown(other),
        }
    }

    /// The wire byte, or `None` for [`Crossfeed::Unknown`].
    #[must_use]
    pub const fn to_byte(self) -> Option<u8> {
        match self {
            Self::Low => Some(0),
            Self::High => Some(1),
            Self::Off => Some(2),
            Self::Unknown(_) => None,
        }
    }
}

impl ChargeState {
    /// Reads the wire byte.
    #[must_use]
    pub const fn from_byte(byte: u8) -> Self {
        match byte {
            0 => Self::NotCharging,
            1 => Self::Charging,
            other => Self::Unknown(other),
        }
    }
}

impl Codec {
    /// Reads the wire byte.
    #[must_use]
    pub const fn from_byte(byte: u8) -> Self {
        match byte {
            0 => Self::Sbc,
            1 => Self::Aac,
            2 => Self::AptX,
            3 => Self::AptXLowLatency,
            4 => Self::Mp3,
            5 => Self::AptXHd,
            6 => Self::Faststream,
            7 => Self::Lhdc,
            8 => Self::AptXAdaptive,
            9 => Self::AptXLossless,
            10 => Self::Lc3,
            255 => Self::None,
            other => Self::Unknown(other),
        }
    }
}

impl AudioMode {
    /// Reads the wire byte (`deviceConfigs/HDB630.js:11-17`).
    #[must_use]
    pub const fn from_byte(byte: u8) -> Self {
        match byte {
            0 => Self::Off,
            1 => Self::Eq,
            2 => Self::Podcast,
            3 => Self::Personalized,
            4 => Self::Peq,
            other => Self::Unknown(other),
        }
    }

    /// The wire byte, or `None` for [`AudioMode::Unknown`].
    #[must_use]
    pub const fn to_byte(self) -> Option<u8> {
        match self {
            Self::Off => Some(0),
            Self::Eq => Some(1),
            Self::Podcast => Some(2),
            Self::Personalized => Some(3),
            Self::Peq => Some(4),
            Self::Unknown(_) => None,
        }
    }
}

impl AutoPowerOff {
    /// The delay in seconds, as carried on the wire (`senhBudsSocket.js:1229-1234`).
    #[must_use]
    pub const fn seconds(self) -> u16 {
        match self {
            Self::Never => 0,
            Self::Min15 => 900,
            Self::Min30 => 1800,
            Self::Min60 => 3600,
        }
    }

    /// Reads a delay in seconds. Only the four exact values count; upstream floors to minutes
    /// (`senhBudsSocket.js:1219`), which would accept 901 s as 15 minutes.
    #[must_use]
    pub const fn from_seconds(seconds: u16) -> Option<Self> {
        match seconds {
            0 => Some(Self::Never),
            900 => Some(Self::Min15),
            1800 => Some(Self::Min30),
            3600 => Some(Self::Min60),
            _ => None,
        }
    }
}
