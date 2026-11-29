//! How risky a device-changing action is (rule A4).

/// Why a sensitive action needs a confirmation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SensitiveKind {
    /// Can play loud sound in the ear, or lets the user stop protecting their hearing.
    HearingRisk,
    /// Cannot be undone or disrupts the device: reset, unpair, firmware, deleting stored data.
    Irreversible,
    /// Sends personal data to the device.
    PersonalData,
}

/// What an action does to a device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ActionRisk {
    /// Only reads.
    Read,
    /// Changes a reversible setting.
    Write,
    /// Needs a confirmation naming the device, model, part and effect.
    Sensitive(SensitiveKind),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sensitive_carries_its_kind() {
        assert_ne!(
            ActionRisk::Sensitive(SensitiveKind::HearingRisk),
            ActionRisk::Sensitive(SensitiveKind::Irreversible)
        );
        assert_ne!(ActionRisk::Read, ActionRisk::Write);
    }
}
