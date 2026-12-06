//! Which headphones the shortcuts' Connect uses (feature 8, gap G122): the one choice the app's
//! key and `dcx shortcut connect` share, so the two never disagree.

use dc_core::{DeviceClass, DeviceId};

use crate::DeviceSnapshot;

/// Whether the device is headphones or earbuds.
#[must_use]
pub fn is_audio(d: &DeviceSnapshot) -> bool {
    match d.class {
        Some(DeviceClass::Headphones | DeviceClass::Earbuds) => true,
        Some(
            DeviceClass::Watch
            | DeviceClass::Band
            | DeviceClass::Ring
            | DeviceClass::Mic
            | DeviceClass::Other,
        )
        | None => false,
    }
}

/// The headphones Connect uses: the device last connected through the app this run (`recorded`,
/// [`DeviceManager::last_connected`](crate::DeviceManager::last_connected)) when it is headphones
/// or earbuds, otherwise the one the app kept from before (`kept`).
#[must_use]
pub fn last_headphones(
    recorded: Option<DeviceId>,
    kept: Option<DeviceId>,
    devices: &[DeviceSnapshot],
) -> Option<DeviceId> {
    recorded
        .filter(|id| devices.iter().any(|d| d.id == *id && is_audio(d)))
        .or(kept)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(n: u8, class: DeviceClass) -> DeviceSnapshot {
        DeviceSnapshot::not_connected(
            DeviceId::from_bytes([n; 16]),
            Some(format!("Device {n}")),
            None,
            Some(class),
        )
    }

    // derived-doc: coordinator ruling 2026-12-06 (Shortcuts, point 3, and the dcx-shortcut ruling):
    // the headphones connected through the app this run win; a watch connected last does not
    // count, and then the ones kept from before are used.
    #[test]
    fn the_headphones_connected_this_run_win_over_the_kept_ones() {
        let cans = device(1, DeviceClass::Headphones);
        let watch = device(2, DeviceClass::Watch);
        let kept = Some(DeviceId::from_bytes([9; 16]));
        let devices = [cans.clone(), watch.clone()];
        assert_eq!(
            last_headphones(Some(cans.id), kept, &devices),
            Some(cans.id)
        );
        assert_eq!(last_headphones(Some(watch.id), kept, &devices), kept);
        assert_eq!(last_headphones(None, kept, &devices), kept);
        assert_eq!(last_headphones(None, None, &devices), None);
    }
}
