//! Which bytes of a state are personal, as data of each row, and which ones the app reads. The
//! scrubber (`soundcore/scrub.rs`) is the only user.

use super::{Body, SoundcoreModel, StateLayout};
use crate::soundcore::eq::EQ_BLOCK_LENGTH;
use crate::soundcore::messages::SOUND_MODES_LENGTH;

/// Some bytes of a state that say something about the user, and what a recording has in their place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PersonalRange {
    /// Offset of the first byte.
    pub offset: usize,
    /// How many bytes.
    pub len: usize,
    /// The value each becomes: one that earbuds without a hearing test send there.
    pub blank: u8,
}

/// The personal data of a state besides the serial number ([`StateLayout::serial`]): the hearing
/// test (`HearID`) and its time, the gender, the age, and times of other tests.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Personal {
    /// It is not known where they are: every byte that the row does not read becomes zero.
    NotMapped,
    /// They are in these ranges and nowhere else.
    At(&'static [PersonalRange]),
}

/// Offsets inside the equalizer block that are read: the preset and the channels (0 to 21), whether
/// `HearID` is on (23), its type (48) and genre (69). The rest is the test and, at 22, probably the age: a write
/// carries that byte back, and no reading shows it.
const EQ_READ: [(usize, usize); 4] = [(0, 22), (23, 1), (48, 1), (69, EQ_BLOCK_LENGTH - 69)];

impl StateLayout {
    /// Whether `body` is a state this layout describes.
    #[must_use]
    pub fn covers(&self, body: &[u8]) -> bool {
        (body.len() == self.body_len || self.other_lens.contains(&body.len()))
            && self
                .marker
                .is_none_or(|(offset, value)| body.get(offset) == Some(&value))
    }
}

impl SoundcoreModel {
    /// Whether the app reads the byte at `offset` of this model's state. The serial number is not read.
    #[must_use]
    pub fn reads(&self, offset: usize) -> bool {
        let l = &self.layout;
        let batteries = match self.body {
            Body::Earbuds => 2,
            Body::Headband => 1,
        };
        let buttons = self.button_order.len().saturating_mul(2);
        let fields = [
            l.marker.map(|(at, _)| (at, 1)),
            l.earbud_link.map(|at| (at, 2)),
            Some((l.battery, batteries)),
            l.charging.map(|at| (at, batteries)),
            l.case_battery.map(|at| (at, 1)),
            l.sound_modes.map(|at| (at, SOUND_MODES_LENGTH)),
            l.firmware_left,
            l.firmware_right,
            l.dual_enabled.map(|at| (at, 1)),
            l.auto_power_off.map(|at| (at, 2)),
            l.limit_volume.map(|at| (at, 3)),
            l.buttons.map(|at| (at, buttons)),
            l.ambient_cycle.map(|at| (at, 1)),
            l.ldac.map(|at| (at, 1)),
        ];
        let equalizer = l
            .equalizer
            .into_iter()
            .flat_map(|block| EQ_READ.map(|(at, len)| (block.saturating_add(at), len)));
        fields
            .into_iter()
            .flatten()
            .chain(l.flags.iter().map(|slot| (slot.offset, 1)))
            .chain(equalizer)
            .any(|(at, len)| (at..at.saturating_add(len)).contains(&offset))
    }

    /// What a recording has at `offset` of this model's state instead of the byte, if the byte is
    /// personal.
    #[must_use]
    pub fn blank(&self, offset: usize) -> Option<u8> {
        match self.layout.personal {
            Personal::NotMapped => (!self.reads(offset)).then_some(0),
            Personal::At(ranges) => ranges
                .iter()
                .find(|r| (r.offset..r.offset.saturating_add(r.len)).contains(&offset))
                .map(|r| r.blank),
        }
    }
}
