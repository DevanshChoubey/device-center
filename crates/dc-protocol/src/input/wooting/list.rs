//! The complete list of advanced keys. Wootility 5.4.2 stores a start offset
//! and total count even for a single chunk. See `OpenMouse` 518e27c7,
//! docs/wooting-support.md L358–390, eng1n88r 7d4c6ad0 docs/captures/README.md L120–130.

use super::proto::{Field, Value, fields, message};
use super::values::{Job, Kind, MOST_JOBS, Values, matrix, place};
use crate::input::keys::{KeyBackup, Layout};
use dc_core::input_keys::KeyAction;

/// A complete Wooting jobs list, for matching the last confirmed copy on disk.
/// This is never used as input to a write.
#[derive(Clone, Eq, PartialEq, serde::Serialize)]
pub struct WootingJobs {
    product: u16,
    profile: u8,
    jobs: Vec<u8>,
}

impl std::fmt::Debug for WootingJobs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WootingJobs").finish_non_exhaustive()
    }
}

impl WootingJobs {
    /// Includes unrecognised variants, in particular the optional second depth.
    #[must_use]
    pub fn has_dks(&self) -> bool {
        entries(&self.jobs).is_none_or(|items| {
            items
                .iter()
                .any(|item| entry(item).is_none_or(|fields| fields.iter().any(|f| f.number == 1)))
        })
    }
}

/// The model, profile and complete raw jobs list for a Wooting copy.
#[must_use]
pub fn wooting_jobs(backup: &KeyBackup) -> Option<WootingJobs> {
    let Layout::Wooting(product) = backup.layout() else {
        return None;
    };
    let values = Values::stored(backup.stored())?;
    Some(WootingJobs {
        product,
        profile: values.slot,
        jobs: values.jobs,
    })
}

/// No partial reads, repeated trailers, extra fields or lossy re-encoding.
fn entries(bytes: &[u8]) -> Option<Vec<Field>> {
    let mut items = fields(bytes)?;
    if !bytes.is_empty() {
        if message(&items) != bytes {
            return None;
        }
        let total = items.pop()?.is(3)?;
        let start = items.pop()?.is(2)?;
        if start != 0 || items.len() != usize::try_from(total).ok()? || items.len() > MOST_JOBS {
            return None;
        }
    }
    Some(items)
}

fn entry(item: &Field) -> Option<Vec<Field>> {
    let (1, Value::Bytes(bytes)) = (item.number, &item.value) else {
        return None;
    };
    let parsed = fields(bytes)?;
    (message(&parsed) == *bytes).then_some(parsed)
}

impl Values {
    /// The same with this job for the key at `place`. `None` when there is no room.
    pub(super) fn with_job(&self, place: u8, other: Option<u8>, kind: Kind) -> Option<Self> {
        let item = item(place, other, kind)?;
        self.with_items(|items| items.push(item))
    }

    /// The same with another way for the pair `is`, which stays where it is. `kind` is told from the key at `place`.
    pub(super) fn with_way(&self, is: &Job, place: u8, kind: Kind) -> Option<Self> {
        let kind = if is.key == place { kind } else { kind.turned() };
        let new = item(is.key, is.other, kind)?;
        let at = self.jobs()?.iter().position(|j| j == is)?;
        let mut there = false;
        let new = self.with_items(|items| {
            if let Some(item) = items.get_mut(at) {
                *item = new;
                there = true;
            }
        })?;
        there.then_some(new)
    }

    /// The same without `job`.
    pub(super) fn without_job(&self, job: &Job) -> Option<Self> {
        let jobs = self.jobs()?;
        let mut keep = jobs.iter().map(|j| j != job);
        self.with_items(|items| items.retain(|_| keep.next().unwrap_or(true)))
    }

    /// The complete list has exactly two trailer fields, including after an edit.
    fn with_items(&self, change: impl FnOnce(&mut Vec<Field>)) -> Option<Self> {
        let mut items = entries(&self.jobs)?;
        change(&mut items);
        if items.len() > MOST_JOBS {
            return None;
        }
        let count = u64::try_from(items.len()).ok()?;
        items.extend([Field::number(2, 0_u8), Field::number(3, count)]);
        Some(Self {
            jobs: message(&items),
            ..self.clone()
        })
    }

    /// An entry with a mode we can only show must be present verbatim in both.
    pub(super) fn compatible_with(&self, other: &Self, codes: &[u8]) -> bool {
        let locked = |v: &Self| -> Option<Vec<Field>> {
            let mut keep = Vec::new();
            for (item, job) in entries(&v.jobs)?.into_iter().zip(v.jobs()?) {
                let code = *codes.get(usize::from(job.key))?;
                let protected = matches!(job.kind, Kind::Other)
                    || matches!(job.kind, Kind::Stays(holds) if holds != code)
                    || matches!(job.kind, Kind::ModTap { hold, .. } if hold != code)
                    || [Some(job.key), job.other].into_iter().flatten().any(|key| {
                        !codes
                            .get(usize::from(key))
                            .is_some_and(|c| matches!(super::values::action(*c), KeyAction::Key(_)))
                    });
                if protected {
                    keep.push(item);
                }
            }
            Some(keep)
        };
        locked(self).zip(locked(other)).is_some_and(|(a, b)| a == b)
    }

    /// Unfamiliar entries with a known position are shown as another job.
    pub(super) fn jobs(&self) -> Option<Vec<Job>> {
        entries(&self.jobs)?
            .iter()
            .map(|item| {
                let fields = entry(item)?;
                let of = |number| fields.iter().find_map(|f| f.is(number));
                let key = place(of(8)?)?;
                let first_layer = of(9) == Some(0);
                let (kind, other) = known(&fields).unwrap_or((Kind::Other, None));
                Some(Job {
                    key,
                    other,
                    kind,
                    first_layer,
                })
            })
            .collect()
    }

    /// To send a list, every field and every owner must be unambiguous. A
    /// second depth, another layer, conflicting jobs or unknown fields lock it.
    pub(super) fn writable_jobs(&self, dks: bool) -> Option<()> {
        let mut taken = Vec::new();
        for item in entries(&self.jobs)? {
            let all = entry(&item)?;
            let [_, key, layer] = all.as_slice() else {
                return None;
            };
            let key = place(key.is(8)?)?;
            let (kind, other) = known(&all)?;
            if layer.is(9)? != 0 || matches!(kind, Kind::ByDepth(_)) && !dks {
                return None;
            }
            for place in [Some(key), other].into_iter().flatten() {
                if taken.contains(&place) {
                    return None;
                }
                taken.push(place);
            }
        }
        Some(())
    }
}

/// Only the captured shapes are safe to reproduce. Known pair modes which
/// cannot be changed here are still safe to keep verbatim beside another job.
fn known(all: &[Field]) -> Option<(Kind, Option<u8>)> {
    let [what, key, layer] = all else {
        return None;
    };
    key.is(8)?;
    layer.is(9)?;
    let Value::Bytes(bytes) = &what.value else {
        return None;
    };
    let body = fields(bytes)?;
    if message(&body) != *bytes {
        return None;
    }
    let kind = Kind::of(what.number, &body);
    let other = match (what.number, body.as_slice()) {
        (1, _) => {
            let Kind::ByDepth(job) = kind else {
                return None;
            };
            job.job()?;
            None
        }
        (2, [_, _]) => {
            let Kind::ModTap { .. } = kind else {
                return None;
            };
            None
        }
        (3, [code]) => {
            u8::try_from(code.is(1)?).ok()?;
            None
        }
        (4, [other, mode]) if mode.is(2)? <= 1 => Some(place(other.is(1)?)?),
        (5, [other, mode, bottom]) if mode.is(2)? <= 4 && bottom.is(3)? <= 1 => {
            Some(place(other.is(1)?)?)
        }
        _ => return None,
    };
    Some((kind, other))
}

/// The item of the list of jobs for the key at `place`, on its first layer.
fn item(place: u8, other: Option<u8>, kind: Kind) -> Option<Field> {
    let item = message(&[
        kind.field(other)?,
        Field::number(8, matrix(place)?),
        Field::number(9, 0_u8),
    ]);
    Some(Field::bytes(1, item))
}
