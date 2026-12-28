// The names and product ids are facts from Omega-Destroyer/PairFree `docs/jabra/MODELS.md` L11-L61
// (commit 0ebba78, GPL-3.0-or-later): what the vendor's app knows. The product ids of the Elite 8
// Active, Elite Active 75t and Elite 7 Active are also in answers of real earbuds
// (`docs/jabra-id-audit.md`). Read 2026-12-21. The code is ours.

//! Recognising Jabra devices, and what this app may ask each model.
//!
//! The control link is the plain serial port, which says nothing about the maker, so the whole
//! Bluetooth name decides, and the session then checks the product id before anything else. A
//! device the owner renamed is not recognised.

use super::extra::Extra;
use super::messages::{NoiseMode, Switch};
use crate::model::{DeviceFacts, SPP_UUID};
use crate::wire::{Basis, Source};

/// The shape of a device, which decides its battery parts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Body {
    /// Two earbuds and a case.
    Earbuds,
    /// Headphones or a headset with one battery.
    Headband,
    /// Earphones on a neckband, with one battery.
    Neckband,
}

/// Why nothing is sent to a model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameOnly {
    /// No source shows a frame of a real one over Bluetooth.
    NoFrames,
    /// It speaks another protocol (Qualcomm's GAIA with Jabra's vendor id), which only the vendor's
    /// app shows.
    OtherProtocol,
}

/// What this app may send a model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    /// Nothing at all.
    None(NameOnly),
    /// Questions only: answers of a real one are known, changes are not.
    Reads,
    /// Questions, the noise mode, and on some the equalizer: only what [`BASES`] has a source for on the model. It is not asked for
    /// events, as the sources do not agree on which ones it takes.
    Mode {
        /// The modes the sources have.
        modes: &'static [NoiseMode],
        /// Whether the question for the equalizer curve is known on the model.
        equalizer_read: bool,
        /// Whether the change of the equalizer is known on it too.
        equalizer: bool,
        /// Whether no source shows a real one taking the change.
        not_tried: bool,
    },
    /// Questions, the event subscription, the noise mode and the equalizer.
    Settings {
        /// Whether the `HearThrough` level can be read and changed too.
        hear_through_level: bool,
        /// Whether a real one was seen to take an equalizer curve that did not follow the request
        /// that turns the equalizer on. Then a refusal of that request does not end the change.
        curve_alone: bool,
        /// The on/off settings that are read. Which of them can be changed is dc-api's answer.
        switches: &'static [Switch],
        /// The settings with a few fixed values.
        extras: &'static [Extra],
    },
}

/// A Jabra device we know.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JabraModel {
    /// The name, which is also the Bluetooth name it comes with.
    pub name: &'static str,
    /// Its shape.
    pub body: Body,
    /// The product id it answers; `None` for a model that is never asked.
    pub product: Option<u16>,
    /// What may be sent to it.
    pub access: Access,
}

impl JabraModel {
    /// Whether anything may be sent to it.
    #[must_use]
    pub const fn readable(&self) -> bool {
        match self.access {
            Access::None(_) => false,
            Access::Reads | Access::Mode { .. } | Access::Settings { .. } => true,
        }
    }

    /// The noise modes that can be set.
    #[must_use]
    pub const fn modes(&self) -> &'static [NoiseMode] {
        match self.access {
            Access::None(_) | Access::Reads => &[],
            Access::Mode { modes, .. } => modes,
            Access::Settings { .. } => ALL_MODES,
        }
    }

    /// Whether the equalizer curve is asked for.
    #[must_use]
    pub const fn reads_equalizer(&self) -> bool {
        match self.access {
            Access::None(_) => false,
            Access::Mode { equalizer_read, .. } => equalizer_read,
            Access::Reads | Access::Settings { .. } => true,
        }
    }

    /// Whether the equalizer can be changed.
    #[must_use]
    pub const fn sets_equalizer(&self) -> bool {
        match self.access {
            Access::None(_) | Access::Reads => false,
            Access::Mode { equalizer, .. } => equalizer,
            Access::Settings { .. } => true,
        }
    }

    /// Whether no source shows a real one taking the change that is offered.
    #[must_use]
    pub const fn not_tried(&self) -> bool {
        match self.access {
            Access::Mode { not_tried, .. } => not_tried,
            Access::None(_) | Access::Reads | Access::Settings { .. } => false,
        }
    }

    /// Whether the event subscription is sent, and with it the noise mode and the equalizer can be changed.
    #[must_use]
    pub const fn has_settings(&self) -> bool {
        match self.access {
            Access::None(_) | Access::Reads | Access::Mode { .. } => false,
            Access::Settings { .. } => true,
        }
    }

    /// Whether the `HearThrough` level can be read and changed.
    #[must_use]
    pub const fn has_hear_through_level(&self) -> bool {
        match self.access {
            Access::None(_) | Access::Reads | Access::Mode { .. } => false,
            Access::Settings {
                hear_through_level, ..
            } => hear_through_level,
        }
    }

    /// The on/off settings that are read.
    #[must_use]
    pub const fn switches(&self) -> &'static [Switch] {
        match self.access {
            Access::None(_) | Access::Reads | Access::Mode { .. } => &[],
            Access::Settings { switches, .. } => switches,
        }
    }

    /// The settings with a few fixed values that are read and can be changed.
    #[must_use]
    pub const fn extras(&self) -> &'static [Extra] {
        match self.access {
            Access::None(_) | Access::Reads | Access::Mode { .. } => &[],
            Access::Settings { extras, .. } => extras,
        }
    }

    /// Whether the curve of a preset is sent although the device refused to turn the equalizer on.
    #[must_use]
    pub const fn takes_curve_alone(&self) -> bool {
        match self.access {
            Access::None(_) | Access::Reads | Access::Mode { .. } => false,
            Access::Settings { curve_alone, .. } => curve_alone,
        }
    }
}

const ALL_MODES: &[NoiseMode] = &[NoiseMode::Off, NoiseMode::HearThrough, NoiseMode::Anc];

const fn known(name: &'static str, product: u16, access: Access) -> JabraModel {
    JabraModel {
        name,
        body: Body::Earbuds,
        product: Some(product),
        access,
    }
}

const fn named(name: &'static str, body: Body) -> JabraModel {
    JabraModel {
        name,
        body,
        product: None,
        access: Access::None(NameOnly::NoFrames),
    }
}

const fn gaia(name: &'static str) -> JabraModel {
    JabraModel {
        name,
        body: Body::Earbuds,
        product: None,
        access: Access::None(NameOnly::OtherProtocol),
    }
}

/// Every Jabra device we know, those we can read first.
pub static JABRA_MODELS: &[JabraModel] = &[
    known(
        "Jabra Elite 8 Active",
        11847,
        Access::Settings {
            hear_through_level: true,
            curve_alone: false,
            switches: &Switch::ALL,
            extras: &Extra::ALL,
        },
    ),
    // undone37/EarCtl src/jabra.rs (8ea6751) changes the curve of a real one without that request.
    known(
        "Jabra Elite 10",
        11846,
        Access::Settings {
            hear_through_level: true,
            curve_alone: true,
            switches: &[Switch::AutoPause],
            // The recordings are of an Elite 8 Active; no source for this model was read.
            extras: &[],
        },
    ),
    // The question for the curve was seen answered by a real one (docs/jabra-id-audit.md).
    known(
        "Jabra Elite Active 75t",
        9420,
        Access::Mode {
            modes: ALL_MODES,
            equalizer_read: true,
            equalizer: false,
            not_tried: true,
        },
    ),
    known(
        "Jabra Elite 85t",
        9421,
        Access::Mode {
            modes: ALL_MODES,
            equalizer_read: true,
            equalizer: true,
            not_tried: false,
        },
    ),
    // Gadgetbridge switches between two modes, so the third is not offered.
    JabraModel {
        body: Body::Headband,
        ..known(
            "Jabra Evolve2 55",
            9461,
            Access::Mode {
                modes: &[NoiseMode::Off, NoiseMode::Anc],
                equalizer_read: false,
                equalizer: false,
                not_tried: false,
            },
        )
    },
    known("Jabra Elite 7 Active", 9447, Access::Reads),
    named("Jabra Elite 10 Gen 2", Body::Earbuds),
    named("Jabra Elite 8 Active Gen 2", Body::Earbuds),
    named("Jabra Elite 7 Pro", Body::Earbuds),
    named("Jabra Elite 7 Sport", Body::Earbuds),
    named("Jabra Elite 75t", Body::Earbuds),
    named("Jabra Elite 65t", Body::Earbuds),
    named("Jabra Elite Active 65t", Body::Earbuds),
    named("Jabra Elite 85h", Body::Headband),
    named("Jabra Elite 45h", Body::Headband),
    named("Jabra Elite Flex", Body::Headband),
    named("Jabra Elite 65e", Body::Neckband),
    named("Jabra Elite 45e", Body::Neckband),
    named("Jabra Elite Active 45e", Body::Neckband),
    gaia("Jabra Elite 2"),
    gaia("Jabra Elite 3"),
    gaia("Jabra Elite 3 Active"),
    gaia("Jabra Elite 4"),
    gaia("Jabra Elite 4 Active"),
    gaia("Jabra Elite 5"),
    gaia("Jabra Connect 5t"),
    named("Jabra Evolve2 Buds", Body::Earbuds),
    named("Jabra Evolve 65t", Body::Earbuds),
    named("Jabra Evolve 65e", Body::Neckband),
    named("Jabra Evolve2 65", Body::Headband),
    named("Jabra Evolve2 65 Flex", Body::Headband),
    named("Jabra Evolve2 75", Body::Headband),
    named("Jabra Evolve2 85", Body::Headband),
];

/// The Elite 7 Active while a person tries its noise mode (`crate::buds_trial`). `HearThrough` lets sound in, so it is not
/// among the modes.
static TRIED: JabraModel = known(
    "Jabra Elite 7 Active",
    9447,
    Access::Mode {
        modes: &[NoiseMode::Off, NoiseMode::Anc],
        equalizer_read: true,
        equalizer: false,
        not_tried: true,
    },
);

/// The row of the model with this name: the one everybody has, or the one a trial uses.
#[must_use]
pub fn row(name: &str, tried: bool) -> Option<&'static JabraModel> {
    if tried {
        return Some(&TRIED).filter(|m| m.name == name);
    }
    JABRA_MODELS.iter().find(|m| m.name == name)
}

/// What a change of a model rests on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SettingBasis {
    /// The product id.
    pub product: u16,
    /// The setting byte after `13`.
    pub setting: u8,
    /// Something official, or two separate sources (`docs/jabra-id-audit.md`).
    pub basis: Basis,
}

const fn at(name: &'static str, id: u16, url: &'static str) -> Source {
    Source::Command {
        name,
        id,
        url,
        date: "2026-12-25",
    }
}

/// It reads the maker's app and names no place in it, so it is an ordinary source.
const BLUECASTER: Source = at(
    "AMBIENCE_PRODUCTS, 13 BE 01",
    0x13BE,
    "https://github.com/SeiyaFunaokaJP/BlueCaster/blob/9907ae8ee1ffd4c64a00c500e5a65a06c71907c0/crates/profiles/vendor-control/src/jabra.rs#L199-L209",
);

/// A line of hush's notes: Jabra Sound+ 5.21.0 with the places in it (L7), and its own runs on a real Elite 10 and Elite 85t (L62).
macro_rules! hush {
    ($name:literal, $id:literal, $line:literal) => {
        at(
            $name,
            $id,
            concat!(
                "https://github.com/dmitthedazed/hush/blob/6c6eaddee22245984e2c053929dffdbf5f5da3ea/docs/JABRA.md#L",
                $line
            ),
        )
    };
}

/// The maker's app switching a setting of a real Elite 8 Active, firmware 4.6.0, each read back (Kindleshard's notes, L3-L10 for the app).
macro_rules! recorded {
    ($screen:literal, $id:literal, $line:literal) => {
        Basis::Official {
            app: "Jabra Sound+ 5.21.0",
            place: concat!("its ", $screen, " switch, recorded with a real Elite 8 Active"),
            read_in: at(
                $screen,
                $id,
                concat!(
                    "https://github.com/Kindleshard/unofficial-jabra-elite-8-active/blob/cb19218d1bf535a738b22f8545177d3b2dba8793/jabra-protocol-notes.md#L",
                    $line
                ),
            ),
        }
    };
}

/// What each change rests on that is not in the guard's own list of sources for the Elite 8 Active and the Elite 10.
pub static BASES: &[SettingBasis] = &[
    SettingBasis {
        product: 11847,
        setting: 0x92,
        basis: recorded!("In-ear detection", 0x1392, "272-280"),
    },
    SettingBasis {
        product: 11847,
        setting: 0xEF,
        basis: recorded!("Reduce wind", 0x13EF, "255-264"),
    },
    // hush set the level of a real one and read it back: 0 to 4, 0 is the most (L33-L46). PairFree has the command and the values from the
    // maker's app. The mode has the sources of the guard's list.
    SettingBasis {
        product: 11846,
        setting: 0xBE,
        basis: Basis::Separate([
            hush!("13be strengths, selector 02", 0x13BE, "33-46"),
            Source::Command {
                name: "13/BE, selector 2, HearThrough level",
                id: 0x13BE,
                url: "https://github.com/Omega-Destroyer/PairFree/blob/0ebba7871fb916dfbd3cf61c94c54fe7cfde4951/docs/jabra/PROTOCOL.md#L68",
                date: "2026-12-21",
            },
        ]),
    },
    SettingBasis {
        product: 11846,
        setting: 0x8E,
        basis: Basis::Official {
            app: "Jabra Sound+ 5.21.0",
            place: "res/raw/device_info.zip, the pause command of the Elite 10",
            read_in: hush!("138e Elite 10 auto-pause", 0x138E, "39"),
        },
    },
    SettingBasis {
        product: 9420,
        setting: 0xBE,
        basis: Basis::Separate([
            // a recording of the maker's app with a real one, firmware 2.0.0
            at(
                "setMode, 13 BE 01 over the serial port",
                0x13BE,
                "https://github.com/pLum0/JabraLibre/blob/0abedd6146280c8ca0376a1b955dc0616bee9066/README.md#L68-L99",
            ),
            BLUECASTER,
        ]),
    },
    SettingBasis {
        product: 9421,
        setting: 0xBE,
        basis: Basis::Separate([hush!("13be mode", 0x13BE, "32"), BLUECASTER]),
    },
    SettingBasis {
        product: 9421,
        setting: 0x7D,
        basis: Basis::Official {
            app: "Jabra Sound+ 5.21.0",
            place: "libjabralib.so, the equalizer structures",
            read_in: hush!("137d EQ, 137e EQ enable", 0x137D, "35-48"),
        },
    },
    SettingBasis {
        product: 9461,
        setting: 0xBE,
        basis: Basis::Separate([
            // recordings of the maker's app with a real one
            at(
                "FEAT_ANC, 13 BE 01",
                0x13BE,
                "https://github.com/pschmitt/Gadgetbridge/blob/a96c48882117e5b9414ba6f3fc9c529e21ae6d0a/app/src/main/java/nodomain/freeyourgadget/gadgetbridge/service/devices/jabra/JabraEvolve255Support.kt#L1033-L1041",
            ),
            BLUECASTER,
        ]),
    },
];

/// The Jabra device with exactly this Bluetooth name.
#[must_use]
pub fn model_by_name(name: &str) -> Option<&'static JabraModel> {
    JABRA_MODELS.iter().find(|m| m.name == name)
}

/// A Jabra device a session may talk to: its name is that of a readable model, and it lists the
/// serial port. The session still checks the product id first.
#[must_use]
pub fn match_readable(facts: &DeviceFacts<'_>) -> Option<&'static JabraModel> {
    let model = model_by_name(facts.name?)?;
    (model.readable() && facts.uuids.contains(&SPP_UUID)).then_some(model)
}

#[cfg(test)]
mod tests {
    use super::*;

    // provenance: derived-doc, PairFree `docs/jabra/MODELS.md` L11-L61 (0ebba78): 34 names, of
    // which `Jabra Speak2 75` is a speakerphone and left out. Counts typed out here.
    #[test]
    fn the_table_holds_every_name_once() {
        assert_eq!(JABRA_MODELS.len(), 33);
        for (i, m) in JABRA_MODELS.iter().enumerate() {
            assert!(m.name.starts_with("Jabra "));
            assert_eq!(m.product.is_some(), m.readable(), "{}", m.name);
            assert!(
                !JABRA_MODELS[..i].iter().any(|o| o.name == m.name),
                "{} is there twice",
                m.name
            );
        }
        let gaia = Access::None(NameOnly::OtherProtocol);
        assert_eq!(JABRA_MODELS.iter().filter(|m| m.access == gaia).count(), 7);
    }

    // provenance: the evidence for each is in docs/jabra-id-audit.md, "Models". A model may join
    // only with two separate sources for it.
    #[test]
    fn only_six_models_are_asked_and_five_changed() {
        let readable: Vec<_> = JABRA_MODELS
            .iter()
            .filter(|m| m.readable())
            .map(|m| {
                (
                    m.name,
                    m.product,
                    m.has_settings(),
                    m.has_hear_through_level(),
                    m.modes().len(),
                    m.sets_equalizer(),
                    m.switches().len(),
                )
            })
            .collect();
        assert_eq!(
            readable,
            [
                ("Jabra Elite 8 Active", Some(0x2E47), true, true, 3, true, 3),
                ("Jabra Elite 10", Some(0x2E46), true, true, 3, true, 1),
                (
                    "Jabra Elite Active 75t",
                    Some(0x24CC),
                    false,
                    false,
                    3,
                    false,
                    0
                ),
                ("Jabra Elite 85t", Some(0x24CD), false, false, 3, true, 0),
                ("Jabra Evolve2 55", Some(0x24F5), false, false, 2, false, 0),
                (
                    "Jabra Elite 7 Active",
                    Some(0x24E7),
                    false,
                    false,
                    0,
                    false,
                    0
                ),
            ]
        );
    }

    // Rule H2, per model and setting: each change has something official, or two separate sources. The mode of the Elite 10 and the rest of the
    // Elite 8 Active are in the guard's own list.
    #[test]
    fn every_change_of_a_model_has_a_basis() {
        for m in JABRA_MODELS {
            let mut want = Vec::new();
            match m.access {
                Access::None(_) | Access::Reads => {}
                Access::Mode { equalizer, .. } => {
                    want.push(0xBE);
                    want.extend(equalizer.then_some(0x7D));
                }
                Access::Settings { .. } if m.name == "Jabra Elite 10" => want.extend([0xBE, 0x8E]),
                Access::Settings { .. } => {
                    assert_eq!(m.name, "Jabra Elite 8 Active");
                    want.extend([0x92, 0xEF]);
                }
            }
            let listed: Vec<_> = BASES
                .iter()
                .filter(|b| Some(b.product) == m.product)
                .collect();
            let settings: Vec<_> = listed.iter().map(|b| b.setting).collect();
            assert_eq!(settings, want, "{}", m.name);
            for b in listed {
                let id = u16::from_be_bytes([0x13, b.setting]);
                assert_eq!(b.basis.lacks(id), None, "{} {id:04X}", m.name);
            }
        }
    }

    #[test]
    fn a_session_needs_the_whole_name_and_the_serial_port() {
        let found = |name, uuids: &[_]| {
            match_readable(&DeviceFacts {
                name,
                modalias: None,
                uuids,
            })
            .map(|m| m.name)
        };
        let spp = [SPP_UUID];
        assert_eq!(
            found(Some("Jabra Elite 8 Active"), &spp),
            Some("Jabra Elite 8 Active")
        );
        assert_eq!(found(Some("Jabra Elite 8 Active"), &[]), None);
        // The second generation is another product (11866), and nobody showed its frames.
        assert_eq!(found(Some("Jabra Elite 8 Active Gen 2"), &spp), None);
        assert_eq!(found(Some("My Jabra Elite 8 Active"), &spp), None);
        assert_eq!(found(Some("Jabra Elite 5"), &spp), None);
        assert_eq!(found(Some("Jabra"), &spp), None);
        assert_eq!(found(None, &spp), None);
    }
}
