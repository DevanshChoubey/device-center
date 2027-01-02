//! A profile as it lies in the memory of a mouse: one sector, byte for byte.
//!
//! Layout, facts only (`docs/research/input/logitech.md`, "Stored profiles"): from the start, the milliseconds between
//! reports, the step of resolution to begin with, the one of the DPI shift button, five resolutions (low byte first,
//! 0 for none); from 32 on, sixteen buttons of four bytes, then the same for while G-Shift is held; a CRC in the last
//! two bytes. Format 7 has the same things in other places ([`Map`]), and more to a resolution. Nothing else is read here
//! but the lights (`glow`), and nothing else is ever changed.

use dc_core::input::LiftOff;
use dc_core::input_keys::{
    ComputerKey, KeyAction, KeyChange, KeyPosition, KeyStroke, MediaKey, MouseButton,
    MouseFunction, OtherAction,
};

use super::line::word;
use super::wire::{LEVELS, PROFILES};
use crate::input::keys::{Layout, RawKey};

/// Where a format keeps what is read and changed here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Map {
    /// Which resolution is used first, and which one while a button for it is held.
    first: usize,
    shift: usize,
    /// The resolutions, and how many bytes one has. All before them are the rates and these two.
    dpi: usize,
    stage: usize,
    /// The buttons, those of the second layer, and how many of these there are at most.
    buttons: usize,
    held: usize,
    most_held: u8,
}

const CLASSIC: Map = Map {
    first: 1,
    shift: 2,
    dpi: 3,
    stage: 2,
    buttons: 32,
    held: 96,
    most_held: 16,
};
/// Format 7: a rate for the receiver and one for the cable, and a resolution has two axes and a lift-off distance.
const WIDE: Map = Map {
    first: 2,
    shift: 3,
    dpi: 4,
    stage: 5,
    buttons: 48,
    held: 112,
    most_held: 12,
};
/// The format with the map [`WIDE`].
pub(super) const WIDE_FORMAT: u8 = 7;

/// How many buttons there are at most, and how many bytes one has.
pub(super) const PLACES: u8 = 16;
const BYTES: usize = 4;
/// The layer that is always there, and the one while G-Shift is held.
pub(super) const NORMAL: u8 = 0;
pub(super) const HELD: u8 = 1;

/// What one button does.
pub(super) type Binding = [u8; BYTES];

const LEFT: Binding = [0x80, 1, 0, 1];
const RIGHT: Binding = [0x80, 1, 0, 2];
/// A click counts on these buttons: left, right, wheel, back and forward. Further ones can be anywhere on a mouse.
const CLICKS: u8 = 5;
pub(super) const OFF: Binding = [0xFF; BYTES];

/// What the memory of a mouse is like, as it says itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Shape {
    pub(super) format: u8,
    pub(super) buttons: u8,
    pub(super) profiles: u8,
    /// How many sectors there are, the list and the profiles among them. 0 in the shape of a copy.
    pub(super) sectors: u8,
    pub(super) size: u16,
    /// It says that a button can hold the second layer, and that one can hold another resolution. A copy does not say.
    pub(super) layers: bool,
    pub(super) shifts: bool,
}

/// Which formats two separate sources describe with this layout, each with the length its sectors were seen with.
const FORMATS: [(u8, u16); 7] = [
    (1, 256),
    (2, 256),
    (3, 255),
    (4, 255),
    (5, 255),
    (WIDE_FORMAT, 255),
    (10, 255),
];

impl Shape {
    /// The answer to what the memory is like. `None` when no two sources say how such a memory is written.
    pub(super) fn of(says: &[u8]) -> Option<Self> {
        // Memory, profile format, macro format, profiles, factory profiles, buttons, sectors, their length.
        let &[1, format, 1, profiles, _, buttons, sectors, _, _, can, ..] = says else {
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
            sectors,
            size,
            layers: can & 0x03 == 2,
            shifts: can & 0x0C == 8,
        })
    }

    /// The shape of a copy.
    pub(super) fn of_copy(layout: Layout) -> Option<Self> {
        let Layout::Logitech {
            format,
            size,
            buttons,
            ..
        } = layout
        else {
            return None;
        };
        let known = FORMATS.contains(&(format, size)) && (1..=PLACES).contains(&buttons);
        known.then_some(Self {
            format,
            buttons,
            profiles: PROFILES,
            sectors: 0,
            size,
            layers: false,
            shifts: false,
        })
    }

    pub(super) fn is_wide(self) -> bool {
        self.format == WIDE_FORMAT
    }

    fn map(self) -> Map {
        if self.is_wide() { WIDE } else { CLASSIC }
    }

    /// How many bytes of [`rates`] are one.
    pub(super) fn rates(self) -> usize {
        if self.is_wide() { 2 } else { 1 }
    }

    /// Where the rates and the resolutions end, which go back with a copy.
    pub(super) fn settings(self) -> usize {
        let Map { dpi, stage, .. } = self.map();
        usize::from(LEVELS)
            .saturating_mul(stage)
            .saturating_add(dpi)
    }

    /// The resolutions in the sector, each with all of its bytes.
    fn stages(self, sector: &[u8]) -> impl Iterator<Item = &[u8]> {
        let Map { dpi, stage, .. } = self.map();
        let all = sector.get(dpi..).unwrap_or_default();
        all.chunks_exact(stage).take(LEVELS.into())
    }

    /// The resolutions in use, in order. `None` when there is a gap between them, or one is not the same for both axes.
    pub(super) fn resolutions(self, sector: &[u8]) -> Option<Vec<u16>> {
        let axis = |stage: &[u8], at| {
            let bytes = stage.get(at..)?.first_chunk::<2>()?;
            Some(u16::from_le_bytes(*bytes))
        };
        let none = |v: &u16| *v == 0 || *v == u16::MAX;
        let mut used = Vec::new();
        let mut ended = false;
        for stage in self.stages(sector) {
            let x = axis(stage, 0)?;
            if none(&x) {
                ended = true;
            } else if ended || (self.is_wide() && axis(stage, 2) != Some(x)) {
                return None;
            } else {
                used.push(x);
            }
        }
        (!used.is_empty()).then_some(used)
    }

    /// Sets the resolutions, one to five. The steps the mouse begins with and shifts to stay, unless they are gone: then
    /// they are the last one. One that is new gets the lift-off distance of the first.
    pub(super) fn set_resolutions(self, sector: &mut [u8], new: &[u16]) {
        let Some(last) = new.len().checked_sub(1).and_then(|l| u8::try_from(l).ok()) else {
            return;
        };
        let map = self.map();
        for at in [map.first, map.shift] {
            // Another number is none of them.
            if let Some(step) = sector.get_mut(at).filter(|s| **s < LEVELS) {
                *step = (*step).min(last);
            }
        }
        let height = self.stages(sector).next().and_then(|s| s.get(4)).copied();
        let had = self.resolutions(sector).map_or(0, |r| r.len());
        let places = sector.get_mut(map.dpi..).unwrap_or_default();
        let places = places.chunks_exact_mut(map.stage).take(LEVELS.into());
        let values = new.iter().copied().chain(std::iter::repeat(0));
        for (index, (place, value)) in places.zip(values).enumerate() {
            for axis in place.as_chunks_mut::<2>().0 {
                *axis = value.to_le_bytes();
            }
            if let (Some(at), Some(height)) = (place.get_mut(4), height)
                && index >= had
                && value != 0
            {
                *at = height;
            }
        }
    }

    /// Which of the resolutions is used first, from 0; `None` for one that is not there.
    pub(super) fn first(self, sector: &[u8]) -> Option<u8> {
        self.step(sector, self.map().first)
    }

    /// Which one is used while a button for it is held.
    pub(super) fn shift(self, sector: &[u8]) -> Option<u8> {
        self.step(sector, self.map().shift)
    }

    fn step(self, sector: &[u8], at: usize) -> Option<u8> {
        let steps = self.resolutions(sector)?.len();
        let step = sector.get(at).copied();
        step.filter(|s| usize::from(*s) < steps)
    }

    pub(super) fn set_first(self, sector: &mut [u8], step: u8) {
        put(sector, self.map().first, step);
    }

    pub(super) fn set_shift(self, sector: &mut [u8], step: u8) {
        put(sector, self.map().shift, step);
    }

    /// The lift-off distance, when it is the same for all resolutions in use.
    pub(super) fn lift_off(self, sector: &[u8]) -> Option<LiftOff> {
        let used = self.resolutions(sector)?.len();
        let mut all = self.stages(sector).take(used).map(|s| s.get(4).copied());
        let one = all.next()??;
        let height = match one {
            1 => LiftOff::Low,
            2 => LiftOff::Medium,
            3 => LiftOff::High,
            _ => return None,
        };
        all.all(|h| h == Some(one)).then_some(height)
    }

    pub(super) fn set_lift_off(self, sector: &mut [u8], height: LiftOff) {
        let Map { dpi, stage, .. } = self.map();
        let used = self.resolutions(sector).map_or(0, |r| r.len());
        let height = match height {
            LiftOff::Low => 1,
            LiftOff::Medium => 2,
            LiftOff::High => 3,
            // These have no scale, and none is offered.
            LiftOff::Height(_) => return,
        };
        let stages = sector.get_mut(dpi..).unwrap_or_default();
        for place in stages.chunks_exact_mut(stage).take(used) {
            put(place, 4, height);
        }
    }

    fn place(self, layer: u8, position: u8) -> Option<std::ops::Range<usize>> {
        let map = self.map();
        let (start, most) = match layer {
            NORMAL => (map.buttons, PLACES),
            HELD => (map.held, map.most_held),
            _ => return None,
        };
        let index = position.checked_sub(1).filter(|i| *i < most)?;
        let start = usize::from(index).checked_mul(BYTES)?.checked_add(start)?;
        Some(start..start.checked_add(BYTES)?)
    }

    pub(super) fn binding(self, sector: &[u8], layer: u8, position: u8) -> Option<Binding> {
        let place = self.place(layer, position)?;
        sector.get(place)?.first_chunk().copied()
    }

    pub(super) fn set_binding(self, sector: &mut [u8], layer: u8, position: u8, new: Binding) {
        if let Some(bytes) = self.place(layer, position).and_then(|p| sector.get_mut(p)) {
            bytes.copy_from_slice(&new);
        }
    }

    /// Whether a button does the left click.
    pub(super) fn has_left(self, sector: &[u8]) -> bool {
        (1..=self.buttons.min(CLICKS)).any(|b| self.binding(sector, NORMAL, b) == Some(LEFT))
    }

    /// Whether a button does the right click.
    pub(super) fn has_right(self, sector: &[u8]) -> bool {
        (1..=self.buttons.min(CLICKS)).any(|b| self.binding(sector, NORMAL, b) == Some(RIGHT))
    }

    /// Every button in both layers.
    pub(super) fn keys(self, sector: &[u8]) -> Vec<RawKey> {
        let layer = |layer| (1..=self.buttons).map(move |position| (layer, position));
        let places = layer(NORMAL).chain(layer(HELD));
        places
            .filter_map(|(layer, position)| {
                let [a, b, c, d] = self.binding(sector, layer, position)?;
                Some(RawKey {
                    layer,
                    position,
                    block: [a, b, c, d, 0, 0, 0],
                })
            })
            .collect()
    }
}

fn put(bytes: &mut [u8], at: usize, value: u8) {
    if let Some(byte) = bytes.get_mut(at) {
        *byte = value;
    }
}

/// CRC-16 with the polynomial 1021, begun at FFFF. A whole byte at a time: every look at a mouse checks thousands of them.
fn crc(bytes: &[u8]) -> u16 {
    bytes.iter().fold(0xFFFF, |crc: u16, byte| {
        let top = (crc >> 8) ^ u16::from(*byte);
        let top = top ^ (top >> 4);
        (crc << 8) ^ (top << 12) ^ (top << 5) ^ top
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

/// The bytes of the rate: milliseconds between reports; in format 7 the number of a rate, for the receiver and for the
/// cable.
pub(super) fn rates(sector: &[u8]) -> [u8; 2] {
    sector.first_chunk().copied().unwrap_or_default()
}

/// Sets the first of them, or the second.
pub(super) fn set_rate(sector: &mut [u8], second: bool, rate: u8) {
    put(sector, usize::from(second), rate);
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

/// The bytes that ask for `function`; `None` for one these mice do not have. The last two say nothing.
fn special(function: MouseFunction) -> Option<Binding> {
    let number = match function {
        MouseFunction::ScrollLeft => 0x01,
        MouseFunction::ScrollRight => 0x02,
        MouseFunction::DpiUp => 0x03,
        MouseFunction::DpiDown => 0x04,
        MouseFunction::DpiNext => 0x05,
        MouseFunction::DpiShift => 0x07,
        MouseFunction::ProfileNext => 0x0A,
        MouseFunction::LayerHeld => 0x0B,
        // As a media key.
        MouseFunction::Computer(key) => {
            let [high, low] = key.usage()?.to_be_bytes();
            return Some([0x80, 3, high, low]);
        }
        MouseFunction::DpiHeld(_) | MouseFunction::Layers(_) | MouseFunction::ProfilePrevious => {
            return None;
        }
    };
    Some([0x90, number, 0, 0])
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
        KeyChange::Function(function) => special(function)?,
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
            let media = MediaKey::from_usage(usage).map(KeyAction::Media);
            let computer = || {
                let key = ComputerKey::from_usage(usage)?;
                Some(KeyAction::Function(MouseFunction::Computer(key)))
            };
            media.or_else(computer).unwrap_or(unknown)
        }
        // The last two bytes of these say nothing.
        [0x90, 0x01, ..] => KeyAction::Function(MouseFunction::ScrollLeft),
        [0x90, 0x02, ..] => KeyAction::Function(MouseFunction::ScrollRight),
        [0x90, 0x03, ..] => KeyAction::Function(MouseFunction::DpiUp),
        [0x90, 0x04, ..] => KeyAction::Function(MouseFunction::DpiDown),
        [0x90, 0x05, ..] => KeyAction::Function(MouseFunction::DpiNext),
        [0x90, 0x06, ..] => KeyAction::Other(OtherAction::Dpi),
        [0x90, 0x07, ..] => KeyAction::Function(MouseFunction::DpiShift),
        [0x90, 0x0A, ..] => KeyAction::Function(MouseFunction::ProfileNext),
        [0x90, 0x08 | 0x09 | 0x0D, ..] => KeyAction::Other(OtherAction::Profile),
        [0x90, 0x0B, ..] => KeyAction::Function(MouseFunction::LayerHeld),
        [0x90, 0x10, ..] => KeyAction::Mouse(MouseButton::WheelDown),
        [0x90, 0x11, ..] => KeyAction::Mouse(MouseButton::WheelUp),
        [0, ..] => KeyAction::Other(OtherAction::Macro),
        _ => unknown,
    }
}

/// What the place is called on the mouse that calls itself `name`.
pub(super) fn place_name(name: &str, layer: u8, position: u8) -> String {
    let button = button_name(name, position);
    if layer == NORMAL {
        button
    } else {
        format!("Layer 2, {button}")
    }
}

/// How the place of a button is called outside.
pub(super) fn position(key: &RawKey) -> KeyPosition {
    KeyPosition::in_layer(key.layer, key.position)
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
    // derived-upstream: elberacasa/omalogi d722f076, docs/hardware-tests.md lines 499 to 522 (G502 LIGHTSPEED, with the
    // maker's quick-start guide), and Blue-Sky-Bandit/mousey 19c6dbe4, STATUS.md lines 346 to 353 (G502 HERO: each button
    // typed a letter of its own).
    const G502: [&str; 11] = [
        "Left button",
        "Right button",
        "Wheel click",
        "Back button",
        "Forward button",
        "DPI shift button",
        "DPI down button",
        "DPI up button",
        "Button below the wheel",
        "Wheel tilt right",
        "Wheel tilt left",
    ];
    let name = name.strip_prefix("Logitech ").unwrap_or(name);
    let known: &[&str] = if name.starts_with("G502 X") {
        &G502_X
    } else if name.starts_with("G502 HERO") || name.starts_with("G502 LIGHTSPEED") {
        &G502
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

    /// What the memory of a G502 X LIGHTSPEED is like, by its report; the profile above has the same layout.
    pub(in crate::input::logitech) fn shape() -> Shape {
        Shape::of(&[1, 3, 1, 5, 2, 0x0B, 0x10, 0, 0xFF, 0x0A, 4]).unwrap()
    }

    /// The same as it is defined, a bit at a time.
    fn by_bits(bytes: &[u8]) -> u16 {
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

    #[test]
    fn the_crc_of_every_byte_after_every_kind_of_byte_is_that_of_the_definition() {
        for (first, second) in (0..=255_u8).flat_map(|a| (0..=255_u8).map(move |b| (a, b))) {
            let bytes = [first, second, first ^ 0x5A];
            assert_eq!(crc(&bytes), by_bits(&bytes), "{bytes:02X?}");
        }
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
        assert_eq!(
            shape().resolutions(&after),
            Some(vec![800, 1200, 1600, 2400, 3200])
        );
        shape().set_resolutions(&mut after, &[800, 1200, 1600, 2450, 3200]);
        seal(&mut after);
        assert_eq!(differ(&after), [9, 253, 254]);
        let mut after = before.clone();
        shape().set_resolutions(&mut after, &[800, 1200]);
        // The step it begins with was the third.
        assert_eq!((after[1], after[2]), (1, 0));
        assert_eq!(shape().resolutions(&after), Some(vec![800, 1200]));
        let mut after = before.clone();
        shape().set_binding(&mut after, 0, 5, [0x80, 2, 1, 6]);
        assert_eq!(differ(&after), [48, 49, 50, 51]);
        let mut gap = before.clone();
        gap[5..7].fill(0);
        assert_eq!(shape().resolutions(&gap), None);
    }

    #[test]
    fn the_buttons_are_the_ones_of_the_factory() {
        let sector = profile();
        let does = |p| decode(shape().binding(&sector, 0, p).unwrap());
        assert_eq!(does(1), KeyAction::Mouse(MouseButton::Left));
        assert_eq!(does(6), KeyAction::Mouse(MouseButton::Forward));
        assert_eq!(does(5), KeyAction::Function(MouseFunction::DpiShift));
        assert_eq!(does(8), KeyAction::Function(MouseFunction::ScrollRight));
        assert!(shape().has_left(&sector));
        assert_eq!(shape().keys(&sector).len(), 22);
        assert_eq!(shape().binding(&sector, 0, 17), None);
        assert_eq!(shape().binding(&sector, 0, 0), None);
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
            // derived-upstream: elberacasa/omalogi d722f076, docs/hardware-tests.md lines 397 to 421 (written to a G502 X
            // and read back), with the numbers of pwr-Solaar/Solaar e7304c4c, lib/logitech_receiver/hidpp20.py lines
            // 1419 to 1437.
            (
                KeyChange::Function(MouseFunction::ScrollLeft),
                [0x90, 1, 0, 0],
            ),
            (
                KeyChange::Function(MouseFunction::ScrollRight),
                [0x90, 2, 0, 0],
            ),
            (KeyChange::Function(MouseFunction::DpiUp), [0x90, 3, 0, 0]),
            (KeyChange::Function(MouseFunction::DpiDown), [0x90, 4, 0, 0]),
            (KeyChange::Function(MouseFunction::DpiNext), [0x90, 5, 0, 0]),
            (
                KeyChange::Function(MouseFunction::DpiShift),
                [0x90, 7, 0, 0],
            ),
            (
                KeyChange::Function(MouseFunction::ProfileNext),
                [0x90, 0x0A, 0, 0],
            ),
            (
                KeyChange::Function(MouseFunction::LayerHeld),
                [0x90, 0x0B, 0, 0],
            ),
        ] {
            assert_eq!(encode(change), Some(bytes));
            let action = match change {
                KeyChange::Off => KeyAction::Off,
                KeyChange::Key(k) => KeyAction::Key(k),
                KeyChange::Media(k) => KeyAction::Media(k),
                KeyChange::Mouse(b) => KeyAction::Mouse(b),
                KeyChange::Function(f) => KeyAction::Function(f),
                KeyChange::Original => continue,
            };
            assert_eq!(decode(bytes), action);
        }
        assert_eq!(encode(KeyChange::Original), None);
        let held = KeyChange::Function(MouseFunction::DpiHeld(400));
        assert_eq!(encode(held), None);
        // The mouse of omalogi's lines 22 to 39 has another end, which says nothing.
        let held = KeyAction::Function(MouseFunction::LayerHeld);
        assert_eq!(decode([0x90, 0x0B, 0xFF, 0]), held);
        assert!(is_macro([0, 6, 0, 0]) && !is_macro(OFF));
    }
}
