//! Keeping what a mouse has now where it does that only when another profile comes into use (`dc_protocol::input::atk::keep`): another profile
//! for a moment, and the first one again. Only when the person asks for it, never in a scene or by itself.
//!
//! The mouse could stay in the other profile. So the first one is on the disk before anything is sent, and stays there until the mouse says that it uses it
//! again, or that the person chose another one. The way back is tried at once, and later whenever the mouse is there again, also by the next
//! Device Center or `dcx`.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use dc_core::DeviceId;
use dc_protocol::input::atk::keep::{self, End, Note, Talk};
use dc_protocol::input::{Model, find};
use serde::{Deserialize, Serialize};

use super::backups::Failure;
use super::keys::refused;
use super::settings::Desk;
use super::unread::{NOT_HERE, NOTHING_CHANGED};
use super::{InputSnapshot, InputState, Interface, Known, Shared, Worker, exchange, hear, whole};
use crate::ApiError;

const FILE: &str = "keeping.json";
const LOCK: &str = "keeping.lock";
/// How long until a mouse that did not come back is asked again.
const AGAIN: Duration = Duration::from_secs(30);

const NO_PLACE: &str =
    "Device Center has no folder to write down which profile was in use, so nothing was sent";
const OTHER: &str = "another Device Center does this now";
const NOT_SAID: &str = "the mouse did not say which profile it uses, so nothing was sent";
const CHOSEN: &str = "the mouse uses another profile than a moment ago, so nothing was sent";
const NOT_TURNED: &str = "the mouse did not change to another profile, so it was not told to keep anything. It is as before";
const NOT_THE_SAME: &str = "the mouse uses its first profile again, but not every setting is as before. Look at them, and change them again";
const CUT_OFF: &str = "not confirmed: this was cut off. The mouse uses the same profile as before again; whether it keeps its settings is not known";
const LEFT: &str = "not confirmed: this was cut off, and the mouse uses a profile that Device Center did not choose. It is left as it is";
const STUCK: &str = "not confirmed: this was cut off, and the mouse can still use another profile than before. Device Center puts the first one back as soon as the mouse \
                     answers";

/// What a person reads about it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeepWords {
    /// Under the title of the row.
    pub sub: &'static str,
    /// In the question before it.
    pub ask: &'static str,
    /// The same as a fact: what it does.
    pub effect: &'static str,
    /// After it.
    pub done: &'static str,
}

/// The words for a mouse that keeps its settings only this way; `None` for every other device.
#[must_use]
pub fn keep_words(snapshot: &InputSnapshot) -> Option<KeepWords> {
    let (vendor, product) = snapshot.ids;
    find(vendor, product)
        .filter(|model| keep::can_be(model))
        .map(|_| KeepWords {
            sub: "This mouse can forget your changes when it is switched off. It stores them when it changes to another profile.",
            ask: "The mouse changes to another profile for a moment and then back. The DPI can jump meanwhile. Nothing is written into the other profile.",
            effect: "Another profile, then this one",
            done: "The mouse uses the same profile again, and its settings are as before. It does not say whether it keeps them: switch it off once and look.",
        })
}

/// A mouse that can still use the other profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Left {
    device: DeviceId,
    ids: (u16, u16),
    note: Note,
}

/// The file. It is written whole beside the old one and then takes its place.
struct Store(PathBuf);

impl Store {
    fn load(&self) -> Result<Vec<Left>, Failure> {
        let bytes = whole::read(&self.0, FILE)?;
        bytes.map_or_else(
            || Ok(Vec::new()),
            |bytes| serde_json::from_slice(&bytes).map_err(|_| Failure::Unreadable),
        )
    }

    fn save(&self, all: &[Left]) -> Result<(), Failure> {
        let bytes = serde_json::to_vec(all).map_err(|_| Failure::Unreadable)?;
        whole::write(&self.0, FILE, &bytes)
    }

    fn forget(&self, device: DeviceId) {
        let kept = self.load().and_then(|mut all| {
            all.retain(|left| left.device != device);
            self.save(&all)
        });
        if let Err(failure) = kept {
            tracing::warn!(
                ?failure,
                "the profile that was in use is still written down"
            );
        }
    }
}

/// When to look next for a mouse that did not come back; at once when something was plugged in.
#[derive(Debug, Default)]
pub(super) struct Looks(Option<Instant>);

impl Looks {
    /// Something was plugged in: it can be that mouse.
    pub(super) fn at_once(&mut self) {
        self.0 = None;
    }
}

impl Shared {
    fn turning_store(&self) -> Option<Store> {
        self.trials_dir().map(Store)
    }
}

/// Whether what is left from an earlier time can be of this one.
fn is_of(known: &Known, left: &Left) -> bool {
    known.plugged && known.interface.ids == left.ids
}

impl Worker {
    /// After a change: whether this mouse keeps its settings only this way. It is asked once for each connection.
    pub(super) fn can_it_turn(&mut self, id: DeviceId) {
        let shared = Arc::clone(&self.shared);
        if shared.turns(id).is_some() || shared.turning_store().is_none() {
            return;
        }
        let Ok((desk, known)) = self.at(id) else {
            return;
        };
        let Some(talk) = keep::look(known.interface.model) else {
            return;
        };
        let (end, _) = desk.turn(&known.interface, talk);
        match end {
            End::Seen(_) => shared.it_turns(id, true),
            End::OtherMouse => shared.it_turns(id, false),
            // It is asked again after the next change.
            End::Silent
            | End::Same
            | End::NotTheSame
            | End::First
            | End::Another
            | End::Between => {}
        }
    }

    /// What the button does.
    pub(super) fn keep_by_turning(&mut self, id: DeviceId) -> Result<(), ApiError> {
        let shared = Arc::clone(&self.shared);
        if !shared.has_changes(id) {
            return Err(refused(NOTHING_CHANGED));
        }
        let store = shared.turning_store().ok_or(refused(NO_PLACE))?;
        let _lock = whole::lock(&store.0, LOCK)
            .map_err(|_| refused(NO_PLACE))?
            .ok_or(refused(OTHER))?;
        let mut all = store.load().map_err(|_| refused(NO_PLACE))?;
        let (desk, known) = self.at(id)?;
        desk.awake(known, id)?;
        if all.iter().any(|left| is_of(known, left)) {
            return Err(refused(STUCK));
        }
        let model: &Model = known.interface.model;
        let look = keep::look(model).ok_or(refused(NOT_HERE))?;
        let seen = match desk.turn(&known.interface, look).0 {
            End::Seen(seen) => seen,
            End::OtherMouse => return Err(refused(NOT_HERE)),
            End::First | End::Another | End::Between => return Err(refused(CHOSEN)),
            End::Silent | End::Same | End::NotTheSame => return Err(refused(NOT_SAID)),
        };
        let left = Left {
            device: id,
            ids: known.interface.ids,
            note: seen.note(),
        };
        all.push(left.clone());
        store.save(&all).map_err(|_| refused(NO_PLACE))?;
        let (end, sent) = desk.turn(&known.interface, keep::keep(seen));
        let answer = match end {
            End::Same => Ok(()),
            End::NotTheSame => Err(NOT_THE_SAME),
            End::First | End::Another | End::Between | End::OtherMouse | End::Silent if !sent => {
                Err(CHOSEN)
            }
            End::First => Err(NOT_TURNED),
            End::Another => Err(LEFT),
            End::Between | End::Silent | End::OtherMouse | End::Seen(_) => {
                match desk.turn(&known.interface, keep::back(left.note)).0 {
                    End::First => Err(CUT_OFF),
                    End::Another => Err(LEFT),
                    End::Silent
                    | End::OtherMouse
                    | End::Seen(_)
                    | End::Same
                    | End::NotTheSame
                    | End::Between => {
                        self.looks = Looks(Instant::now().checked_add(AGAIN));
                        return Err(refused(STUCK));
                    }
                }
            }
        };
        store.forget(id);
        if answer.is_err()
            && sent
            && let Err(error) = self.read_settings(id)
        {
            tracing::warn!(%error, "the settings were not read after the profile was changed");
        }
        answer.map_err(refused)
    }

    /// Puts the first profile back into use on a mouse that an earlier time left in the other one, when it is here again.
    pub(super) fn turn_back(&mut self) {
        let now = Instant::now();
        if self.looks.0.is_some_and(|next| next > now) {
            return;
        }
        let Some(store) = self.shared.turning_store() else {
            return;
        };
        self.looks = Looks(now.checked_add(AGAIN));
        // Most of the time there is no such file, and then none is made for a lock.
        if store.load().is_ok_and(|all| all.is_empty()) {
            return;
        }
        let Ok(Some(_lock)) = whole::lock(&store.0, LOCK) else {
            return;
        };
        let Ok(all) = store.load() else {
            tracing::warn!("which profile was in use cannot be read any more");
            return;
        };
        for left in all {
            if self.is_back(&left) {
                store.forget(left.device);
            }
        }
    }

    /// Whether the mouse has its first profile again, or one that the person chose since.
    fn is_back(&mut self, left: &Left) -> bool {
        let here: Vec<DeviceId> = {
            let known = self.known.iter().filter(|known| is_of(known, left));
            let on = |s: &&InputSnapshot| s.state == InputState::On;
            let all = known.flat_map(|known| known.snapshots.values().filter(on));
            all.map(|s| s.peripheral.id).collect()
        };
        for id in here {
            if self.shared.no_other_trial_on(id).is_err() {
                continue;
            }
            let Ok((desk, known)) = self.at(id) else {
                continue;
            };
            let (end, sent) = desk.turn(&known.interface, keep::back(left.note));
            self.turn = None;
            // Another mouse behind the same kind of receiver says that it is one.
            if matches!(end, End::First | End::Another) {
                if sent && let Err(error) = self.read_settings(id) {
                    tracing::warn!(%error, "the settings were not read after the profile was changed");
                }
                return true;
            }
        }
        false
    }
}

impl Desk<'_> {
    /// Cannot be cut short: the way back has to be taken also while the program ends. Every conversation ends by itself.
    fn turn(&self, interface: &Interface, mut talk: Talk) -> (End, bool) {
        match self.bus.open(interface) {
            Err(error) => tracing::warn!(%error, "the mouse could not be opened"),
            Ok(mut link) => {
                while let Some(next) = talk.step() {
                    match exchange(&mut *link, &next, &super::trials::GOES_ON) {
                        Ok(Some(report)) => hear(report, |r| talk.answer(r)),
                        Ok(None) => {}
                        Err(error) => {
                            tracing::warn!(%error, "changing the profile was cut off");
                            break;
                        }
                    }
                }
            }
        }
        let sent = talk.has_sent();
        (talk.end(), sent)
    }
}

/// Only for the tests: what is written down.
#[cfg(test)]
pub(super) fn left_in(dir: &std::path::Path) -> usize {
    Store(dir.to_owned()).load().unwrap().len()
}
