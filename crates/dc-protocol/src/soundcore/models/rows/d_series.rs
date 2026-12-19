// derived-upstream (facts only, no code): OpenSCQ30, see ../rows.rs for the commit and the files.

//! The D series earbuds that are only recognised: the P31i, the R60i NC and the Sleep A30.
//!
//! Each row has a name and a vendor UUID, and no layout. No source shows that a state of the P31i or
//! the R60i NC was recorded from a real device. `OpenSCQ30` has states of the Sleep A30 that its tests
//! call captured, but which of their bytes are personal is not known, so none is committed here
//! (`docs/soundcore-id-audit.md`, "Vendor UUIDs of the D series").

use super::recognised;
use crate::soundcore::models::{Series, SoundcoreModel, SoundcoreModelId};

/// P31i. derived-upstream: its vendor UUID ends in `d1202` (`OpenSCQ30`
/// `tools/soundcore-device-faker/devices/d1202.toml:3`, b9d2bab). One source, a device simulator.
pub(in super::super) const P31I: SoundcoreModel = recognised(
    SoundcoreModelId::P31i,
    "P31i",
    "Soundcore P31i",
    Series::D,
    [0x12, 0x02],
);

/// R60i NC. derived-upstream: its vendor UUID ends in `1202c`, with no `d` in front
/// (`d1202c.toml:3`, same commit). That is [`Series::NoLetter`] and the code bytes `20 2c`. One source,
/// a device simulator.
pub(in super::super) const R60I_NC: SoundcoreModel = recognised(
    SoundcoreModelId::R60iNc,
    "R60i NC",
    "Soundcore R60i NC",
    Series::NoLetter,
    [0x20, 0x2c],
);

/// Sleep A30. derived-upstream: its vendor UUID ends in `d1301` (`d1301.toml:3`, same commit). One
/// source, a device simulator.
pub(in super::super) const SLEEP_A30: SoundcoreModel = recognised(
    SoundcoreModelId::SleepA30,
    "Sleep A30",
    "Soundcore Sleep A30",
    Series::D,
    [0x13, 0x01],
);
