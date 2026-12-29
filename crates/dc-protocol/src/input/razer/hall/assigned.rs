//! The depths of the older analog keyboards: a byte for where a key counts as pressed and one for where it is let go, in front of what it does.
//!
//! `janeblower/easyrazer` 695830eb, `docs/en/devices/huntsman-v2-analog/protocol.md` L70-L83. A byte `n` is `n / 255 * 2.1 + 1.5` mm. The keyboard keeps
//! where a key counts as pressed to 15..250, and where it is let go to at least 5 and at most 10 below that, whatever is sent: so no byte does harm.
//! The maker's app leaves both 0, which are then 15 and 5.

use dc_core::input_keys::{KeyDepth, PressDepth};

use super::super::buttons::{self, Block, can_write_key};
use super::values::Key;
use super::{Form, HALL, LIVE, NORMAL};
use crate::input::keys::{NotChanged, RawDepth};

/// How many bytes a question and a change announce.
pub(super) const LENGTH: u8 = 80;
/// What can be chosen, in tenths of a millimetre. The keyboard goes from 1.62 to 3.56.
pub(super) const LEAST: u8 = 16;
pub(super) const MOST: u8 = 35;
/// Where the keyboard keeps the byte for pressed.
const PRESSED: std::ops::RangeInclusive<u16> = 15..=250;
/// The least for let go, and the least between the two that it keeps.
const LET_GO: u16 = 5;
const BETWEEN: u16 = 10;
/// The least between the two that this app asks for: with less a key near its depth chatters (L132).
const QUIET: u16 = 12;
/// Hundredths of a millimetre at 0, and over all 255 steps.
const FROM: u16 = 150;
const OVER: u16 = 210;
const STEPS: u16 = 255;

/// Whether one of these keyboards has a key with this number.
pub(super) fn is_key(number: u8) -> bool {
    let mut ones = HALL.iter().filter(|h| h.form == Form::Assigned);
    ones.any(|h| buttons::numbers_of(h.product).contains(&number))
}

/// The bytes of a change: as they are read, with the depths of `key`.
pub(super) fn set(key: &Key, does: Block) -> Vec<u8> {
    let low = |n: u16| n.to_be_bytes()[1];
    let mut all = vec![LIVE, key.number, NORMAL, low(key.press), low(key.release)];
    all.extend(does);
    all
}

/// What these bytes say of a key, and what it does.
pub(super) fn of(args: &[u8]) -> Option<(Key, Block)> {
    let &[LIVE, number, NORMAL, press, release, ref rest @ ..] = args else {
        return None;
    };
    let key = Key {
        form: Form::Assigned,
        number,
        release: release.into(),
        press: press.into(),
        rapid: false,
        up: 0,
        down: 0,
        does: None,
    };
    Some((key, *rest.first_chunk()?))
}

/// Whether both are bytes.
pub(super) fn is_sound(key: &Key) -> bool {
    key.press <= STEPS && key.release <= STEPS && !key.rapid && (key.up, key.down) == (0, 0)
}

pub(super) fn depth_can_be_set(key: &Key) -> bool {
    is_key(key.number) && is_sound(key)
}

/// Whether what this key does can go back with its depths: something that a person can choose. Nothing says no to it where that was not read.
pub(super) fn does_stay(key: &Key) -> bool {
    match key.form {
        Form::Words => true,
        Form::Assigned => key.does.is_none_or(can_write_key),
    }
}

/// Whether this may be sent. The Fn key is always left alone.
pub(super) fn can_be_set(key: &Key, does: Block) -> bool {
    const FN: u8 = 59;
    key.number != FN && depth_can_be_set(key) && can_write_key(does)
}

/// Where it counts as pressed and where it is let go, as the keyboard takes its bytes.
fn effective(key: &Key) -> (u16, u16) {
    let press = key.press.clamp(*PRESSED.start(), *PRESSED.end());
    let release = key.release.clamp(LET_GO, press.saturating_sub(BETWEEN));
    (press, release)
}

/// The bytes for a new depth of `key`, which is let go as far above as before, but never above the half of its new way.
pub(super) fn deep(key: Key, PressDepth(hundredths): PressDepth) -> Result<(u16, u16), NotChanged> {
    let steps = hundredths
        .checked_sub(FROM)
        .and_then(|n| n.checked_mul(STEPS))
        .and_then(|n| n.checked_add(OVER / 2))
        .ok_or(NotChanged::Depth)?;
    let press = (steps / OVER).clamp(*PRESSED.start(), *PRESSED.end());
    let (was, let_go) = effective(&key);
    let gap = was.saturating_sub(let_go).min(press / 2).max(QUIET);
    let release = press.saturating_sub(gap).max(LET_GO);
    Ok((press, release))
}

/// How deep a key must go, in the hundredths of a millimetre nearest to what the keyboard takes its byte for.
pub(super) fn depth(key: &Key) -> RawDepth {
    let steps = effective(key).0.saturating_mul(OVER);
    let hundredths = steps.saturating_add(STEPS / 2) / STEPS;
    RawDepth {
        position: key.number,
        count: hundredths.saturating_add(FROM),
        per_mm: 100,
        mode: None,
        steps: None,
        ends: None,
        top: None,
        deep: None,
        job: None,
    }
}

pub(super) fn shown(depth: &RawDepth) -> KeyDepth {
    KeyDepth {
        position: depth.position.into(),
        press: PressDepth(depth.count),
        rapid: false,
        moves: None,
        ends: None,
        job: None,
    }
}
