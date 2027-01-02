//! Mice that take all of their settings in one block (AULA). The block as it was is kept on disk before the first write, every
//! write is compared with what is read back, and the kept block can be written back while the mouse holds a block that was
//! written here (`docs/input-id-audit.md`, "AULA").
//!
//! Only a block that was planned here counts as ours: what is merely read back never does. A kept block is never written over
//! unless the mouse holds it: the file is moved aside under a dated name, of which the first and the
//! newest few stay. After a write that was cut off nothing is changed until
//! the block is put back, or the person keeps what the mouse holds.

use std::fs;
use std::io::{ErrorKind, Write as _};
use std::path::{Path, PathBuf};

use dc_core::DeviceId;
use dc_protocol::input::aula::settings::{BLOCK, NOT_UNDERSTOOD, is_ours, is_whole, put_back};
use dc_protocol::input::settings::WholeBlock;

use super::backups::create;
use super::check::ChangeNote;
use super::settings::{Desk, Lasts, NOT_SENT, STORES};
use super::{InputSetting, InputState, KeptCopy};
use crate::{ApiError, WriteOutcome};

/// The folder beside that of the copies of the keys.
const FOLDER: &str = "kept-settings";
const NOT_KEPT: &str = "Device Center could not keep a copy of the mouse's settings, so nothing was written. Check that its data folder is writable.";
const NOTHING_KEPT: &str = "no copy of these settings is kept, so there is nothing to put back";
const NOT_OURS: &str =
    "the mouse holds settings that were not written here, so nothing is put back";
const DAMAGED: &str = "the saved copy of this mouse's settings cannot be read, so nothing is written: set it aside first";
const CUT_OFF_FIRST: &str = "writing was cut off earlier: put the settings back, or keep them as they are, before changing one";
const NOTHING_TO_KEEP: &str = "nothing waits to be decided about this mouse's settings";
/// How many of the files set aside stay beside the first.
const NEWEST: usize = 3;

fn refused(reason: &'static str) -> ApiError {
    ApiError::Refused { reason }
}

/// The file of the copy of the mouse `id`, from the app's data folder: for the page to name one that cannot be read.
#[must_use]
pub fn kept_file(id: DeviceId) -> String {
    format!("{FOLDER}/{id}.json")
}

/// Whether two blocks are the same but for the stage in use, which the button on the mouse changes without a word.
fn same(a: &[u8], b: &[u8]) -> bool {
    is_ours(a, b, None)
}

/// What is on disk of one mouse.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
struct Record {
    /// Which model and firmware the mouse said it has: nothing is written to another with this.
    model: u8,
    firmware: [u8; 2],
    /// The block as it was before the first change, or before the first since something else changed it.
    kept: Vec<u8>,
    /// The block that was planned and sent last.
    written: Vec<u8>,
    /// What it replaces, while nobody has read back that it is there.
    from: Option<Vec<u8>>,
    /// The mouse changed other bytes with it.
    others: bool,
}

impl Record {
    fn is_of(&self, block: &WholeBlock) -> bool {
        self.model == block.which && self.firmware == block.firmware
    }
}

/// The file is there and is not a record.
struct Damaged;

#[derive(Debug, Clone)]
struct Place(PathBuf);

impl Place {
    fn load(&self) -> Result<Option<Record>, Damaged> {
        let bytes = match fs::read(&self.0) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
            Err(_) => return Err(Damaged),
        };
        let record: Record = serde_json::from_slice(&bytes).map_err(|_| Damaged)?;
        let from = record.from.as_ref().map_or(BLOCK, Vec::len);
        let whole = [record.kept.len(), record.written.len(), from] == [BLOCK; 3];
        whole.then_some(Some(record)).ok_or(Damaged)
    }

    /// Writes `record`, or with `None` removes what is there.
    fn keep(&self, record: Option<&Record>) -> std::io::Result<()> {
        let Some(record) = record else {
            return match fs::remove_file(&self.0) {
                Err(e) if e.kind() != ErrorKind::NotFound => Err(e),
                Err(_) | Ok(()) => Ok(()),
            };
        };
        let folder = self.0.parent().ok_or(ErrorKind::NotFound)?;
        fs::create_dir_all(folder)?;
        let bytes = serde_json::to_vec(record)?;
        let temp = self.0.with_extension(format!("new-{}", std::process::id()));
        let written = create(&temp).and_then(|mut file| {
            file.write_all(&bytes)?;
            file.sync_all()?;
            fs::rename(&temp, &self.0)
        });
        written.inspect_err(|_| {
            let _ = fs::remove_file(&temp);
        })?;
        sync(folder)
    }

    /// The files set aside from this one, the oldest first, each with its number.
    fn aside(&self) -> Vec<(PathBuf, u32)> {
        let (Some(folder), Some(name)) = (self.0.parent(), self.0.file_stem()) else {
            return Vec::new();
        };
        let prefix = format!("{}.before-", name.to_string_lossy());
        let files = fs::read_dir(folder).into_iter().flatten().flatten();
        let mut aside: Vec<(PathBuf, u32)> = files
            .filter_map(|f| {
                let name = f.file_name().into_string().ok()?;
                let rest = name.strip_prefix(&prefix)?.strip_suffix(".json")?;
                let (_, number) = rest.split_once('-')?;
                Some((f.path(), number.parse().ok()?))
            })
            .collect();
        aside.sort_by_key(|(_, number)| *number);
        aside
    }

    /// Moves the file to a name with `now` in it, under which nothing reads it, and drops old ones of those. The number
    /// behind the date only grows, so that it says which was first also when the clock does not.
    fn set_aside(&self, now: i64) -> std::io::Result<()> {
        let last = self.aside().last().map_or(0, |(_, number)| *number);
        let number = last.saturating_add(1);
        let aside = self.0.with_extension(format!("before-{now}-{number}.json"));
        // A rename can write over a file, and not every file system has links.
        if aside.try_exists()? {
            return Err(ErrorKind::AlreadyExists.into());
        }
        fs::rename(&self.0, &aside)?;
        self.prune();
        self.0.parent().map_or(Ok(()), sync)
    }

    /// Of the files set aside, the first that holds a block and the newest few stay. Nothing reads any of them: they are
    /// there for the person.
    fn prune(&self) {
        let aside = self.aside();
        let first = aside
            .iter()
            .position(|(f, _)| matches!(Place(f.clone()).load(), Ok(Some(_))));
        let older = aside.len().saturating_sub(NEWEST);
        for (at, (file, _)) in aside.iter().enumerate().take(older) {
            if Some(at) != first
                && let Err(error) = fs::remove_file(file)
            {
                tracing::warn!(kind = ?error.kind(), "an old copy of settings was not removed");
            }
        }
    }

    /// Why a file that could not be moved stops the person, with what to do.
    fn not_moved(&self) -> ApiError {
        let path = self.0.display();
        let text = format!(
            "Device Center could not move {path}. Move or delete that file yourself, then read the mouse again."
        );
        ApiError::Refused {
            reason: super::settings::reason(&text),
        }
    }

    fn note(&self, record: Option<&Record>) {
        if let Err(error) = self.keep(record) {
            tracing::warn!(kind = ?error.kind(), "the copy of settings was not updated");
        }
    }
}

#[cfg(unix)]
fn sync(folder: &Path) -> std::io::Result<()> {
    fs::File::open(folder)?.sync_all()
}

#[cfg(not(unix))]
#[allow(
    clippy::unnecessary_wraps,
    reason = "the other systems have no such call"
)]
fn sync(_: &Path) -> std::io::Result<()> {
    Ok(())
}

/// What to note when a write that was to leave `planned` in place of `before` was read back as `after`. `old` is what
/// was noted before it.
fn came_out(
    mut record: Record,
    old: Option<&Record>,
    before: &[u8],
    planned: &[u8],
    after: &[u8],
) -> Option<Record> {
    if same(after, planned) {
        record.from = None;
        record.others = false;
    } else if same(after, before) {
        // The mouse took nothing of it.
        return old.cloned();
    } else if !is_ours(after, planned, Some(before)) {
        // The mouse did something else with our write. What it holds now is not ours.
        record.from = None;
        record.others = true;
    }
    Some(record)
}

impl Desk<'_> {
    fn kept_place(&self, id: DeviceId) -> Option<Place> {
        let folder = self.shared.backups()?.beside(FOLDER);
        Some(Place(folder.join(format!("{id}.json"))))
    }

    /// What can be said of the kept copy, for a mouse that holds `block` now.
    pub(super) fn kept_copy(&self, id: DeviceId, block: &WholeBlock) -> Option<KeptCopy> {
        let place = self.kept_place(id)?;
        let mut record = match place.load() {
            Ok(record) => record?,
            Err(Damaged) => return Some(KeptCopy::Damaged),
        };
        if !record.is_of(block) {
            // Nothing of it is offered here. A cut-off stops changes, so it is shown all the same.
            return record.from.is_some().then_some(KeptCopy::CutOffUnknown);
        }
        let now = &block.before;
        let can = is_whole(now) && is_whole(&record.kept);
        if let Some(from) = record.from.clone() {
            if same(now, &record.written) {
                record.others = false;
            } else if same(now, &from) {
                record.written = from;
            } else if can && is_ours(now, &record.written, Some(&from)) {
                return Some(KeptCopy::CutOff);
            } else {
                return Some(KeptCopy::CutOffUnknown);
            }
            record.from = None;
            place.note(Some(&record));
        }
        if same(now, &record.kept) {
            None
        } else if same(now, &record.written) {
            can.then_some(KeptCopy::PutBack)
        } else {
            record.others.then_some(KeptCopy::OthersChanged)
        }
    }

    /// One rule: a change is refused if and only if the mouse, read now, has a notice that stops changes.
    fn may_change(&self, known: &mut super::Known, slot: u8) -> Result<(), ApiError> {
        self.read(known, slot)?;
        let settings = known.snapshots.get(&slot).and_then(|s| s.settings.as_ref());
        match settings.and_then(|s| s.kept_copy).filter(|k| k.blocks()) {
            None => Ok(()),
            Some(KeptCopy::Damaged) => Err(refused(DAMAGED)),
            Some(
                KeptCopy::CutOff
                | KeptCopy::CutOffUnknown
                | KeptCopy::PutBack
                | KeptCopy::OthersChanged,
            ) => Err(refused(CUT_OFF_FIRST)),
        }
    }

    /// Changes one setting of such a mouse.
    pub(super) fn change_block(
        &self,
        known: &mut super::Known,
        slot: u8,
        setting: &InputSetting,
        lasts: Lasts,
        note: &mut ChangeNote,
    ) -> Result<WriteOutcome, ApiError> {
        if lasts == Lasts::UntilNoPower {
            return Err(refused(STORES));
        }
        let id = known.snapshots.get(&slot).map(|s| s.peripheral.id);
        let id = id.ok_or(ApiError::NotConnected)?;
        let place = self.kept_place(id).ok_or(refused(NOT_KEPT))?;
        self.may_change(known, slot)?;
        let old = place.load().map_err(|Damaged| refused(DAMAGED))?;
        let model = known.interface.model;
        let settings = known.read.get(&slot).map(|r| r.settings.clone());
        let dialog = settings
            .and_then(|s| (self.dialogs.change)(model, slot, &s, setting))
            .ok_or_else(|| super::settings::not_taken(setting))?;
        let mut failed = false;
        let now = self.clock.now().as_millis();
        let heard = self.talk_keeping(&known.interface, dialog, &mut |block| {
            let Some(planned) = &block.planned else {
                return true;
            };
            let ours = old
                .as_ref()
                .filter(|o| o.is_of(block) && same(&block.before, &o.written));
            // One that the mouse does not hold now may be the only way back for another state of it.
            let moved = match &old {
                Some(o) if ours.is_none() && o.kept != block.before => place.set_aside(now),
                Some(_) | None => Ok(()),
            };
            let record = Record {
                model: block.which,
                firmware: block.firmware,
                kept: ours.map_or_else(|| block.before.clone(), |o| o.kept.clone()),
                written: planned.clone(),
                from: Some(block.before.clone()),
                others: false,
            };
            failed = moved.and_then(|()| place.keep(Some(&record))).is_err();
            !failed
        });
        note.sent = Some(heard.changes);
        let value = heard.value(setting.field());
        note.said(value.as_ref());
        let fault = heard.usable().err();
        let Some(block) = heard.block else {
            let error = fault.map_or(refused(NOT_SENT), |f| self.give_up(known, slot, f));
            self.shared.publish(known);
            return Err(error);
        };
        if failed {
            return Err(refused(NOT_KEPT));
        }
        if !block.wrote {
            if block.planned.is_some() {
                // Nothing of it went out.
                place.note(old.as_ref());
            }
            let closed = heard.settings.offers.iter().any(|o| o.read_only.is_some());
            // What was just read is what is shown, whatever it says.
            self.read_again(known, slot);
            return if value.as_ref() == Some(setting) {
                Ok(WriteOutcome::Confirmed)
            } else if closed {
                Err(refused(NOT_UNDERSTOOD))
            } else {
                Err(refused(NOT_SENT))
            };
        }
        let planned = block.planned.unwrap_or_default();
        let mut done = false;
        if let Some(after) = &block.after {
            done = same(after, &planned) && value.as_ref() == Some(setting);
            if let Ok(Some(record)) = place.load() {
                let noted = came_out(record, old.as_ref(), &block.before, &planned, after);
                place.note(noted.as_ref());
            }
        }
        self.read_again(known, slot);
        Ok(if done {
            WriteOutcome::Confirmed
        } else {
            WriteOutcome::NotConfirmed
        })
    }

    /// What was read before is not current any more: the mouse is read again.
    fn read_again(&self, known: &mut super::Known, slot: u8) {
        known.read.remove(&slot);
        if let Some(settings) = known
            .snapshots
            .get_mut(&slot)
            .and_then(|s| s.settings.as_mut())
        {
            settings.are_old(self.clock.now());
        }
        if let Err(error) = self.read(known, slot) {
            tracing::debug!(?error, "the settings were not read again");
        }
        self.shared.publish(known);
    }

    /// Writes the kept block back.
    pub(super) fn put_settings_back(
        &self,
        known: &mut super::Known,
        slot: u8,
    ) -> Result<WriteOutcome, ApiError> {
        let id = known.snapshots.get(&slot).map(|s| s.peripheral.id);
        let id = id.ok_or(ApiError::NotConnected)?;
        let place = self.kept_place(id).ok_or(refused(NOTHING_KEPT))?;
        let old = place.load().map_err(|Damaged| refused(DAMAGED))?;
        let old = old.ok_or(refused(NOTHING_KEPT))?;
        let dialog = put_back(
            known.interface.model,
            (old.model, old.firmware),
            old.kept.clone(),
            old.written.clone(),
            old.from.clone(),
        );
        let mut failed = false;
        let heard = self.talk_keeping(&known.interface, dialog, &mut |block| {
            let record = Record {
                written: old.kept.clone(),
                from: Some(block.before.clone()),
                others: false,
                ..old.clone()
            };
            failed = block.planned.is_some() && place.keep(Some(&record)).is_err();
            !failed
        });
        let fault = heard.usable().err();
        let Some(block) = heard.block else {
            let error = fault.map_or(refused(NOT_SENT), |f| self.give_up(known, slot, f));
            self.shared.publish(known);
            return Err(error);
        };
        if failed {
            return Err(refused(NOT_KEPT));
        }
        if !block.wrote {
            if block.planned.is_some() {
                place.note(Some(&old));
            }
            let there = fault.is_none() && old.is_of(&block) && same(&block.before, &old.kept);
            if there {
                place.note(None);
            }
            self.read_again(known, slot);
            return if there {
                Ok(WriteOutcome::Confirmed)
            } else if block.planned.is_some() || fault.is_some() {
                Err(refused(NOT_SENT))
            } else {
                Err(refused(NOT_OURS))
            };
        }
        let mut done = false;
        if let Some(after) = &block.after {
            done = same(after, &old.kept);
            if done {
                place.note(None);
            } else if let Ok(Some(record)) = place.load() {
                let noted = came_out(record, Some(&old), &block.before, &old.kept, after);
                place.note(noted.as_ref());
            }
        }
        self.read_again(known, slot);
        Ok(if done {
            WriteOutcome::Confirmed
        } else {
            WriteOutcome::NotConfirmed
        })
    }

    /// The person keeps what the mouse holds, or has seen that it changed other settings: nothing is sent to the mouse,
    /// which need not answer for it.
    pub(super) fn keep_settings(
        &self,
        known: &mut super::Known,
        slot: u8,
    ) -> Result<WriteOutcome, ApiError> {
        let snapshot = known.snapshots.get(&slot).ok_or(ApiError::NotConnected)?;
        let (id, on) = (snapshot.peripheral.id, snapshot.state == InputState::On);
        let place = self.kept_place(id).ok_or(refused(NOTHING_TO_KEEP))?;
        let now = self.clock.now().as_millis();
        match place.load() {
            Ok(Some(mut record)) if record.from.is_none() && record.others => {
                record.others = false;
                place.keep(Some(&record)).map_err(|_| place.not_moved())?;
            }
            Ok(Some(record)) if record.from.is_some() => {
                place.set_aside(now).map_err(|_| place.not_moved())?;
            }
            Err(Damaged) => place.set_aside(now).map_err(|_| place.not_moved())?,
            Ok(_) => return Err(refused(NOTHING_TO_KEEP)),
        }
        if let Some(settings) = known
            .snapshots
            .get_mut(&slot)
            .and_then(|s| s.settings.as_mut())
        {
            settings.kept_copy = None;
        }
        if on {
            self.read_again(known, slot);
        } else {
            self.shared.publish(known);
        }
        Ok(WriteOutcome::Confirmed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_that_cannot_be_moved_is_named_whole_with_what_to_do() {
        let place = Place(PathBuf::from("/data/kept-settings/ab.json"));
        let ApiError::Refused { reason } = place.not_moved() else {
            panic!("a refusal");
        };
        assert!(reason.contains("/data/kept-settings/ab.json"), "{reason}");
        assert!(
            reason.contains("Move or delete that file yourself"),
            "{reason}"
        );
    }
}
