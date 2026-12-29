// derived-upstream (facts only, no code): OpenSCQ30, lib/src/devices/soundcore/common/structures/equalizer_configuration.rs,
// custom_hear_id.rs and basic_hear_id.rs, and the state parser of each model, commit
// b9d2bab0ce94dfd4cfe24ecded80b8c50150f817, GPL-3.0; PairFree, data/soundcore/eq_presets.json, commit
// 46e760b52cf5f172083491f3366afd7da3ee820b, GPL-3.0.

//! The equalizer of the models that do not carry it back: the preset, the bands, and whether `HearID` is on; and
//! the short command that sets it on some of them.

use super::{
    Channel, EDITABLE, EQ_ABSENT, EQ_BANDS, EQ_MIN, EqBlock, EqChange, EqError, EqPreset, EqState,
    HearIdKind, HearingBytes, HearingWrite, PRESET_CUSTOM, band_byte, drc_channel,
};

/// Where the `HearID` bytes are, from the start of the equalizer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HearIdAt {
    /// Whether it is on: 1 or 0.
    pub switch: usize,
    /// The type and the favourite genre. `None`: there is only the result of the test.
    pub kind_and_genre: Option<(usize, usize)>,
    /// `ff` in the switch says that the model has no test: recorded states of the Life P3 and the P31i have `ff` in the whole block. On
    /// any other model it says nothing.
    pub ff_is_none: bool,
}

/// The set command of the equalizer of a model that carries nothing back, and what its body has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EqSet {
    /// `02 83`: the preset, one channel of ten bands, and the bands after compression.
    Compressed,
    /// The same with two channels: both curves, then both compressed ones. The Life P3.
    CompressedTwice,
    /// `02 81`: the preset and the eight bands. The Life Q30.
    Plain,
}

/// How a state holds an equalizer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EqFormat {
    /// The bands of a channel, after the two bytes of the preset. The first eight are shown.
    pub bands: usize,
    /// The channels, one after the other.
    pub channels: usize,
    /// `HearID`, on a model that has it.
    pub hear_id: Option<HearIdAt>,
    /// The id of Bass Booster.
    pub bass_booster: u16,
    /// How it is set, on a model the guard lets the command to.
    pub set: EqSet,
}

/// The id of Bass Booster on some models, in place of 2.
const BASS_BOOSTER_OTHER: u16 = 0x7E7E;

impl EqFormat {
    /// Two channels of ten bands, the age, and `HearID` with two channels.
    pub const TWO_CHANNELS: Self = Self {
        bands: EQ_BANDS,
        channels: 2,
        hear_id: Some(HearIdAt {
            switch: 23,
            kind_and_genre: Some((48, 69)),
            ff_is_none: false,
        }),
        bass_booster: 2,
        set: EqSet::CompressedTwice,
    };
    /// One channel of ten bands: the P30i and the `AeroClip`.
    pub const ONE_CHANNEL: Self = Self {
        bands: EQ_BANDS,
        channels: 1,
        hear_id: None,
        bass_booster: 2,
        set: EqSet::Compressed,
    };
    /// The Q20i.
    pub const Q20I: Self = Self {
        bass_booster: BASS_BOOSTER_OTHER,
        ..Self::ONE_CHANNEL
    };
    /// One channel of ten bands, two bytes, and `HearID` with one channel: the Space One Pro and the Space 2.
    pub const ONE_CHANNEL_HEAR_ID: Self = Self {
        hear_id: Some(HearIdAt {
            switch: 14,
            kind_and_genre: Some((29, 40)),
            ff_is_none: false,
        }),
        ..Self::Q20I
    };
    /// The same two channels on a model whose recorded state has `ff` where `HearID` is: the Life P3, the P31i and the R60i NC.
    pub const MAYBE_HEAR_ID: Self = Self {
        hear_id: Some(HearIdAt {
            switch: 23,
            kind_and_genre: Some((48, 69)),
            ff_is_none: true,
        }),
        ..Self::TWO_CHANNELS
    };
    /// One channel of ten bands, its compressed copy, and `HearID` with two channels further on: the Space Q45.
    pub const SPACE_Q45: Self = Self {
        hear_id: Some(HearIdAt {
            switch: 54,
            kind_and_genre: Some((79, 110)),
            ff_is_none: false,
        }),
        ..Self::Q20I
    };
    /// Two channels of eight bands, followed by gender, age and custom `HearID`: the Liberty Air 2 Pro.
    /// The model's guard keeps equalizer writes closed.
    pub const LIBERTY_AIR_2_PRO: Self = Self {
        bands: EDITABLE,
        channels: 2,
        hear_id: Some(HearIdAt {
            switch: 20,
            kind_and_genre: Some((41, 42)),
            ff_is_none: false,
        }),
        bass_booster: 2,
        set: EqSet::Plain,
    };
    /// One channel of eight bands, the gender, the age, and `HearID` without a type: the Life Q30.
    pub const LIFE_Q30: Self = Self {
        bands: EDITABLE,
        channels: 1,
        hear_id: Some(HearIdAt {
            switch: 12,
            kind_and_genre: None,
            ff_is_none: false,
        }),
        bass_booster: 2,
        set: EqSet::Plain,
    };

    /// The id of a preset on this model; `None` for an unknown one.
    #[must_use]
    pub fn id_of(&self, preset: EqPreset) -> Option<u16> {
        if matches!(preset, EqPreset::Unknown(_)) {
            return None;
        }
        Some(if preset == EqPreset::BassBooster {
            self.bass_booster
        } else {
            preset.id()
        })
    }

    /// The body of the short set command (`02 83`) for one channel: the preset, the bands, and the bands after
    /// compression.
    #[must_use]
    pub fn body(id: u16, channel: &Channel) -> Vec<u8> {
        let mut out = id.to_le_bytes().to_vec();
        out.extend_from_slice(channel);
        out.extend_from_slice(&drc_channel(channel));
        out
    }

    /// The body of the set command ([`EqSet`]) for a change. The two bands that are not shown are 0 and -12 dB with a
    /// preset, and 0 with a custom curve, as the vendor's app sends them (`PairFree`
    /// `data/soundcore/reports/A3004_05.08.txt`, 46e760b).
    ///
    /// # Errors
    /// [`EqError::Unknown`] for an unknown preset, [`EqError::OutOfRange`] for a band outside -6..=6 dB.
    pub fn set_body(&self, change: EqChange) -> Result<Vec<u8>, EqError> {
        let (id, channel) = self.id_and_channel(change)?;
        Ok(match self.set {
            EqSet::Compressed => Self::body(id, &channel),
            EqSet::CompressedTwice => {
                let mut out = id.to_le_bytes().to_vec();
                for curve in [
                    channel,
                    channel,
                    drc_channel(&channel),
                    drc_channel(&channel),
                ] {
                    out.extend_from_slice(&curve);
                }
                out
            }
            EqSet::Plain => {
                let mut out = id.to_le_bytes().to_vec();
                out.extend(channel.iter().take(EDITABLE));
                out
            }
        })
    }

    /// The preset id and the channel of a change, as in [`Self::set_body`].
    pub(super) fn id_and_channel(&self, change: EqChange) -> Result<(u16, Channel), EqError> {
        let flat = band_byte(0);
        let mut channel = [flat; EQ_BANDS];
        for (slot, tenths) in channel.iter_mut().zip(change.tenths()?) {
            *slot = band_byte(tenths);
        }
        let id = match change {
            EqChange::Preset(preset) => {
                if let Some(last) = channel.last_mut() {
                    *last = 0;
                }
                self.id_of(preset).ok_or(EqError::Unknown)?
            }
            EqChange::Custom(_) => PRESET_CUSTOM,
        };
        Ok((id, channel))
    }

    /// The bytes read, as offset and length.
    pub(in crate::soundcore) fn read(&self) -> impl Iterator<Item = (usize, usize)> {
        let bands = self.bands.saturating_mul(self.channels);
        let hear_id = self.hear_id.into_iter().flat_map(|h| {
            let (kind, genre) = h.kind_and_genre.unzip();
            [Some(h.switch), kind, genre].into_iter().flatten()
        });
        std::iter::once((0, bands.saturating_add(2))).chain(hear_id.map(|at| (at, 1)))
    }

    /// Reads the equalizer that starts at the first byte of `bytes`. `None` if they are too few.
    fn decode(&self, bytes: &[u8]) -> Option<Result<EqState, EqError>> {
        if let Some(hear_id) = self.hear_id {
            match *bytes.get(hear_id.switch)? {
                0 => {}
                EQ_ABSENT if hear_id.ff_is_none => {}
                1 => {
                    let (kind, genre) = match hear_id.kind_and_genre {
                        Some((kind, genre)) => (
                            HearIdKind::from_byte(*bytes.get(kind)?),
                            Some(*bytes.get(genre)?),
                        ),
                        None => (HearIdKind::Initial, None),
                    };
                    return Some(Ok(EqState::HearId { kind, genre }));
                }
                other => return Some(Err(EqError::HearIdSwitch(other))),
            }
        }
        let id = u16::from_le_bytes([*bytes.first()?, *bytes.get(1)?]);
        let curves = bytes.get(2..self.bands.checked_mul(self.channels)?.checked_add(2)?)?;
        if id == self.bass_booster {
            return Some(Ok(EqState::Preset(EqPreset::BassBooster)));
        }
        if id != PRESET_CUSTOM {
            let preset = EqPreset::from_id(id);
            // an id that other models use for it
            let named = preset != EqPreset::BassBooster;
            return Some(Ok(EqState::Preset(if named {
                preset
            } else {
                EqPreset::Unknown(id)
            })));
        }
        let Some(channel) = curves
            .chunks(self.bands)
            .find(|c| c.first() != Some(&EQ_ABSENT))
        else {
            return Some(Err(EqError::NoChannel));
        };
        let mut bands = [0i16; EDITABLE];
        for (band, byte) in bands.iter_mut().zip(channel) {
            *band = i16::from(*byte).saturating_add(EQ_MIN);
        }
        Some(Ok(EqState::Custom(bands)))
    }
}

/// How a row reads its equalizer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EqLayout {
    /// The 71-byte block of the Liberty 4 NC, kept whole because a write carries it back.
    Block,
    /// Read field by field. A write needs nothing of it.
    Shown(&'static EqFormat),
    /// Read field by field, with the `HearID` bytes kept because a write carries them back.
    ShownWithHearing(&'static EqFormat, &'static HearingWrite),
}

/// The equalizer of a state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Equalizer {
    /// The whole block, which a write is built on.
    Block(EqBlock),
    /// What it is set to.
    Shown(Result<EqState, EqError>),
    /// What it is set to, and the `HearID` bytes, which a write is built on.
    ShownWithHearing(Result<EqState, EqError>, HearingBytes),
}

impl EqLayout {
    /// Reads the equalizer that starts at the first byte of `bytes`. `None` if they are too few.
    #[must_use]
    pub fn decode(&self, bytes: &[u8]) -> Option<Equalizer> {
        match self {
            Self::Block => EqBlock::decode(bytes).map(Equalizer::Block),
            Self::Shown(format) => format.decode(bytes).map(Equalizer::Shown),
            Self::ShownWithHearing(format, write) => Some(Equalizer::ShownWithHearing(
                format.decode(bytes)?,
                HearingBytes::decode(write, bytes)?,
            )),
        }
    }
}

impl Equalizer {
    /// What it is set to.
    ///
    /// # Errors
    /// [`EqError::NoChannel`] for a custom curve with no channel, [`EqError::HearIdSwitch`] when it is not known
    /// whether `HearID` is on.
    pub fn state(&self) -> Result<EqState, EqError> {
        match self {
            Self::Block(block) => block.state(),
            Self::Shown(state) | Self::ShownWithHearing(state, _) => *state,
        }
    }

    /// The block a write can be built on, if there is one.
    #[must_use]
    pub fn into_block(self) -> Option<EqBlock> {
        match self {
            Self::Block(block) => Some(block),
            Self::Shown(_) | Self::ShownWithHearing(..) => None,
        }
    }

    /// The `HearID` bytes a write can be built on, if there are any.
    #[must_use]
    pub fn hearing(&self) -> Option<HearingBytes> {
        match self {
            Self::ShownWithHearing(_, hearing) => Some(*hearing),
            Self::Block(_) | Self::Shown(_) => None,
        }
    }
}
