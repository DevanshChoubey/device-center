//! A key that does up to four things by depth: 19 bytes of a profile, and the message that writes them.
//!
//! `Keychron/qmk_firmware` 57e682ca, `keyboards/keychron/common/analog_matrix/`: the bytes are `okmc_config_t` (`analog_matrix_type.h` L95-L118), what each
//! action does is in `action_okmc.c` L21-L27, and the message in `profile.c` L221-L257. `OpenMouse-Project/keyboard-protocol` 518e27c7,
//! `src/keychron/index.ts` L313-L332, has the same order from the maker's web app.
//!
//! Two things the firmware does by itself: once the key is up, everything it typed is let go; and what stands for "up, first" happens only when the
//! key was past the second point before.

use dc_core::by_depth::{ByDepth, DepthDoes, DepthKey, DepthPoints};
use dc_core::input_keys::{KeyAction, KeyChange, PressDepth};

use super::super::keycode;

/// How many bytes one has.
pub(super) const SEVERAL: usize = 19;
/// How far above a point, in tenths of a millimetre, it counts as passed on the way up: the least there is.
const ABOVE: u8 = 1;
/// Further above, two points of the maker's program are not the same one, and such a key is only shown.
const FAR: u8 = 3;

/// The bytes of one, as they are in a profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::input::via) struct Several(pub(super) [u8; SEVERAL]);

impl Several {
    /// The four depths in tenths of a millimetre, as the message has them: past the first point down and up, past the second down and up.
    fn depths(self) -> [u8; 4] {
        let [a, b, c, ..] = self.0;
        let bits = u32::from_le_bytes([a, b, c, 0]);
        [0, 6, 12, 18].map(|at| u8::try_from(bits >> at & 63).unwrap_or(0))
    }

    /// What follows the depths in the message: the codes of four keys, and two bytes for what each does.
    fn rest(self) -> [u8; 16] {
        self.0.last_chunk().copied().unwrap_or_default()
    }

    /// As it is in the message.
    pub(super) fn message(self) -> Vec<u8> {
        [&self.depths()[..], &self.rest()].concat()
    }

    /// From the message; `None` for a depth that does not fit.
    pub(super) fn of_message(message: &[u8; 20]) -> Option<Self> {
        let (depths, rest) = message.split_first_chunk::<4>()?;
        Self::new(*depths, *rest.first_chunk()?)
    }

    fn new(depths: [u8; 4], rest: [u8; 16]) -> Option<Self> {
        let fits = depths.iter().all(|d| *d < 64);
        let bits = depths.iter().rev().fold(0_u32, |all, depth| {
            all.checked_shl(6).unwrap_or(0) | u32::from(*depth)
        });
        let [a, b, c, _] = bits.to_le_bytes();
        let mut bytes = [0; SEVERAL];
        let (first, last) = bytes.split_first_chunk_mut::<3>()?;
        *first = [a, b, c];
        last.copy_from_slice(&rest);
        fits.then_some(Self(bytes))
    }

    /// The bytes for a job; `None` when it has no points, or one between two tenths of a millimetre.
    pub(super) fn of(job: ByDepth) -> Option<Self> {
        let DepthPoints { first, second } = job.points?;
        let tenths = |PressDepth(depth): PressDepth| {
            let whole = depth.is_multiple_of(10).then_some(depth / 10)?;
            u8::try_from(whole).ok()
        };
        let (first, second) = (tenths(first)?, tenths(second)?);
        let up = |down: u8| down.checked_sub(ABOVE);
        let mut rest = [0; 16];
        let (codes, does) = rest.split_at_mut(8);
        let (codes, _) = codes.as_chunks_mut::<2>();
        let (does, _) = does.as_chunks_mut::<2>();
        for ((typed, code), action) in job.typed().zip(codes).zip(does) {
            let number = keycode::encode(KeyChange::Key(typed.key))?;
            *code = u16::from(u8::try_from(number).ok()?).to_le_bytes();
            let [down_first, down_second, up_second, up_first] = typed.does.map(number_of);
            *action = [up_first << 4 | down_first, up_second << 4 | down_second];
        }
        Self::new([first, up(first)?, second, up(second)?], rest)
    }

    /// The job in the bytes; `None` for one that cannot be told in our words.
    pub(super) fn job(self) -> Option<ByDepth> {
        let [first, first_up, second, second_up] = self.depths();
        let near = |down: u8, up: u8| down.checked_sub(up).is_some_and(|gap| gap <= FAR);
        if first == 0 || !near(first, first_up) || !near(second, second_up) {
            return None;
        }
        let rest = self.rest();
        let (codes, does) = rest.split_first_chunk::<8>()?;
        let mut keys = [None; 4];
        let mut places = keys.iter_mut();
        let (codes, _) = codes.as_chunks::<2>();
        let (does, _) = does.as_chunks::<2>();
        for (code, [one, other]) in codes.iter().zip(does) {
            let code = u16::from_le_bytes(*code);
            if code == 0 {
                continue;
            }
            // The firmware does nothing with a code above these.
            u8::try_from(code).ok()?;
            let KeyAction::Key(key) = keycode::decode(code, 0) else {
                return None;
            };
            let does = [one & 0x0F, other & 0x0F, other >> 4, one >> 4];
            let [a, b, c, d] = does.map(does_of);
            let does = [a?, b?, c?, d?];
            *places.next()? = Some(DepthKey { key, does });
        }
        let depth = |tenths: u8| PressDepth(u16::from(tenths).saturating_mul(10));
        let points = DepthPoints {
            first: depth(first),
            second: depth(second),
        };
        Some(ByDepth {
            points: Some(points),
            keys,
        })
    }

    /// Whether it may be written: it can be told in our words, and no key stays pressed.
    pub(super) fn can_be_written(self) -> bool {
        self.job().is_some_and(|job| job.can_be().is_ok())
    }
}

fn number_of(does: DepthDoes) -> u8 {
    match does {
        DepthDoes::Nothing => 0,
        DepthDoes::LetGo => 0b001,
        DepthDoes::Press => 0b010,
        DepthDoes::Tap => 0b110,
    }
}

/// `None` for "press it again", which is not offered, and for what the firmware has no name for.
fn does_of(number: u8) -> Option<DepthDoes> {
    let mut all = DepthDoes::ALL.into_iter();
    all.find(|does| number_of(*does) == number)
}
