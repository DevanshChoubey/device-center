//! Typing on an X11 desktop: the `XTest` extension, with the keyboard mapping of the server.
//!
//! derived-doc: `XTestFakeInput` takes 2 for a key press and 3 for a release
//! (<https://www.x.org/releases/X11R7.7/doc/xextproto/xtest.html>); the core mapping of a server with XKB has the levels of
//! a key as group 1 levels 1 and 2, group 2 levels 1 and 2, then group 1 levels 3 and 4, and group 2 levels 3 and 4
//! (<https://www.x.org/releases/X11R7.7/doc/kbproto/xkbproto.html>, 12.4). Read 2026-12-25.

use dc_core::input_keys::KeyStroke;
use dc_core::pointer::{ClickButton, PointerStep, WheelWay};
use kbvm::{Keysym, syms};
use x11rb::connection::Connection as _;
use x11rb::protocol::xkb::{self, ConnectionExt as _};
use x11rb::protocol::xproto::{ConnectionExt as _, ModMask, Window};
use x11rb::protocol::xtest::ConnectionExt as _;
use x11rb::rust_connection::RustConnection;

use super::layout::codes_of;
use super::{Hands, TypeError};
use crate::DesktopError;

const PRESS: u8 = 2;
const RELEASE: u8 = 3;
/// A button is pressed and let go, and the pointer moved: with 1 as the detail, from where it is.
///
/// derived-doc: `XTestFakeInput`, as above, "`MotionNotify`": "detail ... `TRUE` for relative". The numbers are those of the core events
/// (<https://www.x.org/releases/X11R7.7/doc/xproto/x11protocol.html>). Read 2026-12-29.
const BUTTON_PRESS: u8 = 4;
const BUTTON_RELEASE: u8 = 5;
const MOTION: u8 = 6;
const RELATIVE: u8 = 1;
/// X11 numbers a key 8 higher than Linux.
const OFFSET: u16 = 8;

/// The keys of an X server.
pub(super) struct Server {
    connection: RustConnection,
    root: Window,
    mapping: Mapping,
}

/// What the keys mean at the server.
struct Mapping {
    /// The first key of `syms`, and how many each has.
    first: u8,
    each: usize,
    syms: Vec<u32>,
}

/// What one stroke is.
pub(super) enum Pressed {
    /// Keys by their numbers at the server, in the order they are pressed.
    Keys(Vec<u8>),
    /// A button, by the place that has its number. The wheel is buttons, too.
    Button(u8),
    /// A move to the right and down.
    Move(i16, i16),
}

/// The number that programs know a button or a step of the wheel by.
const fn number(step: PointerStep) -> Option<u8> {
    match step {
        PointerStep::Click(ClickButton::Left) => Some(1),
        PointerStep::Click(ClickButton::Middle) => Some(2),
        PointerStep::Click(ClickButton::Right) => Some(3),
        PointerStep::Wheel(WheelWay::Up) => Some(4),
        PointerStep::Wheel(WheelWay::Down) => Some(5),
        PointerStep::Wheel(WheelWay::Left) => Some(6),
        PointerStep::Wheel(WheelWay::Right) => Some(7),
        PointerStep::Move(..) => None,
    }
}

/// The place whose button has `number`: a person can have the left and right one changed. `map` has the number of each place from 1 on.
fn place(map: &[u8], number: u8) -> Option<u8> {
    let at = map.iter().position(|n| *n == number)?;
    u8::try_from(at).ok()?.checked_add(1)
}

fn failed(error: impl std::fmt::Display) -> TypeError {
    DesktopError::Refused(format!("X11: {error}")).into()
}

impl Server {
    pub(super) fn connect() -> Result<Self, TypeError> {
        let (connection, screen) =
            RustConnection::connect(None).map_err(|_| TypeError::NotOffered)?;
        let setup = connection.setup();
        let (first, last) = (setup.min_keycode, setup.max_keycode);
        let screen = setup.roots.get(screen).ok_or(TypeError::NotOffered)?;
        let root = screen.root;
        let version = connection.xtest_get_version(2, 2).map_err(failed)?;
        version.reply().map_err(|_| TypeError::NotOffered)?;
        let extension = connection.xkb_use_extension(1, 0).map_err(failed)?;
        extension.reply().map_err(|_| TypeError::NotOffered)?;
        let count = last.saturating_sub(first).saturating_add(1);
        let mapping = connection
            .get_keyboard_mapping(first, count)
            .map_err(failed)?;
        let mapping = mapping.reply().map_err(failed)?;
        Ok(Self {
            connection,
            root,
            mapping: Mapping {
                first,
                each: mapping.keysyms_per_keycode.into(),
                syms: mapping.keysyms,
            },
        })
    }

    fn state(&self) -> Result<xkb::GetStateReply, TypeError> {
        let device = xkb::ID::USE_CORE_KBD.into();
        let state = self.connection.xkb_get_state(device).map_err(failed)?;
        state.reply().map_err(failed)
    }

    fn fake(&self, kind: u8, key: u8) -> Result<(), TypeError> {
        self.fake_at(kind, key, (0, 0))
    }

    fn fake_at(&self, kind: u8, key: u8, (x, y): (i16, i16)) -> Result<(), TypeError> {
        // A relative move is about no window.
        let root = if kind == MOTION {
            x11rb::NONE
        } else {
            self.root
        };
        let sent = self
            .connection
            .xtest_fake_input(kind, key, 0, root, x, y, 0);
        sent.map_err(failed)?.check().map_err(failed)
    }
}

impl Mapping {
    /// The first key that has `wanted` in one of the places `at`, and which of them.
    fn find(&self, at: &[usize], wanted: &dyn Fn(Keysym) -> bool) -> Option<(u8, usize)> {
        let keys = || self.syms.chunks(self.each.max(1)).zip(self.first..=u8::MAX);
        at.iter().enumerate().find_map(|(way, place)| {
            let has = |syms: &[u32]| syms.get(*place).is_some_and(|s| wanted(Keysym(*s)));
            let (_, code) = keys().find(|(syms, _)| has(syms))?;
            Some((code, way))
        })
    }

    /// The keys for `letter`. Caps Lock turns the two cases of a letter round where one key has both. What it does to another
    /// letter is up to the kind of the key, which this mapping does not say: such a letter is not typed.
    fn letter(&self, letter: char, group: usize, caps: bool) -> Result<Pressed, TypeError> {
        let code = |usage| {
            let codes = codes_of(KeyStroke::new(0, usage).ok_or(TypeError::Layout)?)?;
            let key = codes.key.and_then(at_server).ok_or(TypeError::Layout)?;
            Ok(Pressed::Keys(vec![key]))
        };
        match letter {
            '\n' => return code(0x28),
            '\t' => return code(0x2B),
            _ => {}
        }
        // The core mapping has two groups; in a third nothing is known.
        let places: [usize; 4] = match group {
            0 => [0, 1, 4, 5],
            1 => [2, 3, 6, 7],
            _ => return Err(TypeError::Layout),
        };
        let find = |wanted: &dyn Fn(Keysym) -> bool| self.find(&places, wanted);
        let found = find(&|s| s.char() == Some(letter));
        let (key, way) = found.ok_or(TypeError::Layout)?;
        let turned = caps && letter.is_alphabetic();
        if turned && (way >= 2 || !self.has_both_cases(key, &places)) {
            return Err(TypeError::CapsLock);
        }
        let mut keys = Vec::new();
        if way >= 2 {
            let level3 = find(&|s| s == syms::ISO_Level3_Shift);
            keys.push(level3.ok_or(TypeError::Layout)?.0);
        }
        if (way % 2 == 1) != turned {
            keys.push(find(&|s| s == syms::Shift_L).ok_or(TypeError::Layout)?.0);
        }
        keys.push(key);
        Ok(Pressed::Keys(keys))
    }

    /// Whether the first two levels of `key` are one letter, small and large.
    fn has_both_cases(&self, key: u8, places: &[usize; 4]) -> bool {
        let at = usize::from(key.saturating_sub(self.first));
        let syms = self.syms.chunks(self.each.max(1)).nth(at);
        let level = |n: usize| Some(Keysym(*syms?.get(*places.get(n)?)?));
        level(0).zip(level(1)).is_some_and(|(small, large)| {
            small != large && small.to_uppercase() == large && large.to_lowercase() == small
        })
    }
}

fn at_server(code: u16) -> Option<u8> {
    u8::try_from(code.checked_add(OFFSET)?).ok()
}

impl Hands for Server {
    type Stroke = Pressed;

    fn letters(&mut self, text: &str) -> Result<Vec<Pressed>, TypeError> {
        let state = self.state()?;
        let group = usize::from(u8::from(state.group));
        let caps = u16::from(state.locked_mods) & u16::from(ModMask::LOCK) != 0;
        let letters = text.chars();
        letters
            .map(|c| self.mapping.letter(c, group, caps))
            .collect()
    }

    fn key(&mut self, key: KeyStroke) -> Result<Pressed, TypeError> {
        let codes = codes_of(key)?;
        let all = codes.held.into_iter().chain(codes.key).map(at_server);
        all.collect::<Option<_>>()
            .map(Pressed::Keys)
            .ok_or(TypeError::Layout)
    }

    fn pointer(&mut self, step: PointerStep) -> Result<Pressed, TypeError> {
        if let PointerStep::Move(right, down) = step {
            return Ok(Pressed::Move(right, down));
        }
        let map = self.connection.get_pointer_mapping().map_err(failed)?;
        let map = map.reply().map_err(failed)?.map;
        let place = number(step).and_then(|n| place(&map, n));
        place.map(Pressed::Button).ok_or(TypeError::NotOffered)
    }

    fn held(&mut self) -> Result<bool, TypeError> {
        let watched = ModMask::SHIFT | ModMask::CONTROL | ModMask::M1 | ModMask::M4 | ModMask::M5;
        let base = u16::from(self.state()?.base_mods);
        Ok(base & u16::from(watched) != 0)
    }

    fn down(&mut self, stroke: &Pressed) -> Result<(), TypeError> {
        match stroke {
            Pressed::Keys(keys) => keys.iter().try_for_each(|k| self.fake(PRESS, *k)),
            Pressed::Button(place) => self.fake(BUTTON_PRESS, *place),
            Pressed::Move(right, down) => self.fake_at(MOTION, RELATIVE, (*right, *down)),
        }
    }

    fn up(&mut self, stroke: &Pressed) -> Result<(), TypeError> {
        match stroke {
            Pressed::Keys(keys) => {
                // Every one, also when one of them fails.
                let all = keys.iter().rev().map(|k| self.fake(RELEASE, *k));
                all.fold(Ok(()), Result::and)
            }
            Pressed::Button(place) => self.fake(BUTTON_RELEASE, *place),
            Pressed::Move(..) => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Three keys of a French keyboard and one of a German one, from number 11 on, then Shift and `AltGr`. Each has group 1
    /// levels 1 and 2, nothing in group 2, then group 1 levels 3 and 4.
    ///
    /// observed: xkeyboard-config of Ubuntu 26.10, symbols/fr "basic" (AE02, AE10, AD01) and symbols/de "basic" (AE11),
    /// 2026-12-25; `NoSymbol` (0) where there is none, and 0x0AC3 is `oneeighth`.
    fn mapping() -> Mapping {
        let sym = |c: char| syms_of(c);
        let rows = [
            [sym('é'), sym('2'), sym('~'), 0x0AC3],
            [sym('à'), sym('0'), sym('@'), sym('°')],
            [sym('a'), sym('A'), sym('æ'), sym('Æ')],
            [sym('ß'), sym('?'), sym('\\'), sym('¿')],
            [syms::Shift_L.0, 0, 0, 0],
            [syms::ISO_Level3_Shift.0, 0, 0, 0],
        ];
        let rows = rows.map(|[one, two, three, four]| [one, two, 0, 0, three, four]);
        Mapping {
            first: 11,
            each: 6,
            syms: rows.concat(),
        }
    }

    /// Latin-1 letters have their own numbers.
    fn syms_of(c: char) -> u32 {
        u32::from(c)
    }

    fn typed(letter: char, caps: bool) -> Result<Vec<u8>, TypeError> {
        mapping().letter(letter, 0, caps).map(|p| match p {
            Pressed::Keys(keys) => keys,
            Pressed::Button(_) | Pressed::Move(..) => Vec::new(),
        })
    }

    #[test]
    fn a_button_is_the_one_that_programs_know_by_its_number() {
        let left = number(PointerStep::Click(ClickButton::Left)).unwrap();
        let right = number(PointerStep::Click(ClickButton::Right)).unwrap();
        // As it comes, and for a left hand.
        for (map, places) in [
            ([1, 2, 3, 4, 5, 6, 7], (1, 3)),
            ([3, 2, 1, 4, 5, 6, 7], (3, 1)),
        ] {
            assert_eq!(place(&map, left), Some(places.0));
            assert_eq!(place(&map, right), Some(places.1));
            let down = number(PointerStep::Wheel(WheelWay::Down)).unwrap();
            assert_eq!(place(&map, down), Some(5));
        }
        // A mouse whose wheel does not tilt.
        let tilt = number(PointerStep::Wheel(WheelWay::Left)).unwrap();
        assert_eq!(place(&[1, 2, 3, 4, 5], tilt), None);
    }

    #[test]
    fn without_caps_lock_every_letter_has_its_key() {
        for (letter, keys) in [
            ('é', vec![11]),
            ('2', vec![15, 11]),
            ('a', vec![13]),
            ('A', vec![15, 13]),
            ('@', vec![16, 12]),
            ('æ', vec![16, 13]),
            ('ß', vec![14]),
        ] {
            assert_eq!(typed(letter, false), Ok(keys), "{letter}");
        }
        assert_eq!(typed('ñ', false), Err(TypeError::Layout));
    }

    /// Caps Lock turns only the keys round that have both cases of a letter. For the others Shift gave a digit.
    #[test]
    fn with_caps_lock_only_what_is_certain_is_typed() {
        assert_eq!(typed('a', true), Ok(vec![15, 13]));
        assert_eq!(typed('A', true), Ok(vec![13]));
        assert_eq!(typed('2', true), Ok(vec![15, 11]));
        assert_eq!(typed('@', true), Ok(vec![16, 12]));
        for letter in ['é', 'à', 'ß', 'æ', 'Æ'] {
            assert_eq!(typed(letter, true), Err(TypeError::CapsLock), "{letter}");
        }
        assert_eq!(typed('ñ', true), Err(TypeError::Layout));
    }
}
