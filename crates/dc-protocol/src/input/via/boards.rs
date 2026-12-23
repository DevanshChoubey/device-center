//! How many rows and columns a VIA keyboard has, and which places have a key.
//!
//! The protocol does not tell. The numbers are those of the-via/keyboards 9a9b0e35 (GPL-3.0), read 2026-12-23 and
//! taken as facts: USB ids, rows, columns, places. `scripts/via-boards.py` made `boards.txt`. USB ids are not unique,
//! so the keyboard is asked whether the size fits before anything is changed (`keymap`).

/// A line for each: vendor and product id, rows, columns, and four places in each hexadecimal digit, the first in the
/// lowest bit.
static BOARDS: &str = include_str!("boards.txt");

/// The matrix of a keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Board {
    pub(super) rows: u8,
    pub(super) cols: u8,
    used: &'static str,
}

impl Board {
    /// Whether some variant of its layout has a key at this place, counted along the rows.
    pub(super) fn has(&self, place: usize) -> bool {
        let digit = self.used.chars().nth(place / 4);
        let four = digit.and_then(|d| d.to_digit(16)).unwrap_or(0);
        [1, 2, 4, 8]
            .get(place % 4)
            .is_some_and(|bit| four & bit != 0)
    }
}

/// The keyboard with these USB ids.
pub(super) fn find((vendor, product): (u16, u16)) -> Option<Board> {
    let ids = format!("{vendor:04x} {product:04x} ");
    let line = BOARDS.lines().find_map(|line| line.strip_prefix(&ids))?;
    let mut parts = line.split(' ');
    Some(Board {
        rows: parts.next()?.parse().ok()?,
        cols: parts.next()?.parse().ok()?,
        used: parts.next()?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_line_is_a_board_of_its_own() {
        let mut last = "";
        for line in BOARDS.lines() {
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
            assert_eq!(board.used.len(), places.div_ceil(4), "{line}");
            assert!((0..places).any(|p| board.has(p)), "{line}");
            assert!((places..places + 8).all(|p| !board.has(p)), "{line}");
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
