// The names and product ids are facts from Omega-Destroyer/PairFree `docs/jabra/MODELS.md` L11-L61
// (commit 0ebba78, GPL-3.0-or-later): what the vendor's app knows. The product ids of the Elite 8
// Active, Elite Active 75t and Elite 7 Active are also in answers of real earbuds
// (`docs/jabra-id-audit.md`). Read 2026-12-21. The code is ours.

//! Recognising Jabra devices, and what this app may ask each model.
//!
//! The control link is the plain serial port, which says nothing about the maker, so the whole
//! Bluetooth name decides, and the session then checks the product id before anything else. A
//! device the owner renamed is not recognised.

use crate::model::{DeviceFacts, SPP_UUID};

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
    /// Questions, the event subscription, the noise mode and the equalizer.
    Settings {
        /// Whether the `HearThrough` level can be read and changed too.
        hear_through_level: bool,
        /// Whether a real one was seen to take an equalizer curve that did not follow the request
        /// that turns the equalizer on. Then a refusal of that request does not end the change.
        curve_alone: bool,
        /// Whether the on/off settings (in-ear detection, pause, wind) can be read and changed.
        switches: bool,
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
            Access::Reads | Access::Settings { .. } => true,
        }
    }

    /// Whether the noise mode and the equalizer can be changed.
    #[must_use]
    pub const fn has_settings(&self) -> bool {
        match self.access {
            Access::None(_) | Access::Reads => false,
            Access::Settings { .. } => true,
        }
    }

    /// Whether the `HearThrough` level can be read and changed.
    #[must_use]
    pub const fn has_hear_through_level(&self) -> bool {
        match self.access {
            Access::None(_) | Access::Reads => false,
            Access::Settings {
                hear_through_level, ..
            } => hear_through_level,
        }
    }

    /// Whether the on/off settings can be read and changed.
    #[must_use]
    pub const fn has_switches(&self) -> bool {
        match self.access {
            Access::None(_) | Access::Reads => false,
            Access::Settings { switches, .. } => switches,
        }
    }

    /// Whether the curve of a preset is sent although the device refused to turn the equalizer on.
    #[must_use]
    pub const fn takes_curve_alone(&self) -> bool {
        match self.access {
            Access::None(_) | Access::Reads => false,
            Access::Settings { curve_alone, .. } => curve_alone,
        }
    }
}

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
            switches: true,
        },
    ),
    // undone37/EarCtl src/jabra.rs (8ea6751) changes the curve of a real one without that request.
    known(
        "Jabra Elite 10",
        11846,
        Access::Settings {
            hear_through_level: false,
            curve_alone: true,
            switches: false,
        },
    ),
    known("Jabra Elite Active 75t", 9420, Access::Reads),
    known("Jabra Elite 7 Active", 9447, Access::Reads),
    named("Jabra Elite 10 Gen 2", Body::Earbuds),
    named("Jabra Elite 8 Active Gen 2", Body::Earbuds),
    named("Jabra Elite 7 Pro", Body::Earbuds),
    named("Jabra Elite 7 Sport", Body::Earbuds),
    named("Jabra Elite 85t", Body::Earbuds),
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
    named("Jabra Evolve2 55", Body::Headband),
    named("Jabra Evolve2 65", Body::Headband),
    named("Jabra Evolve2 65 Flex", Body::Headband),
    named("Jabra Evolve2 75", Body::Headband),
    named("Jabra Evolve2 85", Body::Headband),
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
    // only with frames of a real one.
    #[test]
    fn only_four_models_are_asked_and_two_changed() {
        let readable: Vec<_> = JABRA_MODELS
            .iter()
            .filter(|m| m.readable())
            .map(|m| {
                (
                    m.name,
                    m.product,
                    m.has_settings(),
                    m.has_hear_through_level(),
                )
            })
            .collect();
        assert_eq!(
            readable,
            [
                ("Jabra Elite 8 Active", Some(0x2E47), true, true),
                ("Jabra Elite 10", Some(0x2E46), true, false),
                ("Jabra Elite Active 75t", Some(0x24CC), false, false),
                ("Jabra Elite 7 Active", Some(0x24E7), false, false),
            ]
        );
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
