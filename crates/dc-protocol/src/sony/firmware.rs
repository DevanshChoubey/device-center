//! Sony firmware that answers a command as done without doing it.
//!
//! A write counts as applied only when the device confirms it. A firmware that confirms a change it
//! did not make cannot be told apart on the wire, so the change is refused on the versions a source
//! names, and until the version is known. What is known about other versions is in
//! `docs/sony-id-audit.md`.

/// A model on which some firmware confirms noise-control changes it does not make.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoiseControlFault {
    /// The model, as in the model table.
    model: &'static str,
    /// The versions a source tested and found broken. Nothing is inferred for the others.
    affected: &'static [&'static str],
    /// Why it is refused on those versions.
    reason: &'static str,
    /// Why it is refused while the version is not known.
    unread: &'static str,
}

impl NoiseControlFault {
    /// Why noise control must not be changed on `firmware`; `None` when it may be. An unknown
    /// version (`None`) is refused too.
    #[must_use]
    pub fn refuses(&self, firmware: Option<&str>) -> Option<&'static str> {
        match firmware {
            Some(version) => self
                .affected
                .contains(&version.trim())
                .then_some(self.reason),
            None => Some(self.unread),
        }
    }
}

// derived-upstream: mos9527/SonyHeadphonesClient docs/device-support/WF-C700N.md, 6d6296a, read
// 2026-12-21: on 2.0.5 each noise-control SET is acknowledged and notified as asked for and the
// earbuds stay in the old mode; "Firmware 2.0.7 fixes this". No other version was tested there.
const NOISE_CONTROL_FAULTS: &[NoiseControlFault] = &[NoiseControlFault {
    model: "WF-C700N",
    affected: &["2.0.5"],
    reason: "firmware 2.0.5 reports noise control changes that it does not make; update the earbuds to firmware 2.0.7 to change noise control",
    unread: "noise control can be changed once the firmware version is read: firmware 2.0.5 of this model reports changes that it does not make",
}];

/// The noise-control fault known for `model` (a name in the model table), if any.
#[must_use]
pub fn noise_control_fault(model: &str) -> Option<&'static NoiseControlFault> {
    NOISE_CONTROL_FAULTS.iter().find(|f| f.model == model)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sony::models::SONY_MODELS;

    // provenance: derived-upstream, mos9527 docs/device-support/WF-C700N.md, 6d6296a (2.0.5 broken,
    // 2.0.7 fixed; 2.0.6 and older versions are not mentioned, so nothing is claimed about them).
    #[test]
    fn only_the_tested_version_is_refused_and_an_unread_one_waits() {
        let fault = noise_control_fault("WF-C700N").unwrap();
        let reason = fault.refuses(Some("2.0.5")).unwrap();
        assert!(reason.contains("2.0.5") && reason.contains("2.0.7"));
        for version in ["2.0.7", "2.0.6", "2.0.4", "12.0.5", "2.0.50"] {
            assert_eq!(fault.refuses(Some(version)), None, "{version}");
        }
        let unread = fault.refuses(None).unwrap();
        assert_ne!(unread, reason);
    }

    #[test]
    fn every_fault_names_a_model_of_the_table() {
        for f in NOISE_CONTROL_FAULTS {
            assert!(SONY_MODELS.iter().any(|m| m.name == f.model), "{f:?}");
        }
        assert_eq!(noise_control_fault("WF-C710N"), None);
    }
}
