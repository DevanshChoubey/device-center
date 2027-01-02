//! The lights, with a made-up keyboard that keeps them as both sources say (`eng1n88r/wooting` 7d4c6ad0, `docs/protocol.md`; `OpenMouse` 518e27c7,
//! `docs/wooting-support.md`): the messages go to its memory in use, `08` stores them, reads give what is stored.
#![expect(
    clippy::arithmetic_side_effects,
    reason = "small numbers of a made-up keyboard"
)]

use std::collections::VecDeque;

use dc_core::input::Colour;
use dc_core::input_keys::KeyPosition;

use super::*;
use crate::input::guard;
use crate::input::key_colours::{change, has, read};
use crate::input::{Family, find};

const IDS: (u16, u16) = (0x31E3, 0x1320);
const W: KeyPosition = KeyPosition(44);
const A: KeyPosition = KeyPosition(64);
const RED: Colour = Colour { r: 255, g: 0, b: 0 };
const BLUE: Colour = Colour { r: 0, g: 0, b: 255 };
/// The core of a captured "Wave": brightness 255, four colours of 65535 (`docs/wooting-support.md` there, "RGB core").
const BASE: [u8; 12] = [
    0x08, 0xFF, 0x01, 0x10, 0xFF, 0xFF, 0x03, 0x18, 0xFF, 0xFF, 0x03, 0x20,
];

fn core(brightness: u8) -> Vec<u8> {
    let mut base = vec![0x08];
    base.extend(if brightness >= 128 {
        vec![brightness | 0x80, 1]
    } else {
        vec![brightness]
    });
    base.extend(&BASE[3..7]);
    let effects = message(&[Field::bytes(
        1,
        message(&[Field::bytes(1, vec![0x08, 0, 0x10, 16, 0x18, 0])]),
    )]);
    message(&[Field::bytes(1, base), Field::bytes(4, effects)])
}

/// Where W and A are and nothing else.
fn codes_of() -> Vec<u8> {
    let mut codes = vec![0xFF; 126];
    codes[44] = 23;
    codes[64] = 1;
    codes
}

struct Keyboard {
    stored: Light,
    ram: Light,
    /// What all keys have: field 5 is Tachyon mode.
    tachyon: bool,
    /// What it answers which profile is in use with, once the colours were written: another one was chosen on the keyboard, or
    /// nothing comes.
    then_says: Option<Vec<u8>>,
    profile: u8,
    deaf: bool,
    live_at: usize,
    reads: usize,
    mute_from: usize,
    sent: Vec<Vec<u8>>,
    waiting: VecDeque<Vec<u8>>,
}

impl Keyboard {
    fn new() -> Self {
        let light = Light {
            core: core(255),
            first: vec![to_565(BLUE); 63],
            second: vec![to_565(BLUE); 63],
        };
        Self {
            stored: light.clone(),
            ram: light,
            tachyon: false,
            then_says: None,
            profile: 0,
            deaf: false,
            live_at: usize::MAX,
            reads: 0,
            mute_from: usize::MAX,
            sent: Vec::new(),
            waiting: VecDeque::new(),
        }
    }

    fn answer(&mut self, command: u8, body: &[u8]) {
        let [low, high] = u16::try_from(body.len()).unwrap().to_le_bytes();
        let mut report = vec![3, 0xD1, 0xDA, command, DONE, low, high];
        report.extend(body);
        report.resize(255, 0);
        self.waiting.push_back(report);
    }

    fn respond(&mut self, sent: &[u8]) {
        assert_eq!(sent[1..3], [0xD1, 0xDA]);
        if sent.len() == 8 {
            let command = sent[3];
            let body = match command {
                0x01 => vec![2, 14, 1],
                0x0B => match &self.then_says {
                    Some(said) if self.ram != self.stored => said.clone(),
                    Some(_) | None => vec![self.profile],
                },
                0x27 => message(&[Field::number(5, u8::from(self.tachyon))]),
                0x30 => message(
                    &codes_of()
                        .chunks(21)
                        .map(|row| Field::bytes(1, message(&[Field::bytes(1, row.to_vec())])))
                        .collect::<Vec<_>>(),
                ),
                0x32 => self.stored.core.clone(),
                0x23 => page_message(&self.stored.first),
                0x24 => page_message(&self.stored.second),
                0x08 => {
                    if !self.deaf {
                        self.stored = self.ram.clone();
                    }
                    Vec::new()
                }
                0x26 => {
                    self.ram = self.stored.clone();
                    Vec::new()
                }
                other => panic!("{other:02X}"),
            };
            return self.answer(command, &body);
        }
        let length = usize::from(u16::from_le_bytes([sent[5], sent[6]]));
        let body = sent[7..7 + length].to_vec();
        match sent[3] {
            0x16 => self.ram.core = body,
            0x0E => self.ram.first = page(&body).unwrap(),
            0x0F => self.ram.second = page(&body).unwrap(),
            other => panic!("{other:02X}"),
        }
    }

    fn talk(&mut self, mut dialog: Box<dyn Talk>) -> End {
        self.sent.clear();
        self.waiting.clear();
        while let Some(next) = dialog.next() {
            if let Some(frame) = next.frame {
                let sent = frame.bytes().to_vec();
                assert!(guard::allowed(Family::Wooting, &sent), "{sent:02X?}");
                assert!(self.sent.len() < 60, "it never ends");
                self.sent.push(sent.clone());
                if self.sent.len() <= self.mute_from {
                    self.respond(&sent);
                }
            }
            if self.reads == self.live_at {
                self.waiting
                    .push_front(vec![3, 0xD1, 0xDA, 0x4A, 0x88, 9, 0]);
            }
            self.reads += 1;
            dialog.answer(&self.waiting.pop_front().unwrap_or_default());
        }
        dialog.end()
    }

    fn wish(&mut self, wish: Wish) -> End {
        let model = find(IDS.0, IDS.1).unwrap();
        self.talk(change(model, IDS, wish, None).unwrap())
    }

    fn colours(&mut self) -> KeyColours {
        let model = find(IDS.0, IDS.1).unwrap();
        let end = self.talk(read(model, IDS).unwrap());
        let End::Read(said) = end else {
            panic!("{end:?}");
        };
        said
    }

    /// Whether each message was a change, by its number.
    fn changes(&self) -> Vec<u8> {
        let all = self
            .sent
            .iter()
            .filter(|s| s.len() != 8 || matches!(s[3], 0x08 | 0x26));
        all.map(|s| s[3]).collect()
    }
}

#[test]
fn the_colours_of_its_keys_and_its_brightness_are_read_and_nothing_is_changed() {
    let mut keyboard = Keyboard::new();
    assert!(has(find(IDS.0, IDS.1).unwrap(), IDS));
    let said = keyboard.colours();
    assert_eq!(said.keys(), [(W, BLUE), (A, BLUE)]);
    assert_eq!(said.brightness(), Some(255));
    assert!(!said.knows_effect());
    assert_eq!(keyboard.changes(), [] as [u8; 0]);
}

#[test]
fn a_colour_goes_with_both_pages_and_the_core_before_it_is_stored_and_comes_back() {
    let mut keyboard = Keyboard::new();
    let copy = keyboard.colours().copy().clone();
    // A preview of another program, which is not stored.
    keyboard.ram.first = vec![0; 63];
    let end = keyboard.wish(Wish::Paint(vec![(W, RED)], Some(copy.clone())));
    let End::Confirmed(said) = end else {
        panic!("{end:?}");
    };
    assert_eq!(said.keys(), [(W, RED), (A, BLUE)]);
    assert_eq!(keyboard.changes(), [0x16, 0x0E, 0x0F, 0x08, 0x26]);
    assert_eq!(keyboard.stored.core, core(255), "the effect stays");
    assert_eq!(keyboard.stored.second, vec![to_565(BLUE); 63]);
    assert!(matches!(
        keyboard.wish(Wish::Back(vec![W], copy.clone())),
        End::Confirmed(_)
    ));
    assert_eq!(keyboard.colours().copy(), &copy);
}

#[test]
fn the_brightness_alone_changes_in_the_core() {
    let mut keyboard = Keyboard::new();
    assert!(matches!(
        keyboard.wish(Wish::Brightness(64)),
        End::Confirmed(_)
    ));
    assert_eq!(keyboard.stored.core, core(64));
    assert_eq!(keyboard.colours().brightness(), Some(64));
}

#[test]
fn a_keyboard_that_does_not_store_is_not_believed() {
    let mut keyboard = Keyboard::new();
    keyboard.deaf = true;
    let end = keyboard.wish(Wish::Paint(vec![(A, RED)], None));
    assert!(matches!(end, End::Differs(_, wrong) if wrong == [A]));
}

#[test]
fn what_is_not_done_here_is_not_sent() {
    let mut keyboard = Keyboard::new();
    for wish in [
        Wish::Show,
        Wish::ShowZones,
        Wish::Paint(vec![(KeyPosition(1), RED)], None),
    ] {
        assert!(matches!(keyboard.wish(wish), End::Refused(_)));
        assert_eq!(keyboard.changes(), [] as [u8; 0]);
    }
}

#[test]
fn a_report_about_a_moving_key_ends_it_and_silence_is_not_believed() {
    let mut keyboard = Keyboard::new();
    keyboard.live_at = 0;
    assert_eq!(
        keyboard.talk(read(find(IDS.0, IDS.1).unwrap(), IDS).unwrap()),
        End::NotRead(ReadError::ControlChannelBusy)
    );
    for mute_from in 0..6 {
        let mut keyboard = Keyboard::new();
        keyboard.mute_from = mute_from;
        let end = keyboard.wish(Wish::Paint(vec![(W, RED)], None));
        assert!(
            matches!(end, End::NotRead(_) | End::NotConfirmed(_)),
            "{mute_from}: {end:?}"
        );
    }
}

#[test]
fn a_colour_keeps_its_bits() {
    for value in [0, 0xFFFF, 0xF800, 0x07E0, 0x001F, 0x1234] {
        assert_eq!(to_565(from_565(value)), value);
    }
}

/// "Tachyon (also sets field 9 = 1 and limits brightness to 179)": `eng1n88r/wooting` 7d4c6ad0, `docs/protocol.md` L120-L121.
#[test]
fn with_tachyon_mode_on_the_brightness_stays_within_its_limit() {
    let mut keyboard = Keyboard::new();
    keyboard.tachyon = true;
    keyboard.stored.core = core(100);
    keyboard.ram.core = core(100);
    let end = keyboard.wish(Wish::Brightness(180));
    assert!(
        matches!(end, End::Refused(why) if why.contains("Tachyon")),
        "{end:?}"
    );
    assert_eq!(keyboard.changes(), [] as [u8; 0]);
    assert!(matches!(
        keyboard.wish(Wish::Brightness(179)),
        End::Confirmed(_)
    ));
    assert_eq!(keyboard.stored.core, core(179));
}

/// `OpenMouse` 518e27c7, `src/wooting/index.ts`: the `UwU` has `hasRGB: false`, the `UwU` RGB `true`.
#[test]
fn a_model_without_coloured_lights_is_offered_no_colours() {
    for (product, lit) in [
        (0x1500, false),
        (0x1502, false),
        (0x1510, true),
        (0x1320, true),
    ] {
        let model = find(0x31E3, product).unwrap();
        assert_eq!(has(model, (0x31E3, product)), lit, "{product:04X}");
    }
}

#[test]
fn a_reading_says_how_bright_tachyon_mode_lets_it_be() {
    let mut keyboard = Keyboard::new();
    assert_eq!(keyboard.colours().most_brightness(), None);
    keyboard.tachyon = true;
    assert_eq!(keyboard.colours().most_brightness(), Some(179));
}

#[test]
fn nothing_is_stored_when_the_profile_is_switched_while_the_colours_are_written() {
    let mut keyboard = Keyboard::new();
    keyboard.then_says = Some(vec![1]);
    let end = keyboard.wish(Wish::Paint(vec![(W, RED)], None));
    assert!(matches!(end, End::NotConfirmed(_)), "{end:?}");
    // Nothing is stored, and the profile in use is loaded again, without what was written into it.
    assert_eq!(keyboard.changes(), [0x16, 0x0E, 0x0F, 0x26]);
    assert_eq!(keyboard.sent.iter().find(|s| s[3] == 0x26).unwrap()[4], 1);
}

#[test]
fn nothing_is_stored_when_it_does_not_say_which_profile_is_in_use() {
    let mut keyboard = Keyboard::new();
    keyboard.then_says = Some(Vec::new());
    let end = keyboard.wish(Wish::Paint(vec![(W, RED)], None));
    assert!(matches!(end, End::NotConfirmed(_)), "{end:?}");
    assert_eq!(keyboard.changes(), [0x16, 0x0E, 0x0F]);
}
