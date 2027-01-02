// The Liberty 4 NC's seven bytes are ported from BudsLink (https://github.com/maniacx/BudsLink), soundcoreConfig.js
// (decodeSoundModes :89-99, encodeSoundModes :102-113), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.
// derived-upstream (facts only, no code): the other formats are from OpenSCQ30, lib/src/devices/soundcore/ (the
// structures of a3936, a3952, a3953, a3955, a3957, a3959, a3968, a3062, d1402 and common/structures/sound_modes.rs),
// commit b9d2bab0ce94dfd4cfe24ecded80b8c50150f817, and PairFree, docs/soundcore/PROTOCOL.md (the Q20i: section 12; the
// P30i: section 14), commit 46e760b52cf5f172083491f3366afd7da3ee820b. Both GPL-3.0.

//! The sound modes block: noise control and its sub-modes.
//!
//! Every model starts it with the ambient mode. What follows differs, so a row names its
//! [`ModesFormat`], which says where each field is. A field that a format does not have is `None`
//! in [`SoundModes`]: it is not shown, and a write that names it is refused.

use super::MessageError;
use super::values::{AmbientMode, NcMode, TransparencyMode, TransportMode};

/// Length of the longest sound modes block.
pub const SOUND_MODES_LENGTH: usize = 8;

/// One field of the sound modes block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModeField {
    /// The ambient mode: noise cancelling, transparency or normal.
    Ambient,
    /// How noise cancelling is driven.
    NcMode,
    /// The manual noise cancelling level.
    ManualLevel,
    /// The adaptive noise cancelling level.
    AdaptiveLevel,
    /// The transparency flavour.
    Transparency,
    /// The way of travelling or the kind of place.
    Transport,
    /// Wind noise reduction.
    WindNoise,
    /// Environment detection.
    EnvironmentDetection,
}

/// Every [`ModeField`].
pub const MODE_FIELD_NAMES: [ModeField; 8] = [
    ModeField::Ambient,
    ModeField::NcMode,
    ModeField::ManualLevel,
    ModeField::AdaptiveLevel,
    ModeField::Transparency,
    ModeField::Transport,
    ModeField::WindNoise,
    ModeField::EnvironmentDetection,
];

/// Where a level is in the block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LevelAt {
    /// The high four bits of this byte.
    High(usize),
    /// The low four bits of this byte.
    Low(usize),
    /// The whole byte.
    Byte(usize),
}

/// The wind noise byte.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindByte {
    /// 0 off, 1 on, anything else not known.
    Switch(usize),
    /// Bit 0 is the setting and bit 1 says that wind is heard. A write changes bit 0 and no other.
    Bits(usize),
    /// The same, on a model whose app sends the setting alone (the Q20i: a recorded `8d` goes back as `01`; the Liberty 4).
    BitAlone(usize),
}

/// A value and the byte that stands for it.
type Named<T> = &'static [(u8, T)];

/// Which fields a model's sound modes block has, and where. Byte 0 is always the ambient mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModesFormat {
    /// How many bytes the block has.
    pub len: usize,
    /// The manual noise cancelling level, with the lowest and highest a user can pick.
    pub manual: Option<(LevelAt, (u8, u8))>,
    /// The level that adaptive noise cancelling has now.
    pub adaptive: Option<LevelAt>,
    /// The transparency flavour.
    pub transparency: Option<usize>,
    /// How noise cancelling is driven.
    pub nc_mode: Option<(usize, Named<NcMode>)>,
    /// Wind noise reduction.
    pub wind: Option<WindByte>,
    /// Environment detection.
    pub environment: Option<usize>,
    /// The way of travelling or the kind of place noise cancelling is tuned for.
    pub transport: Option<(usize, Named<TransportMode>)>,
    /// A byte that is not shown. Where the device reports `ff` the write has 0, as every recorded write of the vendor's app. No recording has
    /// another value there, so any other goes back as reported.
    pub unset_as_zero: Option<usize>,
    /// A byte that has the mode a second time. A write puts the mode there too.
    pub mode_again: Option<usize>,
    /// A byte that holds the mode and its strength on one scale, on a model that has it.
    pub position: Option<usize>,
}

/// The places on the scale of [`ModesFormat::position`]: 1 to 5 transparency, 6 normal, 7 to 11 noise cancelling. In airplane mode a real
/// Liberty 4 Pro reported 13 (`SoundcoreNext` `README.md:39`, c1bf3e6), which nobody explains.
const POSITIONS: core::ops::RangeInclusive<u8> = 1..=11;

/// Where a mode goes on the scale when it is changed: the ends and the middle, the three places a real one was set to and read back at.
const fn position_of(mode: AmbientMode) -> Option<u8> {
    match mode {
        AmbientMode::Transparency => Some(1),
        AmbientMode::Normal => Some(6),
        AmbientMode::NoiseCancelling => Some(11),
        AmbientMode::Unknown(_) => None,
    }
}

const NOTHING: ModesFormat = ModesFormat {
    len: 1,
    manual: None,
    adaptive: None,
    transparency: None,
    nc_mode: None,
    wind: None,
    environment: None,
    transport: None,
    unset_as_zero: None,
    mode_again: None,
    position: None,
};

const MANUAL_ADAPTIVE: Named<NcMode> = &[(0, NcMode::Manual), (1, NcMode::Adaptive)];
const WITH_TRANSPORTATION: Named<NcMode> = &[
    (0, NcMode::Manual),
    (1, NcMode::Adaptive),
    (2, NcMode::Transportation),
];
const WITH_SCENES: Named<NcMode> = &[
    (0, NcMode::Manual),
    (1, NcMode::Adaptive),
    (2, NcMode::MultiScene),
];
const SCENES: Named<TransportMode> = &[
    (0, TransportMode::Transport),
    (1, TransportMode::Outdoor),
    (2, TransportMode::Indoor),
];

impl ModesFormat {
    /// Whether the format has this field.
    #[must_use]
    pub fn has(&self, field: ModeField) -> bool {
        match field {
            ModeField::Ambient => true,
            ModeField::NcMode => self.nc_mode.is_some(),
            ModeField::ManualLevel => self.manual.is_some(),
            ModeField::AdaptiveLevel => self.adaptive.is_some(),
            ModeField::Transparency => self.transparency.is_some(),
            ModeField::Transport => self.transport.is_some(),
            ModeField::WindNoise => self.wind.is_some(),
            ModeField::EnvironmentDetection => self.environment.is_some(),
        }
    }

    /// The Liberty 4 NC (`decodeSoundModes`).
    pub const LIBERTY_4_NC: Self = Self {
        len: 7,
        manual: Some((LevelAt::High(1), (1, 5))),
        adaptive: Some(LevelAt::Low(1)),
        transparency: Some(2),
        nc_mode: Some((3, WITH_TRANSPORTATION)),
        wind: Some(WindByte::Switch(4)),
        environment: Some(5),
        transport: Some((
            6,
            &[
                (0, TransportMode::Plane),
                (1, TransportMode::Train),
                (2, TransportMode::Bus),
                (3, TransportMode::Car),
            ],
        )),
        unset_as_zero: None,
        mode_again: None,
        position: None,
    };
    /// The Space A40, the Liberty 3 Pro and the Sport X20: three manual levels. The sixth byte is an
    /// adaptive sensitivity or not known, and is carried.
    pub const THREE_LEVELS: Self = Self {
        len: 6,
        manual: Some((LevelAt::High(1), (1, 3))),
        adaptive: Some(LevelAt::Low(1)),
        transparency: Some(2),
        nc_mode: Some((3, MANUAL_ADAPTIVE)),
        wind: Some(WindByte::Bits(4)),
        ..NOTHING
    };
    /// The Liberty 4, whose app offers only the ambient mode and wind noise reduction
    /// (`OpenSCQ30` `a3953/structures.rs`); the rest is carried. The app sends the wind noise setting alone (`OpenSCQ30`
    /// `a3953/structures.rs:43`, b9d2bab; `PairFree` `docs/soundcore/PROTOCOL_RESEARCH_2026_11_13.md:109`, 0ebba78).
    pub const LIBERTY_4: Self = Self {
        len: 6,
        wind: Some(WindByte::BitAlone(4)),
        ..NOTHING
    };
    /// The Liberty 4 Pro: the mode, the place on a scale of 1 to 11 that goes with it, the update of the air pressure (carried), wind
    /// noise, and `ff`.
    pub const LIBERTY_4_PRO: Self = Self {
        len: 5,
        wind: Some(WindByte::BitAlone(3)),
        position: Some(1),
        ..NOTHING
    };
    /// The P40i. The sixth byte is carried.
    pub const P40I: Self = Self {
        len: 7,
        manual: Some((LevelAt::High(1), (1, 5))),
        adaptive: Some(LevelAt::Low(1)),
        transparency: Some(2),
        nc_mode: Some((3, WITH_SCENES)),
        wind: Some(WindByte::Bits(4)),
        transport: Some((6, SCENES)),
        ..NOTHING
    };
    /// The P30i / R50i NC. The vendor's app offers no transparency flavour and carries that byte. The
    /// sixth byte is `ff` in both recorded states and 0 in every recorded write. The sources differ on what it is: environment detection
    /// (`PairFree`, section 14) or an adaptive sensitivity (`OpenSCQ30`). It is not shown.
    pub const P30I: Self = Self {
        transparency: None,
        unset_as_zero: Some(5),
        ..Self::P40I
    };
    /// The Liberty 5. Only plane and car are known ways of travelling. The sixth byte is carried.
    pub const LIBERTY_5: Self = Self {
        nc_mode: Some((3, WITH_TRANSPORTATION)),
        transport: Some((6, &[(0, TransportMode::Plane), (3, TransportMode::Car)])),
        ..Self::P40I
    };
    /// The Life Q30: the kind of noise cancelling is a kind of place, or a level of 0 to 10.
    pub const LIFE_Q30: Self = Self {
        len: 4,
        manual: Some((LevelAt::Byte(3), (0, 10))),
        nc_mode: Some((
            1,
            &[
                (0, NcMode::Transportation),
                (1, NcMode::Outdoor),
                (2, NcMode::Indoor),
                (3, NcMode::Manual),
            ],
        )),
        transparency: Some(2),
        ..NOTHING
    };
    /// The A3951 family headphones: three ANC scenes, with the other bytes carried.
    pub const A3951_SCENES: Self = Self {
        transparency: None,
        ..Self::LIFE_P3
    };
    /// The Q20i. `OpenSCQ30` reads bytes 1 to 3 as the Life Q30's, `PairFree` (from the vendor's app) as
    /// the Space A40's, so they are carried and not shown.
    pub const Q20I: Self = Self {
        len: 6,
        wind: Some(WindByte::BitAlone(4)),
        ..NOTHING
    };
    /// The Space One Pro. The last byte is a transparency level, which is carried.
    pub const SPACE_ONE_PRO: Self = Self {
        len: 6,
        manual: Some((LevelAt::High(1), (1, 5))),
        adaptive: Some(LevelAt::Low(1)),
        nc_mode: Some((3, MANUAL_ADAPTIVE)),
        wind: Some(WindByte::Switch(4)),
        ..NOTHING
    };
    /// The Space One. Both programs that a real one took the write from have the mode in the third byte too, where the Space One Pro has a kind of
    /// transparency.
    pub const SPACE_ONE: Self = Self {
        mode_again: Some(2),
        ..Self::SPACE_ONE_PRO
    };
    /// The Life P3: the kind of noise cancelling is a kind of place. The last byte is a level on the Life Q30 and nothing is known of it here.
    pub const LIFE_P3: Self = Self {
        len: 4,
        nc_mode: Some((
            1,
            &[
                (0, NcMode::Transportation),
                (1, NcMode::Outdoor),
                (2, NcMode::Indoor),
            ],
        )),
        transparency: Some(2),
        ..NOTHING
    };
    /// The P31i and the R60i NC: the P40i's seven bytes, then whether the adaptive kind follows the ear, which is carried.
    pub const D1202: Self = Self {
        len: 8,
        ..Self::P40I
    };
    /// The P31i as the maker's app reads it: the third byte is the side tone, which is carried, so there is no transparency kind, and the
    /// wind noise byte goes back as the switch alone (`PairFree` `docs/soundcore/PROTOCOL.md:733-739`, 67877f4).
    pub const D1202_APP: Self = Self {
        transparency: None,
        wind: Some(WindByte::BitAlone(4)),
        ..Self::D1202
    };
    /// The Space 2. The low bits of the level byte and the last four bytes are carried.
    pub const SPACE_2: Self = Self {
        len: 6,
        manual: Some((LevelAt::High(1), (1, 5))),
        ..NOTHING
    };
}

/// A decoded sound modes block. A field the model's format does not have is `None`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SoundModes {
    /// The format the block was read with.
    pub format: &'static ModesFormat,
    /// The ambient mode.
    pub ambient: AmbientMode,
    /// The manual noise cancelling level.
    pub manual_level: Option<u8>,
    /// The adaptive noise cancelling level.
    pub adaptive_level: Option<u8>,
    /// The transparency flavour.
    pub transparency: Option<TransparencyMode>,
    /// How noise cancelling is driven.
    pub nc_mode: Option<NcMode>,
    /// Wind noise reduction is on.
    pub wind_noise: Option<bool>,
    /// Environment detection is on (`byte == 1`).
    pub environment_detection: Option<bool>,
    /// The way of travelling.
    pub transport: Option<TransportMode>,
    /// The bytes as reported, then zeros.
    pub raw: [u8; SOUND_MODES_LENGTH],
}

fn name_of<T: Copy>(names: Named<T>, raw: u8) -> Option<T> {
    names.iter().find(|(byte, _)| *byte == raw).map(|(_, v)| *v)
}

fn byte_of<T: PartialEq>(
    names: Named<T>,
    value: &T,
    what: &'static str,
) -> Result<u8, MessageError> {
    names
        .iter()
        .find(|(_, v)| v == value)
        .map(|(byte, _)| *byte)
        .ok_or(MessageError::NotOnModel { what })
}

/// A field to write and where it goes. A value the format has no place for is refused.
fn placed<T, P>(
    value: Option<T>,
    place: Option<P>,
    what: &'static str,
) -> Result<Option<(T, P)>, MessageError> {
    match (value, place) {
        (Some(value), Some(place)) => Ok(Some((value, place))),
        (Some(_), None) => Err(MessageError::NotOnModel { what }),
        (None, Some(_) | None) => Ok(None),
    }
}

const MANUAL_LEVEL: &str = "manual noise cancelling level";
const ADAPTIVE_LEVEL: &str = "adaptive noise cancelling level";

impl LevelAt {
    fn read(self, raw: [u8; SOUND_MODES_LENGTH]) -> u8 {
        let byte = |at: usize| raw.get(at).copied().unwrap_or(0);
        match self {
            Self::High(at) => byte(at) >> 4,
            Self::Low(at) => byte(at) & 0x0F,
            Self::Byte(at) => byte(at),
        }
    }

    fn write(
        self,
        out: &mut [u8; SOUND_MODES_LENGTH],
        level: u8,
        what: &'static str,
    ) -> Result<(), MessageError> {
        if level > 0x0F && !matches!(self, Self::Byte(_)) {
            return Err(MessageError::OutOfRange { what, raw: level });
        }
        let (Self::High(at) | Self::Low(at) | Self::Byte(at)) = self;
        if let Some(byte) = out.get_mut(at) {
            *byte = match self {
                Self::High(_) => (*byte & 0x0F) | (level << 4),
                Self::Low(_) => (*byte & 0xF0) | level,
                Self::Byte(_) => level,
            };
        }
        Ok(())
    }
}

impl SoundModes {
    /// Reads a block of this format; `None` if `bytes` is shorter.
    #[must_use]
    pub fn decode(bytes: &[u8], format: &'static ModesFormat) -> Option<Self> {
        let mut raw = [0; SOUND_MODES_LENGTH];
        for (slot, byte) in raw.iter_mut().zip(bytes.get(..format.len)?) {
            *slot = *byte;
        }
        let at = |offset: usize| raw.get(offset).copied().unwrap_or(0);
        Some(Self {
            format,
            ambient: AmbientMode::from_wire(at(0)),
            manual_level: format.manual.map(|(level, _)| level.read(raw)),
            adaptive_level: format.adaptive.map(|level| level.read(raw)),
            transparency: format
                .transparency
                .map(|offset| TransparencyMode::from_wire(at(offset))),
            nc_mode: format.nc_mode.map(|(offset, names)| {
                name_of(names, at(offset)).unwrap_or(NcMode::Unknown(at(offset)))
            }),
            wind_noise: format.wind.map(|wind| match wind {
                WindByte::Switch(offset) => at(offset) == 1,
                WindByte::Bits(offset) | WindByte::BitAlone(offset) => at(offset) & 1 == 1,
            }),
            environment_detection: format.environment.map(|offset| at(offset) == 1),
            transport: format.transport.map(|(offset, names)| {
                name_of(names, at(offset)).unwrap_or(TransportMode::Unknown(at(offset)))
            }),
            raw,
        })
    }

    /// The fields that differ from the reported bytes: what a write of this block changes.
    #[must_use]
    pub fn changed(&self) -> Vec<ModeField> {
        let was = Self::decode(&self.raw, self.format);
        let same = |field: ModeField| {
            was.is_some_and(|was| match field {
                ModeField::Ambient => was.ambient == self.ambient,
                ModeField::NcMode => was.nc_mode == self.nc_mode,
                ModeField::ManualLevel => was.manual_level == self.manual_level,
                ModeField::AdaptiveLevel => was.adaptive_level == self.adaptive_level,
                ModeField::Transparency => was.transparency == self.transparency,
                ModeField::Transport => was.transport == self.transport,
                ModeField::WindNoise => was.wind_noise == self.wind_noise,
                ModeField::EnvironmentDetection => {
                    was.environment_detection == self.environment_detection
                }
            })
        };
        let mut fields = MODE_FIELD_NAMES.to_vec();
        fields.retain(|field| !same(*field));
        fields
    }

    /// The wind noise setting as a switch byte: 0 off, 1 on, anything else not known.
    #[must_use]
    pub fn wind_byte(&self) -> Option<u8> {
        self.format.wind.and_then(|wind| match wind {
            WindByte::Switch(offset) => self.raw.get(offset).copied(),
            WindByte::Bits(offset) | WindByte::BitAlone(offset) => {
                self.raw.get(offset).map(|byte| byte & 1)
            }
        })
    }

    /// The place on the scale of [`ModesFormat::position`], if it is one that nobody explains: the mode next to it is not a mode then.
    #[must_use]
    pub fn unknown_position(&self) -> Option<u8> {
        let place = self.raw.get(self.format.position?).copied()?;
        (!POSITIONS.contains(&place)).then_some(place)
    }

    /// The environment detection byte: 0 off, 1 on, anything else not known.
    #[must_use]
    pub fn environment_byte(&self) -> Option<u8> {
        self.format
            .environment
            .and_then(|offset| self.raw.get(offset).copied())
    }

    /// The set body (`encodeSoundModes`, `soundcoreConfig.js:102-113`).
    ///
    /// What the device reported is carried back as reported: every byte the format does not name, a
    /// manual level equal to the reported one whatever it is (upstream sends its stored modes back
    /// unchanged, `_toggle1ButtonClicked`, `soundcoreDevice.js:325-334`), and a wind noise or
    /// environment detection byte the device reported as neither 0 nor 1, while its flag still
    /// agrees with it. A level that differs from the reported one is a new value and must be one
    /// the format offers. Of a wind noise byte with a detection bit only bit 0 is ever changed. Two bytes do not go back
    /// as reported, as the recorded writes of the vendor's app show: the wind noise byte of [`WindByte::BitAlone`], as the
    /// setting alone, and an unset `ff` in [`ModesFormat::unset_as_zero`], as 0.
    ///
    /// # Errors
    /// [`MessageError::Unknown`] for an unknown value, [`MessageError::OutOfRange`] for a new
    /// manual level the format does not offer or a level that does not fit, and
    /// [`MessageError::NotOnModel`] for a field or a value the format does not have.
    pub fn encode(&self) -> Result<Vec<u8>, MessageError> {
        let format = self.format;
        let mut out = self.raw;
        let mode = self.ambient.wire()?;
        put(&mut out, 0, mode);
        if let Some(at) = format.mode_again {
            put(&mut out, at, mode);
        }
        // a mode and a place that do not match move each other, so a new mode takes its own place along
        if let (Some(at), Some(place)) = (format.position, position_of(self.ambient))
            && self.raw.first() != Some(&mode)
        {
            put(&mut out, at, place);
        }
        if let Some((level, (at, (low, high)))) =
            placed(self.manual_level, format.manual, MANUAL_LEVEL)?
        {
            if level != at.read(self.raw) && !(low..=high).contains(&level) {
                return Err(MessageError::OutOfRange {
                    what: MANUAL_LEVEL,
                    raw: level,
                });
            }
            at.write(&mut out, level, MANUAL_LEVEL)?;
        }
        if let Some((level, at)) = placed(self.adaptive_level, format.adaptive, ADAPTIVE_LEVEL)? {
            at.write(&mut out, level, ADAPTIVE_LEVEL)?;
        }
        if let Some((value, at)) =
            placed(self.transparency, format.transparency, "transparency mode")?
        {
            put(&mut out, at, value.wire()?);
        }
        let what = "noise cancelling mode";
        if let Some((value, (at, names))) = placed(self.nc_mode, format.nc_mode, what)? {
            if let NcMode::Unknown(raw) = value {
                return Err(MessageError::Unknown { what, raw });
            }
            put(
                &mut out,
                at,
                byte_of(names, &value, "this noise cancelling mode")?,
            );
        }
        if let Some((on, wind)) = placed(self.wind_noise, format.wind, "wind noise reduction")? {
            match wind {
                WindByte::Switch(at) => self.switch(&mut out, at, on),
                WindByte::Bits(at) => {
                    let reported = self.raw.get(at).copied().unwrap_or(0);
                    put(&mut out, at, (reported & !1) | u8::from(on));
                }
                WindByte::BitAlone(at) => put(&mut out, at, u8::from(on)),
            }
        }
        let what = "environment detection";
        if let Some((on, at)) = placed(self.environment_detection, format.environment, what)? {
            self.switch(&mut out, at, on);
        }
        let what = "transport mode";
        if let Some((value, (at, names))) = placed(self.transport, format.transport, what)? {
            if let TransportMode::Unknown(raw) = value {
                return Err(MessageError::Unknown { what, raw });
            }
            put(&mut out, at, byte_of(names, &value, "this transport mode")?);
        }
        if let Some(at) = format.unset_as_zero
            && self.raw.get(at) == Some(&0xFF)
        {
            put(&mut out, at, 0);
        }
        Ok(out.into_iter().take(format.len).collect())
    }

    /// Writes a switch, unless the reported byte already says the same.
    fn switch(&self, out: &mut [u8; SOUND_MODES_LENGTH], at: usize, on: bool) {
        if (self.raw.get(at) == Some(&1)) != on {
            put(out, at, u8::from(on));
        }
    }
}

fn put(out: &mut [u8; SOUND_MODES_LENGTH], at: usize, value: u8) {
    if let Some(byte) = out.get_mut(at) {
        *byte = value;
    }
}
