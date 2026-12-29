//! A picture on the small screen of a keyboard, for a while ([`dc_protocol::input::screen`]).
//!
//! Nothing says what the screen shows, so a picture is only ever "sent". It goes back by itself: when its time is over, when Device Center ends, and
//! when the person asks for it. Before a picture is sent, a note that names the keyboard by its id is on the disk; it goes with the picture. Whoever shows
//! one holds a lock file as long, which the system lets go of when the program dies. A note whose lock is free was left by such a program: then the
//! screen is given back at once, at the start or when the keyboard comes back.

use std::collections::BTreeMap;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use dc_core::{DeviceId, Timestamp};
use dc_protocol::input::{Model, screen};
use dc_transport::input::HidError;

use super::keys::refused;
use super::more::More;
use super::settings::Desk;
use super::{InputDevices, Known, Order, Picture, Shared, Worker, exchange, whole};
use crate::{ApiError, Ticket};

const FILE: &str = "input-screens.json";
const LOCK: &str = "input-screens.lock";

/// The times that are offered, in minutes. A picture that stays for hours can leave a mark on such a screen.
pub const SCREEN_MINUTES: [u16; 3] = [1, 10, 60];
/// How long after a try that nobody confirmed the screen is given back again by itself.
const AGAIN: i64 = 60_000;

const NO_SCREEN: &str = "this device has no screen that Device Center knows";
const NO_NOTE: &str = "nothing was sent, because Device Center must first save a note on this computer, and that failed";
const ANOTHER: &str = "another program, Device Center or dcx, shows a picture on this keyboard now";
const NOT_SENT: &str = "the picture could not be sent. Unplug the keyboard and plug it in again to have its own screen back for certain";
const NOT_BACK: &str = "the keyboard did not confirm that it has its own screen back. Unplugging it brings it back, too";

/// Where a screen stands, as far as this program knows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScreenStage {
    /// Nothing was sent since it was plugged in.
    Own,
    /// A picture was sent. Whether it is shown nobody can say.
    Sent {
        /// When.
        at: Timestamp,
        /// When its own screen comes back by itself.
        until: Timestamp,
    },
    /// Its own screen was given back.
    Back {
        /// When.
        at: Timestamp,
        /// Whether the keyboard said so. Some never do.
        confirmed: bool,
    },
    /// It was to be given back, and the keyboard, which can say so, did not.
    NotBack {
        /// When it is tried again by itself.
        again: Timestamp,
    },
    /// Another Device Center, the app or `dcx`, shows a picture there now, and gives the screen back itself.
    ShownByAnother,
    /// A picture was there when Device Center was not closed as usual, and whether another one shows it now cannot be told.
    MayBeLeft,
}

impl ScreenStage {
    /// Whether a picture of ours may be there.
    #[must_use]
    pub const fn may_show_ours(self) -> bool {
        matches!(
            self,
            Self::Sent { .. } | Self::NotBack { .. } | Self::MayBeLeft
        )
    }

    /// When something is to be done by itself.
    const fn due(self) -> Option<Timestamp> {
        match self {
            Self::Sent { until, .. } => Some(until),
            Self::NotBack { again } => Some(again),
            Self::Own | Self::Back { .. } | Self::ShownByAnother | Self::MayBeLeft => None,
        }
    }
}

/// The screen of a keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InputScreen {
    /// Where it stands.
    pub stage: ScreenStage,
    /// Whether it says that its own screen is back.
    pub confirms: bool,
    /// Whether somebody is known to have shown a picture on this model.
    pub shown_by_others: bool,
    /// The same of having its own screen back.
    pub given_back_by_others: bool,
}

impl InputScreen {
    /// Who is known to have done this on this model. We have not, on any.
    #[must_use]
    pub const fn tried(&self) -> &'static str {
        match (self.shown_by_others, self.given_back_by_others) {
            (true, true) => "Others have done this on this model; we have not.",
            (true, false) => "Others have shown pictures on this model; we have not.",
            (false, _) => "As far as we know, nobody has tried this on this model yet.",
        }
    }

    pub(super) fn of(model: &Model) -> Option<Self> {
        screen::of(model).map(|s| Self {
            stage: ScreenStage::Own,
            confirms: s.confirms,
            shown_by_others: s.shown_by_others,
            given_back_by_others: s.given_back_by_others,
        })
    }
}

/// The notes on disk: the ids of the keyboards that may show a picture of ours, and a lock for each that this program shows one on.
#[derive(Debug, Clone, Default)]
pub(super) struct ScreenNotes(Option<PathBuf>, Arc<Mutex<BTreeMap<DeviceId, File>>>);

/// Whether the lock of a keyboard could be had.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Lock {
    Ours,
    /// Another program shows a picture there.
    Theirs,
    /// No file can be locked here.
    Unknown,
}

impl ScreenNotes {
    pub(super) fn within(dir: &Path) -> Self {
        Self(Some(dir.to_owned()), Arc::default())
    }

    fn locks(&self) -> MutexGuard<'_, BTreeMap<DeviceId, File>> {
        self.1.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Takes the lock of this keyboard, and keeps it until [`Self::over`].
    fn hold(&self, id: DeviceId) -> Lock {
        let mut locks = self.locks();
        if locks.contains_key(&id) {
            return Lock::Ours;
        }
        let Some(dir) = self.0.as_deref() else {
            return Lock::Unknown;
        };
        match whole::lock(dir, &format!("input-screen-{id}.lock")) {
            Ok(Some(lock)) => {
                locks.insert(id, lock);
                Lock::Ours
            }
            Ok(None) => Lock::Theirs,
            Err(failure) => {
                tracing::warn!(?failure, "the lock of a screen could not be had");
                Lock::Unknown
            }
        }
    }

    /// No picture of ours is there any more: the note goes first, and then the lock.
    fn over(&self, id: DeviceId) {
        self.put(id, false);
        self.locks().remove(&id);
    }

    fn load(dir: &Path) -> Vec<DeviceId> {
        let bytes = whole::read(dir, FILE).ok().flatten();
        bytes
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    fn has(&self, id: DeviceId) -> bool {
        self.0
            .as_deref()
            .is_some_and(|dir| Self::load(dir).contains(&id))
    }

    /// Adds `id`, or takes it away. Whether it is on the disk so.
    fn put(&self, id: DeviceId, there: bool) -> bool {
        let Some(dir) = self.0.as_deref() else {
            return false;
        };
        let Ok(Some(_lock)) = whole::lock(dir, LOCK) else {
            return false;
        };
        let mut all = Self::load(dir);
        if all.contains(&id) == there {
            return true;
        }
        all.retain(|other| *other != id);
        if there {
            all.push(id);
        }
        let bytes = serde_json::to_vec(&all);
        bytes.is_ok_and(|bytes| whole::write(dir, FILE, &bytes).is_ok())
    }
}

impl InputDevices {
    /// Shows `picture` on the screen of a keyboard for so many minutes, one of [`SCREEN_MINUTES`]. The answer is when it went out, never that the
    /// keyboard shows it. Nothing is stored in the keyboard.
    #[must_use]
    pub fn show_picture(&self, id: DeviceId, picture: Picture, minutes: u16) -> Ticket<Timestamp> {
        if !SCREEN_MINUTES.contains(&minutes) {
            return Ticket::ready(Err(ApiError::InvalidValue {
                what: "time for a picture",
            }));
        }
        self.on_screen(id, Some((picture, minutes)))
    }

    /// Gives a keyboard its own screen back. The answer is when that went out; [`InputScreen::stage`] says whether the keyboard confirmed it.
    #[must_use]
    pub fn give_screen_back(&self, id: DeviceId) -> Ticket<Timestamp> {
        self.on_screen(id, None)
    }

    fn on_screen(&self, id: DeviceId, picture: Option<(Picture, u16)>) -> Ticket<Timestamp> {
        if !self.shared.changing().insert(id) {
            return Ticket::ready(Err(ApiError::WritePending));
        }
        let (ticket, done) = Ticket::pending(Arc::clone(&self.shared.repaint));
        self.order(Order::More(More::Screen { id, picture, done }));
        ticket
    }
}

impl Shared {
    /// A keyboard that is unplugged has its own screen again, whatever was there.
    pub(super) fn forget_screen(known: &mut Known, notes: &ScreenNotes) {
        for snapshot in known.snapshots.values_mut() {
            if let Some(screen) = &mut snapshot.screen {
                if screen.stage.may_show_ours() {
                    notes.over(snapshot.peripheral.id);
                }
                screen.stage = ScreenStage::Own;
            }
        }
    }
}

impl Desk<'_> {
    /// Sends the picture, once.
    fn show(&self, known: &mut Known, slot: u8, picture: &Picture) -> Result<(), ApiError> {
        let model = known.interface.model;
        let (way, _) = screen::ways(model).ok_or(refused(NO_SCREEN))?;
        let mut link = match self.bus.open_for(&known.interface, way) {
            Ok(link) => link,
            Err(error) => return Err(self.lost(known, slot, error)),
        };
        screen::can(model, link.firmware()).map_err(refused)?;
        let next = screen::show(model, picture).ok_or(refused(NO_SCREEN))?;
        match exchange(&mut *link, &next, self.stop()) {
            Ok(_) => Ok(()),
            Err(HidError::Unplugged) => Err(self.lost(known, slot, HidError::Unplugged)),
            Err(error) => {
                tracing::debug!(%error, "a picture could not be sent");
                Err(refused(NOT_SENT))
            }
        }
    }

    /// Gives the screen back, once. Whether the keyboard confirmed it; one that never does counts as not confirmed.
    fn give_back(&self, known: &Known) -> Result<bool, HidError> {
        let model = known.interface.model;
        let Some((_, way)) = screen::ways(model) else {
            return Ok(false);
        };
        let mut link = self.bus.open_for(&known.interface, way)?;
        let Some(next) = screen::give_back(model) else {
            return Ok(false);
        };
        if let Some(frame) = &next.frame {
            link.send(frame)?;
        }
        for _ in 0..if next.read { screen::READS } else { 0 } {
            let report = link.fetch()?;
            if screen::is_back(model, &report) {
                return Ok(true);
            }
            if report.is_empty() {
                break;
            }
        }
        Ok(false)
    }
}

impl Known {
    /// The one keyboard on this cable, with its screen.
    fn screen(&mut self) -> Option<(DeviceId, &mut InputScreen)> {
        let snapshot = self.snapshots.values_mut().next()?;
        let id = snapshot.peripheral.id;
        snapshot.screen.as_mut().map(|screen| (id, screen))
    }
}

impl Worker {
    pub(super) fn serve_screen(
        &mut self,
        id: DeviceId,
        picture: Option<(Picture, u16)>,
    ) -> Result<Timestamp, ApiError> {
        let notes = self.screens.clone();
        let (desk, known) = self.at(id)?;
        if known.screen().is_none() {
            return Err(refused(NO_SCREEN));
        }
        let Some((picture, minutes)) = picture else {
            return self.screen_goes_back(id);
        };
        desk.shared.no_other_trial_on(id)?;
        let slot = desk.awake(known, id)?;
        match notes.hold(id) {
            Lock::Ours => {}
            Lock::Theirs => return Err(refused(ANOTHER)),
            Lock::Unknown => return Err(refused(NO_NOTE)),
        }
        if !notes.put(id, true) {
            notes.over(id);
            return Err(refused(NO_NOTE));
        }
        let end = desk.show(known, slot, &picture);
        let at = desk.clock.now();
        let time = i64::from(minutes).saturating_mul(60_000);
        let until = Timestamp::from_millis(at.as_millis().saturating_add(time));
        if let Some((_, screen)) = known.screen() {
            if end.is_ok() {
                screen.stage = ScreenStage::Sent { at, until };
            } else if !screen.stage.may_show_ours() {
                notes.over(id);
            }
        }
        desk.shared.publish(known);
        end.map(|()| at)
    }

    /// Gives the screen of a keyboard back now.
    fn screen_goes_back(&mut self, id: DeviceId) -> Result<Timestamp, ApiError> {
        let notes = self.screens.clone();
        // One that another program shows can be ended, too; its note goes with that program.
        let theirs = notes.hold(id) == Lock::Theirs;
        let (desk, known) = self.at(id)?;
        let end = desk.give_back(known);
        let at = desk.clock.now();
        let end = match end {
            Ok(confirmed) => {
                let mut end = Ok(at);
                if let Some((_, screen)) = known.screen() {
                    screen.stage = if confirmed || !screen.confirms {
                        if !theirs {
                            notes.over(id);
                        }
                        ScreenStage::Back { at, confirmed }
                    } else {
                        end = Err(refused(NOT_BACK));
                        not_back(at)
                    };
                }
                end
            }
            Err(error) => {
                if let Some((_, screen)) = known.screen() {
                    screen.stage = not_back(at);
                }
                let slot = known.snapshots.keys().next().copied().unwrap_or(0);
                Err(desk.lost(known, slot, error))
            }
        };
        desk.shared.publish(known);
        end
    }

    /// Whether another program shows a picture, or died and left one: then its screen is given back at once.
    pub(super) fn look_for_pictures(&mut self) {
        if !self.open {
            return;
        }
        let notes = self.screens.clone();
        let mut left = Vec::new();
        for known in self.known.iter_mut().filter(|k| k.plugged) {
            let Some((id, screen)) = known.screen() else {
                continue;
            };
            let stage = match screen.stage {
                ScreenStage::Own | ScreenStage::ShownByAnother | ScreenStage::Back { .. }
                    if notes.has(id) =>
                {
                    match notes.hold(id) {
                        Lock::Theirs => ScreenStage::ShownByAnother,
                        Lock::Unknown => ScreenStage::MayBeLeft,
                        Lock::Ours => {
                            left.push(id);
                            ScreenStage::MayBeLeft
                        }
                    }
                }
                ScreenStage::ShownByAnother => ScreenStage::Own,
                other @ (ScreenStage::Own
                | ScreenStage::Back { .. }
                | ScreenStage::Sent { .. }
                | ScreenStage::NotBack { .. }
                | ScreenStage::MayBeLeft) => other,
            };
            if screen.stage != stage {
                screen.stage = stage;
                self.shared.publish(known);
            }
        }
        for id in left {
            // The page says how it ended.
            let _ = self.screen_goes_back(id);
        }
    }

    fn screens_with(&self, of: impl Fn(ScreenStage) -> bool) -> Vec<DeviceId> {
        let plugged = self.known.iter().filter(|k| k.plugged);
        let all = plugged.flat_map(|k| k.snapshots.values());
        all.filter(|s| s.screen.is_some_and(|s| of(s.stage)))
            .map(|s| s.peripheral.id)
            .collect()
    }

    /// Gives back every screen whose time is over.
    pub(super) fn end_late_pictures(&mut self) {
        let now = self.clock.now();
        for id in self.screens_with(|stage| stage.due().is_some_and(|due| due <= now)) {
            // The page says how it ended.
            let _ = self.screen_goes_back(id);
        }
    }

    /// Device Center ends: no picture of this time stays.
    pub(super) fn end_pictures(&mut self) {
        for id in self.screens_with(|stage| stage.due().is_some()) {
            let _ = self.screen_goes_back(id);
        }
    }

    /// How long until the next one is due.
    pub(super) fn picture_left(&self) -> Option<Duration> {
        let now = self.clock.now().as_millis();
        let plugged = self.known.iter().filter(|k| k.plugged);
        let all = plugged.flat_map(|k| k.snapshots.values());
        let due = all.filter_map(|s| s.screen?.stage.due());
        let left = due.map(|due| due.as_millis().saturating_sub(now)).min()?;
        Some(Duration::from_millis(u64::try_from(left).unwrap_or(0)))
    }
}

fn not_back(now: Timestamp) -> ScreenStage {
    ScreenStage::NotBack {
        again: Timestamp::from_millis(now.as_millis().saturating_add(AGAIN)),
    }
}
