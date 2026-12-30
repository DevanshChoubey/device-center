//! One reversible assignment on Arctis `GameBuds`. C9 has no scalar form. It stays outside
//! both ordinary guards and can only be built from a complete B0 table for both earbuds.
//!
//! `SteelSeries` support article 30934084828813 limits remapping to single and double presses.
//! See `loteran/Arctis-Sound-Manager` #337 (comments 6755291998 and 6775731407) for the broken
//! built-in gestures. All other bytes, even unknown or unequal mappings, must round-trip.

use super::{Frame, Refusal, denied, nova::Sent};
use crate::headsets::models::{Extra, Family, Model, Values, find};
use crate::headsets::{BatteryReport, nova_pro};
use crate::wire::{Basis, Source};

// Official: published readings of GG's device file (6e57e8318ce934a24b6f8e727961bab3754e15b5)
// and GG 123's button choices (31d3ec944f102710c790f9e415277844467ef461).
// Same pinned file L51-56: both dongles include this layout. L225-254: B0 offsets.
// GG 123 capture on 2317, #337 comment 6730712435: packets 84, 173, 527, 535.
const REMAP: Sent = Sent {
    families: &[Family::GameBuds],
    command: 0xC9,
    name: "single or double press",
    basis: Basis::Official {
        app: "SteelSeries GG 123",
        place: "base_arctis_gamebuds_dongle.device: button_mapping and headset_settings; button mapping UI",
        read_in: Source::Command {
            name: "buttons_frame",
            id: 0xC9,
            url: "https://github.com/loteran/Arctis-Sound-Manager/blob/4f868baf69db21cd6c1a5001a3113ca1800ae264/src/arctis_sound_manager/devices/gamebuds.yaml#L408-L513",
            date: "2026-12-29",
        },
    },
};

pub(in crate::headsets) const ACTIONS: Values = Values::Named(&[
    (0xCD, "Play / pause"),
    (0xE9, "Volume up"),
    (0xEA, "Volume down"),
    (0xB5, "Next track"),
    (0xB6, "Previous track"),
    (0x51, "Voice assistant"),
    (0x49, "Noise control"),
    (0xE2, "Mute microphone"),
    (0x53, "Quick Switch"),
    (0, "Unassigned"),
]);

// Eight (dongle, Bluetooth, call) triples and two flags. Only the first two
// bytes of these four triples may change. Offsets are relative to B0[14].
const SLOTS: [(Extra, usize); 4] = [
    (Extra::GameBudsRightSingle, 0),
    (Extra::GameBudsRightDouble, 3),
    (Extra::GameBudsLeftSingle, 9),
    (Extra::GameBudsLeftDouble, 12),
];

fn offset(what: Extra) -> Option<usize> {
    SLOTS
        .iter()
        .find(|(slot, _)| *slot == what)
        .map(|(_, at)| *at)
}

fn known(what: Extra, value: u8) -> bool {
    crate::headsets::extras::offer_of(what, ACTIONS).takes(value)
}

/// The complete button table from one status report. Only [`Self::read`] constructs it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Buttons([u8; 26]);

impl std::fmt::Debug for Buttons {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Buttons").finish_non_exhaustive()
    }
}

/// Only for comparison with a new read. A prediction cannot be the basis of another write.
pub struct ExpectedButtons([u8; 26]);

impl ExpectedButtons {
    /// Whether the entire table, including the hidden assignments, was confirmed.
    #[must_use]
    pub fn matches(&self, actual: &Buttons) -> bool {
        self.0 == actual.0
    }
}

// GG's empty response marker (gamebuds.yaml L234). Do not create it either:
// a subsequent read could not confirm that choice or restore the old one.
fn readable(table: &[u8; 26]) -> bool {
    !table.starts_with(&[0; 6])
}

impl Buttons {
    /// A 64-byte B0 from both connected earbuds on a supported dongle.
    /// Returns `None` for a malformed, incomplete or empty report.
    #[must_use]
    pub fn read(model: &Model, status: &[u8]) -> Option<Self> {
        if model.products != [0x230A, 0x2317]
            || find(0x1038, 0x230A) != Some(model)
            || !REMAP.families.contains(&model.family)
            || status.len() != 64
            || !nova_pro::buds(status)?
                .iter()
                .all(|b| matches!(b, Ok(BatteryReport::Level { .. })))
        {
            return None;
        }
        let table = status.get(14..40)?.try_into().ok()?;
        readable(&table).then_some(Self(table))
    }

    /// A single restorable assignment. A split mapping or unknown action locks only its own slot.
    #[must_use]
    pub fn value(&self, what: Extra) -> Option<u8> {
        let [rf, bt, ..] = self.0.get(offset(what)?..)? else {
            return None;
        };
        (rf == bt && known(what, *rf)).then_some(*rf)
    }

    /// Whether this assignment is a change that can also be undone.
    #[must_use]
    pub fn takes(&self, what: Extra, value: u8) -> bool {
        self.preview(what, value).is_ok()
    }

    fn preview(&self, what: Extra, value: u8) -> Result<ExpectedButtons, Refusal> {
        let at = offset(what).ok_or(Refusal::NotOnModel(super::NO_QUESTION))?;
        let invalid = Refusal::Value(u32::from(REMAP.command));
        if !known(what, value) || self.value(what).is_none_or(|old| old == value) {
            return Err(invalid);
        }
        let mut table = self.0;
        let Some([rf, bt, ..]) = table.get_mut(at..) else {
            return Err(invalid);
        };
        *rf = value;
        *bt = value;
        readable(&table)
            .then_some(ExpectedButtons(table))
            .ok_or(invalid)
    }

    /// Build a single change to a freshly read table and the expected result for readback.
    ///
    /// # Errors
    /// [`Refusal`] for an unsupported slot, a no-op or a change that could not be reversed.
    pub fn change(self, what: Extra, value: u8) -> Result<(Frame, ExpectedButtons), Refusal> {
        let table = self.preview(what, value)?;
        let bytes = [&[0, REMAP.command][..], &table.0].concat();
        let expected = self.check(what, value, &bytes)?;
        Ok((Frame { bytes }, expected))
    }

    // Validate the finished report independently of the builder, including every untouched byte.
    fn check(&self, what: Extra, value: u8, bytes: &[u8]) -> Result<ExpectedButtons, Refusal> {
        let id = u32::from(REMAP.command);
        if let Some(why) = denied(Family::GameBuds, id) {
            return Err(Refusal::NeverSent(why));
        }
        let [0, command, rest @ ..] = bytes else {
            return Err(Refusal::NotListed(id));
        };
        if *command != REMAP.command {
            return Err(Refusal::NotListed(u32::from(*command)));
        }
        let invalid = Refusal::Value(id);
        let table: [u8; 26] = rest.try_into().map_err(|_| invalid)?;
        let at = offset(what).ok_or(invalid)?;
        if !readable(&self.0)
            || !readable(&table)
            || !known(what, value)
            || self.value(what).is_none_or(|old| old == value)
        {
            return Err(invalid);
        }
        for (index, (old, new)) in self.0.iter().zip(table).enumerate() {
            let target = index == at || index == at.saturating_add(1);
            let expected = if target { value } else { *old };
            if new != expected {
                return Err(invalid);
            }
        }
        Ok(ExpectedButtons(table))
    }
}

#[cfg(test)]
mod tests;
