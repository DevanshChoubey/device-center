// Ported from BudsLink (https://github.com/maniacx/BudsLink), cambridgeBuds/cambridgeBudsConfig.js (`Touchpad`, `TouchActions`, `encodeGestureEntry`, `touchActionEntries`, `gestureEntriesToAction`, `applyTouchAction`, :146-195), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Touch gesture entries: a 16-bit word `touchpad << 14 | context << 7 | id`, one or more per
//! gesture and side. An entry with touchpad 3 (both) belongs to neither side and is kept as it is
//! when one side is rewritten.

use super::values::{Side, TouchAction};

/// The touchpad number that means both earbuds (`Touchpad.BOTH`).
const BOTH: u8 = 3;

/// One gesture entry word (`encodeGestureEntry`): `touchpad << 14 | context << 7 | action`.
pub fn entry(touchpad: u8, context: u8, action: u8) -> u16 {
    (u16::from(touchpad & 0x03) << 14) | (u16::from(context & 0x7F) << 7) | u16::from(action & 0x7F)
}

/// The touchpad number an entry belongs to (`gestureEntryTouchpad`).
pub fn touchpad_of(entry: u16) -> u8 {
    u8::try_from(entry >> 14).unwrap_or(BOTH)
}

/// Upstream's `TouchActions` in its key order, each with its `(context, id)` pairs.
const TABLE: [(TouchAction, &[(u8, u8)]); 8] = [
    (TouchAction::None, &[]),
    (TouchAction::PlayPause, &[(2, 0x00), (1, 0x00)]),
    (TouchAction::Next, &[(1, 0x02)]),
    (TouchAction::Previous, &[(1, 0x03)]),
    (TouchAction::VolumeUp, &[(0, 0x10)]),
    (TouchAction::VolumeDown, &[(0, 0x11)]),
    (TouchAction::NoiseControl, &[(0, 0x0F)]),
    (TouchAction::VoiceAssistant, &[(2, 0x15), (1, 0x15)]),
];

/// The entries that make `action` on `side` (`touchActionEntries`). `Custom` has none.
pub fn entries_for(action: TouchAction, side: Side) -> Vec<u16> {
    TABLE
        .iter()
        .find(|(a, _)| *a == action)
        .map_or_else(Vec::new, |(_, pairs)| {
            pairs
                .iter()
                .map(|&(context, id)| entry(side.touchpad(), context, id))
                .collect()
        })
}

/// What `side` does in `entries` (`gestureEntriesToAction`): the side's own entries, sorted, are
/// compared with each action in upstream's order; no match is `Custom`.
pub fn action_of(entries: &[u16], side: Side) -> TouchAction {
    let mut own: Vec<u16> = entries
        .iter()
        .copied()
        .filter(|e| touchpad_of(*e) == side.touchpad())
        .collect();
    own.sort_unstable();
    for (action, _) in TABLE {
        let mut expected = entries_for(action, side);
        expected.sort_unstable();
        if expected == own {
            return action;
        }
    }
    TouchAction::Custom
}

/// The entry list with `side` set to `action` (`applyTouchAction`): the other touchpads' entries
/// in their order (a "both" entry survives), then the new action's. `None` for `Custom`, which
/// cannot be written.
pub fn apply(entries: &[u16], side: Side, action: TouchAction) -> Option<Vec<u16>> {
    if action == TouchAction::Custom {
        return None;
    }
    let mut out: Vec<u16> = entries
        .iter()
        .copied()
        .filter(|e| touchpad_of(*e) != side.touchpad())
        .collect();
    out.extend(entries_for(action, side));
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    // derived-upstream: cambridgeBudsConfig.js:146-163 and :165-167 (`tp << 14 | ctx << 7 | id`,
    // touchpad right 1, left 2), c7d169b, computed by hand.
    #[test]
    fn entry_encoding() {
        assert_eq!(
            entries_for(TouchAction::PlayPause, Side::Left),
            [0x8100, 0x8080]
        );
        assert_eq!(
            entries_for(TouchAction::VoiceAssistant, Side::Right),
            [0x4115, 0x4095]
        );
        assert_eq!(
            entries_for(TouchAction::NoiseControl, Side::Right),
            [0x400F]
        );
        assert_eq!(
            entries_for(TouchAction::None, Side::Left),
            Vec::<u16>::new()
        );
        assert_eq!(
            entries_for(TouchAction::Custom, Side::Left),
            Vec::<u16>::new()
        );
    }

    // derived-upstream: cambridgeBudsConfig.js:178-188 (`gestureEntriesToAction` filters by
    // touchpad and sorts), c7d169b.
    #[test]
    fn action_of_ignores_order_and_other_side() {
        let entries = [0x4115, 0x8080, 0x8100, 0x4095];
        assert_eq!(action_of(&entries, Side::Left), TouchAction::PlayPause);
        assert_eq!(
            action_of(&entries, Side::Right),
            TouchAction::VoiceAssistant
        );
    }

    // derived-upstream: cambridgeBudsConfig.js `gestureEntriesToAction` (:178-188): no entry of the
    // side's is `None`, whose expected list is empty (`TouchActions.none`), c7d169b.
    #[test]
    fn empty_is_none() {
        assert_eq!(action_of(&[], Side::Left), TouchAction::None);
        // Only the other side's entries: this side does nothing.
        assert_eq!(action_of(&[0x4100], Side::Left), TouchAction::None);
    }

    // derived-upstream: `gestureEntriesToAction` (:178-188) returns no action when the side's
    // sorted entries match none of the lists, c7d169b; we call that `Custom` (plan call 8).
    #[test]
    fn unmatched_is_custom() {
        // left: context 1 id 2 plus an unlisted entry
        assert_eq!(
            action_of(&[0x8082, 0x8001], Side::Left),
            TouchAction::Custom
        );
        // half of play-pause
        assert_eq!(action_of(&[0x8100], Side::Left), TouchAction::Custom);
    }

    // derived-upstream: cambridgeBudsConfig.js:190-195 (`applyTouchAction` keeps every entry of
    // another touchpad, BOTH included, then appends), c7d169b.
    #[test]
    fn both_touchpad_entries_survive_apply() {
        assert_eq!(
            apply(&[0xC00F, 0x8082], Side::Left, TouchAction::VolumeUp),
            Some(vec![0xC00F, 0x8010])
        );
        assert_eq!(apply(&[0x8082], Side::Left, TouchAction::Custom), None);
        assert_eq!(
            apply(&[0x8082, 0x4083], Side::Left, TouchAction::VolumeUp),
            Some(vec![0x4083, 0x8010])
        );
    }
}
