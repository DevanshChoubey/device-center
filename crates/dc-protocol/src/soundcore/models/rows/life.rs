// derived-upstream (facts only, no code): OpenSCQ30, see ../rows.rs for the commit and the files.

//! The Life series.

use super::recognised;
use crate::soundcore::models::{Series, SoundcoreModel, SoundcoreModelId};

/// Life P2 Mini.
pub(in super::super) const LIFE_P2_MINI: SoundcoreModel = recognised(
    SoundcoreModelId::LifeP2Mini,
    "Life P2 Mini",
    "Soundcore Life P2 Mini",
    Series::A,
    [0x39, 0x44],
);

/// Life Note 3S.
pub(in super::super) const LIFE_NOTE_3S: SoundcoreModel = recognised(
    SoundcoreModelId::LifeNote3s,
    "Life Note 3S",
    "Soundcore Life Note 3S",
    Series::A,
    [0x39, 0x45],
);

/// Life Note 3.
pub(in super::super) const LIFE_NOTE_3: SoundcoreModel = recognised(
    SoundcoreModelId::LifeNote3,
    "Life Note 3",
    "Soundcore Life Note 3",
    Series::A,
    [0x39, 0x33],
);

/// Life P3.
pub(in super::super) const LIFE_P3: SoundcoreModel = recognised(
    SoundcoreModelId::LifeP3,
    "Life P3",
    "Soundcore Life P3",
    Series::A,
    [0x39, 0x39],
);

/// Life Dot 2S.
pub(in super::super) const LIFE_DOT_2S: SoundcoreModel = recognised(
    SoundcoreModelId::LifeDot2s,
    "Life Dot 2S",
    "Soundcore Life Dot 2S",
    Series::A,
    [0x39, 0x26],
);

/// Life Dot 2 NC.
pub(in super::super) const LIFE_DOT_2_NC: SoundcoreModel = recognised(
    SoundcoreModelId::LifeDot2Nc,
    "Life Dot 2 NC",
    "Soundcore Life Dot 2 NC",
    Series::A,
    [0x39, 0x31],
);

/// Life A2 NC.
pub(in super::super) const LIFE_A2_NC: SoundcoreModel = recognised(
    SoundcoreModelId::LifeA2Nc,
    "Life A2 NC",
    "Soundcore Life A2 NC",
    Series::A,
    [0x39, 0x35],
);
