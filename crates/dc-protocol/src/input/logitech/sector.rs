//! A profile as it lies in the memory of a mouse: one sector, byte for byte.
//!
//! Layout, facts only (`docs/research/input/logitech.md`, "Stored profiles"): from the start, the milliseconds between
//! reports, the step of resolution to begin with, the one of the DPI shift button, five resolutions (low byte first,
//! 0 for none); from 32 on, sixteen buttons of four bytes, then the same for while G-Shift is held; a CRC in the last
//! two bytes. Nothing else is read here, and nothing else is ever changed.

use dc_core::input_keys::{KeyAction, KeyChange, KeyStroke, MediaKey, MouseButton, OtherAction};

use super::line::{first, word};
use super::wire::{LEVELS, PROFILES};
use crate::input::keys::RawKey;

/// Where the resolutions are, and where they end. Before them are the rate and which of them is used first.
const DPI: usize = 3;
pub(super) const SETTINGS: usize = 13;
/// Where the buttons are, how many have room, and how many bytes one has.
const BUTTONS: usize = 32;
const PLACES: usize = 16;
const BYTES: usize = 4;
/// The layer that is always there, and the one while G-Shift is held.
const NORMAL: u8 = 0;
const SHIFTED: u8 = 1;

/// What one button does.
pub(super) type Binding = [u8; BYTES];

const LEFT: Binding = [0x80, 1, 0, 1];
const OFF: Binding = [0xFF; BYTES];

/// What the memory of a mouse is like, as it says itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Shape {
    pub(super) format: u8,
    pub(super) buttons: u8,
    pub(super) profiles: u8,
    pub(super) size: u16,
}

/// Which formats two separate sources describe with this layout, each with the length its sectors were seen with.
const FORMATS: [(u8, u16); 6] = [(1, 256), (2, 256), (3, 255), (4, 255), (5, 255), (10, 255)];

impl Shape {
    /// The answer to what the memory is like. `None` when no two sources say how such a memory is written.
    pub(super) fn of(says: &[u8]) -> Option<Self> {
        // Memory, profile format, macro format, profiles, factory profiles, buttons, sectors, their length.
        let &[1, format, 1, profiles, _, buttons, sectors, ..] = says else {
            return None;
        };
        let size = word(says, 7);
        let known = FORMATS.contains(&(format, size))
            && (1..=PROFILES).contains(&profiles)
            && sectors > profiles
            && (1..=16).contains(&buttons);
        known.then_some(Self {
            format,
            buttons,
            profiles,
            size,
        })
    }

    pub(super) fn is_known(format: u8, size: u16, buttons: u8) -> bool {
        FORMATS.contains(&(format, size)) && (1..=16).contains(&buttons)
    }
}

/// CRC-16 with the polynomial 1021, begun at FFFF.
fn crc(bytes: &[u8]) -> u16 {
    bytes.iter().fold(0xFFFF, |crc, byte| {
        (0..8).fold(crc ^ (u16::from(*byte) << 8), |crc: u16, _| {
            let next = crc << 1;
            if crc & 0x8000 == 0 {
                next
            } else {
                next ^ 0x1021
            }
        })
    })
}

/// Whether the CRC in the last two bytes is that of the others.
pub(super) fn is_whole(sector: &[u8]) -> bool {
    sector
        .split_last_chunk::<2>()
        .is_some_and(|(body, kept)| !body.is_empty() && crc(body).to_be_bytes() == *kept)
}

/// Puts the CRC in the last two bytes.
pub(super) fn seal(sector: &mut [u8]) {
    if let Some((body, kept)) = sector.split_last_chunk_mut::<2>() {
        *kept = crc(body).to_be_bytes();
    }
}

/// Whether the list of profiles was never written: the mouse then uses the ones of its factory.
pub(super) fn is_blank(list: &[u8]) -> bool {
    let start = list.get(..4);
    start == Some(&[0xFF; 4]) || start == Some(&[0; 4])
}

/// The profiles that are switched on, by the list of a mouse with `profiles` of them; `None` when it names one that
/// is not there.
pub(super) fn switched_on(list: &[u8], profiles: u8) -> Option<Vec<u8>> {
    let mut on = Vec::new();
    for entry in list.as_chunks::<4>().0 {
        match *entry {
            [0xFF, 0xFF, _, _] => break,
            [0, number, enabled, _] if (1..=profiles).contains(&number) => {
                if enabled == 1 && !on.contains(&number) {
                    on.push(number);
                }
            }
            _ => return None,
        }
    }
    Some(on)
}

/// Milliseconds between reports.
pub(super) fn interval(sector: &[u8]) -> u8 {
    first(sector)
}

pub(super) fn set_interval(sector: &mut [u8], ms: u8) {
    if let Some(at) = sector.first_mut() {
        *at = ms;
    }
}

/// The resolutions in use, in order. `None` when there is a gap between them.
pub(super) fn resolutions(sector: &[u8]) -> Option<Vec<u16>> {
    let all = sector.get(DPI..)?.as_chunks::<2>().0;
    let all: Vec<u16> = all
        .iter()
        .take(LEVELS.into())
        .map(|b| u16::from_le_bytes(*b))
        .collect();
    let none = |v: &u16| *v == 0 || *v == u16::MAX;
    let used: Vec<u16> = all.iter().copied().take_while(|v| !none(v)).collect();
    let rest = all.get(used.len()..)?;
    (!used.is_empty() && rest.iter().all(none)).then_some(used)
}

/// Sets the resolutions, one to five. The steps the mouse begins with and shifts to stay, unless they are gone: then
/// they are the last one.
pub(super) fn set_resolutions(sector: &mut [u8], new: &[u16]) {
    let Some(last) = new.len().checked_sub(1).and_then(|l| u8::try_from(l).ok()) else {
        return;
    };
    for step in sector.iter_mut().skip(1).take(2) {
        // Another number is none of them.
        if *step < LEVELS {
            *step = (*step).min(last);
        }
    }
    let values = new.iter().copied().chain(std::iter::repeat(0));
    let places = sector.get_mut(DPI..).map(|s| s.as_chunks_mut::<2>().0);
    for (place, value) in places.into_iter().flatten().take(LEVELS.into()).zip(values) {
        *place = value.to_le_bytes();
    }
}

fn place(layer: u8, position: u8) -> Option<std::ops::Range<usize>> {
    let index = usize::from(position)
        .checked_sub(1)
        .filter(|i| *i < PLACES)?;
    let index = usize::from(layer).checked_mul(PLACES)?.checked_add(index)?;
    let start = index.checked_mul(BYTES)?.checked_add(BUTTONS)?;
    Some(start..start.checked_add(BYTES)?)
}

pub(super) fn binding(sector: &[u8], layer: u8, position: u8) -> Option<Binding> {
    sector.get(place(layer, position)?)?.first_chunk().copied()
}

pub(super) fn set_binding(sector: &mut [u8], layer: u8, position: u8, new: Binding) {
    if let Some(bytes) = place(layer, position).and_then(|p| sector.get_mut(p)) {
        bytes.copy_from_slice(&new);
    }
}

/// Whether a button does the left click.
pub(super) fn has_left(sector: &[u8], buttons: u8) -> bool {
    (1..=buttons).any(|b| binding(sector, NORMAL, b) == Some(LEFT))
}

/// Every button in both layers.
pub(super) fn keys(sector: &[u8], buttons: u8) -> Vec<RawKey> {
    let layer = |layer| (1..=buttons).map(move |position| (layer, position));
    let places = layer(NORMAL).chain(layer(SHIFTED));
    places
        .filter_map(|(layer, position)| {
            let [a, b, c, d] = binding(sector, layer, position)?;
            Some(RawKey {
                layer,
                position,
                block: [a, b, c, d, 0, 0, 0],
            })
        })
        .collect()
}

/// Whether it plays a macro. That is in another part of the memory, which is not kept here.
pub(super) fn is_macro(binding: Binding) -> bool {
    let [kind, ..] = binding;
    kind == 0
}

fn mask(button: MouseButton) -> Option<u8> {
    Some(match button {
        MouseButton::Left => 0x01,
        MouseButton::Right => 0x02,
        MouseButton::Middle => 0x04,
        MouseButton::Back => 0x08,
        MouseButton::Forward => 0x10,
        MouseButton::WheelUp | MouseButton::WheelDown => return None,
    })
}

/// The bytes that ask for `change`; `None` for the original, which is in the copy.
pub(super) fn encode(change: KeyChange) -> Option<Binding> {
    Some(match change {
        KeyChange::Off => OFF,
        KeyChange::Mouse(MouseButton::WheelDown) => [0x90, 0x10, 0, 0],
        KeyChange::Mouse(MouseButton::WheelUp) => [0x90, 0x11, 0, 0],
        KeyChange::Mouse(button) => [0x80, 1, 0, mask(button)?],
        KeyChange::Key(key) => [0x80, 2, key.modifiers(), key.usage()],
        KeyChange::Media(key) => {
            let [high, low] = key.usage().to_be_bytes();
            [0x80, 3, high, low]
        }
        KeyChange::Original => return None,
    })
}

/// What the bytes mean.
pub(super) fn decode(binding: Binding) -> KeyAction {
    let unknown = KeyAction::Other(OtherAction::Unknown);
    match binding {
        OFF => KeyAction::Off,
        [0x80, 1, 0, bits] => {
            let mut all = [
                MouseButton::Left,
                MouseButton::Right,
                MouseButton::Middle,
                MouseButton::Back,
                MouseButton::Forward,
            ]
            .into_iter();
            all.find(|b| mask(*b) == Some(bits))
                .map_or(unknown, KeyAction::Mouse)
        }
        [0x80, 2, modifiers, usage] => {
            KeyStroke::new(modifiers, usage).map_or(unknown, KeyAction::Key)
        }
        [0x80, 3, high, low] => {
            let usage = u16::from_be_bytes([high, low]);
            MediaKey::from_usage(usage).map_or(unknown, KeyAction::Media)
        }
        // The last two bytes of these say nothing.
        [0x90, 0x01 | 0x02, ..] => KeyAction::Other(OtherAction::Tilt),
        [0x90, 0x03..=0x07, ..] => KeyAction::Other(OtherAction::Dpi),
        [0x90, 0x08..=0x0A | 0x0D, ..] => KeyAction::Other(OtherAction::Profile),
        [0x90, 0x0B, ..] => KeyAction::Other(OtherAction::Layer),
        [0x90, 0x10, ..] => KeyAction::Mouse(MouseButton::WheelDown),
        [0x90, 0x11, ..] => KeyAction::Mouse(MouseButton::WheelUp),
        [0, ..] => KeyAction::Other(OtherAction::Macro),
        _ => unknown,
    }
}

/// What the button at `position` is called on the mouse that calls itself `name`.
pub(super) fn button_name(name: &str, position: u8) -> String {
    // derived-upstream: the factory profile of the mouse, which names each button by what it does
    // (docs/research/input/logitech.md, "Stored profiles").
    const G502_X: [&str; 11] = [
        "Left button",
        "Right button",
        "Wheel click",
        "Back button",
        "DPI shift button",
        "Forward button",
        "Wheel tilt left",
        "Wheel tilt right",
        "Profile button",
        "DPI up button",
        "DPI down button",
    ];
    let known: &[&str] = if name.starts_with("G502 X") {
        &G502_X
    } else {
        G502_X.get(..2).unwrap_or_default()
    };
    let index = usize::from(position).checked_sub(1);
    let known = index.and_then(|i| known.get(i));
    known.map_or_else(|| format!("Button {position}"), |n| (*n).to_owned())
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// derived-upstream: hex-dump/perihub b1e940cd, `tests/fixtures/transcripts/logitech-g502-x-plus-receiver.json`,
    /// what a G502 X PLUS answered for its first profile (format 5).
    pub(in crate::input::logitech) fn profile() -> Vec<u8> {
        let mut sector = vec![0xFF; 255];
        let start = [1, 2, 0, 0x20, 3, 0xB0, 4, 0x40, 6, 0x60, 9, 0x80, 0x0C];
        sector.splice(..13, start);
        sector[17] = 0;
        sector.splice(28..32, [0x3C, 0, 0x2C, 1]);
        let buttons: [Binding; 11] = [
            [0x80, 1, 0, 1],
            [0x80, 1, 0, 2],
            [0x80, 1, 0, 4],
            [0x80, 1, 0, 8],
            [0x90, 7, 0, 0],
            [0x80, 1, 0, 0x10],
            [0x90, 1, 0, 0],
            [0x90, 2, 0, 0],
            [0x90, 0x0A, 0, 0],
            [0x90, 3, 0, 0],
            [0x90, 4, 0, 0],
        ];
        sector.splice(32..76, buttons.concat());
        sector.splice(
            208..253,
            [
                0x0F, 0, 0, 0, 0, 0, 0, 0, 0x64, 0, 0, 0x0F, 0, 0, 0, 0, 0, 0, 0, 0x64, 0, 0, 0x10,
                0, 0, 0, 0, 0, 0, 0, 0x64, 0, 0, 0x10, 0, 0, 0, 0, 0, 0, 0, 0x64, 0, 0, 3,
            ],
        );
        seal(&mut sector);
        sector
    }

    /// The same source: its list of profiles.
    pub(in crate::input::logitech) fn list() -> Vec<u8> {
        let mut list = vec![0xFF; 255];
        list.splice(
            ..20,
            [
                0, 1, 1, 0xFF, 0, 2, 1, 0xFF, 0, 3, 0, 0xFF, 0, 4, 0, 0xFF, 0, 5, 0, 0xFF,
            ],
        );
        seal(&mut list);
        list
    }

    #[test]
    fn the_checksum_is_the_one_of_a_real_mouse() {
        assert_eq!(crc(b"123456789"), 0x29B1);
        assert_eq!(profile().split_last_chunk::<2>().unwrap().1, &[0x94, 0xFB]);
        assert_eq!(list().split_last_chunk::<2>().unwrap().1, &[0x82, 0x32]);
        let mut broken = profile();
        broken[40] ^= 1;
        assert!(is_whole(&profile()) && !is_whole(&broken));
        assert!(!is_whole(&[]) && !is_whole(&[0xFF, 0xFF]));
    }

    #[test]
    fn a_memory_no_two_sources_describe_is_not_known() {
        // The G502 X LIGHTSPEED, by its report.
        let real = [1, 3, 1, 5, 2, 0x0B, 0x10, 0, 0xFF, 0x0A, 4];
        let shape = Shape::of(&real).unwrap();
        assert_eq!((shape.format, shape.buttons, shape.size), (3, 11, 255));
        for (at, other) in [
            (0, 2),
            (1, 6),
            (1, 7),
            (1, 9),
            (2, 2),
            (3, 0),
            (3, 6),
            (5, 17),
            (6, 5),
            (8, 0),
            (8, 254),
        ] {
            let mut says = real;
            says[at] = other;
            assert_eq!(Shape::of(&says), None, "{at}: {other}");
        }
    }

    #[test]
    fn the_list_says_which_profiles_are_on() {
        assert_eq!(switched_on(&list(), 5), Some(vec![1, 2]));
        assert_eq!(switched_on(&list(), 4), None);
        assert!(is_blank(&[0xFF; 16]) && is_blank(&[0; 16]) && !is_blank(&list()));
    }

    #[test]
    fn only_the_bytes_of_a_change_and_the_checksum_change() {
        let before = profile();
        let differ = |after: &[u8]| -> Vec<usize> {
            let pairs = before.iter().zip(after).enumerate();
            pairs.filter(|(_, (a, b))| a != b).map(|(i, _)| i).collect()
        };
        let mut after = before.clone();
        assert_eq!(resolutions(&after), Some(vec![800, 1200, 1600, 2400, 3200]));
        set_resolutions(&mut after, &[800, 1200, 1600, 2450, 3200]);
        seal(&mut after);
        assert_eq!(differ(&after), [9, 253, 254]);
        let mut after = before.clone();
        set_resolutions(&mut after, &[800, 1200]);
        // The step it begins with was the third.
        assert_eq!((after[1], after[2]), (1, 0));
        assert_eq!(resolutions(&after), Some(vec![800, 1200]));
        let mut after = before.clone();
        set_binding(&mut after, 0, 5, [0x80, 2, 1, 6]);
        assert_eq!(differ(&after), [48, 49, 50, 51]);
        let mut gap = before.clone();
        gap[5..7].fill(0);
        assert_eq!(resolutions(&gap), None);
    }

    #[test]
    fn the_buttons_are_the_ones_of_the_factory() {
        let sector = profile();
        let does = |p| decode(binding(&sector, 0, p).unwrap());
        assert_eq!(does(1), KeyAction::Mouse(MouseButton::Left));
        assert_eq!(does(6), KeyAction::Mouse(MouseButton::Forward));
        assert_eq!(does(5), KeyAction::Other(OtherAction::Dpi));
        assert_eq!(does(8), KeyAction::Other(OtherAction::Tilt));
        assert!(has_left(&sector, 11));
        assert_eq!(keys(&sector, 11).len(), 22);
        assert_eq!(binding(&sector, 0, 17), None);
        assert_eq!(binding(&sector, 0, 0), None);
        assert_eq!(button_name("G502 X PLUS", 5), "DPI shift button");
        assert_eq!(button_name("G502", 5), "Button 5");
    }

    #[test]
    fn every_change_is_what_it_is_read_as() {
        let key = KeyStroke::new(1, 6).unwrap();
        for (change, bytes) in [
            (KeyChange::Off, [0xFF; 4]),
            (KeyChange::Key(key), [0x80, 2, 1, 6]),
            (KeyChange::Media(MediaKey::Mute), [0x80, 3, 0, 0xE2]),
            (KeyChange::Mouse(MouseButton::Forward), [0x80, 1, 0, 0x10]),
            (KeyChange::Mouse(MouseButton::WheelUp), [0x90, 0x11, 0, 0]),
            (KeyChange::Mouse(MouseButton::WheelDown), [0x90, 0x10, 0, 0]),
        ] {
            assert_eq!(encode(change), Some(bytes));
            let action = match change {
                KeyChange::Off => KeyAction::Off,
                KeyChange::Key(k) => KeyAction::Key(k),
                KeyChange::Media(k) => KeyAction::Media(k),
                KeyChange::Mouse(b) => KeyAction::Mouse(b),
                KeyChange::Original => continue,
            };
            assert_eq!(decode(bytes), action);
        }
        assert_eq!(encode(KeyChange::Original), None);
        assert!(is_macro([0, 6, 0, 0]) && !is_macro(OFF));
    }
}
