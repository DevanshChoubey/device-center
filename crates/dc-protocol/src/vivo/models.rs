// Facts (service UUID, model names, model codes, what each model answers) from the projects named in
// `docs/vivo-id-audit.md`: the names from TIANLI0/EncoDeck VivoCatalog.g.cs at 50f492e, the rest
// from runs on real earbuds. Only names and numbers are taken; the code is ours.

//! The vivo and iQOO models. A model with [`Tested`] data was tried on real earbuds by a public
//! project; its generation decides the frame version and the noise control payload. What such a model
//! takes beyond that run is on the maker's own list (`guard::WRITES` says which). Every other model is
//! known by name only, and nothing is sent to it: the maker's list names it and its features, and
//! nothing followable tells the frame version its requests need (`docs/vivo-id-audit.md`).

use crate::model::{DeviceFacts, Uuid128};

use super::messages::EqPreset;

/// The control service, an RFCOMM service whose number is vivo's Bluetooth company id. The standard
/// serial port service of the same earbuds does not answer.
pub const VIVO_UUID: Uuid128 = Uuid128([
    0x00, 0x00, 0x08, 0x37, 0xd1, 0x02, 0x11, 0xe1, 0x9b, 0x23, 0x00, 0x02, 0x5b, 0x00, 0xa5, 0xa5,
]);

/// The name on the box.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Maker {
    /// vivo.
    Vivo,
    /// iQOO, vivo's second brand.
    Iqoo,
}

/// The shape of the device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Body {
    /// Earbuds: left, right and the case.
    Earbuds,
    /// Headphones: one battery.
    Headband,
}

/// A protocol generation. The generations share the command numbers and differ in the frame version
/// of control requests, the payloads of noise control and the reports they must be asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Generation {
    /// vivo TWS Air3 Pro.
    Air3Pro,
    /// vivo TWS 3e.
    Tws3e,
    /// vivo TWS 4.
    Tws4,
    /// vivo TWS 5 and 5 Hi-Fi.
    Tws5,
}

impl Generation {
    /// The frame version of control requests. The greeting, the battery and the report
    /// registrations are version 4 on every generation.
    ///
    /// The TWS 4 is version 3 because a project read every change back on one with version 3
    /// (`ex1side/vivo-tws`, firmware 2.60.1); another project's notes of the vendor app show
    /// version 4 (`docs/vivo-id-audit.md`).
    #[must_use]
    pub const fn control_version(self) -> u8 {
        match self {
            Self::Air3Pro | Self::Tws3e | Self::Tws4 => 3,
            Self::Tws5 => 4,
        }
    }

    /// The payload of the noise control question.
    #[must_use]
    pub const fn noise_question(self) -> &'static [u8] {
        match self {
            Self::Air3Pro | Self::Tws3e | Self::Tws4 => &[],
            Self::Tws5 => &[0],
        }
    }

    /// The bytes after the mode in a noise control change where they are fixed; `None` where they
    /// are the noise cancelling level and the kind of transparency.
    #[must_use]
    pub const fn fixed_noise_tail(self) -> Option<&'static [u8]> {
        match self {
            Self::Air3Pro => Some(&[4, 0]),
            Self::Tws3e => Some(&[3]),
            Self::Tws4 | Self::Tws5 => None,
        }
    }
}

/// What a model that ran with a public project takes.
#[expect(
    clippy::struct_excessive_bools,
    reason = "one flag per setting; this is a capability table"
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tested {
    /// The protocol generation.
    pub generation: Generation,
    /// The start of the model code the earbuds report, without the variant letters.
    pub code: &'static str,
    /// The firmware it was tried with, where the project says.
    pub firmware: Option<&'static str>,
    /// Whether the earbuds are asked to report changes.
    pub registers: bool,
    /// Whether the noise cancelling level and the kind of transparency are read and changed.
    pub levels: bool,
    /// The equalizer presets that may be chosen. Empty: the equalizer is not read either.
    pub presets: &'static [EqPreset],
    /// Whether game mode is read and changed.
    pub game_mode: bool,
    /// Whether wear detection is read and changed, and where each earbud is is read.
    pub wear: bool,
}

/// A model of the table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VivoModel {
    /// The model name, as the earbuds advertise it.
    pub name: &'static str,
    /// The name on the box.
    pub maker: Maker,
    /// The shape.
    pub body: Body,
    /// What a real device was seen to do; `None` when no project tried one.
    pub tested: Option<Tested>,
}

const FIVE: &[EqPreset] = &[
    EqPreset::Standard,
    EqPreset::Vocal,
    EqPreset::Bass,
    EqPreset::Treble,
    EqPreset::Audiobook,
];

/// A model no project tried. The names start with the maker.
const fn untested(name: &'static str) -> VivoModel {
    let maker = match name.as_bytes() {
        [b'i', ..] => Maker::Iqoo,
        _ => Maker::Vivo,
    };
    let body = match name.as_bytes() {
        [.., b'p', b'h', b'o', b'n', b'e', b's'] => Body::Headband,
        _ => Body::Earbuds,
    };
    VivoModel {
        name,
        maker,
        body,
        tested: None,
    }
}

const fn tested(name: &'static str, tested: Tested) -> VivoModel {
    VivoModel {
        name,
        maker: Maker::Vivo,
        body: Body::Earbuds,
        tested: Some(tested),
    }
}

/// Every model. The first five were tried on real earbuds.
pub static VIVO_MODELS: &[VivoModel] = &[
    tested(
        "vivo TWS Air3 Pro",
        Tested {
            generation: Generation::Air3Pro,
            code: "DPD2431",
            firmware: None,
            registers: false,
            levels: false,
            presets: FIVE,
            game_mode: true,
            wear: true,
        },
    ),
    tested(
        "vivo TWS 3e",
        Tested {
            generation: Generation::Tws3e,
            code: "DPD2321",
            firmware: Some("2.5.9"),
            registers: true,
            levels: false,
            presets: FIVE,
            game_mode: false,
            wear: true,
        },
    ),
    tested(
        "vivo TWS 4",
        Tested {
            generation: Generation::Tws4,
            code: "DPD2327",
            firmware: Some("2.60.1"),
            registers: true,
            levels: true,
            presets: FIVE,
            game_mode: true,
            wear: true,
        },
    ),
    // The battery, noise control and its levels were tried; the rest is from the maker's app and list.
    tested(
        "vivo TWS 5",
        Tested {
            generation: Generation::Tws5,
            code: "DPD2523",
            firmware: Some("2.11.1"),
            registers: false,
            levels: true,
            presets: FIVE,
            game_mode: true,
            wear: true,
        },
    ),
    tested(
        "vivo TWS 5 Hi-Fi",
        Tested {
            generation: Generation::Tws5,
            code: "DPD2523",
            firmware: Some("2.10.55"),
            registers: true,
            levels: true,
            presets: &[
                EqPreset::Standard,
                EqPreset::Vocal,
                EqPreset::Bass,
                EqPreset::Treble,
                EqPreset::Audiobook,
                EqPreset::MasterHiFi,
            ],
            game_mode: true,
            wear: true,
        },
    ),
    untested("vivo TWS 1"),
    untested("vivo TWS Neo"),
    untested("vivo TWS 2"),
    untested("vivo TWS 2e"),
    untested("vivo TWS Air"),
    untested("vivo TWS A1"),
    untested("vivo TWS 3"),
    untested("iQOO TWS Air"),
    untested("vivo TWS 3 Pro"),
    untested("vivo TWS Air Pro"),
    untested("vivo TWS A1 Pro"),
    untested("iQOO TWS Air Pro"),
    untested("vivo TWS X1"),
    untested("iQOO TWS 1"),
    untested("vivo TWS Air2"),
    untested("vivo TWS A2"),
    untested("iQOO TWS Air2"),
    untested("iQOO TWS 1e"),
    untested("iQOO TWS 2"),
    untested("vivo TWS 4 Hi-Fi"),
    untested("vivo TWS 3i"),
    untested("iQOO TWS 1i"),
    untested("vivo TWS A3"),
    untested("vivo TWS 3i (Long Battery)"),
    untested("vivo TWS Air3"),
    untested("iQOO TWS Air3"),
    untested("vivo TWS A4"),
    untested("iQOO TWS Air3 Pro"),
    untested("vivo TWS Air3 Pro (Long Battery)"),
    untested("iQOO TWS 5"),
    untested("vivo TWS 5i"),
    untested("vivo TWS A5"),
    untested("iQOO TWS 5i"),
    untested("iQOO TWS 5e"),
    untested("vivo TWS 5e"),
    untested("vivo TWS 5 Pro"),
    untested("vivo Headphones"),
    untested("iQOO Headphones"),
];

/// The letters and digits of a name, in lower case.
fn plain(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// The model with exactly this name; case, spaces and punctuation do not count.
#[must_use]
pub fn model_by_name(name: &str) -> Option<&'static VivoModel> {
    let name = plain(name);
    VIVO_MODELS.iter().find(|m| plain(m.name) == name)
}

/// What the facts of a paired device say about it being a vivo or iQOO model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VivoMatch {
    /// A tried model with the control service: a session can run.
    Model(&'static VivoModel, Tested),
    /// Nothing is sent: a model no project tried, one without the control service, or (`None`) a
    /// device with the control service whose name is no model's.
    NothingSent(Option<&'static VivoModel>),
    /// It has the control service, and the system has not reported its name yet.
    NeedsName,
}

/// Matches a paired device: by the control service and the exact name of a tried model, or else by
/// one of the two. `None` for a device with neither.
#[must_use]
pub fn match_vivo(facts: &DeviceFacts<'_>) -> Option<VivoMatch> {
    let service = facts.uuids.contains(&VIVO_UUID);
    let model = facts.name.and_then(model_by_name);
    match (service, model) {
        (true, Some(model)) => Some(match model.tested {
            Some(tested) => VivoMatch::Model(model, tested),
            None => VivoMatch::NothingSent(Some(model)),
        }),
        (true, None) if facts.name.is_none() => Some(VivoMatch::NeedsName),
        (true, None) => Some(VivoMatch::NothingSent(None)),
        (false, Some(model)) => Some(VivoMatch::NothingSent(Some(model))),
        (false, None) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn matched(name: Option<&str>, uuids: &[Uuid128]) -> Option<VivoMatch> {
        match_vivo(&DeviceFacts {
            name,
            modalias: None,
            uuids,
        })
    }

    // provenance: derived-doc: ex1side/vivo-tws docs/superpowers/specs/2026-12-07-vivo-tws-design.md
    // L54 at 1394938 and Star-ZER0/Pods-Protocol-Reverse-Engineering handmade/vivo-Protocol.txt L1
    // at 7c5c566, read 2026-12-21
    #[test]
    fn the_service_is_the_one_the_sources_name() {
        assert_eq!(
            Uuid128::parse("00000837-d102-11e1-9b23-00025b00a5a5"),
            Some(VIVO_UUID)
        );
    }

    // provenance: derived-doc: the tables of docs/vivo-id-audit.md ("Models tried on hardware"),
    // from the projects at the commits named there, read 2026-12-21
    #[test]
    fn five_models_were_tried_and_their_generations_stay_apart() {
        let table: Vec<_> = VIVO_MODELS
            .iter()
            .filter_map(|m| m.tested.map(|t| (m.name, t.generation, t.code, t.firmware)))
            .collect();
        assert_eq!(
            table,
            [
                ("vivo TWS Air3 Pro", Generation::Air3Pro, "DPD2431", None),
                ("vivo TWS 3e", Generation::Tws3e, "DPD2321", Some("2.5.9")),
                ("vivo TWS 4", Generation::Tws4, "DPD2327", Some("2.60.1")),
                ("vivo TWS 5", Generation::Tws5, "DPD2523", Some("2.11.1")),
                (
                    "vivo TWS 5 Hi-Fi",
                    Generation::Tws5,
                    "DPD2523",
                    Some("2.10.55")
                ),
            ]
        );
        for m in VIVO_MODELS.iter().filter(|m| m.maker == Maker::Iqoo) {
            assert_eq!(m.tested, None, "{}", m.name);
        }
    }

    // provenance: derived-doc: TIANLI0/EncoDeck VivoCatalog.g.cs L13-L55 at 50f492e (43 models),
    // read 2026-12-21
    #[test]
    fn every_name_is_in_the_table_once() {
        assert_eq!(VIVO_MODELS.len(), 43);
        for m in VIVO_MODELS {
            assert!(
                std::ptr::eq(model_by_name(m.name).unwrap(), m),
                "{}",
                m.name
            );
            assert_eq!(m.maker == Maker::Iqoo, m.name.starts_with("iQOO"));
            assert!(m.maker == Maker::Iqoo || m.name.starts_with("vivo"));
        }
        let heads: Vec<_> = VIVO_MODELS
            .iter()
            .filter(|m| m.body == Body::Headband)
            .map(|m| m.name)
            .collect();
        assert_eq!(heads, ["vivo Headphones", "iQOO Headphones"]);
    }

    #[test]
    fn only_a_tried_model_with_the_service_is_spoken_to() {
        for m in VIVO_MODELS {
            let got = matched(Some(m.name), &[VIVO_UUID]);
            match m.tested {
                Some(t) => assert_eq!(got, Some(VivoMatch::Model(m, t))),
                None => assert_eq!(got, Some(VivoMatch::NothingSent(Some(m)))),
            }
            assert_eq!(
                matched(Some(m.name), &[]),
                Some(VivoMatch::NothingSent(Some(m)))
            );
        }
        // near a name is not the name
        for name in ["vivo TWS 4 Pro", "My vivo TWS 4", "vivo TWS"] {
            assert_eq!(
                matched(Some(name), &[VIVO_UUID]),
                Some(VivoMatch::NothingSent(None)),
                "{name}"
            );
            assert_eq!(matched(Some(name), &[]), None);
        }
        assert_eq!(matched(None, &[VIVO_UUID]), Some(VivoMatch::NeedsName));
        assert_eq!(matched(None, &[]), None);
        assert_eq!(matched(Some("vivo X200 Pro"), &[]), None);
    }
}
