//! What has to be given back, on the disk: which mice (by their keyed ids) and which of their buttons.

use std::path::Path;

use dc_core::DeviceId;
use serde::{Deserialize, Serialize};

use super::Wanted;
use crate::disk;

/// Its file in the data folder.
pub(super) const FILE: &str = "buttons-taken.json";
const VERSION: u32 = 1;
const MAX_BYTES: usize = 64 * 1024;

#[derive(Serialize, Deserialize)]
struct Raw {
    version: u32,
    devices: Vec<RawDevice>,
}

#[derive(Serialize, Deserialize)]
struct RawDevice {
    device: DeviceId,
    /// The number of each button and whether its movement was taken.
    buttons: Vec<(u16, bool)>,
}

/// What is noted; nothing when the file is not there or cannot be read. A note that cannot be read is no reason to
/// stop: the mouse forgets the diversion when it is switched off.
pub(super) fn read(dir: &Path) -> Wanted {
    let bytes = disk::read(&dir.join(FILE), MAX_BYTES).ok().flatten();
    let raw = bytes
        .filter(|b| b.len() <= MAX_BYTES)
        .and_then(|b| serde_json::from_slice::<Raw>(&b).ok())
        .filter(|r| r.version == VERSION);
    raw.map(|r| {
        r.devices
            .into_iter()
            .map(|d| (d.device, d.buttons.into_iter().collect()))
            .collect()
    })
    .unwrap_or_default()
}

pub(super) fn write(dir: &Path, note: &Wanted) {
    if note.is_empty() {
        let _ = std::fs::remove_file(dir.join(FILE));
        return;
    }
    let raw = Raw {
        version: VERSION,
        devices: note
            .iter()
            .map(|(device, buttons)| RawDevice {
                device: *device,
                buttons: buttons.iter().map(|(c, m)| (*c, *m)).collect(),
            })
            .collect(),
    };
    let written = serde_json::to_string(&raw)
        .map_err(std::io::Error::other)
        .and_then(|text| disk::replace(dir, FILE, &text));
    if let Err(e) = written {
        tracing::warn!(error = %e.kind(), "which buttons were taken could not be written down");
    }
}
