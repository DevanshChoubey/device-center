// Ported from BudsLink (https://github.com/maniacx/BudsLink), cambridgeBuds/cambridgeBudsDevice.js
// (:22-27, :55-73) and cambridgeBuds/deviceConfigs/MelomaniaA100.js (:5), commit
// c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

// The names of the other models are facts from PairFree (https://github.com/Omega-Destroyer/PairFree,
// `data/identify.json` and `data/cambridge/devices.json`, commit
// 0ebba7871fb916dfbd3cf61c94c54fe7cfde4951), which read them in Cambridge Audio's apps; read
// 2026-12-21.

//! Recognising the Melomania A100. Its service UUIDs are Qualcomm's, which other makers use too, so
//! the name decides.

use crate::model::{DeviceFacts, SPP_UUID, Uuid128};

/// The model name, which is also how the name of a device starts.
pub const MODEL: &str = "Melomania A100";

/// The Qualcomm services the earbuds advertise beside the serial port.
pub const QUALCOMM_UUIDS: [Uuid128; 4] = [qualcomm(4), qualcomm(5), qualcomm(6), qualcomm(7)];

const fn qualcomm(n: u8) -> Uuid128 {
    Uuid128([
        0, 0, 0xeb, n, 0xd1, 0x02, 0x11, 0xe1, 0x9b, 0x23, 0x00, 0x02, 0x5b, 0x00, 0xa5, 0xa5,
    ])
}

/// What the facts say about a device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CambridgeMatch {
    /// A Melomania A100.
    A100,
    /// A newer Melomania Connect model.
    Connect(&'static OtherModel),
    /// It has the services, and the system has not reported a name yet.
    NeedsName,
}

/// A Melomania that is recognised by name and never opened.
#[derive(Debug, PartialEq, Eq)]
pub struct OtherModel {
    /// The model name.
    pub name: &'static str,
    /// How the Bluetooth name starts, if not with the model name.
    also: Option<&'static str>,
    /// Headphones, not earbuds.
    pub headphones: bool,
}

const fn other(name: &'static str, headphones: bool) -> OtherModel {
    OtherModel {
        name,
        also: None,
        headphones,
    }
}

/// The other Melomania models. A longer name comes before the one it starts with.
pub static OTHER_MODELS: &[OtherModel] = &[
    other("Melomania A100 SE", false),
    OtherModel {
        name: "Melomania M100",
        also: Some("Melomania T100"),
        headphones: false,
    },
    other("Melomania P100 SE", true),
    other("Melomania P100", true),
    other("Melomania X100", false),
    other("Melomania 1+", false),
    other("Melomania Touch", false),
];

/// The other Melomania a Bluetooth name means: a model name, alone or with more words after it.
#[must_use]
pub fn other_melomania(name: Option<&str>) -> Option<&'static OtherModel> {
    let name = name?;
    let starts = |with: &str| {
        name.strip_prefix(with)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
    };
    OTHER_MODELS
        .iter()
        .find(|m| starts(m.name) || m.also.is_some_and(starts))
}

/// Optional controls exposed by Melomania Connect's per-model configuration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Independent flags in the model configuration"
)]
pub struct ConnectCaps {
    /// Mono playback.
    pub mono: bool,
    /// Sleep mode.
    pub sleep: bool,
    /// Loudness (dynamic equalizer).
    pub loudness: bool,
    /// Hearing your own voice in calls.
    pub side_tone: bool,
}

/// Only the five newer models are eligible for the Connect protocol.
#[must_use]
pub fn connect_caps(name: &str) -> Option<ConnectCaps> {
    let (mono, sleep, loudness, side_tone) = match name {
        "Melomania A100 SE" => (true, true, true, false),
        "Melomania M100" | "Melomania T100" => (true, true, false, false),
        "Melomania P100" => (false, false, false, true),
        "Melomania P100 SE" => (false, false, true, true),
        "Melomania X100" => (false, false, false, false),
        _ => return None,
    };
    Some(ConnectCaps {
        mono,
        sleep,
        loudness,
        side_tone,
    })
}

/// Recognises a supported Melomania by service fingerprint and model name.
#[must_use]
pub fn match_cambridge(facts: &DeviceFacts<'_>) -> Option<CambridgeMatch> {
    let services =
        facts.uuids.contains(&SPP_UUID) && QUALCOMM_UUIDS.iter().all(|u| facts.uuids.contains(u));
    match facts.name {
        _ if !services => None,
        None | Some("") => Some(CambridgeMatch::NeedsName),
        Some(name) => match other_melomania(Some(name)) {
            Some(model) if connect_caps(model.name).is_some() => {
                Some(CambridgeMatch::Connect(model))
            }
            Some(_) => None,
            None => name.starts_with(MODEL).then_some(CambridgeMatch::A100),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn recognise(name: Option<&str>, uuids: &[Uuid128]) -> Option<CambridgeMatch> {
        match_cambridge(&DeviceFacts {
            name,
            modalias: None,
            uuids,
        })
    }

    // provenance: derived-upstream: PairFree data/identify.json:398-443 (0ebba78)
    #[test]
    fn another_melomania_is_named_and_never_taken_for_an_a100() {
        let named = |name| other_melomania(Some(name)).map(|m| m.name);
        for (name, model) in [
            ("Melomania A100 SE", Some("Melomania A100 SE")),
            ("Melomania A100 SE Desk", Some("Melomania A100 SE")),
            ("Melomania M100", Some("Melomania M100")),
            ("Melomania T100", Some("Melomania M100")),
            ("Melomania P100", Some("Melomania P100")),
            ("Melomania P100 SE", Some("Melomania P100 SE")),
            ("Melomania 1+", Some("Melomania 1+")),
            ("Melomania Touch", Some("Melomania Touch")),
            ("Melomania A100", None),
            ("Melomania A100 Seat", None),
            ("Melomania P1000", None),
            ("Pocket Buds", None),
        ] {
            assert_eq!(named(name), model, "{name}");
        }
        assert_eq!(other_melomania(None), None);
        let uuids = [&[SPP_UUID][..], &QUALCOMM_UUIDS].concat();
        assert!(matches!(
            recognise(Some("Melomania A100 SE"), &uuids),
            Some(CambridgeMatch::Connect(_))
        ));
        assert_eq!(
            recognise(Some("Melomania A100 Seat"), &uuids),
            Some(CambridgeMatch::A100)
        );
    }

    // derived-upstream: cambridgeBudsDevice.js:22-27 and :55-73, MelomaniaA100.js:5
    // (`^Melomania A100`), c7d169b
    #[test]
    fn needs_every_service_and_the_name() {
        let mut uuids = vec![SPP_UUID];
        for n in 4..=7 {
            uuids.extend(Uuid128::parse(&format!(
                "0000eb0{n}-d102-11e1-9b23-00025b00a5a5"
            )));
        }
        assert_eq!(uuids.len(), 5);
        for (name, expected) in [
            (Some("Melomania A100"), Some(CambridgeMatch::A100)),
            (Some("Melomania A100 Desk"), Some(CambridgeMatch::A100)),
            (None, Some(CambridgeMatch::NeedsName)),
            (Some(""), Some(CambridgeMatch::NeedsName)),
            (Some("My Melomania A100"), None),
            (Some("Melomania 1+"), None),
        ] {
            assert_eq!(recognise(name, &uuids), expected, "{name:?}");
        }
        for missing in 0..uuids.len() {
            let mut fewer = uuids.clone();
            fewer.remove(missing);
            assert_eq!(recognise(Some("Melomania A100"), &fewer), None);
            assert_eq!(recognise(None, &fewer), None);
        }
    }
}
