//! A mouse keeps a left and a right click, on whatever button each sits.

use std::collections::BTreeSet;

use dc_core::input_keys::{KeyAction, MouseButton};

use super::keys::RawKey;
use super::razer::buttons::put;

/// Whether some button did the right click `before` and none does it `after`. `does` says what one button does.
pub(super) fn takes_the_right_click(
    before: &[RawKey],
    after: &[RawKey],
    does: impl Fn(&RawKey) -> KeyAction,
) -> bool {
    let right = |k: &RawKey| does(k) == KeyAction::Mouse(MouseButton::Right);
    before.iter().any(right) && !after.iter().any(right)
}

/// `writes`, which set one button each, in an order after each of which `current` still has each click that it had; where no order
/// keeps both, one that keeps the left click. `does` says what a button does where a hand can click it.
pub(super) fn ordered(
    current: &[RawKey],
    mut writes: Vec<RawKey>,
    does: impl Fn(&RawKey) -> KeyAction,
) -> Vec<RawKey> {
    const BOTH: [MouseButton; 2] = [MouseButton::Left, MouseButton::Right];
    // A button that gets a click goes before one that may lose it.
    writes.sort_by_key(|k| {
        let now = does(k);
        (
            now != KeyAction::Mouse(MouseButton::Left),
            now != KeyAction::Mouse(MouseButton::Right),
        )
    });
    for keep in [&BOTH[..], &BOTH[..1]] {
        let keeps = |keys: &[RawKey]| {
            keep.iter().all(|button| {
                let click = |k: &RawKey| does(k) == KeyAction::Mouse(*button);
                keys.iter().any(click) || !current.iter().any(click)
            })
        };
        let mut dead = BTreeSet::new();
        if let Some(order) = search(current, &writes, 0, &keeps, &mut dead) {
            return order;
        }
    }
    writes
}

/// The writes that are not `done`, in an order whose every step `keeps`. `dead` are the sets of done writes from which none leads
/// to the end.
fn search(
    held: &[RawKey],
    writes: &[RawKey],
    done: u32,
    keeps: &impl Fn(&[RawKey]) -> bool,
    dead: &mut BTreeSet<u32>,
) -> Option<Vec<RawKey>> {
    let mut left = false;
    for (index, write) in (0_u32..u32::BITS).zip(writes) {
        let bit = 1 << index;
        if done & bit != 0 {
            continue;
        }
        left = true;
        if dead.contains(&(done | bit)) {
            continue;
        }
        let mut after = held.to_vec();
        put(&mut after, *write);
        if !keeps(&after) {
            continue;
        }
        if let Some(mut rest) = search(&after, writes, done | bit, keeps, dead) {
            rest.insert(0, *write);
            return Some(rest);
        }
    }
    if left {
        dead.insert(done);
        return None;
    }
    Some(Vec::new())
}

#[cfg(test)]
pub(super) mod tests {
    use crate::input::keys::{self, KeyReading};
    use crate::input::razer::buttons::Block;

    /// Puts everything back one write at a time, after each of which some button still does the left and some the right click. The
    /// mouse has them on the buttons `first` and `second`, the copy on `second` and `third`; `left` and `right`, the buttons that had them when it
    /// was new, were given something else. `moved` gives the bytes of a button the form they have at another place.
    pub(in crate::input) fn clicks_at_every_cut(
        reading: &KeyReading,
        [left, right, first, second, third]: [u8; 5],
        moved: fn(Block, u8) -> Block,
    ) {
        let at = |place: u8| {
            let mut keys = reading.raw.iter();
            let key = keys.find(|k| (k.layer, k.position) == (0, place));
            key.map(|k| moved(k.block, left)).unwrap()
        };
        let (main, side, one, other) = (at(left), at(right), at(third), at(second));
        let spare = if one == main || one == side {
            other
        } else {
            one
        };
        let with = |on: [Block; 3]| {
            let mut new = reading.clone();
            for key in new.raw.iter_mut().filter(|k| k.layer == 0) {
                let block = match key.position {
                    p if p == left || p == right => spare,
                    p if p == first => on[0],
                    p if p == second => on[1],
                    p if p == third => on[2],
                    _ => continue,
                };
                key.block = moved(block, key.position);
            }
            new
        };
        let now = with([main, side, spare]);
        let copy = keys::back_up(&with([spare, main, side])).unwrap();
        let plan = keys::plan(&copy, &now).unwrap();
        assert_eq!(plan.writes.len(), 3, "all three differ");
        let mut held = now.raw;
        for (count, write) in plan.writes.iter().enumerate() {
            let same =
                |k: &&mut keys::RawKey| (k.layer, k.position) == (write.layer, write.position);
            held.iter_mut().find(same).unwrap().block = write.block;
            for (click, name) in [(main, "left"), (side, "right")] {
                let does = |k: &keys::RawKey| {
                    k.layer == 0
                        && [first, second, third].contains(&k.position)
                        && moved(k.block, left) == click
                };
                let after = count.saturating_add(1);
                assert!(held.iter().any(does), "no {name} click after write {after}");
            }
        }
    }
}

#[cfg(test)]
pub(super) mod refused {
    use dc_core::Timestamp;
    use dc_core::input_keys::{KeyChange, KeyPosition, button_changes};

    use crate::input::Model;
    use crate::input::keys::{self, KeyReading, NotChanged};

    /// What the button at `position` is not given a chip for. Every other change that a page offers for it is taken up by the
    /// mouse's own code. Keys are told by their number and modifiers, the rest by their name.
    pub(in crate::input) fn of(
        model: &'static Model,
        reading: &KeyReading,
        position: u16,
    ) -> Vec<String> {
        let place = KeyPosition(position);
        let all = keys::not_possible(model, 0, reading);
        let refused: Vec<KeyChange> = all.iter().filter(|r| r.0 == place).map(|r| r.1).collect();
        let backup = keys::back_up(reading).unwrap();
        let functions = reading.functions.iter().map(|f| KeyChange::Function(*f));
        for change in button_changes().into_iter().chain(functions) {
            let at = Timestamp::from_millis(0);
            let asked = keys::change(model, 0, &mut backup.clone(), place, change, at);
            let unable = matches!(asked, Err(NotChanged::NotPossible));
            assert_eq!(unable, refused.contains(&change), "{change:?}");
        }
        refused
            .iter()
            .map(|c| match c {
                // Keys are many: only the kinds of them are named.
                KeyChange::Key(k) if k.usage() == 0 => "modifiers alone".to_owned(),
                KeyChange::Key(k) if k.usage() >= 0x68 => "F13 to F24".to_owned(),
                KeyChange::Key(k) => format!("key {:#04x}", k.usage()),
                KeyChange::Mouse(_)
                | KeyChange::Media(_)
                | KeyChange::Function(_)
                | KeyChange::Off
                | KeyChange::Original => format!("{c:?}"),
            })
            .fold(Vec::new(), |mut named, name| {
                if !named.contains(&name) {
                    named.push(name);
                }
                named
            })
    }
}
