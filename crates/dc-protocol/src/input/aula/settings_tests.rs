//! Tests of the block of settings, with a made-up mouse that answers in the way that the source describes (`settings.rs`).

use dc_core::input::{Dpi, DpiStages, InputField, InputSetting, LiftOff};

use super::super::{find, settings as all};
use super::settings::*;
use super::*;
use crate::input::settings::Dialog;

const CABLE: u16 = 0x22B8;
const AIR: u16 = 0x22A0;

/// Where the stage `index` begins.
fn stage(index: usize) -> usize {
    14_usize.saturating_add(index.saturating_mul(9))
}

/// A block that is whole: 400, 800 and 1600 in use, the second one now.
fn block() -> Vec<u8> {
    let mut b = vec![0; BLOCK];
    b[1..12].copy_from_slice(&[0, 3, 2, 1, 0, 10, 20, 30, 7, 3, 3]);
    b[12] = 1;
    for (i, dpi) in [400u16, 800, 1600, 3200, 6400, 12800].iter().enumerate() {
        let at = stage(i);
        b[at] = u8::from(i < 3);
        let [low, high] = dpi.to_le_bytes();
        b[at..]
            .iter_mut()
            .skip(2)
            .zip([low, high, low, high])
            .for_each(|(to, v)| *to = v);
    }
    b[68..70].copy_from_slice(&300u16.to_le_bytes());
    b[70] = 4;
    b[73] = 0x5A;
    b[100] = 0xC3;
    b
}

#[derive(Default)]
struct Mouse {
    block: Vec<u8>,
    which: u8,
    /// The pieces that were written: where, and how long.
    written: Vec<(usize, usize)>,
    forgetful: bool,
    /// It changes this byte when it is written to.
    also: Option<usize>,
    /// It says nothing from this piece of a write on.
    cut_after: Option<usize>,
    /// Every command it was given.
    heard: Vec<u8>,
}

impl Mouse {
    fn new() -> Self {
        Self {
            block: block(),
            which: 6,
            ..Self::default()
        }
    }

    fn hear(&mut self, asked: &[u8]) -> Vec<u8> {
        let mut said = asked.to_vec();
        self.heard.push(asked[3]);
        let at = usize::from(u16::from_le_bytes([asked[5], asked[6]]));
        let length = usize::from(asked[4]);
        match asked[3] {
            0xAA => said[8] = 1,
            0x03 => said[8] = self.which,
            0x01 | 0x02 => {}
            0x05 => said[8..][..length].copy_from_slice(&self.block[at..][..length]),
            0x06 => {
                if self.cut_after.is_some_and(|n| self.written.len() >= n) {
                    return Vec::new();
                }
                self.written.push((at, length));
                if !self.forgetful {
                    self.block[at..][..length].copy_from_slice(&asked[8..][..length]);
                    if let Some(other) = self.also {
                        self.block[other] = 0xEE;
                    }
                }
            }
            other => panic!("{other:02x} is not sent"),
        }
        said
    }

    fn run(&mut self, dialog: &mut dyn Dialog) {
        let mut waiting = Vec::new();
        for _ in 0..400 {
            let Some(next) = dialog.next() else {
                return;
            };
            if let Some(frame) = &next.frame {
                assert!(Frame::new(Family::Aula, frame.bytes().to_vec()).is_ok());
                waiting = self.hear(frame.bytes());
            }
            if next.read {
                dialog.answer(&std::mem::take(&mut waiting));
            }
        }
        panic!("it never ends");
    }

    fn change(&mut self, product: u16, setting: &InputSetting) -> Box<dyn Dialog> {
        let model = find(VENDOR, product).unwrap();
        let mut dialog = super::settings::change(model, setting);
        self.run(dialog.as_mut());
        dialog
    }

    fn read(&mut self, product: u16) -> all::Settings {
        let model = find(VENDOR, product).unwrap();
        let mut dialog = super::settings::read(model);
        self.run(dialog.as_mut());
        dialog.settings()
    }
}

fn differing(a: &[u8], b: &[u8]) -> Vec<usize> {
    (0..a.len().max(b.len()))
        .filter(|i| a.get(*i) != b.get(*i))
        .collect()
}

#[test]
fn the_settings_are_read_by_cable_and_through_a_receiver() {
    for product in [CABLE, AIR] {
        let mut mouse = Mouse::new();
        let said = mouse.read(product);
        let value = |field| {
            let found = said.values.iter().find(|(f, _)| *f == field);
            found.unwrap().1.clone().unwrap()
        };
        let stages = [400, 800, 1600].map(|d| Dpi { x: d, y: d }).to_vec();
        let stages = InputSetting::DpiStages(DpiStages { stages, active: 1 });
        assert_eq!(value(InputField::DpiStages), stages);
        assert_eq!(
            value(InputField::PollingRate),
            InputSetting::PollingRate(1000)
        );
        assert_eq!(value(InputField::SleepAfter), InputSetting::SleepAfter(300));
        assert_eq!(value(InputField::Debounce), InputSetting::Debounce(4));
        assert_eq!(said.offers.len(), 7);
        assert_eq!(said.not_tried.len(), 7);
        assert!(said.by_hand_only && said.offers.iter().all(|o| o.read_only.is_none()));
        assert_eq!(mouse.written, []);
    }
}

#[test]
fn a_change_writes_the_whole_block_with_only_its_bytes_changed() {
    let stages = |first: u16, active| {
        let stages = [first, 800, 1600].map(|d| Dpi { x: d, y: d }).to_vec();
        InputSetting::DpiStages(DpiStages { stages, active })
    };
    let cases = [
        (CABLE, InputSetting::PollingRate(500), vec![11]),
        (AIR, InputSetting::PollingRate(500), vec![10]),
        (CABLE, stages(450, 1), vec![16, 18]),
        (AIR, stages(400, 2), vec![12]),
        (CABLE, InputSetting::LiftOff(LiftOff::Height(20)), vec![13]),
        (AIR, InputSetting::SleepAfter(600), vec![68, 69]),
        (CABLE, InputSetting::Debounce(8), vec![70]),
        (CABLE, InputSetting::MotionSync(true), vec![71]),
        (AIR, InputSetting::StraightLines(true), vec![72]),
    ];
    for (product, setting, places) in cases {
        let mut mouse = Mouse::new();
        let dialog = mouse.change(product, &setting);
        assert_eq!(differing(&block(), &mouse.block), places, "{setting:?}");
        let pieces = if product == CABLE { 3 } else { 6 };
        assert_eq!(mouse.written.len(), pieces);
        let copy = dialog.whole_block().unwrap();
        assert_eq!(copy.before, block());
        assert_eq!(copy.planned.as_ref(), Some(&mouse.block));
        assert_eq!(copy.after, copy.planned);
        let said = dialog.settings().values;
        assert_eq!(said, [(setting.field(), Ok(setting.clone()))]);
    }
}

#[test]
fn a_block_that_is_not_understood_is_never_written() {
    type Spoil = fn(&mut Mouse);
    let spoils: [Spoil; 7] = [
        |m| m.block[0] = 1,
        |m| m.block[1] = 9,
        |m| m.block[10] = 7,
        |m| m.block[70] = 3,
        |m| m.block[61] = 1,
        |m| m.block[74] = 31,
        |m| m.which = 12,
    ];
    for spoil in spoils {
        let mut mouse = Mouse::new();
        spoil(&mut mouse);
        let said = mouse.read(CABLE);
        assert!(said.offers.iter().all(|o| o.read_only.is_some()));
        mouse.change(CABLE, &InputSetting::Debounce(8));
        assert_eq!(mouse.written, []);
    }
}

#[test]
fn a_write_that_is_cut_off_is_read_back() {
    let mut mouse = Mouse::new();
    mouse.cut_after = Some(1);
    let dialog = mouse.change(AIR, &InputSetting::SleepAfter(600));
    let copy = dialog.whole_block().unwrap();
    assert!(copy.wrote);
    assert_eq!(copy.after.as_ref(), Some(&mouse.block));
    assert_ne!(copy.after, copy.planned);
    // One try for the piece that was not answered, and the transfer is ended.
    let writes: Vec<&u8> = mouse.heard.iter().filter(|c| **c == 0x06).collect();
    assert_eq!(writes.len(), 2);
}

#[test]
fn another_byte_that_changes_with_the_write_is_seen() {
    let mut mouse = Mouse::new();
    mouse.also = Some(100);
    let dialog = mouse.change(CABLE, &InputSetting::Debounce(8));
    let copy = dialog.whole_block().unwrap();
    assert_ne!(copy.after, copy.planned);
}

#[test]
fn only_a_block_that_was_written_here_is_put_back() {
    let model = find(VENDOR, CABLE).unwrap();
    let kept = block();
    let mut written = block();
    written[70] = 8;
    let put = |mouse: &mut Mouse, which, from: Option<&[u8]>| {
        let from = from.map(<[u8]>::to_vec);
        let mut dialog = put_back(model, which, kept.clone(), written.clone(), from);
        mouse.run(dialog.as_mut());
        mouse.block.clone()
    };
    let mut mouse = Mouse::new();
    mouse.block.clone_from(&written);
    // The button on the mouse changed the stage: that is no one else's work.
    mouse.block[12] = 2;
    assert_eq!(put(&mut mouse, 6, None), kept);
    for (which, spoiled) in [(5, None), (6, Some(100))] {
        let mut mouse = Mouse::new();
        mouse.block.clone_from(&written);
        if let Some(at) = spoiled {
            mouse.block[at] ^= 1;
        }
        let before = mouse.block.clone();
        assert_eq!(put(&mut mouse, which, None), before);
        assert_eq!(mouse.written, []);
    }
    // Half of a write that was cut off.
    let mut mouse = Mouse::new();
    mouse.block[70] = 8;
    assert_eq!(put(&mut mouse, 6, Some(&kept)), kept);
}

#[test]
fn only_pieces_of_a_block_in_range_pass_the_guard() {
    let taken = |bytes: Vec<u8>| Frame::new(Family::Aula, bytes).is_ok();
    let whole = block();
    assert!(taken(piece_report(SET_SETTINGS, 0, 56, &whole[..56])));
    assert!(taken(piece_report(SET_SETTINGS, 120, 8, &whole[120..])));
    assert!(taken(piece_report(READ_SETTINGS, 24, 24, &[])));
    let mut out = whole.clone();
    out[10] = 7;
    assert!(!taken(piece_report(SET_SETTINGS, 0, 56, &out[..56])));
    assert!(!taken(piece_report(SET_SETTINGS, 8, 56, &whole[8..64])));
    assert!(!taken(piece_report(SET_SETTINGS, 0, 128, &whole)));
    assert!(!taken(piece_report(READ_SETTINGS, 0, 56, &[1])));
    for number in [0x0D, 0x15, 0xB2, 0x0A, 0x04] {
        assert!(!taken(piece_report(number, 0, 56, &[])), "{number:02x}");
    }
}
