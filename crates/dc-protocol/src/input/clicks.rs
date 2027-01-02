//! A mouse keeps a left and a right click, on whatever button each sits.

use dc_core::input_keys::{KeyAction, MouseButton};

use super::keys::RawKey;
use super::razer::buttons::{put, same_place};

/// Whether some button did the right click `before` and none does it `after`. `does` says what one button does.
pub(super) fn takes_the_right_click(
    before: &[RawKey],
    after: &[RawKey],
    does: impl Fn(&RawKey) -> KeyAction,
) -> bool {
    let right = |k: &RawKey| does(k) == KeyAction::Mouse(MouseButton::Right);
    before.iter().any(right) && !after.iter().any(right)
}

/// `writes`, which set one button each, in an order after each of which `current` still has each click that it had, and a left
/// click from the first write on where only the writes bring one; where no order does that for both, one that does for the left
/// click. Every write is in it once. `does` says what a button does where a hand can click it.
pub(super) fn ordered(
    current: &[RawKey],
    writes: Vec<RawKey>,
    does: impl Fn(&RawKey) -> KeyAction,
) -> Vec<RawKey> {
    const BOTH: [MouseButton; 2] = [MouseButton::Left, MouseButton::Right];
    keeping(current, &writes, &BOTH, &does)
        .or_else(|| keeping(current, &writes, &BOTH[..1], &does))
        .unwrap_or_else(|| {
            let mut writes = writes;
            writes.sort_by_key(|k| gives(does(k)));
            writes
        })
}

/// How late a write of this action goes where no order keeps the clicks: the left click first, then the right one.
fn gives(action: KeyAction) -> u8 {
    if action == KeyAction::Mouse(MouseButton::Left) {
        0
    } else if action == KeyAction::Mouse(MouseButton::Right) {
        1
    } else {
        2
    }
}

/// The writes in an order that `keep`s these clicks, or `None` where there is none.
///
/// Of the writes that may go next, one that gives a click goes first, then one that makes one click the other, then the rest. That finds an order whenever there is one: a click given never hurts, a click taken never
/// helps, and of two writes that swap clicks each makes room for the other.
fn keeping(
    current: &[RawKey],
    writes: &[RawKey],
    keep: &[MouseButton],
    does: &impl Fn(&RawKey) -> KeyAction,
) -> Option<Vec<RawKey>> {
    let clicks = |k: &RawKey| gives(does(k)) < 2;
    let has = |keys: &[RawKey], button: MouseButton| {
        keys.iter().any(|k| does(k) == KeyAction::Mouse(button))
    };
    // A mouse without a left click gets one before anything else.
    let needed = |b: MouseButton| has(current, b) || (b == MouseButton::Left && has(writes, b));
    let mut held = current.to_vec();
    let mut waiting = writes.to_vec();
    let mut order = Vec::with_capacity(writes.len());
    while !waiting.is_empty() {
        let next = waiting
            .iter()
            .enumerate()
            .filter_map(|(index, write)| {
                let mut after = held.clone();
                put(&mut after, *write);
                let kept = keep.iter().all(|b| has(&after, *b) || !needed(*b));
                let old = held.iter().find(|k| same_place(k, write));
                let rank = match (old.is_some_and(clicks), clicks(write)) {
                    (false, true) => 0_u8,
                    (true, true) => 1,
                    (_, false) => 2,
                };
                kept.then_some((rank, index, after))
            })
            .min_by_key(|(rank, index, _)| (*rank, *index));
        let (_, index, after) = next?;
        order.push(waiting.remove(index));
        held = after;
    }
    Some(order)
}

#[cfg(test)]
mod order {
    use std::time::{Duration, Instant};

    use super::*;

    const LEFT: u8 = 1;
    const RIGHT: u8 = 2;
    const OTHER: u8 = 3;

    fn key(position: u8, what: u8) -> RawKey {
        let block = [what, 0, 0, 0, 0, 0, 0];
        RawKey {
            layer: 0,
            position,
            block,
        }
    }

    fn does(k: &RawKey) -> KeyAction {
        match k.block[0] {
            LEFT => KeyAction::Mouse(MouseButton::Left),
            RIGHT => KeyAction::Mouse(MouseButton::Right),
            _ => KeyAction::Off,
        }
    }

    fn keys(what: impl IntoIterator<Item = u8>) -> Vec<RawKey> {
        (0_u8..).zip(what).map(|(p, w)| key(p, w)).collect()
    }

    /// Whether after each of the writes `held` has every one of `clicks` that it had before, and from the first write on a left
    /// click where only the writes bring one.
    fn keeps(held: &[RawKey], writes: &[RawKey], clicks: &[u8]) -> bool {
        let has = |keys: &[RawKey], w: u8| keys.iter().any(|k| k.block[0] == w);
        let mut now = held.to_vec();
        let brought = writes.iter().any(|k| k.block[0] == LEFT);
        writes.iter().all(|write| {
            put(&mut now, *write);
            clicks
                .iter()
                .all(|w| has(&now, *w) || !(has(held, *w) || (*w == LEFT && brought)))
        })
    }

    fn every_order(writes: &[RawKey]) -> Vec<Vec<RawKey>> {
        if writes.is_empty() {
            return vec![Vec::new()];
        }
        let mut all = Vec::new();
        for index in 0..writes.len() {
            let mut rest = writes.to_vec();
            let first = rest.remove(index);
            for mut order in every_order(&rest) {
                order.insert(0, first);
                all.push(order);
            }
        }
        all
    }

    /// Four buttons, each with every action before and after, against every order there is.
    #[test]
    fn an_order_that_keeps_the_clicks_is_found_whenever_there_is_one() {
        let actions = [LEFT, RIGHT, OTHER];
        let four: Vec<[u8; 4]> = (0..81_usize)
            .map(|n| [n / 27, n / 9 % 3, n / 3 % 3, n % 3].map(|i| actions[i]))
            .collect();
        for before in &four {
            for after in &four {
                let (held, writes) = (keys(*before), keys(*after));
                let order = ordered(&held, writes.clone(), does);
                let mut same = order.clone();
                same.sort_by_key(|k| k.position);
                assert_eq!(same, writes, "every write once");
                let all = every_order(&writes);
                for clicks in [&[LEFT, RIGHT][..], &[LEFT][..]] {
                    if all.iter().any(|o| keeps(&held, o, clicks)) {
                        assert!(
                            keeps(&held, &order, clicks),
                            "{before:?} to {after:?}: {order:?}"
                        );
                        break;
                    }
                }
            }
        }
    }

    /// A Razer mouse has up to 46 places. None is left out, and an end without a click, which no order reaches, is found out
    /// at once: trying every order froze here.
    #[test]
    fn many_places_are_all_written_and_take_no_time() {
        let held = keys([LEFT, RIGHT].into_iter().chain([OTHER; 44]));
        let begun = Instant::now();
        for end in [[RIGHT, LEFT], [LEFT, OTHER], [OTHER, RIGHT], [OTHER, OTHER]] {
            let writes = keys(end.into_iter().chain([OTHER; 44]));
            let order = ordered(&held, writes.clone(), does);
            let mut same = order;
            same.sort_by_key(|k| k.position);
            assert_eq!(same, writes, "every write once");
        }
        assert!(begun.elapsed() < Duration::from_secs(5), "it took long");
    }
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
