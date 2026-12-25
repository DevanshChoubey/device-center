//! Which buttons send the key of an action, as each device said it last. A device that is away can still have one, so this is
//! kept from one start to the next, with the time it was read. It is never shown as what the device does now.

use std::collections::BTreeSet;
use std::io::ErrorKind;
use std::path::Path;

use dc_core::input_keys::KeyPosition;
use dc_core::{DeviceId, Timestamp};
use dc_desktop::shortcuts::ActionKey;
use serde::{Deserialize, Serialize};

use crate::disk;

/// Its file in the data folder.
const FILE: &str = "action-places.json";
/// The version this program writes and reads.
const VERSION: u32 = 1;
const MAX_BYTES: usize = 256 * 1024;
/// More devices than anybody has: the ones that were read longest ago are forgotten.
const MAX_DEVICES: usize = 100;
/// A time that moved less is not written again.
const HOUR_MS: i64 = 3_600_000;

/// A button that sends the key of an action.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Button {
    /// Its place.
    pub position: KeyPosition,
    /// What it is called.
    pub name: String,
    /// The key.
    pub key: ActionKey,
}

/// What a device was seen to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seen {
    /// The device. Its id is another at another USB port.
    pub device: DeviceId,
    /// What the pages call it.
    pub name: String,
    /// When it was read.
    pub at: Timestamp,
    /// Its buttons with keys that can be those of actions.
    pub buttons: Vec<Button>,
}

/// What every device was seen to do last, those that have such a button only.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Places(Vec<Seen>);

#[derive(Serialize, Deserialize)]
struct RawFile {
    version: u32,
    devices: Vec<RawSeen>,
}

#[derive(Serialize, Deserialize)]
struct RawSeen {
    device: DeviceId,
    name: String,
    read_ms: i64,
    buttons: Vec<RawButton>,
}

#[derive(Serialize, Deserialize)]
struct RawButton {
    position: KeyPosition,
    name: String,
    key: String,
}

impl Places {
    /// Every device.
    #[must_use]
    pub fn all(&self) -> &[Seen] {
        &self.0
    }

    /// Every key a button was seen to send.
    pub fn keys(&self) -> impl Iterator<Item = ActionKey> {
        self.0.iter().flat_map(|s| s.buttons.iter().map(|b| b.key))
    }

    /// Takes in what a device does now. Whether it is worth writing.
    pub fn see(&mut self, seen: Seen) -> bool {
        let before = self.0.iter().position(|s| s.device == seen.device);
        let before = before.map(|at| self.0.remove(at));
        if seen.buttons.is_empty() {
            return before.is_some();
        }
        let worth = before.is_none_or(|b| {
            let later = seen.at.as_millis().saturating_sub(b.at.as_millis());
            b.buttons != seen.buttons || b.name != seen.name || later >= HOUR_MS
        });
        self.0.push(seen);
        if self.0.len() > MAX_DEVICES {
            self.0.sort_by_key(|s| s.at);
            self.0.remove(0);
        }
        worth
    }

    /// Adds what was kept before. A device that was read since stays as it is.
    pub fn add_older(&mut self, older: Self) {
        for seen in older.0 {
            if !self.0.iter().any(|s| s.device == seen.device) {
                self.0.push(seen);
            }
        }
    }

    /// Reads what was kept in `dir`. Without the file, or with one that cannot be read, nothing is known.
    #[must_use]
    pub fn load(dir: &Path) -> Self {
        crate::ui_guard::may_block("Places::load");
        let bytes = match disk::read(&dir.join(FILE), MAX_BYTES) {
            Ok(Some(bytes)) if bytes.len() <= MAX_BYTES => bytes,
            Err(error) if error.kind() == ErrorKind::NotFound => return Self::default(),
            Ok(_) | Err(_) => {
                tracing::warn!("where the actions were is not known: the file was not read");
                return Self::default();
            }
        };
        let raw = serde_json::from_slice::<RawFile>(&bytes).ok();
        let Some(raw) = raw.filter(|r| r.version == VERSION) else {
            tracing::warn!("where the actions were is not known: the file is not one of ours");
            return Self::default();
        };
        let devices = raw.devices.into_iter().take(MAX_DEVICES);
        Self(devices.filter_map(RawSeen::seen).collect())
    }

    /// Keeps it in `dir`.
    ///
    /// # Errors
    /// The kind of the error of the system.
    pub fn save(&self, dir: &Path) -> Result<(), ErrorKind> {
        crate::ui_guard::may_block("Places::save");
        let raw = |s: &Seen| RawSeen {
            device: s.device,
            name: s.name.clone(),
            read_ms: s.at.as_millis(),
            buttons: s
                .buttons
                .iter()
                .map(|b| RawButton {
                    position: b.position,
                    name: b.name.clone(),
                    key: b.key.to_text(),
                })
                .collect(),
        };
        let file = RawFile {
            version: VERSION,
            devices: self.0.iter().map(raw).collect(),
        };
        // Strings and numbers only, so this cannot fail.
        let text = serde_json::to_string(&file).unwrap_or_default();
        disk::replace(dir, FILE, &text).map_err(|e| e.kind())
    }
}

impl RawSeen {
    fn seen(self) -> Option<Seen> {
        let button = |b: RawButton| {
            Some(Button {
                position: b.position,
                name: b.name,
                key: ActionKey::from_text(&b.key)?,
            })
        };
        let buttons: Vec<Button> = self.buttons.into_iter().filter_map(button).collect();
        (!buttons.is_empty()).then_some(Seen {
            device: self.device,
            name: self.name,
            at: Timestamp::from_millis(self.read_ms),
            buttons,
        })
    }
}

/// The keys of actions that buttons did in the copies of what they did at first, in the data folder `dir`: putting the
/// originals back brings such a key back. It reads files: not for the UI thread.
#[must_use]
pub fn keys_in_copies(dir: &Path) -> BTreeSet<ActionKey> {
    crate::ui_guard::may_block("actions::keys_in_copies");
    let all = crate::input_devices::keys_in_copies(dir).into_iter();
    all.filter_map(ActionKey::of_stroke).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(device: u8, at: i64, keys: &[&str]) -> Seen {
        let button = |(n, key): (usize, &&str)| Button {
            position: KeyPosition(u16::try_from(n).unwrap()),
            name: format!("Button {n}"),
            key: ActionKey::from_text(key).unwrap(),
        };
        Seen {
            device: DeviceId::from_bytes([device; 16]),
            name: "Mouse".to_owned(),
            at: Timestamp::from_millis(at),
            buttons: keys.iter().enumerate().map(button).collect(),
        }
    }

    #[test]
    fn what_was_seen_is_there_at_the_next_start_with_its_time() {
        let dir = tempfile::tempdir().unwrap();
        let mut places = Places::default();
        assert_eq!(Places::load(dir.path()), places);
        assert!(places.see(seen(1, 5_000, &["f16", "shift+f17"])));
        assert!(!places.see(seen(2, 5_000, &[])));
        places.save(dir.path()).unwrap();
        assert_eq!(Places::load(dir.path()), places);
        std::fs::write(dir.path().join(FILE), "{").unwrap();
        assert_eq!(Places::load(dir.path()), Places::default());
    }

    #[test]
    fn only_what_is_new_is_written_and_a_button_that_changed_is_forgotten() {
        let mut places = Places::default();
        assert!(places.see(seen(1, 0, &["f16"])));
        assert!(!places.see(seen(1, 60_000, &["f16"])));
        assert_eq!(places.all()[0].at, Timestamp::from_millis(60_000));
        assert!(places.see(seen(1, 60_000 + HOUR_MS, &["f16"])));
        assert!(places.see(seen(1, 0, &["f17"])));
        // What was kept is older than what was read since the start.
        let mut older = Places::default();
        older.see(seen(1, 0, &["f18"]));
        older.see(seen(2, 0, &["f19"]));
        places.add_older(older);
        let keys: Vec<String> = places.keys().map(ActionKey::to_text).collect();
        assert_eq!(keys, ["f17", "f19"]);
        assert!(places.see(seen(1, 0, &[])));
        assert_eq!(places.all().len(), 1);
    }
}
