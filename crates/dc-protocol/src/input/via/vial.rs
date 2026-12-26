//! What a Vial keyboard says of itself: its rows, its columns, and which places have a key.
//!
//! Vial is VIA with more commands, all of which start with FE. Three of them only ask: which version it has, how long its
//! definition is, and for each part of that. Their answers do not repeat the question, so they are only asked of a
//! keyboard with version 9 that is not in the list of boards, and an answer is checked for what it must be. A part that
//! is lost or comes twice shows when the whole is unpacked, which has a checksum.
//!
//! The definition is JSON in an xz file. Sources: vial-kb/vial-gui aef8222a, `keyboard_comm.py` L122-L150 and L165-L175;
//! bskaplou/vitaly e851da22, `src/protocol.rs` L331-L385, tried on a silakka54 and a Corne v4; rmk a7f3bf40,
//! `rmk/src/host/via/vial.rs` L24-L51.

use std::collections::BTreeSet;
use std::io::Read as _;

use lzma_rust2::{Lzma2Reader, XzReader};
use serde_json::Value;

use super::MESSAGE;
use super::boards::Board;

/// The version whose keyboards were seen to tell their definition.
const VERSION: u32 = 6;
/// The longest definition that is read. Those of real keyboards have some hundreds of bytes.
pub(super) const MOST_PACKED: u16 = 0x4000;
/// And when it is unpacked.
const MOST_PLAIN: u64 = 0x8_0000;
/// The largest dictionary, as xz writes it: 16 MiB. That is memory the unpacking takes, whatever the file holds. The
/// keyboards' own tools ask for 8.
const DICTIONARY: u8 = 24;

/// A question of Vial.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Part {
    /// Which version it has.
    Id,
    /// How long the definition is.
    Size,
    /// The part of the definition with this number.
    Definition(u16),
}

fn number(message: &[u8]) -> Option<u32> {
    message.first_chunk().map(|n| u32::from_le_bytes(*n))
}

/// Whether the answer to [`Part::Id`] is of a version that is known.
pub(super) fn is_known(answer: &[u8]) -> bool {
    number(answer) == Some(VERSION)
}

/// The length of the definition, when it is one that is read.
pub(super) fn size(answer: &[u8]) -> Option<u16> {
    let size = u16::try_from(number(answer)?).ok()?;
    (1..=MOST_PACKED).contains(&size).then_some(size)
}

/// How many parts a definition of this length has.
pub(super) fn parts(size: u16) -> u16 {
    u16::try_from(usize::from(size).div_ceil(MESSAGE)).unwrap_or(0)
}

/// Unpacks an xz file with one block and a checksum. It takes no more memory than the limits above, whatever the
/// keyboard sends.
fn unpack(packed: &[u8]) -> Option<Vec<u8>> {
    // The file starts with 12 bytes: a mark, and the kind of the checksum, which is 0 without one. The block says in its
    // first byte how long its head is and in its third which filter it has (21: LZMA2, with one byte that is the size of
    // the dictionary).
    let &[
        0xFD,
        b'7',
        b'z',
        b'X',
        b'Z',
        0,
        0,
        check,
        _,
        _,
        _,
        _,
        head,
        0,
        0x21,
        1,
        dictionary,
    ] = packed.first_chunk::<17>()?
    else {
        return None;
    };
    let check = match check {
        1 => 4,
        4 => 8,
        10 => 32,
        _ => return None,
    };
    if dictionary > DICTIONARY {
        return None;
    }
    let bits = u32::from(dictionary);
    let size = (2 | (bits & 1)).checked_shl((bits / 2).checked_add(11)?)?;
    let start = usize::from(head)
        .checked_add(1)?
        .checked_mul(4)?
        .checked_add(12)?;
    let mut rest = packed.get(start..)?;
    let mut plain = Vec::new();
    let mut reader = Lzma2Reader::new(&mut rest, size, None).take(MOST_PLAIN);
    reader.read_to_end(&mut plain).ok()?;
    if u64::try_from(plain.len()).ok()? >= MOST_PLAIN {
        return None;
    }
    // After the block, filled up to four bytes, and its checksum comes the index, which starts with 0. Another block
    // would start with something else, and could ask for a dictionary of 4 GiB.
    let block = packed.len().checked_sub(rest.len())?;
    let index = block.checked_next_multiple_of(4)?.checked_add(check)?;
    if packed.get(index) != Some(&0) {
        return None;
    }
    // Again, now with the checksum.
    let mut checked = Vec::new();
    let mut reader = XzReader::new(packed, false).take(MOST_PLAIN);
    reader.read_to_end(&mut checked).ok()?;
    (checked == plain).then_some(plain)
}

/// The row and column on a key of the layout. The turns of a knob look the same and have an "e" as their tenth label.
fn place(labels: &str) -> Option<(u8, u8)> {
    let mut labels = labels.split('\n');
    let (row, col) = labels.next()?.split_once(',')?;
    if labels.nth(8) == Some("e") {
        return None;
    }
    Some((row.trim().parse().ok()?, col.trim().parse().ok()?))
}

/// The matrix from a packed definition; `None` when it is not whole or does not make sense.
pub(super) fn board(packed: &[u8]) -> Option<Board> {
    let definition: Value = serde_json::from_slice(&unpack(packed)?).ok()?;
    let size = |name| {
        let size = definition.get("matrix")?.get(name)?.as_u64()?;
        u8::try_from(size).ok()
    };
    let (rows, cols) = (size("rows")?, size("cols")?);
    let keymap = definition.get("layouts")?.get("keymap")?.as_array()?;
    let cells = keymap.iter().filter_map(Value::as_array).flatten();
    let mut used = BTreeSet::new();
    for (row, col) in cells.filter_map(Value::as_str).filter_map(place) {
        if row >= rows || col >= cols {
            return None;
        }
        let before = usize::from(row).checked_mul(usize::from(cols))?;
        used.insert(before.checked_add(usize::from(col))?);
    }
    (!used.is_empty()).then_some(Board { rows, cols, used })
}

/// A part of the keyboard that can be built in more than one way, such as one long key or two short ones there. It only tells
/// programs which drawing fits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Choice {
    /// What the maker calls it.
    pub label: String,
    /// The names of its options; empty for one that is only on or off.
    pub options: Vec<String>,
    /// Where its number is in the four bytes, from the lowest bit.
    pub shift: u32,
    /// How many bits it has.
    pub bits: u32,
}

impl Choice {
    fn mask(&self) -> Option<u32> {
        1_u32.checked_shl(self.bits)?.checked_sub(1)
    }

    /// Its number in `all`.
    pub(super) fn of(&self, all: u32) -> Option<u32> {
        Some(all.checked_shr(self.shift)? & self.mask()?)
    }

    /// `all` with `number` for this one, and every other bit as it was.
    pub(super) fn with(&self, all: u32, number: u32) -> Option<u32> {
        let mask = self.mask()?;
        let most = u32::try_from(self.options.len().max(2)).ok()?;
        let fits = number <= mask && number < most;
        let (mask, number) = (
            mask.checked_shl(self.shift)?,
            number.checked_shl(self.shift)?,
        );
        fits.then_some((all & !mask) | number)
    }
}

/// How many knobs a packed definition has, and its [`Choice`]s.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct More {
    pub knobs: u8,
    pub choices: Vec<Choice>,
}

/// The most knobs and choices that are believed.
const MOST_MORE: usize = 16;

/// The knob on a key of the layout: its number, and the way it is turned.
fn knob(labels: &str) -> Option<u8> {
    let mut labels = labels.split('\n');
    let (knob, way) = labels.next()?.split_once(',')?;
    let is_knob = labels.nth(8) == Some("e") && matches!(way.trim(), "0" | "1");
    knob.trim().parse().ok().filter(|_| is_knob)
}

fn choices(labels: &[Value]) -> Option<Vec<Choice>> {
    let mut all = Vec::new();
    let mut shift = 0_u32;
    // The last one has the lowest bits (vial-gui, `layout_editor.py` L147-L166).
    for label in labels.iter().rev() {
        let texts: Vec<String> = match label {
            Value::String(text) => vec![text.clone()],
            Value::Array(texts) => {
                let texts = texts.iter().map(|t| t.as_str().map(str::to_owned));
                texts.collect::<Option<_>>()?
            }
            Value::Null | Value::Bool(_) | Value::Number(_) | Value::Object(_) => return None,
        };
        let (label, options) = texts.split_first()?;
        let bits = if options.is_empty() {
            1
        } else {
            let last = u32::try_from(options.len().checked_sub(1)?).ok()?;
            u32::BITS.checked_sub(last.leading_zeros())?
        };
        all.push(Choice {
            label: label.clone(),
            options: options.to_vec(),
            shift,
            bits,
        });
        shift = shift.checked_add(bits)?;
    }
    all.reverse();
    (shift <= u32::BITS && all.len() <= MOST_MORE).then_some(all)
}

/// What a packed definition says besides the matrix; `None` when it is not whole.
pub(super) fn more(packed: &[u8]) -> Option<More> {
    let definition: Value = serde_json::from_slice(&unpack(packed)?).ok()?;
    let layouts = definition.get("layouts")?;
    let keymap = layouts.get("keymap")?.as_array()?;
    let cells = keymap.iter().filter_map(Value::as_array).flatten();
    let knobs = cells.filter_map(Value::as_str).filter_map(knob);
    let knobs = knobs.max().map_or(0, |last| last.saturating_add(1));
    let labels = layouts.get("labels").and_then(Value::as_array);
    Some(More {
        knobs: if usize::from(knobs) <= MOST_MORE {
            knobs
        } else {
            0
        },
        // One that is not understood would move the others.
        choices: labels.and_then(|l| choices(l)).unwrap_or_default(),
    })
}

#[cfg(test)]
pub(super) mod tests;
