// Facts (service UUID, model ids, battery layout per model) from BudsLink
// (https://github.com/maniacx/BudsLink), senhBuds/senhBudsDevice.js (:19-22) and
// senhBuds/deviceConfigs/*.js (`id`, `batterySingle`, `batteryMultiple`, `batteryCase`), commit
// c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5, each checked against a second source named in
// `docs/sennheiser-id-audit.md`. Only numbers and names are taken; the code is ours.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Recognising Sennheiser headphones and earbuds. The family is recognised by its control service
//! alone; the model comes from the model id the device reports after connecting.

use crate::model::Uuid128;

/// The control service, an RFCOMM service of its own. The link is opened on this service and
/// never on a channel number: another channel of the same headset is Apple's iAP2, and GAIA frames
/// sent there reportedly power the headset off.
pub const SENNHEISER_UUID: Uuid128 = Uuid128([
    0xa2, 0x12, 0x9f, 0xf3, 0x08, 0x1b, 0x4c, 0x45, 0x8a, 0xfe, 0x46, 0x9d, 0x9c, 0x48, 0x42, 0xec,
]);

/// How a model reports its batteries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Body {
    /// Headphones: one battery.
    Headband,
    /// Earbuds: left, right and the case.
    Earbuds,
}

/// A model this app knows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SennheiserModel {
    /// The model name.
    pub name: &'static str,
    /// The first word of the model id the device reports (`M4AEBT` of `M4AEBT Black`).
    pub id: &'static str,
    /// How it reports its batteries.
    pub body: Body,
    /// Whether this app reads and changes its noise control. Only the model whose writes were seen
    /// working on real hardware has it.
    pub noise_control: bool,
}

/// Every model this app knows. The Momentum 4 is the only one with settings; the others report
/// their batteries.
pub static SENNHEISER_MODELS: &[SennheiserModel] = &[
    SennheiserModel {
        name: "Momentum 4 Wireless",
        id: "M4AEBT",
        body: Body::Headband,
        noise_control: true,
    },
    SennheiserModel {
        name: "Accentum Wireless",
        id: "ACAEBT",
        body: Body::Headband,
        noise_control: false,
    },
    SennheiserModel {
        name: "Accentum Plus Wireless",
        id: "ACPAEBT",
        body: Body::Headband,
        noise_control: false,
    },
    SennheiserModel {
        name: "Accentum True Wireless",
        id: "ATW1",
        body: Body::Earbuds,
        noise_control: false,
    },
    SennheiserModel {
        name: "Momentum True Wireless 3",
        id: "MTW3",
        body: Body::Earbuds,
        noise_control: false,
    },
    SennheiserModel {
        name: "Momentum True Wireless 4",
        id: "MTW4",
        body: Body::Earbuds,
        noise_control: false,
    },
];

/// The longest model id payload that is read; anything longer is not a model id.
const MAX_ID: usize = 64;

/// What a model id payload says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModelId {
    /// A model of the table.
    Known(&'static SennheiserModel),
    /// A well-formed id of no model we know: its first word, letters and digits only, at most 16.
    Unknown(String),
    /// Not text, or too long.
    Invalid,
}

/// Reads a model id payload: text up to an optional NUL, whose first word names the model.
#[must_use]
pub fn model_id(payload: &[u8]) -> ModelId {
    if payload.len() > MAX_ID {
        return ModelId::Invalid;
    }
    let end = payload
        .iter()
        .position(|b| *b == 0)
        .unwrap_or(payload.len());
    let (text, rest) = payload.split_at(end);
    if rest.iter().any(|b| *b != 0) {
        return ModelId::Invalid;
    }
    let Ok(text) = std::str::from_utf8(text) else {
        return ModelId::Invalid;
    };
    let word = text.split(' ').next().unwrap_or("");
    if let Some(model) = SENNHEISER_MODELS.iter().find(|m| m.id == word) {
        return ModelId::Known(model);
    }
    if word.is_empty() || word.len() > 16 || !word.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return ModelId::Invalid;
    }
    ModelId::Unknown(word.to_owned())
}

/// Whether a device has the Sennheiser control service.
#[must_use]
pub fn is_sennheiser(uuids: &[Uuid128]) -> bool {
    uuids.contains(&SENNHEISER_UUID)
}

#[cfg(test)]
mod tests {
    use super::*;

    // derived-upstream: senhBudsDevice.js:19 (`SenhBudsUUID`), c7d169b; derived-doc:
    // skurtz97/momentum-anc docs/protocol.md L12 (the SDP record of a real Momentum 4), read
    // 2026-12-05
    #[test]
    fn the_service_is_the_one_both_sources_name() {
        assert_eq!(
            Uuid128::parse("a2129ff3-081b-4c45-8afe-469d9c4842ec"),
            Some(SENNHEISER_UUID)
        );
        assert!(is_sennheiser(&[SENNHEISER_UUID]));
        assert!(!is_sennheiser(&[crate::model::SPP_UUID]));
    }

    // derived-doc: skurtz97/momentum-anc docs/protocol.md L80, the bytes a real Momentum 4 sent
    // ("M4AEBT PRIDE"); rohit746/sennheiser-control-mac docs/PROTOCOL.md L138, a real Accentum
    // ("ACAEBT Black"); read 2026-12-05
    #[test]
    fn observed_model_ids_name_their_models() {
        let m4 = b"M4AEBT PRIDE\0";
        assert!(matches!(model_id(m4), ModelId::Known(m) if m.name == "Momentum 4 Wireless"));
        assert!(
            matches!(model_id(b"ACAEBT Black"), ModelId::Known(m) if m.name == "Accentum Wireless")
        );
    }

    // derived-upstream: deviceConfigs/*.js `id`, c7d169b; derived-doc: xndbogdan/sennheiser-control
    // crates/protocol/src/product.rs L75-L80 at f96ff51, read 2026-12-05
    #[test]
    fn every_model_has_its_id_and_body() {
        let table: Vec<(&str, Body, bool)> = SENNHEISER_MODELS
            .iter()
            .map(|m| (m.id, m.body, m.noise_control))
            .collect();
        assert_eq!(
            table,
            [
                ("M4AEBT", Body::Headband, true),
                ("ACAEBT", Body::Headband, false),
                ("ACPAEBT", Body::Headband, false),
                ("ATW1", Body::Earbuds, false),
                ("MTW3", Body::Earbuds, false),
                ("MTW4", Body::Earbuds, false),
            ]
        );
    }

    #[test]
    fn other_ids_are_unknown_or_invalid() {
        assert_eq!(model_id(b"HDBT\0"), ModelId::Unknown("HDBT".to_owned()));
        assert_eq!(
            model_id(b"M4AEBTX Black"),
            ModelId::Unknown("M4AEBTX".to_owned())
        );
        assert_eq!(model_id(b""), ModelId::Invalid);
        assert_eq!(model_id(b"\0"), ModelId::Invalid);
        assert_eq!(model_id(b"M4AEBT\0junk"), ModelId::Invalid);
        assert_eq!(model_id(&[0xFF, 0xFE]), ModelId::Invalid);
        assert_eq!(model_id(b"a/b"), ModelId::Invalid);
        assert_eq!(model_id(&[b'A'; 65]), ModelId::Invalid);
    }
}
