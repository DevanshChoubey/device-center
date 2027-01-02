//! A mouse keeps a left and a right click, on whatever button each sits.

use dc_core::input_keys::{KeyAction, MouseButton};

use super::keys::RawKey;

/// Whether some button did the right click `before` and none does it `after`. `does` says what one button does.
pub(super) fn takes_the_right_click(
    before: &[RawKey],
    after: &[RawKey],
    does: impl Fn(&RawKey) -> KeyAction,
) -> bool {
    let right = |k: &RawKey| does(k) == KeyAction::Mouse(MouseButton::Right);
    before.iter().any(right) && !after.iter().any(right)
}

#[cfg(test)]
pub(super) mod tests {
    use crate::input::keys::{self, KeyReading};
    use crate::input::razer::buttons::Block;

    /// Puts everything back one write at a time, from a mouse whose only left click sits on `a` while the copy has it on `b`, a button
    /// that comes later. After each write some button still does the left click. `main` is the left button, which another program gave
    /// something else; `moved` gives the bytes of a button the form they have at another place.
    pub(in crate::input) fn a_left_click_at_every_cut(
        reading: &KeyReading,
        [main, a, b]: [u8; 3],
        moved: fn(Block, u8) -> Block,
    ) {
        let at = |place: u8| {
            let mut keys = reading.raw.iter();
            let key = keys.find(|k| (k.layer, k.position) == (0, place));
            key.map(|k| k.block).unwrap()
        };
        let (left, one, other) = (at(main), at(a), at(b));
        let with = |on_a: Block, on_b: Block| {
            let mut new = reading.clone();
            for key in new.raw.iter_mut().filter(|k| k.layer == 0) {
                let block = match key.position {
                    p if p == main => one,
                    p if p == a => on_a,
                    p if p == b => on_b,
                    _ => continue,
                };
                key.block = moved(block, key.position);
            }
            new
        };
        let now = with(left, other);
        let copy = keys::back_up(&with(other, left)).unwrap();
        let plan = keys::plan(&copy, &now).unwrap();
        assert_eq!(plan.writes.len(), 2, "both buttons differ");
        let mut held = now.raw;
        for (count, write) in plan.writes.iter().enumerate() {
            let same =
                |k: &&mut keys::RawKey| (k.layer, k.position) == (write.layer, write.position);
            held.iter_mut().find(same).unwrap().block = write.block;
            let clicks =
                |k: &keys::RawKey| k.layer == 0 && moved(k.block, main) == moved(left, main);
            assert!(
                held.iter().any(clicks),
                "none after write {}",
                count.saturating_add(1)
            );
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
