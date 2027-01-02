//! The first Lamzu mice (the Atlantis generation), the first wireless Pulsar mice and a Redragon: they speak the first protocol of
//! this module, under USB ids that their maker has for itself. Facts only.
//!
//! They say which mouse they are in the answer to another question than the mice of ATK do: the one that opens every
//! conversation of their makers' own programs. One that does not say it is shown by the name of its whole series.
//!
//! Sources:
//! - Lamzu, official: `Config.ini` 1.5.0.43 of the maker's program (`CID=11` and the names), as read in
//!   `OpenMouse-Project/mouse-protocol` `ef29e64d`, `docs/lamzu-maya-testing.md`; what is where in the memory, by that
//!   program beside a real mouse: `docs/lamzu-atlantis-testing.md`, "Flash fields". The same places: `LeadSun/lamzu-cfg`
//!   `51c08791`, `src/atlantis.rs`. The receiver F50D is only in the maker's table.
//! - Pulsar, official: `Cfg.ini` of Pulsar Fusion 1.3.3 (CID 6, the names, resolutions from 50 to 26000), as read in
//!   `packerlschupfer/pulsar-mouse-linux` `7c7198d4`, `src/pulsar_mouse/drivers/nordic.py`, with recordings of the program.
//!   Read and changed on real mice: `OpenMouse`, `docs/pulsar-x2h-mini-testing.md`, and `Royza/Pulsar-X2A-Gnome-Ext`
//!   `43530a78`, `pulsar_battery/cli.py`.
//! - Redragon M933-ULT: `ladishash/m933-configurator` `a9fa26b2`, `configurator/M933.cs`, `Map`, found by changing one setting at a time in Redragon's app
//!   and comparing the memory of a real one (`configurator/dumps`); `OpenMouse`, `docs/redragon-m933-ult.md`, by both ways on a real one. By its cable it
//!   refuses to say which it is.

use super::Sensor::{Om76, P3395};
use super::identities::{NO_LIGHT, Row};
use super::{Identity, Model};

/// Mice of one maker that differ in nothing that is read or changed here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Series {
    Atlantis,
    Pulsar,
    /// One Redragon.
    M933,
}

/// The first number that every mouse of the series says.
const ATLANTIS: u8 = 11;
const PULSAR: u8 = 6;
const M933: u8 = 23;

/// As in [`super::identities::ROWS`], sorted; the one with 0 is for a mouse that does not say which it is.
#[rustfmt::skip]
pub(super) static ROWS: &[Row] = &[
    (false, PULSAR, 0x00, "Pulsar wireless mouse", P3395, NO_LIGHT),
    (false, PULSAR, 0x01, "Pulsar Xlite Wireless", P3395, NO_LIGHT),
    (false, PULSAR, 0x02, "Pulsar Xlite Mini Wireless", P3395, NO_LIGHT),
    (false, PULSAR, 0x03, "Pulsar X2 Mini Wireless", P3395, NO_LIGHT),
    (false, PULSAR, 0x04, "Pulsar X2 Wireless", P3395, NO_LIGHT),
    (false, PULSAR, 0x05, "Pulsar X2 Mini Bruce Lee", P3395, NO_LIGHT),
    (false, PULSAR, 0x06, "Pulsar X2 Bruce Lee", P3395, NO_LIGHT),
    (false, PULSAR, 0x07, "Pulsar Xlite V3", P3395, NO_LIGHT),
    (false, PULSAR, 0x08, "Pulsar X2A Wireless", P3395, NO_LIGHT),
    (false, PULSAR, 0x09, "Pulsar X2A Mini Wireless", P3395, NO_LIGHT),
    (false, PULSAR, 0x0A, "Pulsar X2V2 Wireless", P3395, NO_LIGHT),
    (false, PULSAR, 0x0B, "Pulsar X2V2 Mini Wireless", P3395, NO_LIGHT),
    (false, PULSAR, 0x0C, "Pulsar X2H Wireless", P3395, NO_LIGHT),
    (false, PULSAR, 0x0D, "Pulsar X2H Mini Wireless", P3395, NO_LIGHT),
    (false, PULSAR, 0x0E, "Pulsar Xlite V3 Mini", P3395, NO_LIGHT),
    (false, PULSAR, 0x0F, "Pulsar Xlite V3 Large", P3395, NO_LIGHT),
    (false, PULSAR, 0x10, "Pulsar Xlite V3 Custom Optical", P3395, NO_LIGHT),
    (false, PULSAR, 0x11, "Pulsar Xlite V3 Custom Mech", P3395, NO_LIGHT),
    (false, PULSAR, 0x12, "Pulsar X2 Custom Optical", P3395, NO_LIGHT),
    (false, PULSAR, 0x13, "Pulsar X2 Custom Mech", P3395, NO_LIGHT),
    (false, PULSAR, 0x14, "Pulsar X2 Custom Optical", P3395, NO_LIGHT),
    (false, PULSAR, 0x15, "Pulsar X2 Custom Mech", P3395, NO_LIGHT),
    (false, ATLANTIS, 0, "Lamzu Atlantis series", P3395, NO_LIGHT),
    (false, ATLANTIS, 1, "Lamzu Atlantis OG V2", P3395, NO_LIGHT),
    (false, ATLANTIS, 2, "Lamzu Atlantis Mini", P3395, NO_LIGHT),
    (false, ATLANTIS, 3, "Lamzu Thorn", P3395, NO_LIGHT),
    (false, ATLANTIS, 4, "Lamzu Maya", P3395, NO_LIGHT),
    (false, ATLANTIS, 5, "Lamzu Paro", P3395, NO_LIGHT),
    (false, ATLANTIS, 9, "Lamzu Atlantis Nordic-R'lyeh", P3395, NO_LIGHT),
    (false, M933, 0, "Redragon M933-ULT", Om76, NO_LIGHT),
    (false, M933, 47, "Redragon M933-ULT", Om76, NO_LIGHT),
];

/// The series that the USB id of `model` belongs to; `None` for the mice of ATK, VXE and VGN.
pub(super) fn of(model: &Model) -> Option<Series> {
    match (model.vendor, model.product) {
        (0x3554, 0xF50D | 0xF50F | 0xF510) => Some(Series::Atlantis),
        (0x3554, 0xF507..=0xF509) => Some(Series::Pulsar),
        (0x3554, 0xFB35 | 0xFB36) => Some(Series::M933),
        _ => None,
    }
}

impl Series {
    fn cid(self) -> u8 {
        match self {
            Self::Atlantis => ATLANTIS,
            Self::Pulsar => PULSAR,
            Self::M933 => M933,
        }
    }

    /// Its place in the list of what each setting rests on, after the two protocols.
    pub(super) const fn bases(self) -> u8 {
        match self {
            Self::Atlantis => 2,
            Self::Pulsar => 3,
            Self::M933 => 4,
        }
    }

    /// Whether the mouse acts on another number of stages and another stage in use. A Pulsar keeps them and does not
    /// (`OpenMouse` `ef29e64d`, `docs/pulsar-x2h-mini-testing.md`); of the M933-ULT the two sources have another highest number.
    pub(super) fn takes_stage(self) -> bool {
        matches!(self, Self::Atlantis)
    }

    /// How many buttons are read and shown, from the top: left, right, wheel, back, forward and, of an Atlantis, the DPI button on
    /// its bottom. A Pulsar with a second pair on its right side keeps them beside these; they are not shown. `None` where no two
    /// sources say what is on the buttons.
    pub(super) const fn buttons(self) -> Option<u8> {
        match self {
            Self::Atlantis => Some(6),
            Self::Pulsar => Some(5),
            Self::M933 => None,
        }
    }

    /// Whether a button of it can turn the wheel or scroll sideways: Pulsar's program has no such kind.
    pub(super) const fn scrolls_by_button(self) -> bool {
        matches!(self, Self::Atlantis)
    }

    /// The series whose mice say `cid` first; `None` for those of ATK, VXE and VGN.
    pub(super) const fn by_number(cid: u8) -> Option<Self> {
        match cid {
            ATLANTIS => Some(Self::Atlantis),
            PULSAR => Some(Self::Pulsar),
            M933 => Some(Self::M933),
            _ => None,
        }
    }

    /// A mouse that does not say which one it is.
    pub(super) fn unnamed(self) -> Identity {
        Identity {
            cid: self.cid(),
            mid: 0,
        }
    }

    /// The mouse with the numbers `said`: one that is not listed has the row of the series. `None` when it is of another maker.
    pub(super) fn row(self, said: Identity) -> Option<&'static Row> {
        let of = |mid: u32| ROWS.iter().find(|r| (r.1, r.2) == (self.cid(), mid));
        (said.cid == self.cid()).then(|| of(said.mid).or_else(|| of(0)))?
    }
}

/// The two numbers in the answer to that first question: after four bytes that prove the receiver to the maker's program.
pub(super) fn identity(value: &[u8]) -> Option<Identity> {
    match value {
        [_, _, _, _, 0, 0, ..] => None,
        [_, _, _, _, cid, mid, ..] => Some(Identity {
            cid: *cid,
            mid: u32::from(*mid),
        }),
        _ => None,
    }
}
