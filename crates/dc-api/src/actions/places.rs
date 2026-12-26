//! Which buttons send the key of an action, as each device said it last. A device that is away can still have one, so this is
//! kept from one start to the next, with the time it was read. It is never shown as what the device does now.

use std::collections::{BTreeMap, BTreeSet};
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
    /// How many of this name were connected at once. One that was alone has only moved to another USB port when its id is new.
    pub alike: usize,
}

/// What every device was seen to do last, those that have such a button only.
#[derive(Debug, Clone, Default)]
pub struct Places {
    seen: Vec<Seen>,
    /// The times as they were written last.
    written: BTreeMap<DeviceId, Timestamp>,
}

impl PartialEq for Places {
    fn eq(&self, other: &Self) -> bool {
        self.seen == other.seen
    }
}

impl Eq for Places {}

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
    #[serde(default = "one")]
    alike: usize,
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
        &self.seen
    }

    /// Every key a button was seen to send.
    pub fn keys(&self) -> impl Iterator<Item = ActionKey> {
        self.seen
            .iter()
            .flat_map(|s| s.buttons.iter().map(|b| b.key))
    }

    /// Takes in what a device does now. Whether all of it is to be written: something else is there, or the time that was
    /// written is an hour old.
    pub fn see(&mut self, mut seen: Seen) -> bool {
        let (same, others): (Vec<_>, Vec<_>) = std::mem::take(&mut self.seen)
            .into_iter()
            .partition(|s| s.device == seen.device);
        self.seen = others;
        let before = same.into_iter().next();
        let mut changed = self.leave_out_older(&mut seen);
        if seen.buttons.is_empty() {
            changed |= before.is_some();
        } else {
            changed |= before.is_none_or(|b| b.buttons != seen.buttons || b.alike != seen.alike);
            let written = self.written.get(&seen.device);
            changed |= written
                .is_none_or(|w| seen.at.as_millis().saturating_sub(w.as_millis()) >= HOUR_MS);
            self.seen.push(seen);
        }
        if self.seen.len() > MAX_DEVICES {
            self.seen.sort_by_key(|s| s.at);
            self.seen.remove(0);
        }
        if changed {
            self.written = self.seen.iter().map(|s| (s.device, s.at)).collect();
        }
        changed
    }

    /// Leaves out readings of the same model that are more than there are devices of it: a device has another id at another
    /// USB port, and what it does now is what `new` says. Whether one was left out.
    fn leave_out_older(&mut self, new: &mut Seen) -> bool {
        let of_it = |s: &Seen| s.name == new.name;
        let most = self.seen.iter().filter(|s| of_it(s)).map(|s| s.alike);
        let alike = most.max().unwrap_or(1).max(new.alike).max(1);
        let mut kept: Vec<(Timestamp, DeviceId)> = Vec::new();
        for s in self.seen.iter_mut().filter(|s| s.name == new.name) {
            s.alike = alike;
            kept.push((s.at, s.device));
        }
        new.alike = alike;
        kept.sort_unstable_by_key(|(at, device)| std::cmp::Reverse((*at, *device)));
        let gone: Vec<DeviceId> = kept
            .iter()
            .skip(alike.saturating_sub(1))
            .map(|k| k.1)
            .collect();
        self.seen.retain(|s| !gone.contains(&s.device));
        !gone.is_empty()
    }

    /// Adds what was kept before. A device that was read since stays as it is.
    pub fn add_older(&mut self, older: Self) {
        let now = std::mem::replace(self, older);
        for seen in now.seen {
            self.see(seen);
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
        let seen: Vec<Seen> = devices.filter_map(RawSeen::seen).collect();
        let written = seen.iter().map(|s| (s.device, s.at)).collect();
        Self { seen, written }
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
            alike: s.alike,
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
            devices: self.seen.iter().map(raw).collect(),
        };
        // Strings and numbers only, so this cannot fail.
        let text = serde_json::to_string(&file).unwrap_or_default();
        disk::replace(dir, FILE, &text).map_err(|e| e.kind())
    }
}

fn one() -> usize {
    1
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
            alike: self.alike.max(1),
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
            alike: 1,
        }
    }

    /// Of another model.
    fn other(device: u8, at: i64, keys: &[&str]) -> Seen {
        Seen {
            name: "Another".to_owned(),
            ..seen(device, at, keys)
        }
    }

    fn keys(places: &Places) -> Vec<String> {
        places.keys().map(ActionKey::to_text).collect()
    }

    #[test]
    fn what_was_seen_is_there_at_the_next_start_with_its_time() {
        let dir = tempfile::tempdir().unwrap();
        let mut places = Places::default();
        assert_eq!(Places::load(dir.path()), places);
        assert!(places.see(seen(1, 5_000, &["f16", "shift+f17"])));
        assert!(!places.see(other(2, 5_000, &[])));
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
        older.see(other(2, 0, &["f19"]));
        places.add_older(older);
        assert_eq!(keys(&places), ["f19", "f17"]);
        assert!(places.see(seen(1, 0, &[])));
        assert_eq!(places.all().len(), 1);
    }

    /// A mouse at another USB port has another id, and is still one mouse.
    #[test]
    fn a_newer_reading_of_the_same_mouse_takes_the_place_of_the_one_at_its_old_port() {
        let mut places = Places::default();
        places.see(seen(1, 10, &["f16"]));
        places.see(other(7, 10, &["f20"]));
        assert!(places.see(seen(2, 20, &["f17"])));
        assert_eq!(keys(&places), ["f20", "f17"]);
        // Also when it has none any more.
        assert!(places.see(seen(3, 30, &[])));
        assert_eq!(keys(&places), ["f20"]);
    }

    /// Two alike that were connected at once are two, also when only one of them is here later.
    #[test]
    fn of_two_mice_that_are_alike_both_are_kept() {
        let two = |device, at, keys: &[&str]| Seen {
            alike: 2,
            ..seen(device, at, keys)
        };
        let mut places = Places::default();
        places.see(two(1, 10, &["f16"]));
        places.see(two(2, 10, &["f17"]));
        assert!(!places.see(seen(2, 20, &["f17"])));
        assert_eq!(keys(&places), ["f16", "f17"]);
        // One has moved: the one that was read longest ago goes.
        assert!(places.see(seen(3, 30, &["f17"])));
        assert_eq!(places.all().len(), 2);
        assert!(places.see(two(1, 40, &["f16"])));
        assert_eq!(keys(&places), ["f17", "f16"]);
    }

    /// Every look moves the time a little, and none of them alone is worth writing.
    #[test]
    fn the_time_on_the_disk_is_never_much_older_than_the_last_look() {
        let mut places = Places::default();
        assert!(places.see(seen(1, 0, &["f16"])));
        let minute = 60_000;
        let written = (1..=120).filter(|n| places.see(seen(1, n * minute, &["f16"])));
        assert_eq!(written.collect::<Vec<_>>(), [60, 120]);
    }
}
