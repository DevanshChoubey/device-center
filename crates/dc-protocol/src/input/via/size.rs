//! Whether a VIA keyboard has the size the list gives it.
//!
//! Its whole map comes as one row of bytes ([`super::Ask::Keys`]), and one key comes by layer, row and column
//! ([`super::Ask::Key`]). With another size the same numbers name another key. There are two ways to tell:
//!
//! - [`edges`]: firmware that checks says 0 for a place outside the matrix, and then the answers just inside and just
//!   outside show where it ends. It is asked from version 12 on. PRK Firmware, which says 9, may stop at such a question.
//! - [`doubts`]: for every other size, a key is looked for that would answer something else. A size that no key rules out
//!   may be the real one, and then only the keys that are the same with both are certain.

use super::{At, MOST};

/// The matrix, and what every key does.
#[derive(Debug, Clone, Copy)]
pub(super) struct Map<'a> {
    pub(super) rows: u8,
    pub(super) cols: u8,
    /// The codes, layer by layer and row by row.
    pub(super) codes: &'a [u16],
}

/// Where firmware with this many rows and columns that does not check looks for a key.
fn unchecked([layer, row, col]: At, rows: u8, cols: u8) -> Option<usize> {
    let [layer, row, col] = [layer, row, col].map(usize::from);
    let before = layer.checked_mul(rows.into())?.checked_add(row)?;
    before.checked_mul(cols.into())?.checked_add(col)
}

/// Where a key is in the map of a keyboard with this many rows and columns; `None` when it has no such place.
fn index(at: At, rows: u8, cols: u8) -> Option<usize> {
    unchecked(at, rows, cols).filter(|_| at[1] < rows && at[2] < cols)
}

/// A place, and the code it has when the size is right and the firmware checks.
pub(super) type Question = (At, u16);

impl Map<'_> {
    fn code(&self, at: At) -> Option<u16> {
        self.codes.get(index(at, self.rows, self.cols)?).copied()
    }

    /// Every place, in the order of the map.
    pub(super) fn places(&self) -> impl Iterator<Item = At> + use<> {
        let (rows, cols) = (self.rows, self.cols);
        let all = (0..MOST).flat_map(move |layer| {
            (0..rows).flat_map(move |row| (0..cols).map(move |col| [layer, row, col]))
        });
        all.take(self.codes.len())
    }
}

/// The questions whose answers prove the size: two just inside the matrix, then two just outside. `None` when a 0 there
/// would say nothing, because the key it could be mistaken for does nothing either.
pub(super) fn edges(map: Map<'_>) -> Option<[Question; 4]> {
    let used = |code: Option<u16>| code.filter(|c| *c != 0);
    let last_row = map.rows.checked_sub(1)?;
    let last_col = map.cols.checked_sub(1)?;
    let inside = |at: At| used(map.code(at)).map(|code| (at, code));
    let low = (0..map.cols).find_map(|col| inside([0, last_row, col]))?;
    let right = (0..map.rows).find_map(|row| inside([0, row, last_col]))?;
    // What firmware that does not check would say is what comes next in the map.
    let next = |at: usize| used(map.codes.get(at).copied());
    next(usize::from(map.cols))?;
    let below = (0..map.cols).find(|col| {
        let start = usize::from(map.rows).checked_mul(usize::from(map.cols));
        let at = start.and_then(|s| s.checked_add(usize::from(*col)));
        at.and_then(next).is_some()
    })?;
    let outside = [[0, map.rows, below], [0, 0, map.cols]];
    let asked = outside.iter().flatten().all(|n| *n < MOST);
    asked.then_some([low, right, (outside[0], 0), (outside[1], 0)])
}

/// What cannot be told of the size.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Doubts {
    /// Keys to ask for: together they rule out every size that can be ruled out.
    pub(super) ask: Vec<At>,
    /// Whether each key of the map is the same one with every size that is left.
    pub(super) certain: Vec<bool>,
}

/// Looks for the sizes that cannot be ruled out.
pub(super) fn doubts(map: Map<'_>) -> Doubts {
    let mut ask: Vec<At> = Vec::new();
    let mut certain = vec![true; map.codes.len()];
    let sizes = (1..=MOST).flat_map(|rows| (1..=MOST).map(move |cols| (rows, cols)));
    for (rows, cols) in sizes {
        let too_large = u16::from(rows).saturating_mul(u16::from(cols)) > 256;
        if too_large || (rows, cols) == (map.rows, map.cols) {
            continue;
        }
        let tells = |at: &At| {
            let (Some(code), Some(other)) = (map.code(*at), unchecked(*at, rows, cols)) else {
                return false;
            };
            if code == 0 && index(*at, rows, cols).is_none() {
                // Firmware that checks would say 0, too.
                return false;
            }
            // What is behind the map is not known. That it is by chance the same key is only likely for the two codes
            // that fill unused layers: nothing, and the layer below.
            let other = map.codes.get(other);
            other.map_or(code > 1, |other| *other != code)
        };
        if ask.iter().any(tells) {
            continue;
        }
        if let Some(at) = map.places().find(tells) {
            ask.push(at);
            continue;
        }
        for ((place, certain), at) in certain.iter_mut().enumerate().zip(map.places()) {
            *certain &= index(at, rows, cols) == Some(place);
        }
    }
    Doubts { ask, certain }
}

#[cfg(test)]
#[expect(
    clippy::arithmetic_side_effects,
    reason = "small numbers of a made-up keyboard"
)]
mod tests {
    use super::*;

    /// Layers of `rows` rows of four keys: other codes in the first, `upper` in the others.
    fn codes(rows: u16, upper: u16) -> Vec<u16> {
        let first = (0..rows * 4).map(|key| key + 4);
        first.chain((0..rows * 8).map(|_| upper)).collect()
    }

    fn map(codes: &[u16]) -> Map<'_> {
        Map {
            rows: 3,
            cols: 4,
            codes,
        }
    }

    #[test]
    fn the_edges_are_asked_for_where_a_zero_says_something() {
        let filled = codes(3, 1);
        assert_eq!(
            edges(map(&filled)),
            Some([
                ([0, 2, 0], 12),
                ([0, 0, 3], 7),
                ([0, 3, 0], 0),
                ([0, 0, 4], 0)
            ])
        );
        // The second layer does nothing, so a 0 below the matrix could be of it.
        assert_eq!(edges(map(&codes(3, 0))), None);
        // One layer.
        assert_eq!(edges(map(&filled[..12])), None);
    }

    #[test]
    fn empty_upper_layers_leave_only_the_first_certain() {
        for upper in [0, 1] {
            let codes = codes(3, upper);
            let certain = doubts(map(&codes)).certain;
            assert!(certain[..12].iter().all(|c| *c), "{upper}");
            assert!(certain[12..].iter().all(|c| !*c), "{upper}");
        }
    }

    #[test]
    fn a_row_that_may_be_of_the_next_layer_is_not_certain() {
        // The third row is as empty as the layers above: there may be two rows.
        let mut codes = codes(3, 1);
        codes[8..12].fill(1);
        let certain = doubts(map(&codes)).certain;
        assert!(certain[..8].iter().all(|c| *c));
        assert!(certain[8..].iter().all(|c| !*c));
    }

    #[test]
    fn different_keys_above_make_all_certain() {
        let mut codes = codes(3, 1);
        // A key for another layer in each.
        codes[12 + 5] = 0x5222;
        codes[24 + 9] = 0x5223;
        let found = doubts(map(&codes));
        assert!(found.certain.iter().all(|c| *c));
        assert!(!found.ask.is_empty() && found.ask.len() < 12);
    }
}
