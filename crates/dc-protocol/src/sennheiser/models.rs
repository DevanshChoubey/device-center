// Facts (service UUID, model ids, battery layout per model) from BudsLink
// (https://github.com/maniacx/BudsLink), senhBuds/senhBudsDevice.js (:19-22) and
// senhBuds/deviceConfigs/*.js (:5-9: the model id and the batteries), commit
// c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5, each checked against a second source named in
// `docs/sennheiser-id-audit.md`. Only numbers and names are taken; the code is ours.
// What each model can read and change is from the sources of real devices named there, read 2026-12-21.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Recognising Sennheiser headphones and earbuds. The family is recognised by its control service
//! alone; the model comes from the model id the device reports after connecting.

use super::messages::{Dial, Switch};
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

/// Something a model can report, and maybe change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Feature {
    /// Noise cancelling on or off.
    NoiseCancelling,
    /// Adaptive noise cancelling on or off.
    Adaptive,
    /// The anti-wind setting.
    AntiWind,
    /// A switch.
    Switch(Switch),
    /// How much outside sound comes through, on this dial.
    TransparencyLevel(Dial),
    /// The time until the device turns itself off.
    PowerOff,
    /// The gains of the five-band equalizer.
    Equalizer,
    /// The phones and computers the device is paired with.
    PairedDevices,
}

impl Feature {
    /// What it is called in a message.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::NoiseCancelling => "noise cancelling",
            Self::Adaptive => "adaptive noise cancelling",
            Self::AntiWind => "anti-wind",
            Self::Switch(switch) => switch.name(),
            Self::TransparencyLevel(_) => "transparency level",
            Self::PowerOff => "auto power off",
            Self::Equalizer => "equalizer",
            Self::PairedDevices => "list of paired devices",
        }
    }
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
    /// Whether it has noise cancelling with the adaptive mode. The True Wireless models and the
    /// Accentum have a plain noise cancelling switch instead: see [`Self::readable`].
    pub noise_control: bool,
    /// What this app reads on it.
    pub readable: &'static [Feature],
    /// What this app changes on it; each is in [`Self::readable`] too, because a change is only
    /// confirmed by reading it back.
    pub changeable: &'static [Feature],
    /// Whether anti-wind has the automatic setting. The Momentum 5 takes it and stays on "max".
    pub anti_wind_auto: bool,
}

impl SennheiserModel {
    /// Whether this app reads `feature` on it.
    #[must_use]
    pub fn reads(&self, feature: Feature) -> bool {
        self.readable.contains(&feature)
    }

    /// Whether this app changes `feature` on it.
    #[must_use]
    pub fn changes(&self, feature: Feature) -> bool {
        self.changeable.contains(&feature)
    }

    /// Whether noise cancelling and transparency are two switches that can both be on, with only
    /// transparency heard: the True Wireless 4 (gabors0/smartcontrol-linux docs/PROTOCOL.md L59 at
    /// 786b396) and the Accentum (onlyilkr/sennsei docs/PROTOCOL.md L139-L147 at d1f4165), both
    /// from real devices. On such a model "noise cancelling is on" alone does not say what is
    /// heard.
    #[must_use]
    pub fn transparency_wins(&self) -> bool {
        !self.noise_control
            && self.reads(Feature::NoiseCancelling)
            && self.reads(Feature::Switch(Switch::Transparency))
    }

    /// Whether a source names the middle of its noise level "neutral", neither noise cancelling nor
    /// transparency: the Momentum 5 (Asfax03L/momentum-5-control docs/COMPATIBILITE.en.md L32 at
    /// ec29ea8) and the Accentum Plus (Mefgner README.md L205). No source does for the Momentum 4 or
    /// the HDB 630 (docs/sennheiser-id-audit.md).
    #[must_use]
    pub fn neutral_middle(&self) -> bool {
        ["Momentum 5 Wireless", "Accentum Plus Wireless"].contains(&self.name)
    }

    /// The dial of its transparency level, if this app reads one.
    #[must_use]
    pub fn dial(&self) -> Option<Dial> {
        self.readable.iter().find_map(|f| match f {
            Feature::TransparencyLevel(dial) => Some(*dial),
            Feature::NoiseCancelling
            | Feature::Adaptive
            | Feature::AntiWind
            | Feature::Switch(_)
            | Feature::PowerOff
            | Feature::Equalizer
            | Feature::PairedDevices => None,
        })
    }
}

const fn switch(switch: Switch) -> Feature {
    Feature::Switch(switch)
}

/// Every one of these was changed and read back on a real Momentum 4, frames and all.
const MOMENTUM_4: &[Feature] = &[
    Feature::NoiseCancelling,
    Feature::Adaptive,
    Feature::AntiWind,
    Feature::TransparencyLevel(Dial::NoiseControl),
    switch(Switch::Transparency),
    switch(Switch::PauseInTransparency),
    switch(Switch::OnHead),
    switch(Switch::SmartPause),
    switch(Switch::AutoAnswer),
    switch(Switch::ComfortCall),
    switch(Switch::BassBoost),
    Feature::PowerOff,
    Feature::Equalizer,
];
/// The Momentum 5's equalizer has eight bands, and its read-back was never seen to follow a
/// change, so it is left out.
const MOMENTUM_5: &[Feature] = &[
    Feature::NoiseCancelling,
    Feature::Adaptive,
    Feature::AntiWind,
    Feature::TransparencyLevel(Dial::NoiseControl),
    switch(Switch::Transparency),
    switch(Switch::PauseInTransparency),
    switch(Switch::OnHead),
    switch(Switch::SmartPause),
    switch(Switch::AutoAnswer),
    switch(Switch::ComfortCall),
    switch(Switch::BassBoost),
    Feature::PowerOff,
];
/// No source shows the transparency switch on the HDB 630, or its equalizer read back after a
/// change.
const HDB_630: &[Feature] = &[
    Feature::NoiseCancelling,
    Feature::Adaptive,
    Feature::AntiWind,
    Feature::TransparencyLevel(Dial::NoiseControl),
    switch(Switch::PauseInTransparency),
    switch(Switch::OnHead),
    switch(Switch::SmartPause),
    switch(Switch::AutoAnswer),
    switch(Switch::ComfortCall),
    switch(Switch::BassBoost),
    Feature::PowerOff,
];
const ACCENTUM: &[Feature] = &[Feature::NoiseCancelling, switch(Switch::Transparency)];
const ACCENTUM_PLUS: &[Feature] = &[
    Feature::NoiseCancelling,
    Feature::Adaptive,
    Feature::TransparencyLevel(Dial::NoiseControl),
    switch(Switch::BassBoost),
];
const MOMENTUM_TW4: &[Feature] = &[
    Feature::NoiseCancelling,
    Feature::AntiWind,
    Feature::TransparencyLevel(Dial::Transparency),
    switch(Switch::Transparency),
    switch(Switch::BassBoost),
    Feature::PowerOff,
];
const MOMENTUM_4_READ: &[Feature] = &[
    Feature::NoiseCancelling,
    Feature::Adaptive,
    Feature::AntiWind,
    Feature::TransparencyLevel(Dial::NoiseControl),
    switch(Switch::Transparency),
    switch(Switch::PauseInTransparency),
    switch(Switch::OnHead),
    switch(Switch::SmartPause),
    switch(Switch::AutoAnswer),
    switch(Switch::ComfortCall),
    switch(Switch::BassBoost),
    Feature::PowerOff,
    Feature::Equalizer,
    Feature::PairedDevices,
];
const MOMENTUM_5_READ: &[Feature] = &[
    Feature::NoiseCancelling,
    Feature::Adaptive,
    Feature::AntiWind,
    Feature::TransparencyLevel(Dial::NoiseControl),
    switch(Switch::Transparency),
    switch(Switch::PauseInTransparency),
    switch(Switch::OnHead),
    switch(Switch::SmartPause),
    switch(Switch::AutoAnswer),
    switch(Switch::ComfortCall),
    switch(Switch::BassBoost),
    Feature::PowerOff,
    Feature::PairedDevices,
];
const HDB_630_READ: &[Feature] = &[
    Feature::NoiseCancelling,
    Feature::Adaptive,
    Feature::AntiWind,
    Feature::TransparencyLevel(Dial::NoiseControl),
    switch(Switch::PauseInTransparency),
    switch(Switch::OnHead),
    switch(Switch::SmartPause),
    switch(Switch::AutoAnswer),
    switch(Switch::ComfortCall),
    switch(Switch::BassBoost),
    Feature::PowerOff,
    Feature::PairedDevices,
];
/// The last three were read on a real Momentum True Wireless 4 and never changed.
const MOMENTUM_TW4_READ: &[Feature] = &[
    Feature::NoiseCancelling,
    Feature::AntiWind,
    Feature::TransparencyLevel(Dial::Transparency),
    switch(Switch::Transparency),
    switch(Switch::BassBoost),
    Feature::PowerOff,
    switch(Switch::OnHead),
    switch(Switch::SmartPause),
    switch(Switch::AutoAnswer),
];

/// Every model this app knows. A model with nothing readable only reports its batteries.
pub static SENNHEISER_MODELS: &[SennheiserModel] = &[
    SennheiserModel {
        name: "Momentum 4 Wireless",
        id: "M4AEBT",
        body: Body::Headband,
        noise_control: true,
        readable: MOMENTUM_4_READ,
        changeable: MOMENTUM_4,
        anti_wind_auto: true,
    },
    SennheiserModel {
        name: "Accentum Wireless",
        id: "ACAEBT",
        body: Body::Headband,
        noise_control: false,
        readable: ACCENTUM,
        changeable: ACCENTUM,
        anti_wind_auto: false,
    },
    SennheiserModel {
        name: "Accentum Plus Wireless",
        id: "ACPAEBT",
        body: Body::Headband,
        noise_control: false,
        readable: ACCENTUM_PLUS,
        changeable: ACCENTUM_PLUS,
        anti_wind_auto: false,
    },
    SennheiserModel {
        name: "Accentum True Wireless",
        id: "ATW1",
        body: Body::Earbuds,
        noise_control: false,
        readable: &[],
        changeable: &[],
        anti_wind_auto: false,
    },
    SennheiserModel {
        name: "Momentum True Wireless 3",
        id: "MTW3",
        body: Body::Earbuds,
        noise_control: false,
        readable: &[],
        changeable: &[],
        anti_wind_auto: false,
    },
    SennheiserModel {
        name: "Momentum True Wireless 4",
        id: "MTW4",
        body: Body::Earbuds,
        noise_control: false,
        readable: MOMENTUM_TW4_READ,
        changeable: MOMENTUM_TW4,
        anti_wind_auto: false,
    },
    SennheiserModel {
        name: "Momentum 5 Wireless",
        id: "M5AEBT",
        body: Body::Headband,
        noise_control: true,
        readable: MOMENTUM_5_READ,
        changeable: MOMENTUM_5,
        anti_wind_auto: false,
    },
    SennheiserModel {
        name: "HDB 630",
        id: "HDBT",
        body: Body::Headband,
        noise_control: true,
        readable: HDB_630_READ,
        changeable: HDB_630,
        anti_wind_auto: true,
    },
    SennheiserModel {
        name: "Momentum Sport",
        id: "MSPORT1",
        body: Body::Earbuds,
        noise_control: false,
        readable: &[],
        changeable: &[],
        anti_wind_auto: false,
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

    // derived-upstream: senhBudsDevice.js:19, c7d169b; derived-doc:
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

    // provenance: derived-doc, the sources in docs/sennheiser-id-audit.md, `1B03`: two owners' projects name the
    // middle of the dial, for these two models only.
    #[test]
    fn the_middle_is_named_only_where_a_source_names_it() {
        let named: Vec<_> = SENNHEISER_MODELS
            .iter()
            .filter(|m| m.neutral_middle())
            .map(|m| m.name)
            .collect();
        assert_eq!(named, ["Accentum Plus Wireless", "Momentum 5 Wireless"]);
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

    // derived-upstream: deviceConfigs/*.js:5, c7d169b; derived-doc: xndbogdan/sennheiser-control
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
                // derived-upstream: deviceConfigs/MomentumWireless5.js and HDB630.js, a7fce99;
                // derived-doc: Asfax03L/momentum-5-control docs/MOMENTUM5.md at ec29ea8 (a real
                // Momentum 5) and xndbogdan/sennheiser-control crates/protocol/src/product.rs L81
                // at 37d0c24, read 2026-12-21
                ("M5AEBT", Body::Headband, true),
                ("HDBT", Body::Headband, true),
                ("MSPORT1", Body::Earbuds, false),
            ]
        );
    }

    // Read-back is the only proof of a change, so nothing is changed that is not read.
    #[test]
    fn everything_changed_is_read() {
        for m in SENNHEISER_MODELS {
            for f in m.changeable {
                assert!(m.reads(*f), "{}: {}", m.name, f.name());
            }
            assert!(!m.changes(Feature::PairedDevices));
            assert_eq!(
                m.noise_control,
                m.reads(Feature::Adaptive) && m.reads(Feature::AntiWind)
            );
        }
    }

    // provenance: observed, Ariazonaa/momentum-control tests/CapturedPackets/M5/m5-6.21.5-hardware.json
    // (1206) at dee4ab1, a real Momentum 5, read 2026-12-21
    #[test]
    fn a_momentum_5_is_named() {
        assert!(
            matches!(model_id(b"M5AEBT Black\0"), ModelId::Known(m) if m.name == "Momentum 5 Wireless")
        );
    }

    // What docs/sennheiser-id-audit.md found no evidence for.
    #[test]
    fn settings_without_evidence_stay_off() {
        let model = |id: &str| SENNHEISER_MODELS.iter().find(|m| m.id == id).unwrap();
        for id in ["ATW1", "MTW3", "MSPORT1"] {
            assert!(model(id).readable.is_empty() && model(id).changeable.is_empty());
        }
        for m in SENNHEISER_MODELS.iter().filter(|m| m.id != "M4AEBT") {
            assert!(!m.reads(Feature::Equalizer), "{}", m.name);
        }
        assert!(!model("HDBT").reads(Feature::Switch(Switch::Transparency)));
        for s in [Switch::OnHead, Switch::SmartPause, Switch::AutoAnswer] {
            let f = Feature::Switch(s);
            assert!(model("MTW4").reads(f) && !model("MTW4").changes(f));
        }
        assert!(!model("MTW4").reads(Feature::Adaptive));
        let wins = SENNHEISER_MODELS.iter().filter(|m| m.transparency_wins());
        assert_eq!(wins.map(|m| m.id).collect::<Vec<_>>(), ["ACAEBT", "MTW4"]);
    }

    #[test]
    fn other_ids_are_unknown_or_invalid() {
        assert_eq!(model_id(b"HD450\0"), ModelId::Unknown("HD450".to_owned()));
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
