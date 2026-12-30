//! Device Center's own link to AirPods where the system talks to them itself (macOS): it is opened
//! only after a person chose that for the device, and the choice is kept on this computer.
//!
//! Nobody knows what a second channel does beside the one of macOS, so this is careful: a link that
//! macOS refuses or closes is tried once more, then left alone until the person presses again or
//! the earbuds connect again (`manager/supervisor/apple.rs`). There is no retry loop.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use dc_core::DeviceId;
use serde::{Deserialize, Serialize};
use tokio::sync::watch;

use crate::disk;

const FILE: &str = "apple-link.json";
/// More than all devices of a computer need.
const MAX_BYTES: usize = 64 * 1024;

/// Where that link stands, for a device where it is not opened by itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AppleLink {
    /// Not chosen: nothing is opened.
    Off,
    /// Chosen: it is opened while the device is connected.
    On,
    /// Chosen, and given up for this connection; why, for the person.
    Stopped(String),
}

/// Why nothing of the device is read while the link is not chosen.
pub(crate) const NOT_CHOSEN: &str = "Device Center has not opened its link to these earbuds";
/// Why the link is given up after it closed twice.
const CLOSED_TWICE: &str =
    "The link closed twice in a row, so Device Center stopped opening it. Connect tries again.";

/// Something that went wrong with the link.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Trouble<'a> {
    /// The open failed; what the system said.
    NotOpened(&'a str),
    /// The link closed while nobody asked for that.
    Closed,
}

/// What went wrong since the person last pressed, or the device connected.
#[derive(Debug, Default)]
pub(crate) struct Attempts(u8);

impl Attempts {
    /// Counts one trouble. The first is followed by one more try; after the second this is why the
    /// link is given up.
    pub(crate) fn trouble(&mut self, what: Trouble<'_>) -> Option<String> {
        self.0 = self.0.saturating_add(1);
        (self.0 >= 2).then(|| match what {
            Trouble::NotOpened(said) => {
                format!("The link could not be opened: {said}. Connect tries again.")
            }
            Trouble::Closed => CLOSED_TWICE.to_owned(),
        })
    }
}

/// What the person wants of one device's link.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Wish {
    /// Whether it is chosen.
    pub(crate) on: bool,
    /// How often the person asked for it, so that asking again starts over.
    pub(crate) presses: u64,
}

#[derive(Serialize, Deserialize)]
struct Kept {
    devices: BTreeSet<DeviceId>,
}

/// The choices, and who follows them.
#[derive(Debug, Default)]
pub(crate) struct Desk {
    dir: Option<PathBuf>,
    wishes: Mutex<BTreeMap<DeviceId, watch::Sender<Wish>>>,
    /// One write of the file at a time, so the last one has the last choice.
    writing: Mutex<()>,
}

fn load(dir: &Path) -> BTreeSet<DeviceId> {
    match disk::read(&dir.join(FILE), MAX_BYTES) {
        Ok(Some(bytes)) if bytes.len() <= MAX_BYTES => {
            let kept = serde_json::from_slice::<Kept>(&bytes);
            kept.map_or_else(
                |_| {
                    tracing::warn!(
                        "the choices of links to earbuds cannot be read; none is chosen"
                    );
                    BTreeSet::new()
                },
                |kept| kept.devices,
            )
        }
        Ok(_) => BTreeSet::new(),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => BTreeSet::new(),
        Err(error) => {
            tracing::warn!(kind = ?error.kind(), "the choices of links to earbuds were not read");
            BTreeSet::new()
        }
    }
}

impl Desk {
    /// The choices kept in `dir`; without one they last as long as this program.
    pub(crate) fn new(dir: Option<PathBuf>) -> Self {
        let chosen = dir.as_deref().map_or_default(load);
        let wishes = chosen
            .into_iter()
            .map(|id| {
                (
                    id,
                    watch::Sender::new(Wish {
                        on: true,
                        presses: 0,
                    }),
                )
            })
            .collect();
        Self {
            dir,
            wishes: Mutex::new(wishes),
            writing: Mutex::default(),
        }
    }

    fn wishes(&self) -> MutexGuard<'_, BTreeMap<DeviceId, watch::Sender<Wish>>> {
        self.wishes.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether the link of `id` is chosen.
    pub(crate) fn chosen(&self, id: DeviceId) -> bool {
        self.wishes().get(&id).is_some_and(|w| w.borrow().on)
    }

    /// The link of a device that no supervisor runs for.
    pub(crate) fn shown(&self, id: DeviceId) -> AppleLink {
        if self.chosen(id) {
            AppleLink::On
        } else {
            AppleLink::Off
        }
    }

    /// The wish for `id`, followed as it changes.
    pub(crate) fn follow(&self, id: DeviceId) -> watch::Receiver<Wish> {
        self.wishes().entry(id).or_default().subscribe()
    }

    /// Chooses or drops the link of `id`, at once; [`Desk::keep`] writes it.
    pub(crate) fn set(&self, id: DeviceId, on: bool) {
        self.wishes().entry(id).or_default().send_modify(|w| {
            w.on = on;
            w.presses = w.presses.wrapping_add(1);
        });
    }

    /// Writes the choices. Blocks.
    pub(crate) fn keep(&self) -> std::io::Result<()> {
        let Some(dir) = &self.dir else {
            return Ok(());
        };
        crate::ui_guard::may_block("apple_link::keep");
        let _one = self.writing.lock().unwrap_or_else(PoisonError::into_inner);
        let devices = (self.wishes().iter())
            .filter(|(_, w)| w.borrow().on)
            .map(|(id, _)| *id)
            .collect();
        let text = serde_json::to_string(&Kept { devices }).map_err(std::io::Error::other)?;
        disk::replace(dir, FILE, &text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // provenance: behaviour defined here (owner's safeguard, 2026-12-30): at most one more try,
    // then stop.
    #[test]
    fn the_second_trouble_stops_the_link() {
        let mut attempts = Attempts::default();
        assert_eq!(attempts.trouble(Trouble::NotOpened("refused")), None);
        let why = attempts.trouble(Trouble::NotOpened("refused")).unwrap();
        assert!(why.contains("refused") && why.contains("Connect"), "{why}");
        let mut attempts = Attempts::default();
        assert_eq!(attempts.trouble(Trouble::Closed), None);
        assert_eq!(
            attempts.trouble(Trouble::Closed),
            Some(CLOSED_TWICE.to_owned())
        );
    }

    #[test]
    fn a_choice_is_kept_and_can_be_taken_back() {
        let dir = tempfile::tempdir().unwrap();
        let (a, b) = (DeviceId::from_bytes([1; 16]), DeviceId::from_bytes([2; 16]));
        let desk = Desk::new(Some(dir.path().to_owned()));
        assert_eq!(desk.shown(a), AppleLink::Off);
        desk.set(a, true);
        desk.keep().unwrap();
        let next = Desk::new(Some(dir.path().to_owned()));
        assert_eq!(
            (next.shown(a), next.shown(b)),
            (AppleLink::On, AppleLink::Off)
        );
        next.set(a, false);
        next.keep().unwrap();
        assert!(!Desk::new(Some(dir.path().to_owned())).chosen(a));
    }

    #[test]
    fn a_damaged_file_chooses_nothing() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join(FILE), b"{not json").unwrap();
        assert!(!Desk::new(Some(dir.path().to_owned())).chosen(DeviceId::from_bytes([1; 16])));
    }

    #[test]
    fn asking_again_is_told_to_who_follows() {
        let desk = Desk::default();
        let id = DeviceId::from_bytes([1; 16]);
        let wish = desk.follow(id);
        desk.set(id, true);
        let first = *wish.borrow();
        desk.set(id, true);
        assert!(first.on && wish.borrow().presses > first.presses);
    }
}
