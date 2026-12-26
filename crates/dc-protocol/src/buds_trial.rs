//! What a person may try on their own earbuds or headphones ("Try it", rule H2): changes that only one ordinary source shows for
//! the model, and that no source shows doing harm.
//!
//! A list of its own. None of it is in the tables that decide what everybody can change: each family has a second row for such a
//! model (`row(…, true)`), and a session uses it only while a trial runs or once the person said that it works. What is never sent
//! stays never sent, and so does everything else the plain row leaves out.
//!
//! Left out although one source has it, with the reason: `docs/try-it.md`.

use crate::wire::Source;

/// What is tried.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum BudsTrial {
    /// Two weaker strengths of noise cancelling.
    WeakerCancelling,
    /// The noise control mode.
    NoiseMode,
    /// The equalizer's own presets.
    Equalizer,
}

/// A change of a model that can be tried.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tried {
    /// The model, as its family's table names it.
    pub model: &'static str,
    /// What of it.
    pub trial: BudsTrial,
    /// The command, then its data, for each value a trial can send: the first one that the device does not have already.
    pub sends: &'static [&'static str],
    /// The one source.
    pub source: Source,
}

const fn source(name: &'static str, id: u16, url: &'static str) -> Source {
    Source::Command {
        name,
        id,
        url,
        date: "2026-12-26",
    }
}

const OPENSCQ30: &str = "https://github.com/Oppzippy/OpenSCQ30/blob/b9d2bab0ce94dfd4cfe24ecded80b8c50150f817/lib/src/devices/soundcore/d1202.rs#L51";
const OPENSCQ30_P40I: &str = "https://github.com/Oppzippy/OpenSCQ30/blob/b9d2bab0ce94dfd4cfe24ecded80b8c50150f817/lib/src/devices/soundcore/a3955.rs#L42";

/// All of them.
pub static TRIED: &[Tried] = &[
    // A program made with a real pair. The maker's list has one strength for this model.
    Tried {
        model: "CMF Buds",
        trial: BudsTrial::WeakerCancelling,
        sends: &["F0 0F: 01 02 00", "F0 0F: 01 03 00"],
        source: source(
            "F00F [1, mode, 0]: 01, 02, 03 strong, medium, weak",
            0xF00F,
            "https://github.com/YTArmen/cmf-buds-linux/blob/1e4dc0382073a6a2a940f550d68732a4142441d0/README.md#L134",
        ),
    },
    // It reads the maker's app and names no place in it. Reading the mode was seen on a real pair.
    Tried {
        model: "Jabra Elite 7 Active",
        trial: BudsTrial::NoiseMode,
        sends: &["13 BE: 01 04"],
        source: source(
            "AMBIENCE_PRODUCTS, 13 BE 01",
            0x13BE,
            "https://github.com/SeiyaFunaokaJP/BlueCaster/blob/9907ae8ee1ffd4c64a00c500e5a65a06c71907c0/crates/profiles/vendor-control/src/jabra.rs#L199-L209",
        ),
    },
    // The rest of the block goes back byte for byte.
    Tried {
        model: "P31i",
        trial: BudsTrial::NoiseMode,
        sends: &["06 81: the block that was read, with 00 first"],
        source: source("06 81, the sound modes", 0x0681, OPENSCQ30),
    },
    Tried {
        model: "P40i",
        trial: BudsTrial::NoiseMode,
        sends: &["06 81: the block that was read, with 00 first"],
        source: source("06 81, the sound modes", 0x0681, OPENSCQ30_P40I),
    },
    // Its author ticks the equalizer as working.
    Tried {
        model: "HUAWEI FreeBuds SE 2",
        trial: BudsTrial::Equalizer,
        sends: &["2B 49: 01 01 09", "2B 49: 01 01 01"],
        source: source(
            "2B 49, the equalizer",
            0x2B49,
            "https://github.com/melianmiko/OpenFreebuds/blob/eeac9cde0a48a76f523bfa5f388c6a7c42c60bdb/docs/devices/HUAWEI_FreeBuds_SE_2.md#L8-L9",
        ),
    },
    Tried {
        model: "HUAWEI FreeLace Pro 2",
        trial: BudsTrial::Equalizer,
        sends: &["2B 49: 01 01 09", "2B 49: 01 01 01"],
        source: source(
            "2B 49, the equalizer",
            0x2B49,
            "https://github.com/melianmiko/OpenFreebuds/blob/eeac9cde0a48a76f523bfa5f388c6a7c42c60bdb/docs/devices/HUAWEI_FreeLace_Pro_2.md#L20-L22",
        ),
    },
    Tried {
        model: "W200BT Plus",
        trial: BudsTrial::Equalizer,
        sends: &["C4: 02", "C4: 00"],
        source: source(
            "C4, Sound Effect",
            0x00C4,
            "https://github.com/wh201906/mEDIFIER/blob/10056b51ce1b354fdf2b18e35e61f8a0b8520cd5/Qt/devices/basedevice.cpp#L64-L74",
        ),
    },
];

/// What can be tried on the model with this name.
#[must_use]
pub fn tried(model: &str) -> Option<&'static Tried> {
    TRIED.iter().find(|t| t.model == model)
}

#[cfg(test)]
mod tests;
