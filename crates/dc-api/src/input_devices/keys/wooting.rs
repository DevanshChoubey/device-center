//! A Wooting job replaces the entire list. An old copy is safe to restore only if the
//! current list is the one confirmed after our own changes to this very copy.

use dc_protocol::input::keys::{WootingJobs, wooting_jobs};

use super::{
    ApiError, Arc, Backups, Desk, DeviceId, Family, JobChange, Kept, KeyDialog, KeyJob, KeyReading,
    KeyRequest, Known, keys, refused,
};

const STALE: &str = "the keyboard's jobs have changed or could not be read. Read the keys again before changing a job";
const UNVERIFIED: &str = "Device Center cannot verify the job list for this keyboard and profile. Replacing it could overwrite other jobs. Put the original jobs back in Wootility, then read the keys again";
const NOT_SAVED: &str = "the keyboard confirmed the change, but Device Center could not record the new job list for a safe restore";

/// Keep the reading across making the first copy, which can ask the keyboard again.
pub(super) fn shown(
    known: &Known,
    slot: u8,
    requested: KeyRequest,
) -> Result<Option<Arc<KeyReading>>, ApiError> {
    if known.interface.model.family != Family::Wooting
        || !matches!(requested, KeyRequest::Job(..) | KeyRequest::PutAllBack)
    {
        return Ok(None);
    }
    let model = known.interface.model;
    if (model.vendor, model.product) != known.interface.ids {
        return Err(refused(STALE));
    }
    let shown = known.keys_read.get(&slot).and_then(|r| r.wooting.clone());
    if shown.is_none() && matches!(requested, KeyRequest::Job(..)) {
        return Err(refused(STALE));
    }
    Ok(shown)
}

fn list(reading: &KeyReading) -> Result<WootingJobs, ApiError> {
    keys::back_up(reading)
        .as_ref()
        .and_then(wooting_jobs)
        .ok_or(refused(STALE))
}

pub(super) struct Check {
    id: DeviceId,
    first: WootingJobs,
}

impl Check {
    /// No raw bytes from the keyboard go in a second file. A moved, replaced, edited or
    /// legacy copy cannot authorize a different list on another keyboard or profile.
    fn mark(&self, desk: &Desk<'_>, jobs: &WootingJobs) -> Result<[u8; 32], ApiError> {
        let bytes = serde_json::to_vec(&("Wooting jobs v1", self.id, &self.first, jobs))
            .map_err(|_| refused(STALE))?;
        Ok(*blake3::keyed_hash(desk.key, &bytes).as_bytes())
    }

    pub(super) fn prepare(
        desk: &Desk<'_>,
        known: &Known,
        (slot, id): (u8, DeviceId),
        requested: KeyRequest,
        shown: Option<&KeyReading>,
        kept: &Kept,
        dialog: &mut dyn KeyDialog,
    ) -> Result<Option<Self>, ApiError> {
        if known.interface.model.family != Family::Wooting
            || !matches!(requested, KeyRequest::Job(..) | KeyRequest::PutAllBack)
        {
            return Ok(None);
        }
        let current = known
            .keys_read
            .get(&slot)
            .and_then(|r| r.wooting.as_deref());
        let current = current.ok_or(refused(STALE))?;
        if shown.is_some_and(|s| s != current) {
            return Err(refused(STALE));
        }
        // Check the whole reading again inside the conversation before any write.
        dialog.require_reading(current);
        let first = wooting_jobs(&kept.backup).ok_or(refused(UNVERIFIED))?;
        let check = Self { id, first };
        let now = list(current)?;
        let supported = super::wired_60he_plus(known.interface.ids);
        if check.first == now {
            return Ok(supported.then_some(check));
        }
        if supported && kept.wooting_jobs == Some(check.mark(desk, &now)?) {
            return Ok(Some(check));
        }
        let adding = matches!(
            requested,
            KeyRequest::Job(_, JobChange::Use(KeyJob::ByDepth(_)))
        );
        // A DKS may also have been removed since the last confirmed change. Its absence
        // on both sides cannot make a different list safe to put back on a 60HE+.
        if supported || adding || now.has_dks() || check.first.has_dks() {
            return Err(refused(UNVERIFIED));
        }
        // Legacy changes without By depth keep working. Do not endorse an unknown list.
        Ok(None)
    }

    /// Called only after full readback. Never attest to a predicted or partially applied list.
    pub(super) fn confirmed(
        &self,
        desk: &Desk<'_>,
        known: &Known,
        slot: u8,
        backups: &Backups,
    ) -> Result<(), ApiError> {
        let read = known.keys_read.get(&slot).ok_or(refused(NOT_SAVED))?;
        let after = read.wooting.as_deref().ok_or(refused(NOT_SAVED))?;
        let mut kept = backups
            .load(self.id, read.profile)
            .ok()
            .flatten()
            .ok_or(refused(NOT_SAVED))?;
        if wooting_jobs(&kept.backup).as_ref() != Some(&self.first) {
            return Err(refused(NOT_SAVED));
        }
        let now = list(after).map_err(|_| refused(NOT_SAVED))?;
        kept.wooting_jobs = if now == self.first {
            None
        } else {
            Some(self.mark(desk, &now).map_err(|_| refused(NOT_SAVED))?)
        };
        backups
            .update(self.id, &kept)
            .map_err(|_| refused(NOT_SAVED))
    }
}
