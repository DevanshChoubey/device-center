//! MKF v5 keeps the profile default and the overrides in different records.
//! A zero field follows the default even when the other fields are explicit.

use std::borrow::Cow;

use super::{
    DepthChange, KeyBackup, KeyDialog, KeyPosition, KeyReading, Model, NotChanged, RawDepth,
    Timestamp, check, he, magnetic, via,
};

/// How a physical key uses the current profile's defaults.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProfileKey {
    /// Physical position in the first layer.
    pub position: KeyPosition,
    /// Which of actuation, mode, down and up follow the profile default.
    pub inherited: [bool; 4],
    /// The same in a matching, restorable copy, when there is one.
    pub original_inherited: Option<[bool; 4]>,
    /// The key itself differs from that copy, even if the effective values coincide.
    pub changed: bool,
}

impl KeyReading {
    /// The override state of each known magnetic key, independently of the default.
    #[must_use]
    pub fn profile_keys(&self, backup: Option<&KeyBackup>) -> Vec<ProfileKey> {
        let Some(ids) = self.layout.and_then(via::ids) else {
            return Vec::new();
        };
        if !he::has_slots(&self.stored) {
            return Vec::new();
        }
        let old = backup.filter(|b| Some(b.layout) == self.layout && b.profile == self.map.profile);
        let changed = old.map_or_default(|b| he::original_slots(ids, &b.stored, &self.stored));
        // Restoring a zero under a new default may yield a depth that cannot
        // be represented here, even if both displayed depths are precise.
        let restorable = old
            .and_then(|b| he::slot_depths(&b.stored, &self.stored))
            .unwrap_or_default();
        self.depths
            .iter()
            .filter_map(|key| {
                let position = key.position;
                let original = old.filter(|_| {
                    restorable
                        .iter()
                        .any(|d| KeyPosition::from(d.position) == position)
                });
                Some(ProfileKey {
                    position,
                    inherited: he::inherited(&self.stored, position)?,
                    original_inherited: original.and_then(|b| he::inherited(&b.stored, position)),
                    changed: changed.contains(&position),
                })
            })
            .collect()
    }
}

impl KeyBackup {
    /// VIA uses one model for many keyboards. A copy must match the open interface.
    #[must_use]
    pub fn via_ids(&self) -> Option<(u16, u16)> {
        via::ids(self.layout)
    }

    /// Whether this copy keeps a separate MKF v5 default, with or without overrides.
    #[must_use]
    pub fn has_profile_default(&self) -> bool {
        self.via_ids().is_some() && he::has_profile_default(&self.stored)
    }

    /// An earlier copy had the global record only. This program could not change
    /// the individual slots then, except possibly using a copy under another ID.
    pub(super) fn complete_profile(&mut self, reading: &KeyReading, others: &[&Self]) -> bool {
        let Some(ids) = self.via_ids() else {
            return false;
        };
        let same = |o: &&&Self| o.layout == self.layout && o.profile == self.profile;
        if others.iter().filter(same).any(|o| he::has_slots(&o.stored)) {
            return false;
        }
        let Some(bytes) = he::upgrade(ids, &self.stored, &reading.stored) else {
            return false;
        };
        let Some(depths) = he::depths_of(&bytes) else {
            return false;
        };
        self.stored = bytes;
        self.depths = depths;
        true
    }

    /// Restoring a slot does not put back a changed default. Report what the
    /// original override would do with the current default.
    pub(super) fn original_depths(&self, current: &KeyReading) -> Cow<'_, [RawDepth]> {
        if self.via_ids().is_some() && he::has_slots(&self.stored) {
            return Cow::Owned(he::slot_depths(&self.stored, &current.stored).unwrap_or_default());
        }
        Cow::Borrowed(&self.depths)
    }
}

/// Changes selected magnetic keys in a Keychron v5 profile. This never addresses
/// the profile default, even if the selection contains every magnetic key.
///
/// # Errors
/// Returns a refusal before writing if the copy lacks the individual slots or
/// any selected key cannot be changed. Store the updated copy before running.
pub fn change_selected_depths(
    model: &'static Model,
    backup: &mut KeyBackup,
    positions: &[KeyPosition],
    change: DepthChange,
    now: Timestamp,
) -> Result<Box<dyn KeyDialog>, NotChanged> {
    check(model, backup)?;
    if backup.via_ids().is_none() || !he::has_slots(&backup.stored) {
        return Err(NotChanged::NoWayBack);
    }
    let dialog = magnetic(backup, he::Change::selected(positions, change)?)?;
    backup.count(now)?;
    backup.cut_off = true;
    Ok(dialog)
}
