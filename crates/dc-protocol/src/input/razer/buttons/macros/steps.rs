//! A macro in the bytes of the mouse, and the bytes of a button that plays one.
//!
//! Layout, facts only (`docs/research/stored-macros.md`, "Razer" and "Three facts asked for later"): `01 key` is down,
//! `02 key` is up, and the modifiers are keys like the others, E0 to E7. `08` is the state of all buttons of the mouse after
//! the step. `11 ms` and `12 ms(2)` wait. Everything else a macro could hold is not written: only one source in the document
//! stands behind media keys and the wheel, and the maker's own program takes a middle click away again.

use dc_core::input_keys::MouseButton;
use dc_core::macros::{HOLD_MS, Macro, MacroPlay, MacroPress, MacroStep};

use super::super::{Block, Kind, of_layout};
use crate::input::keys::Layout;
use crate::input::macros::{MacroCopy, NotStored, Place, Takes};

const DOWN: u8 = 0x01;
const UP: u8 = 0x02;
const BUTTONS: u8 = 0x08;
const WAIT: u8 = 0x11;
const LONG_WAIT: u8 = 0x12;
/// The first of the eight modifiers, in the order of their bits.
const MODIFIERS: u8 = 0xE0;

/// The most bytes of a macro: of a longer one the mouse fails the last part.
pub(super) const MOST_BYTES: usize = 4093;

/// What a macro of these mice can press beside keys and the four buttons.
pub(super) const TAKES: Takes = Takes {
    middle: false,
    wheel: false,
    media: false,
};

const NO_MIDDLE: &str =
    "a macro of this mouse cannot hold a middle click: the maker's own program does not store one";
const NO_WHEEL: &str =
    "a macro of this mouse cannot turn the wheel here: no two sources say how that is stored";
const NO_MEDIA: &str =
    "a macro of this mouse cannot press media keys here: no two sources say how that is stored";

fn wait(out: &mut Vec<u8>, ms: u16) {
    match (ms, u8::try_from(ms)) {
        (0, _) => {}
        (_, Ok(short)) => out.extend([WAIT, short]),
        (_, Err(_)) => {
            out.push(LONG_WAIT);
            out.extend(ms.to_be_bytes());
        }
    }
}

/// The bit of a button in the state of all of them.
fn bit(button: MouseButton) -> Result<u8, NotStored> {
    match button {
        MouseButton::Left => Ok(0x01),
        MouseButton::Right => Ok(0x02),
        MouseButton::Back => Ok(0x08),
        MouseButton::Forward => Ok(0x10),
        MouseButton::Middle => Err(NotStored::NotPossible(NO_MIDDLE)),
        MouseButton::WheelUp | MouseButton::WheelDown => Err(NotStored::NotPossible(NO_WHEEL)),
    }
}

/// The steps in bytes, each key or button held for `hold` milliseconds.
pub(super) fn with_hold(steps: &[MacroStep], hold: u16) -> Result<Vec<u8>, NotStored> {
    let mut out = Vec::new();
    for step in steps {
        match step.press {
            MacroPress::Key(key) => {
                let modifiers = (0_u8..8).filter(|bit| key.modifiers() & (1 << bit) != 0);
                let modifiers = modifiers.map(|bit| MODIFIERS | bit);
                let all: Vec<u8> = modifiers
                    .chain(Some(key.usage()).filter(|u| *u != 0))
                    .collect();
                out.extend(all.iter().flat_map(|usage| [DOWN, *usage]));
                wait(&mut out, hold);
                out.extend(all.iter().rev().flat_map(|usage| [UP, *usage]));
            }
            MacroPress::Mouse(button) => {
                out.extend([BUTTONS, bit(button)?]);
                wait(&mut out, hold);
                out.extend([BUTTONS, 0]);
            }
            MacroPress::Media(_) => return Err(NotStored::NotPossible(NO_MEDIA)),
        }
        wait(&mut out, step.wait_ms);
    }
    Ok(out)
}

/// Whether a part of these bytes is only zeros. A part that was never written can read as zeros, so that its loss would not
/// be seen; and such a part can be the one that lets a click go.
fn has_empty_part(bytes: &[u8]) -> bool {
    bytes
        .chunks(super::proof::PART)
        .any(|part| part.iter().all(|b| *b == 0))
}

/// The steps of a macro in the bytes of the mouse. How often it is played is said by its button.
pub(in crate::input) fn encode(new: &Macro) -> Result<Vec<u8>, NotStored> {
    let mut bytes = with_hold(new.steps(), HOLD_MS)?;
    if has_empty_part(&bytes) {
        // Only the last part can be, with the end of its last step.
        wait(&mut bytes, 1);
    }
    Ok(bytes)
}

/// Whether these bytes are only steps that are written here, and nothing is left down at their end.
fn lets_go(bytes: &[u8]) -> bool {
    let mut down: Vec<u8> = Vec::new();
    let mut buttons = 0;
    let mut rest = bytes;
    loop {
        rest = match rest {
            [] => return down.is_empty() && buttons == 0,
            [DOWN, usage, after @ ..] if !down.contains(usage) => {
                down.push(*usage);
                after
            }
            [UP, usage, after @ ..] if down.contains(usage) => {
                down.retain(|d| d != usage);
                after
            }
            [BUTTONS, state, after @ ..] => {
                buttons = *state;
                after
            }
            [WAIT, _, after @ ..] | [LONG_WAIT, _, _, after @ ..] => after,
            _ => return false,
        };
    }
}

/// Whether these bytes can be a macro of ours with this number, on a mouse with that layout.
pub(in crate::input) fn is_whole(layout: Layout, number: u16, bytes: &[u8]) -> bool {
    let mouse = of_layout(layout).is_some_and(|m| m.kind == Kind::Mouse);
    mouse
        && number != 0
        && (1..=MOST_BYTES).contains(&bytes.len())
        && lets_go(bytes)
        && !has_empty_part(bytes)
}

/// The bytes of a button that plays the macro of `copy`: so many times, or while it is held.
///
/// Sources: Renari/naga-synapse 75329d1f, PROTOCOL.md lines 110 and 111; MatthewSaintBull/freenapse 29577169, src/config.rs
/// lines 1529 to 1531.
pub(in crate::input::razer) fn block(copy: &MacroCopy) -> Option<Block> {
    let Place::Number(number) = copy.place() else {
        return None;
    };
    let [high, low] = number.to_be_bytes();
    Some(match copy.made_of().play() {
        MacroPlay::Times(times) => [3, 3, high, low, times, 0, 0],
        MacroPlay::WhileHeld => [4, 2, high, low, 0, 0, 0],
    })
}

/// The number of the macro a button with these bytes plays, in any of the four ways.
pub(in crate::input) fn played(block: Block) -> Option<u16> {
    match block {
        [3..=5 | 0x0F, _, high, low, ..] => Some(u16::from_be_bytes([high, low])),
        _ => None,
    }
}
