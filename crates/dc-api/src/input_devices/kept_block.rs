//! Mice that take all of their settings in one block (AULA). The block as it was is kept on disk before the first write, every
//! write is compared byte for byte with what is read back, and the kept block can be written back while the mouse still holds
//! what was written here (`docs/input-id-audit.md`, "AULA").

use std::fs;
use std::io::{ErrorKind, Write as _};
use std::path::PathBuf;

use dc_core::DeviceId;
use dc_protocol::input::aula::settings::{NOT_UNDERSTOOD, is_ours, put_back};
use dc_protocol::input::settings::WholeBlock;

use super::backups::create;
use super::check::ChangeNote;
use super::settings::{Desk, Lasts, NOT_SENT, STORES};
use super::{InputSetting, KeptCopy};
use crate::{ApiError, WriteOutcome};

/// The folder beside that of the copies of the keys.
const FOLDER: &str = "kept-settings";
const NOT_KEPT: &str = "Device Center could not keep a copy of the mouse's settings, so nothing was written. Check that its data folder is writable.";
const NOTHING_KEPT: &str = "no copy of these settings is kept, so there is nothing to put back";
const NOT_OURS: &str =
    "the mouse holds settings that were not written here, so nothing is put back";

fn refused(reason: &'static str) -> ApiError {
    ApiError::Refused { reason }
}

/// What is on disk of one mouse.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
struct Record {
    /// Which model the mouse said it is: another mouse behind the same receiver is not written with this.
    model: u8,
    /// The block as it was before the first change, or before the first since something else changed it.
    kept: Vec<u8>,
    /// The block that was written last.
    written: Vec<u8>,
    /// What it replaced, while nobody has read back that it is there.
    from: Option<Vec<u8>>,
    /// The mouse changed other bytes with it.
    others: bool,
}

#[derive(Debug, Clone)]
struct Place(PathBuf);

impl Place {
    fn load(&self) -> Option<Record> {
        let bytes = fs::read(&self.0).ok()?;
        serde_json::from_slice(&bytes)
            .inspect_err(|_| tracing::warn!("a copy of settings cannot be read"))
            .ok()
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
        #[cfg(unix)]
        fs::File::open(folder)?.sync_all()?;
        Ok(())
    }

    fn note(&self, record: Option<&Record>) {
        if let Err(error) = self.keep(record) {
            tracing::warn!(kind = ?error.kind(), "the copy of settings was not updated");
        }
    }
}

/// What to record when a write ended with `after` on the mouse instead of `planned`, which replaced `before`.
fn came_out(mut record: Record, before: &[u8], planned: &[u8], after: &[u8]) -> Record {
    if after == planned {
        record.from = None;
    } else if !is_ours(after, planned, Some(before)) {
        // The mouse did this with our write: that is what it holds now, and it can be put back.
        record.written = after.to_vec();
        record.from = None;
        record.others = true;
    }
    record
}

impl Desk<'_> {
    fn kept_place(&self, id: DeviceId) -> Option<Place> {
        let folder = self.shared.backups()?.beside(FOLDER);
        Some(Place(folder.join(format!("{id}.json"))))
    }

    /// What can be said of the kept copy, for a mouse of `model` that holds `block` now.
    pub(super) fn kept_copy(&self, id: DeviceId, block: &WholeBlock) -> Option<KeptCopy> {
        let place = self.kept_place(id)?;
        let mut record = place.load()?;
        let now = &block.before;
        if record.model != block.which {
            return None;
        }
        if record.from.is_some() && *now == record.written {
            record.from = None;
            place.note(Some(&record));
        }
        if is_ours(now, &record.kept, None)
            || !is_ours(now, &record.written, record.from.as_deref())
        {
            return None;
        }
        Some(if record.from.is_some() {
            KeptCopy::CutOff
        } else if record.others {
            KeptCopy::OthersChanged
        } else {
            KeptCopy::PutBack
        })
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
        let model = known.interface.model;
        let settings = known.read.get(&slot).map(|r| r.settings.clone());
        let dialog = settings
            .and_then(|s| (self.dialogs.change)(model, slot, &s, setting))
            .ok_or_else(|| super::settings::not_taken(setting))?;
        let old = place.load();
        let mut failed = false;
        let heard = self.talk_keeping(&known.interface, dialog, &mut |block| {
            let Some(planned) = &block.planned else {
                return true;
            };
            let ours = old.as_ref().filter(|o| {
                o.model == block.which && is_ours(&block.before, &o.written, o.from.as_deref())
            });
            let record = Record {
                model: block.which,
                kept: ours.map_or_else(|| block.before.clone(), |o| o.kept.clone()),
                written: planned.clone(),
                from: Some(block.before.clone()),
                others: false,
            };
            failed = place.keep(Some(&record)).is_err();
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
            return if value.as_ref() == Some(setting) {
                Ok(WriteOutcome::Confirmed)
            } else if closed {
                Err(refused(NOT_UNDERSTOOD))
            } else {
                Err(refused(NOT_SENT))
            };
        }
        let planned = block.planned.unwrap_or_default();
        let done = block.after.as_ref() == Some(&planned);
        if let Some(after) = &block.after {
            if *after == block.before {
                place.note(old.as_ref());
            } else if let Some(record) = place.load() {
                place.note(Some(&came_out(record, &block.before, &planned, after)));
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
        let old = place.load().ok_or(refused(NOTHING_KEPT))?;
        let dialog = put_back(
            known.interface.model,
            old.model,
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
            if block.which == old.model && is_ours(&block.before, &old.kept, None) {
                place.note(None);
                self.read_again(known, slot);
                return Ok(WriteOutcome::Confirmed);
            }
            return Err(refused(if block.planned.is_some() {
                NOT_SENT
            } else {
                NOT_OURS
            }));
        }
        let done = block.after.as_ref() == Some(&old.kept);
        if done {
            place.note(None);
        } else if let Some(after) = &block.after {
            if *after == block.before {
                place.note(Some(&old));
            } else if let Some(record) = place.load() {
                place.note(Some(&came_out(record, &block.before, &old.kept, after)));
            }
        }
        self.read_again(known, slot);
        Ok(if done {
            WriteOutcome::Confirmed
        } else {
            WriteOutcome::NotConfirmed
        })
    }
}
