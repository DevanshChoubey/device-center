//! How many rows and columns a VIA keyboard has, and which places have a key.
//!
//! The protocol does not tell. The numbers are those of the-via/keyboards 9a9b0e35 (GPL-3.0), read 2026-12-23 and
//! taken as facts: USB ids, rows, columns, places. `scripts/via-boards.py` made `boards.txt`. USB ids are not unique,
//! so the keyboard is asked whether the size fits before anything is changed (`keymap`).

use std::collections::BTreeSet;

/// Lines with a # say where it comes from. A line for each keyboard: vendor and product id, rows, columns, and four places in each hexadecimal digit, the first in the
/// lowest bit.
static BOARDS: &str = include_str!("boards.txt");

/// The matrix of a keyboard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Board {
    pub(super) rows: u8,
    pub(super) cols: u8,
    /// The places that have a key in some variant of its layout, counted along the rows.
    pub(super) used: BTreeSet<usize>,
}

impl Board {
    /// Whether there is a key at this place.
    pub(super) fn has(&self, place: usize) -> bool {
        self.used.contains(&place)
    }
}

/// The keyboard with these USB ids.
pub(super) fn find((vendor, product): (u16, u16)) -> Option<Board> {
    let ids = format!("{vendor:04x} {product:04x} ");
    let line = BOARDS.lines().find_map(|line| line.strip_prefix(&ids))?;
    let mut parts = line.split(' ');
    let (rows, cols) = (parts.next()?.parse().ok()?, parts.next()?.parse().ok()?);
    let digits = parts.next()?.chars().filter_map(|c| c.to_digit(16));
    let bits = digits.flat_map(|digit| [1, 2, 4, 8].map(|bit| digit & bit != 0));
    let used = bits
        .enumerate()
        .filter_map(|(place, key)| key.then_some(place));
    Some(Board {
        rows,
        cols,
        used: used.collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_line_is_a_board_of_its_own() {
        let mut last = "";
        for line in BOARDS.lines().filter(|l| !l.starts_with('#')) {
            let (ids, _) = line.split_at(9);
            assert!(last < ids, "{line}");
            last = ids;
            let id = |at: usize| u16::from_str_radix(&ids[at..at + 4], 16).unwrap();
            let board = find((id(0), id(5))).unwrap();
            let places = usize::from(board.rows) * usize::from(board.cols);
            assert!(
                places <= 256 && board.rows <= 32 && board.cols <= 32,
                "{line}"
            );
            let digits = line.rsplit(' ').next().unwrap();
            assert_eq!(digits.len(), places.div_ceil(4), "{line}");
            assert!(!board.used.is_empty() && board.used.iter().all(|p| *p < places));
        }
    }

    #[test]
    fn two_sizes_are_those_other_programs_found() {
        // derived-upstream: puppe1990/keychron-control 068ecf25, `src-tauri/src/protocol.rs` L98-L116, for a K3 Pro;
        // daefron-cmd/DOIO-KB03-01-editor 5d17c418, `core.py` L8-L22, for a KB03, whose five places all have a key.
        let k3 = find((0x3434, 0x0230)).unwrap();
        assert_eq!((k3.rows, k3.cols), (6, 16));
        let kb03 = find((0xD010, 0x0301)).unwrap();
        assert_eq!((kb03.rows, kb03.cols), (1, 5));
        assert!((0..5).all(|p| kb03.has(p)));
        assert_eq!(find((0x3434, 0xFFFF)), None);
    }
}
