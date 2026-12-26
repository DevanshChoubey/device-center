//! The keyboard layout in use, as the compositor or the X server hands it over: which key, with what held, types a letter,
//! and what the desktop calls a key.

use dc_core::input_keys::KeyStroke;
use kbvm::lookup::LookupTable;
use kbvm::xkb::Context;
use kbvm::xkb::diagnostic::{Diagnostic, DiagnosticHandler};
use kbvm::{GroupIndex, Keycode, Keysym, ModifierMask, syms};

use super::TypeError;

/// The most bytes of a layout: those of today have about 70,000.
pub(crate) const MAX_LAYOUT: usize = 4 * 1024 * 1024;

/// Linux's own numbers of the keys (`input-event-codes.h`), by their numbers on the USB keyboard page from 04 on.
///
/// derived-upstream: torvalds/linux v6.12, drivers/hid/hid-input.c lines 27 to 44 (`hid_keyboard`), 2026-12-25.
#[rustfmt::skip]
const CODES: [u8; 98] = [
    30, 48, 46, 32, 18, 33, 34, 35, 23, 36, 37, 38, 50, 49, 24, 25, 16, 19, 31, 20, 22, 47, 17, 45, 21, 44,
    2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 28, 1, 14, 15, 57, 12, 13, 26, 27, 43, 43, 39, 40, 41, 51, 52, 53, 58,
    59, 60, 61, 62, 63, 64, 65, 66, 67, 68, 87, 88, 99, 70, 119, 110, 102, 104, 111, 107, 109, 106, 105, 108, 103,
    69, 98, 55, 74, 78, 96, 79, 80, 81, 75, 76, 77, 71, 72, 73, 82, 83, 86, 127,
];
/// Left Ctrl, Shift, Alt and Win, then the right ones.
const HELD: [u16; 8] = [29, 42, 56, 125, 97, 54, 100, 126];
/// F13, after which come the others up to F24.
const CODE_F13: u16 = 183;
const ENTER: u16 = 28;
const TAB: u16 = 15;
const LEFT_SHIFT: u16 = 42;

/// Keys by their numbers in Linux: what is held, in the order it is pressed, and the key.
#[derive(Clone, PartialEq, Eq)]
pub(super) struct Codes {
    pub(super) held: Vec<u16>,
    pub(super) key: Option<u16>,
}

/// The number of a key in Linux; `None` when it has none.
pub(crate) fn code_of(usage: u8) -> Option<u16> {
    match usage {
        0x68..=0x73 => u16::from(usage.checked_sub(0x68)?).checked_add(CODE_F13),
        _ => CODES
            .get(usize::from(usage.checked_sub(0x04)?))
            .map(|c| u16::from(*c)),
    }
}

/// The place of a key does not depend on the layout.
pub(super) fn codes_of(key: KeyStroke) -> Result<Codes, TypeError> {
    let bits = HELD.iter().enumerate();
    let held = bits.filter(|(bit, _)| key.modifiers() & 1_u8.rotate_left(low(*bit)) != 0);
    let pressed = match key.usage() {
        0 => None,
        usage => Some(code_of(usage).ok_or(TypeError::Layout)?),
    };
    Ok(Codes {
        held: held.map(|(_, code)| *code).collect(),
        key: pressed,
    })
}

fn low(bit: usize) -> u32 {
    u32::try_from(bit).unwrap_or(0)
}

/// Diagnostics of a layout are not for us, and never for the log.
struct Quiet;

impl DiagnosticHandler for Quiet {
    fn filter(&self, _: kbvm::xkb::diagnostic::DiagnosticKind, _: bool) -> bool {
        false
    }

    fn handle(&mut self, _: Diagnostic) {}
}

/// A layout.
pub(crate) struct Layout {
    table: LookupTable,
    /// The numbers of its keys.
    codes: Vec<u16>,
}

/// What is switched on in the keyboard now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Now {
    /// The layout in use, of those the person has.
    pub(crate) group: u32,
    /// Caps Lock and the like.
    pub(crate) locked: u32,
}

impl Layout {
    /// Reads what the compositor handed over. `None` when it is no layout.
    pub(crate) fn read(text: &[u8]) -> Option<Self> {
        let text = text.strip_suffix(b"\0").unwrap_or(text);
        if text.len() > MAX_LAYOUT {
            return None;
        }
        let mut builder = Context::builder();
        builder.clear();
        builder.enable_default_includes(false);
        builder.enable_environment(false);
        let keymap = builder.build().keymap_from_bytes(Quiet, None, text).ok()?;
        let codes = keymap.keys().filter_map(|k| {
            let code = k.keycode().to_evdev();
            u16::try_from(code).ok().filter(|c| *c < 0x300)
        });
        let mut codes: Vec<u16> = codes.collect();
        // The usual keys first: some layouts have a letter a second time on a key that keyboards lack.
        codes.sort_unstable();
        Some(Self {
            codes,
            table: keymap.to_builder().build_lookup_table(),
        })
    }

    fn sym(&self, code: u16, group: u32, mods: ModifierMask) -> Option<Keysym> {
        let code = Keycode::from_evdev(code.into());
        let looked = self.table.lookup(GroupIndex(group), mods, code);
        let mut syms = looked.with_ctrl_transform(false).into_iter();
        let first = syms.next().map(|s| s.keysym());
        first.filter(|_| syms.next().is_none())
    }

    /// The key that is held for the third level (`AltGr`).
    fn third(&self, group: u32) -> Option<u16> {
        let is = |c: &u16| self.sym(*c, group, ModifierMask::NONE) == Some(syms::ISO_Level3_Shift);
        // The key right of the space bar, when it does it.
        Some(100)
            .filter(is)
            .or_else(|| self.codes.iter().copied().find(|c| is(c)))
    }

    /// The keys that type `letter`; `None` when the layout in use has none for it.
    pub(super) fn letter(&self, letter: char, now: Now) -> Option<Codes> {
        let plain = |key| Codes {
            held: Vec::new(),
            key: Some(key),
        };
        match letter {
            '\n' => return Some(plain(ENTER)),
            '\t' => return Some(plain(TAB)),
            _ => {}
        }
        let locked = ModifierMask(now.locked);
        let third = self.third(now.group);
        let shift = (ModifierMask::SHIFT, vec![LEFT_SHIFT]);
        let mut ways = vec![(ModifierMask::NONE, Vec::new()), shift];
        if let Some(third) = third {
            ways.push((ModifierMask::MOD5, vec![third]));
            ways.push((
                ModifierMask::MOD5 | ModifierMask::SHIFT,
                vec![third, LEFT_SHIFT],
            ));
        }
        ways.into_iter().find_map(|(mods, held)| {
            let types = |c: &&u16| {
                let sym = self.sym(**c, now.group, mods | locked);
                sym.and_then(Keysym::char) == Some(letter)
            };
            let key = self.codes.iter().find(types)?;
            Some(Codes {
                held,
                key: Some(*key),
            })
        })
    }

    /// What the desktop calls the key with this number, for its shortcuts: F14 is `XF86Launch5` in the usual layouts.
    pub(crate) fn name(&self, code: u16) -> Option<String> {
        let sym = self.sym(code, 0, ModifierMask::NONE)?;
        sym.name().map(str::to_owned)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// derived-upstream: written here in the form of xkeyboard-config 2.48 (`symbols/us`, `symbols/de`, `symbols/inet`),
    /// with the few keys the tests need, 2026-12-25. Two groups: US, then German.
    pub(crate) const TWO: &str = r#"xkb_keymap {
xkb_keycodes "k" { minimum = 8; maximum = 255;
 <RTRN> = 36; <LFSH> = 50; <AD01> = 24; <AD03> = 26; <AD06> = 29; <AE02> = 11; <AE01> = 10; <RALT> = 108; <FK14> = 192; <FK19> = 197; };
xkb_types "t" { virtual_modifiers LevelThree;
 type "ONE_LEVEL" { modifiers = none; level_name[1] = "Any"; };
 type "TWO_LEVEL" { modifiers = Shift; map[Shift] = 2; level_name[1] = "Base"; level_name[2] = "Shift"; };
 type "ALPHABETIC" { modifiers = Shift+Lock; map[Shift] = 2; map[Lock] = 2; level_name[1] = "Base"; level_name[2] = "Caps"; };
 type "FOUR_LEVEL" { modifiers = Shift+LevelThree; map[Shift] = 2; map[LevelThree] = 3; map[Shift+LevelThree] = 4;
  level_name[1] = "Base"; level_name[2] = "Shift"; level_name[3] = "Alt Base"; level_name[4] = "Shift Alt"; }; };
xkb_compat "c" { virtual_modifiers LevelThree;
 interpret ISO_Level3_Shift+AnyOf(all) { virtualModifier = LevelThree; useModMapMods = level1; action = SetMods(modifiers=LevelThree,clearLocks); }; };
xkb_symbols "s" { name[Group1] = "English (US)"; name[Group2] = "German";
 key <RTRN> { [ Return ] }; key <LFSH> { [ Shift_L ] };
 key <AD01> { type[Group1] = "ALPHABETIC", symbols[Group1] = [ q, Q ], type[Group2] = "FOUR_LEVEL", symbols[Group2] = [ q, Q, at, Greek_OMEGA ] };
 key <AD03> { type[Group1] = "ALPHABETIC", symbols[Group1] = [ e, E ], type[Group2] = "FOUR_LEVEL", symbols[Group2] = [ e, E, EuroSign, cent ] };
 key <AD06> { type[Group1] = "ALPHABETIC", symbols[Group1] = [ y, Y ], type[Group2] = "ALPHABETIC", symbols[Group2] = [ z, Z ] };
 key <AE02> { type[Group1] = "TWO_LEVEL", symbols[Group1] = [ 2, at ], type[Group2] = "TWO_LEVEL", symbols[Group2] = [ 2, quotedbl ] };
 key <RALT> { [ ISO_Level3_Shift ] }; key <FK14> { [ XF86Launch5 ] }; key <FK19> { [ F19 ] };
 modifier_map Shift { <LFSH> }; modifier_map Mod5 { <RALT> }; }; };"#;

    fn found(layout: &Layout, letter: char, group: u32, locked: u32) -> Option<(Vec<u16>, u16)> {
        let codes = layout.letter(letter, Now { group, locked })?;
        Some((codes.held, codes.key?))
    }

    #[test]
    fn a_letter_is_found_in_the_layout_in_use() {
        let layout = Layout::read(TWO.as_bytes()).unwrap();
        let at = |c, group| found(&layout, c, group, 0);
        assert_eq!(at('q', 0), Some((vec![], 16)));
        assert_eq!(at('Q', 0), Some((vec![42], 16)));
        // @ is Shift 2 on a US keyboard, and AltGr Q on a German one.
        assert_eq!(at('@', 0), Some((vec![42], 3)));
        assert_eq!(at('@', 1), Some((vec![100], 16)));
        assert_eq!(at('€', 0), None);
        assert_eq!(at('€', 1), Some((vec![100], 18)));
        assert_eq!(at('¢', 1), Some((vec![100, 42], 18)));
        // Y and Z change places.
        assert_eq!((at('y', 0), at('z', 0)), (Some((vec![], 21)), None));
        assert_eq!((at('y', 1), at('z', 1)), (None, Some((vec![], 21))));
        assert_eq!(at('\n', 0), Some((vec![], 28)));
    }

    #[test]
    fn caps_lock_does_not_turn_the_letters_round() {
        let layout = Layout::read(TWO.as_bytes()).unwrap();
        let lock = ModifierMask::LOCK.0;
        assert_eq!(found(&layout, 'Q', 0, lock), Some((vec![], 16)));
        assert_eq!(found(&layout, '2', 0, lock), Some((vec![], 3)));
    }

    // observed: libxkbcommon 1.x with xkeyboard-config 2.48 (Ubuntu 26.10), 2026-12-25: F14 is XF86Launch5, F19 is F19.
    #[test]
    fn a_key_has_the_name_the_layout_gives_it() {
        let layout = Layout::read(TWO.as_bytes()).unwrap();
        assert_eq!(layout.name(184).as_deref(), Some("XF86Launch5"));
        assert_eq!(layout.name(189).as_deref(), Some("F19"));
        assert_eq!(layout.name(188), None);
    }

    #[test]
    fn what_is_no_layout_is_refused() {
        for wrong in ["", "xkb_keymap {", "include \"/etc/passwd\"", "\u{0}\u{0}"] {
            assert!(Layout::read(wrong.as_bytes()).is_none(), "{wrong:?}");
        }
    }

    // derived-upstream: torvalds/linux v6.12, include/uapi/linux/input-event-codes.h (KEY_A 30, KEY_Z 44, KEY_0 11,
    // KEY_ENTER 28, KEY_F12 88, KEY_DELETE 111, KEY_UP 103, KEY_KP0 82, KEY_102ND 86, KEY_COMPOSE 127, KEY_F13 183,
    // KEY_F24 194), 2026-12-25.
    #[test]
    fn keys_have_the_numbers_of_linux() {
        for (usage, code) in [
            (0x04, 30),
            (0x1D, 44),
            (0x27, 11),
            (0x28, 28),
            (0x45, 88),
            (0x4C, 111),
            (0x52, 103),
            (0x62, 82),
            (0x64, 86),
            (0x65, 127),
            (0x68, 183),
            (0x73, 194),
        ] {
            assert_eq!(code_of(usage), Some(code), "{usage:x}");
        }
        let codes = codes_of(KeyStroke::new(0x41, 0x06).unwrap()).unwrap();
        assert_eq!((codes.held, codes.key), (vec![29, 100], Some(46)));
        let alone = codes_of(KeyStroke::new(0x08, 0).unwrap()).unwrap();
        assert_eq!((alone.held, alone.key), (vec![125], None));
    }
}
