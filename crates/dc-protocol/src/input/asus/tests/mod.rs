//! Tests with mice that answer as the sources saw real ones. Where a test names no other source, the bytes are `observed` there:
//!
//! - ROG Keris II Origin behind the Omni receiver and by cable: `phifogg/squire-gear` `b1062ce2`, `protocol.json` 23-400 (firmware
//!   01.00.09 and 01.00.10, receiver 07.00.08, macOS, Linux and Windows, 2026-11-10 to 2026-12-23), and what Armoury Crate sent to it, 506-540.
//! - ROG Harpe II Ace: the same file, 1742-1890 (firmware 08.00.17, macOS, 2026-12-24).
//!
//! The older mice are `derived-upstream`: the places are those of libratbag `f77322f9`, `src/asus.c` and `src/asus.h`, and of G-Helper
//! `ddece35f`; their numbers are made up.

#![expect(
    clippy::arithmetic_side_effects,
    reason = "small numbers of a made-up mouse"
)]

use std::collections::BTreeMap;

use dc_core::input::{Dpi, DpiStages, InputField, InputSetting};

use super::super::settings::{Dialog, Settings, change, read};
use super::super::{Found, Model, ask, find};

mod buttons;
mod guard;
mod listing;
mod power;
mod settings;

/// The answers of a Keris II Origin without the number of the report, and without the zeros at their end.
const PAIRED: &str = "a0 00 02 00 06 1b 02 04 0e 1c 03 05";
const PROFILE: &str = "12 00 00 00 08 00 07 00 05 07 00 03 ff ff 10 00 01 00 04";
const POWER: &str = "12 07 00 00 50 02 14 a8 0f 00 00 01";
const SENSOR: &str = "12 04 00 00 ff ff ff ff ff ff ff ff 62 06 02 00 01";
const BOTH: &str = "12 04 02 00 0f 00 0f 00 1f 00 1f 00 27 00 27 00 3f 00 3f";
const COLOURS: &str = "12 04 03 00 ff 00 00 c1 00 ff 00 3d ff 31 ff";
const LOGO: &str = "12 03 00 00 00 50 ff";
const WHEEL: &str = "12 03 01 00 01 48 00 00 ff";
const STRIP: &str = "12 03 02 00 01 48 00 3d ff";
const NO_BOOSTER: &str = "7d 20 02";

/// No report.
const NOTHING: [Vec<u8>; 0] = [];

fn bytes(text: &str) -> Vec<u8> {
    let all = text.split_whitespace();
    all.map(|b| u8::from_str_radix(b, 16).unwrap()).collect()
}

fn model(product: u16) -> &'static Model {
    find(0x0B05, product).unwrap()
}

/// Who hears what the mouse says.
#[derive(PartialEq, Eq)]
enum Listener {
    Always,
    /// The helper program: not what it says to a change.
    QuestionsOnly,
}

/// A mouse that keeps what is written to it, by the places of the answers above.
struct Mouse {
    /// The number of its reports: 0 or 3.
    number: u8,
    /// Its answers, by their first three bytes.
    says: BTreeMap<[u8; 3], Vec<u8>>,
    /// Two stages, with the settings of the sensor where they then are.
    two: bool,
    asleep: bool,
    /// It repeats a change and does not keep it.
    forgetful: bool,
    listener: Listener,
    /// It refuses the next question, as one that wakes up does.
    waking: u8,
    /// What was changed on it, without zeros at the end.
    changes: Vec<Vec<u8>>,
    /// Every question.
    asked: Vec<Vec<u8>>,
    /// What it says to `50 03` instead of repeating it: nothing at all, or that it does not.
    save: Option<&'static str>,
    /// The person switches to this profile on the mouse while a button is written.
    switches: Option<u8>,
}

impl Mouse {
    fn new(number: u8, says: &[&str]) -> Self {
        let says = says.iter().map(|text| {
            let mut answer = bytes(text);
            answer.resize(64, 0);
            let mut key: [u8; 3] = *answer.first_chunk().unwrap();
            // What the receiver carries begins with how many it is.
            if key[0] == 0xA0 {
                key[2] = 0;
            }
            (key, answer)
        });
        Self {
            number,
            says: says.collect(),
            two: false,
            asleep: false,
            forgetful: false,
            listener: Listener::Always,
            waking: 0,
            changes: Vec::new(),
            asked: Vec::new(),
            save: None,
            switches: None,
        }
    }

    /// A Keris II Origin behind the Omni receiver.
    fn keris() -> Self {
        Self::new(
            3,
            &[
                PAIRED, PROFILE, POWER, SENSOR, BOTH, COLOURS, LOGO, WHEEL, STRIP, NO_BOOSTER,
            ],
        )
    }

    fn at(&mut self, key: [u8; 3], place: usize) -> &mut u8 {
        &mut self.says.get_mut(&key).unwrap()[place]
    }

    fn keep(&mut self, a: &[u8]) {
        match (a[0], a[1]) {
            (0x50, 0x02) => *self.at([0x12, 0, 0], 10) = a[2],
            (0x50, 0x03) => {}
            // `51 21 00 00 <button> 01 <code> <kind>`.
            (0x51, 0x21) => {
                let slot = ["f0", "f1", "f2", "e4", "e5", "e6", "e8", "e9"]
                    .iter()
                    .position(|c| bytes(c) == [a[4]])
                    .unwrap();
                let map = self.says.get_mut(&[0x12, 5, 0]).unwrap();
                map[4 + 2 * slot..][..2].copy_from_slice(&a[6..8]);
            }
            (0x51, 0x31) => self.keep_field(a[2], &a[4..]),
            (0x51, 0x28) => {
                let zones = if a[2] == 3 { vec![0] } else { vec![a[2]] };
                for zone in zones {
                    let own = self.says.get_mut(&[0x12, 3, zone]).unwrap();
                    own[4..9].copy_from_slice(&a[4..9]);
                    own[10..13].copy_from_slice(&a[9..12]);
                }
            }
            (0x51, 0x37) => {
                let own = self.says.get_mut(&[0x12, 7, 0]).unwrap();
                (own[5], own[6], own[10], own[11]) = (a[4], a[6], a[7], a[8]);
            }
            other => panic!("{other:02x?} is not sent"),
        }
    }

    fn keep_field(&mut self, field: u8, a: &[u8]) {
        let i = usize::from(field);
        let stages: usize = if self.two { 2 } else { 4 };
        match i {
            9 => *self.at([0x12, 0, 0], 11) = a[0],
            10 => *self.at([0x12, 0, 0], 18) = a[0],
            i if i < stages => {
                if let Some(both) = self.says.get_mut(&[0x12, 4, 2]) {
                    both[4 + 4 * i..][..2].copy_from_slice(&a[..2]);
                    both[6 + 4 * i..][..2].copy_from_slice(&a[..2]);
                } else {
                    self.says.get_mut(&[0x12, 4, 0]).unwrap()[4 + 2 * i..][..2]
                        .copy_from_slice(&a[..2]);
                }
                if let Some(colours) = self.says.get_mut(&[0x12, 4, 3]) {
                    colours[4 + 3 * i..][..3].copy_from_slice(&a[2..5]);
                }
            }
            // The rate keeps what is above its three bits.
            i if i == stages => {
                let rate = self.at([0x12, 4, 0], 4 + 2 * stages);
                *rate = *rate & 0xF8 | a[0];
            }
            i => *self.at([0x12, 4, 0], 4 + 2 * i) = a[0],
        }
    }

    /// What comes back for `report`.
    fn respond(&mut self, report: &[u8]) -> Vec<u8> {
        let (number, body) = (report[0], &report[1..]);
        let mut said = if number == 1 {
            self.says[&[0xA0, 0, 0]].clone()
        } else if self.asleep || self.waking > 0 {
            self.waking = self.waking.saturating_sub(1);
            bytes("ff aa")
        } else {
            assert_eq!(number, self.number);
            if [0x50, 0x51].contains(&body[0]) {
                let end = body.iter().rposition(|b| *b != 0).unwrap() + 1;
                self.changes.push(body[..end].to_vec());
                if !self.forgetful {
                    self.keep(body);
                }
                if body.starts_with(&[0x51, 0x21])
                    && let Some(profile) = self.switches
                {
                    *self.at([0x12, 0, 0], 10) = profile;
                }
                if body.starts_with(&[0x50, 0x03])
                    && let Some(said) = self.save
                {
                    let mut said = bytes(said);
                    if said.is_empty() {
                        return said;
                    }
                    said.resize(report.len() - 1, 0);
                    said.insert(0, number);
                    return said;
                }
                if self.listener == Listener::QuestionsOnly {
                    return Vec::new();
                }
                body.to_vec()
            } else {
                self.asked.push(body[..3].to_vec());
                let known = self.says.get(body.first_chunk::<3>().unwrap());
                known.cloned().unwrap_or_else(|| bytes("ff aa"))
            }
        };
        said.resize(report.len() - 1, 0);
        said.insert(0, number);
        said
    }

    fn talk(&mut self, mut dialog: Box<dyn Dialog>) -> Settings {
        let mut last = Vec::new();
        for _ in 0..500 {
            let Some(next) = dialog.next() else {
                return dialog.settings();
            };
            if let Some(frame) = &next.frame {
                last = self.respond(frame.bytes());
            }
            if next.read {
                dialog.answer(&std::mem::take(&mut last));
            }
        }
        panic!("it never ends");
    }

    fn read(&mut self, product: u16) -> Settings {
        self.talk(read(model(product), 0).unwrap())
    }

    /// Reads it and then changes it. What it says of the setting afterwards.
    fn set(&mut self, product: u16, wanted: &InputSetting) -> Option<InputSetting> {
        let known = self.read(product);
        self.changes.clear();
        let dialog = change(model(product), 0, &known, wanted)?;
        let after = self.talk(dialog);
        after.values.first()?.1.clone().ok()
    }

    fn found(&mut self, product: u16) -> Vec<Found> {
        let mut talk = ask(model(product));
        let mut last = Vec::new();
        for _ in 0..200 {
            let Some(next) = talk.next() else {
                return talk.found();
            };
            if let Some(frame) = &next.frame {
                last = self.respond(frame.bytes());
            }
            if next.read {
                talk.answer(&std::mem::take(&mut last));
            }
        }
        panic!("it never ends");
    }
}

fn value(settings: &Settings, field: InputField) -> Option<InputSetting> {
    let mut all = settings.values.iter();
    all.find(|(f, _)| *f == field)?.1.clone().ok()
}

fn stages(all: &[u16], active: u8) -> InputSetting {
    let stages = all.iter().map(|d| Dpi { x: *d, y: *d }).collect();
    InputSetting::DpiStages(DpiStages { stages, active })
}
