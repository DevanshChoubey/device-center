// Ported from BudsLink (https://github.com/maniacx/BudsLink), cambridgeBuds/cambridgeBudsDevice.js
// (:22-27, :55-73) and cambridgeBuds/deviceConfigs/MelomaniaA100.js (:5), commit
// c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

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
    /// It has the services, and the system has not reported a name yet.
    NeedsName,
}

/// Recognises a Melomania A100; `None` for any other device.
#[must_use]
pub fn match_cambridge(facts: &DeviceFacts<'_>) -> Option<CambridgeMatch> {
    let services =
        facts.uuids.contains(&SPP_UUID) && QUALCOMM_UUIDS.iter().all(|u| facts.uuids.contains(u));
    match facts.name {
        _ if !services => None,
        None | Some("") => Some(CambridgeMatch::NeedsName),
        Some(name) => name.starts_with(MODEL).then_some(CambridgeMatch::A100),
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
