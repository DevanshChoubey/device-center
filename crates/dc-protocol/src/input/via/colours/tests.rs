//! The colours of the keys, with a synthetic keyboard that does what the published firmware does (`Keychron/qmk_firmware` 57e682ca,
//! `keyboards/keychron/common/rgb/keychron_rgb.c`). No keyboard was read.
#![expect(
    clippy::arithmetic_side_effects,
    reason = "small numbers of a made-up keyboard"
)]

use dc_core::input::Colour;

use super::super::{MESSAGE, MODEL};
use super::*;
use crate::input::key_colours::{ZoneLook, change, has, read};
use crate::input::{Family, guard};

/// A Keychron K2 HE: 6 rows, 16 columns, 84 keys and 84 lights (`k2_he/ansi/config.h`).
const K2: (u16, u16) = (0x3434, 0x0E20);
const W: KeyPosition = KeyPosition(2 * 16 + 2);
const A: KeyPosition = KeyPosition(3 * 16 + 1);
const RED: Colour = Colour { r: 255, g: 0, b: 0 };
/// What the hue 170 is, in whole numbers.
const BLUE: Colour = Colour { r: 0, g: 3, b: 255 };
const NOTHING_SENT: [&[u8]; 0] = [];

struct Keyboard {
    /// Hue, saturation, brightness.
    ram: Vec<[u8; 3]>,
    flash: Vec<[u8; 3]>,
    effect: [u8; 2],
    count: u8,
    /// The zone of every light, and the two lists of five effects.
    zones: Vec<u8>,
    lists: Vec<[u8; 8]>,
    /// It knows nothing of zones.
    no_zones: bool,
    /// How often it wrote to the memory that lasts.
    stored: usize,
    /// This light does not take a colour.
    stubborn: Option<usize>,
    mute_from: usize,
    sent: Vec<Vec<u8>>,
}

/// The light of a place: they are numbered along the rows.
fn light_of(place: usize) -> Option<usize> {
    let board = boards::find(K2).unwrap();
    board.used.iter().position(|p| *p == place)
}

impl Keyboard {
    fn new() -> Self {
        // `default_per_key_led`, with a brightness that nothing uses and that must stay.
        let lights: Vec<_> = (0..84).map(|n| [170, 255, n]).collect();
        Self {
            flash: lights.clone(),
            ram: lights,
            effect: [2, 2],
            count: 84,
            zones: vec![0; 84],
            // What the firmware puts there (`keychron_rgb.c`, `eeconfig_reset_custom_rgb`).
            lists: {
                let mut lists = vec![[0; 8]; 10];
                lists[0] = [5, 0, 255, 127, 0x88, 0x13, 0, 0];
                lists[5] = [2, 0, 255, 127, 0x88, 0x13, 0, 0];
                lists
            },
            no_zones: false,
            stored: 0,
            stubborn: None,
            mute_from: usize::MAX,
            sent: Vec::new(),
        }
    }

    fn respond(&mut self, sent: &[u8]) -> Vec<u8> {
        let mut answer = sent.to_vec();
        match sent[1..] {
            [1, ..] => answer[3] = 12,
            [7, 3, 2, effect, ..] => self.effect[0] = effect,
            [8, 3, 2, ..] => answer[4] = self.effect[0],
            [9, 3, ..] => self.effect[1] = self.effect[0],
            [0xA8, command, ref data @ ..] => {
                let data = data.to_vec();
                // The first byte says whether it was taken.
                answer[3] = 0;
                match command {
                    1 => answer[4..6].copy_from_slice(&[1, 0]),
                    2 => {
                        self.flash = self.ram.clone();
                        self.stored += 1;
                    }
                    5 => answer[4] = self.count,
                    6 => {
                        for col in 0..16 {
                            let light = light_of(usize::from(data[0]) * 16 + col);
                            answer[4 + col] = light.map_or(0xFF, |l| u8::try_from(l).unwrap());
                        }
                    }
                    9 => {
                        for n in 0..usize::from(data[1]) {
                            let light = self.ram[usize::from(data[0]) + n];
                            answer[4 + n * 3..][..3].copy_from_slice(&light);
                        }
                    }
                    10 => {
                        for n in 0..usize::from(data[1]) {
                            let at = usize::from(data[0]) + n;
                            // The firmware would write over something else here.
                            assert!(at < self.ram.len(), "beyond the last light");
                            if self.stubborn != Some(at) {
                                let new = data[2 + n * 3..][..3].try_into().unwrap();
                                self.ram[at] = new;
                            }
                        }
                    }
                    11 if self.no_zones => answer[3] = 1,
                    11 => answer[4..6].copy_from_slice(&[2, 5]),
                    12 => {
                        let from = usize::from(data[0]);
                        let all = &self.zones[from..from + usize::from(data[1])];
                        answer[4..4 + all.len()].copy_from_slice(all);
                    }
                    13 => {
                        let from = usize::from(data[0]);
                        for n in 0..usize::from(data[1]) {
                            assert!(data[2 + n] < 2, "no such zone");
                            self.zones[from + n] = data[2 + n];
                        }
                    }
                    14 => {
                        let from = usize::from(data[0]) * 5 + usize::from(data[1]);
                        for n in 0..usize::from(data[2]) {
                            answer[4 + n * 8..][..8].copy_from_slice(&self.lists[from + n]);
                        }
                    }
                    15 => {
                        let from = usize::from(data[0]) * 5 + usize::from(data[1]);
                        for n in 0..usize::from(data[2]) {
                            let entry = data[3 + n * 8..][..8].try_into().unwrap();
                            self.lists[from + n] = entry;
                        }
                    }
                    other => panic!("{other:02X} is never sent"),
                }
            }
            _ => panic!("{sent:02X?} is not known here"),
        }
        answer
    }

    fn talk(&mut self, mut dialog: Box<dyn Talk>) -> End {
        self.sent.clear();
        let mut answer = None;
        while let Some(next) = dialog.next() {
            if let Some(frame) = next.frame {
                let sent = frame.bytes().to_vec();
                assert!(self.sent.len() < 200, "it never ends");
                self.sent.push(sent.clone());
                answer = (self.sent.len() <= self.mute_from).then(|| self.respond(&sent));
            }
            dialog.answer(&answer.take().unwrap_or_default());
        }
        dialog.end()
    }

    fn read(&mut self) -> KeyColours {
        let end = self.talk(read(&MODEL, K2).unwrap());
        let End::Read(colours) = end else {
            panic!("{end:?}");
        };
        colours
    }

    fn wish(&mut self, wish: Wish) -> End {
        self.talk(change(&MODEL, K2, wish, None).unwrap())
    }

    /// The messages that changed something.
    fn changes(&self) -> Vec<&[u8]> {
        let changes = |s: &&Vec<u8>| matches!(s[1..3], [7 | 9, _] | [0xA8, 2 | 10 | 13 | 15]);
        self.sent.iter().filter(changes).map(|s| &s[1..]).collect()
    }

    fn of(&self, key: KeyPosition) -> [u8; 3] {
        self.ram[light_of(key.0.into()).unwrap()]
    }
}

fn colour(colours: &KeyColours, key: KeyPosition) -> Colour {
    let keys = colours.keys();
    keys.iter().find(|(k, _)| *k == key).unwrap().1
}

#[test]
fn every_key_has_its_colour_and_nothing_is_changed() {
    let mut keyboard = Keyboard::new();
    let colours = keyboard.read();
    assert_eq!(colours.keys().len(), 84);
    assert_eq!(colour(&colours, W), BLUE);
    assert!(!colours.are_shown());
    assert_eq!(colours.copy().lights, keyboard.ram);
    assert_eq!(keyboard.changes(), NOTHING_SENT);
}

// One message for lights side by side, everything read again, and stored once. The brightness of a light stays.
#[test]
fn keys_get_a_colour_that_is_read_back_and_stored_once() {
    let mut keyboard = Keyboard::new();
    let keys = [A, KeyPosition(A.0 + 1), KeyPosition(A.0 + 2)];
    let wish = Wish::Paint(keys.map(|k| (k, RED)).to_vec(), None);
    let End::Confirmed(colours) = keyboard.wish(wish.clone()) else {
        panic!("not confirmed");
    };
    let first = u8::try_from(light_of(A.0.into()).unwrap()).unwrap();
    let mut message = vec![0xA8, 0x0A, first, 3];
    message.extend((first..first + 3).flat_map(|n| [0, 255, n]));
    message.resize(MESSAGE, 0);
    let mut store = vec![0xA8, 0x02];
    store.resize(MESSAGE, 0);
    assert_eq!(keyboard.changes(), [&message[..], &store]);
    assert_eq!(keyboard.stored, 1);
    assert_eq!(keyboard.flash, keyboard.ram);
    assert_eq!((colour(&colours, A), colour(&colours, W)), (RED, BLUE));
    assert_eq!(keyboard.effect, [2, 2]);
    // The same again changes nothing, and so writes nothing.
    assert!(matches!(keyboard.wish(wish), End::Confirmed(_)));
    assert_eq!(keyboard.stored, 1);
    assert_eq!(keyboard.changes(), NOTHING_SENT);
}

#[test]
fn all_keys_and_back_byte_for_byte() {
    let mut keyboard = Keyboard::new();
    let before = keyboard.ram.clone();
    let colours = keyboard.read();
    let all: Vec<_> = colours.keys().iter().map(|(k, _)| *k).collect();
    let red = all.iter().map(|k| (*k, RED)).collect();
    assert!(matches!(
        keyboard.wish(Wish::Paint(red, None)),
        End::Confirmed(_)
    ));
    assert!(keyboard.ram.iter().all(|l| l[..2] == [0, 255]));
    let copy = colours.copy().clone();
    // One key alone, and then the others.
    let one = keyboard.wish(Wish::Back(vec![W], copy.clone()));
    assert!(matches!(one, End::Confirmed(_)));
    assert_eq!(keyboard.of(W), before[light_of(W.0.into()).unwrap()]);
    assert_eq!(keyboard.of(A)[..2], [0, 255]);
    let rest = keyboard.wish(Wish::Back(all, copy));
    assert!(matches!(rest, End::Confirmed(_)));
    assert_eq!((&keyboard.ram, &keyboard.flash), (&before, &before));
    assert_eq!(keyboard.stored, 3);
}

#[test]
fn a_key_that_does_not_take_it_is_named_and_nothing_is_stored() {
    let mut keyboard = Keyboard::new();
    keyboard.stubborn = light_of(A.0.into());
    let end = keyboard.wish(Wish::Paint(vec![(W, RED), (A, RED)], None));
    let End::Differs(colours, wrong) = end else {
        panic!("{end:?}");
    };
    assert_eq!(wrong, [A]);
    assert_eq!((colour(&colours, W), colour(&colours, A)), (RED, BLUE));
    assert_eq!(keyboard.stored, 0);
}

#[test]
fn showing_them_changes_only_the_effect_and_the_old_one_comes_back() {
    let mut keyboard = Keyboard::new();
    let copy = keyboard.read().copy().clone();
    let End::Confirmed(colours) = keyboard.wish(Wish::Show) else {
        panic!("not confirmed");
    };
    assert!(colours.are_shown());
    assert_eq!((keyboard.effect, keyboard.stored), ([23, 23], 0));
    let back = keyboard.wish(Wish::EffectBack(copy));
    assert!(matches!(back, End::Confirmed(_)));
    assert_eq!((keyboard.effect, keyboard.stored), ([2, 2], 0));
}

// Beyond the last light the firmware writes over something else.
#[test]
fn a_keyboard_with_another_number_of_lights_is_left_alone() {
    for count in [0, 83, 85, 112, 255] {
        let mut keyboard = Keyboard::new();
        keyboard.count = count;
        let end = keyboard.wish(Wish::Paint(vec![(W, RED)], None));
        assert!(matches!(end, End::Refused(_)), "{count}: {end:?}");
        assert_eq!(keyboard.changes(), NOTHING_SENT);
    }
}

#[test]
fn no_message_reaches_beyond_the_last_light() {
    let one = [[1, 2, 3]; 9];
    assert!(Piece::new(84, 75, &one).is_some());
    assert!(Piece::new(84, 76, &one).is_none());
    assert!(Piece::new(84, 84, &one[..1]).is_none());
    assert!(Piece::new(84, 255, &one[..1]).is_none());
    assert!(Piece::new(84, 0, &[]).is_none() && Piece::new(113, 0, &one).is_none());
    // The guard only sees the bytes: no keyboard in the list has more than so many.
    let allowed = |bytes: &[u8]| {
        let mut report = vec![0, 0xA8];
        report.extend(bytes);
        report.resize(MESSAGE + 1, 0);
        guard::allowed(Family::Via, &report)
    };
    assert!(allowed(&[0x0A, 103, 9]) && allowed(&[0x0A, 111, 1]) && allowed(&[0x09, 103, 9]));
    assert!(!allowed(&[0x0A, 104, 9]) && !allowed(&[0x0A, 112, 1]) && !allowed(&[0x09, 104, 9]));
    assert!(!allowed(&[0x0A, 0, 0]) && !allowed(&[0x0A, 0, 10]) && !allowed(&[0x0A, 250, 9]));
    // The lamps and the kind of light.
    for command in [3, 4, 7, 8, 16] {
        assert!(
            !allowed(&[command]) && !allowed(&[command, 0, 1]),
            "{command}"
        );
    }
    // The zones: no zone but the two, nothing beyond the last light or the last place of a list, and in a list no effect from the zones on.
    assert!(allowed(&[12, 0, 29]) && allowed(&[13, 0, 2, 1, 0]) && allowed(&[14, 1, 3, 2]));
    assert!(!allowed(&[12, 100, 29]) && !allowed(&[12, 0, 30]) && !allowed(&[13, 0, 2, 2, 0]));
    assert!(!allowed(&[13, 0, 29]) && !allowed(&[14, 2, 0, 1]) && !allowed(&[14, 0, 3, 3]));
    assert!(allowed(&[15, 0, 0, 1, 23, 0, 0, 0, 0, 0, 0, 0]));
    assert!(!allowed(&[15, 0, 0, 1, 24, 0, 0, 0, 0, 0, 0, 0]));
    assert!(!allowed(&[15, 0, 5, 1, 1, 0, 0, 0, 0, 0, 0, 0]));
    let lines = LIGHTS.lines().filter(|l| !l.starts_with('#'));
    let counts = lines.map(|l| l.split(' ').nth(2).unwrap().parse::<u8>().unwrap());
    let counts: Vec<_> = counts.collect();
    assert!(counts.len() > 100 && counts.iter().all(|c| (1..=MOST).contains(c)));
    assert_eq!(counts.iter().max(), Some(&MOST));
}

#[test]
fn what_is_broken_off_is_never_confirmed() {
    let whole = {
        let mut keyboard = Keyboard::new();
        keyboard.wish(Wish::Paint(vec![(W, RED)], None));
        keyboard.sent.len()
    };
    for mute in 0..whole {
        let mut keyboard = Keyboard::new();
        keyboard.mute_from = mute;
        let end = keyboard.wish(Wish::Paint(vec![(W, RED)], None));
        let changed = !keyboard.changes().is_empty();
        assert_eq!(
            matches!(end, End::NotConfirmed(_)),
            changed,
            "{mute}: {end:?}"
        );
        assert_eq!(matches!(end, End::NotRead(_)), !changed, "{mute}: {end:?}");
    }
}

#[test]
fn black_a_place_without_a_key_and_a_copy_of_another_are_refused() {
    let mut keyboard = Keyboard::new();
    let copy = LightCopy {
        lights: vec![[0; 3]; 61],
        effect: 1,
        zones: Vec::new(),
        lists: Vec::new(),
        ..LightCopy::default()
    };
    let black = Colour { r: 0, g: 0, b: 0 };
    let wishes = [
        Wish::Paint(vec![(W, black)], None),
        Wish::Paint(vec![(KeyPosition(16 + 15), RED)], None),
        Wish::Back(vec![W], copy),
    ];
    for wish in wishes {
        assert!(matches!(keyboard.wish(wish), End::Refused(_)));
        assert_eq!(keyboard.changes(), NOTHING_SENT);
    }
    // One that is not built with it.
    assert!(!has(&MODEL, (0x3434, 0x0100)) && has(&MODEL, K2));
}

// Chosen as a colour like any other, and still every byte of it is as it was.
#[test]
fn the_colour_of_the_copy_is_its_bytes() {
    let mut keyboard = Keyboard::new();
    keyboard.ram[light_of(W.0.into()).unwrap()] = [171, 254, 7];
    let first = keyboard.read();
    let copy = first.copy().clone();
    let old = colour(&first, W);
    let paint = |colour| Wish::Paint(vec![(W, colour)], Some(copy.clone()));
    assert!(matches!(keyboard.wish(paint(RED)), End::Confirmed(_)));
    assert_eq!(keyboard.of(W), [0, 255, 7]);
    assert!(matches!(keyboard.wish(paint(old)), End::Confirmed(_)));
    assert_eq!(keyboard.of(W), [171, 254, 7]);
}

const GREEN: Colour = Colour { r: 0, g: 255, b: 0 };

#[test]
fn the_zones_of_the_keys_and_their_effects_are_read() {
    let mut keyboard = Keyboard::new();
    keyboard.zones[light_of(W.0.into()).unwrap()] = 1;
    let colours = keyboard.read();
    let zone = |key| colours.zones().into_iter().find(|z| z.0 == key).unwrap().1;
    assert_eq!((zone(W), zone(A)), (1, 0));
    let looks = colours.looks();
    assert_eq!(looks.len(), 2);
    assert_eq!(
        (looks[0].0.effect, looks[1].0.effect, looks[0].1),
        (5, 2, 0)
    );
    assert!(!colours.are_zones_shown());
    assert_eq!(keyboard.changes(), NOTHING_SENT);
}

// derived-upstream: `Keychron/qmk_firmware` 57e682ca, `keyboards/keychron/common/rgb/keychron_rgb.c` L212-L280.
#[test]
fn keys_go_to_a_zone_which_gets_an_effect_and_both_come_back() {
    let mut keyboard = Keyboard::new();
    let copy = keyboard.read().copy().clone();
    let end = keyboard.wish(Wish::Zone(vec![W, A], 1));
    let End::Confirmed(said) = end else {
        panic!("{end:?}");
    };
    assert_eq!(said.zones().into_iter().filter(|z| z.1 == 1).count(), 2);
    let look = ZoneLook {
        effect: 1,
        colour: GREEN,
        speed: 100,
    };
    assert!(matches!(
        keyboard.wish(Wish::ZoneLook(1, look)),
        End::Confirmed(_)
    ));
    // The first place has it, and the others are empty.
    assert_eq!(keyboard.lists[5][..4], [1, 85, 255, 100]);
    assert!(keyboard.lists[6..10].iter().all(|e| e[0] == 0));
    assert_eq!(keyboard.lists[0][0], 5, "the other zone is as it was");
    assert!(matches!(keyboard.wish(Wish::ShowZones), End::Confirmed(_)));
    assert_eq!(keyboard.effect[0], 24);
    assert!(matches!(
        keyboard.wish(Wish::ZonesBack(copy.clone())),
        End::Confirmed(_)
    ));
    assert!(matches!(
        keyboard.wish(Wish::EffectBack(copy.clone())),
        End::Confirmed(_)
    ));
    let after = keyboard.read();
    assert!(after.has_the_zones_of(&copy) && after.has_the_effect_of(&copy));
    assert_eq!(
        keyboard.stored, 3,
        "once for each change of lights or zones"
    );
}

#[test]
fn a_keyboard_without_zones_keeps_its_colours_and_is_given_no_zone() {
    let mut keyboard = Keyboard::new();
    keyboard.no_zones = true;
    let colours = keyboard.read();
    assert!(colours.zones().is_empty() && colours.looks().is_empty());
    assert!(matches!(
        keyboard.wish(Wish::Zone(vec![W], 1)),
        End::Refused(_)
    ));
    assert_eq!(keyboard.changes(), NOTHING_SENT);
    assert!(matches!(
        keyboard.wish(Wish::Paint(vec![(W, RED)], None)),
        End::Confirmed(_)
    ));
}
