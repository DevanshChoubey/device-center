//! Tests with mice that answer in the way that the sources describe, and keep what is written to them.
//!
//! The values of the Inca are `observed`: `OpenMouse` `ef29e64d`, `docs/lamzu-inca-testing.md`, "Raw read responses" (Inca 8K behind
//! its receiver, firmware 0.0.0.18, Windows 11). The states of an answer, the older answer that comes first after a change, and what a mouse says that sleeps are
//! those of a Maya X: `DenzoNL/lamzuctl` `d16e85ae`, `PROTOCOL.md` 169-205 (Windows, 2026-12-12). The other mice are made up from the lists.

#![expect(
    clippy::arithmetic_side_effects,
    reason = "small numbers of a made-up mouse"
)]

use std::collections::BTreeMap;

use dc_core::input::{Dpi, DpiStages, InputField, InputSetting};

use super::super::settings::{Dialog, Settings, change, read};
use super::super::{Exchange, Found, Model, ask, find};

mod buttons;
mod guard;
mod listing;
mod power;
mod settings;

fn bytes(text: &str) -> Vec<u8> {
    let all = text.split_whitespace();
    all.map(|b| u8::from_str_radix(b, 16).unwrap()).collect()
}

fn model(vendor: u16, product: u16) -> &'static Model {
    find(vendor, product).unwrap()
}

/// The receivers of an Inca, and of several `WLmouse` mice.
const INCA: (u16, u16) = (0x37B0, 0x0010);
const HUANS: (u16, u16) = (0x36A7, 0xA863);

/// What a mouse does wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fault {
    None,
    /// The receiver answers for itself, and stays busy for the mouse.
    Asleep,
    /// It says that it took a change and keeps the old value.
    Forgetful,
    /// The first answer to everything is that to the question before.
    Older,
    /// After another profile it is away for so many questions.
    Links(u8),
}

struct Mouse {
    /// What it says to each question, from what the command has with it on. The profile is put in front where there is one.
    says: BTreeMap<u16, Vec<u8>>,
    profile: u8,
    /// Its ids, as its receiver says them.
    paired: Vec<u8>,
    fault: Fault,
    away: u8,
    /// The answer that lies ready, and the older one.
    ready: Vec<u8>,
    older: Option<Vec<u8>>,
    /// How often an answer is still busy.
    busy: u8,
    /// Every change: command, and what went with it without the zeros at the end.
    changes: Vec<(u16, Vec<u8>)>,
    asked: usize,
    /// What each button does: kind, how many bytes, the bytes.
    keys: BTreeMap<u8, Vec<u8>>,
}

impl Mouse {
    fn new(says: &[(u16, &str)]) -> Self {
        Self {
            says: says.iter().map(|(c, text)| (*c, bytes(text))).collect(),
            profile: 1,
            paired: bytes("00 00 37 b0 00 09"),
            fault: Fault::None,
            away: 0,
            ready: Vec::new(),
            older: None,
            busy: 0,
            changes: Vec::new(),
            asked: 0,
            keys: BTreeMap::new(),
        }
    }

    fn inca() -> Self {
        Self::new(&[
            (0x0083, "00 64"),
            (0x0087, "00 3c"),
            (0x0088, "00"),
            (0x0180, "40"),
            (
                0x0181,
                "05 01 90 01 90 07 d0 07 d0 06 40 06 40 0c 80 0c 80 19 00 19 00",
            ),
            (0x0182, "02"),
            (0x0184, "00"),
            (0x0188, "01"),
            (0x0189, "00"),
            (0x018A, "00"),
            (0x018D, "00"),
        ])
    }

    /// A HUAN by what its list says, with a sleep time of never and the third byte of its height.
    fn huan() -> Self {
        let mut mouse = Self::inca();
        mouse.paired = bytes("00 00 36 a7 a8 64");
        mouse.says.insert(0x0087, bytes("ff ff"));
        mouse.says.insert(0x0188, bytes("87 03"));
        mouse
    }

    fn hear(&mut self, asked: &[u8]) -> Vec<u8> {
        let command = u16::from_be_bytes([asked[4], asked[5]]);
        let data = &asked[6..];
        let mut said = asked[..6].to_vec();
        said[0] = 0xA1;
        match command {
            0x008B => said.extend(&self.paired),
            _ if self.fault == Fault::Asleep || self.away > 0 => {
                self.away = self.away.saturating_sub(1);
                said[0] = 0xA0;
            }
            0x0085 => said.push(self.profile),
            0x0005 => {
                self.changes.push((command, vec![data[0]]));
                if self.fault != Fault::Forgetful {
                    self.profile = data[0];
                }
                if let Fault::Links(n) = self.fault {
                    self.away = n;
                }
            }
            0x0083 => said.extend(&self.says[&command]),
            0x0380 => match self.keys.get(&data[1]) {
                Some(record) => {
                    said.extend(&data[..3]);
                    said.extend(record);
                }
                None => said[0] = 0xA2,
            },
            0x0300 => {
                let all = 3 + 2 + usize::from(data[4]);
                self.changes.push((command, data[..all].to_vec()));
                if self.fault != Fault::Forgetful {
                    self.keys.insert(data[1], data[3..all].to_vec());
                }
                said.extend(&data[..all]);
            }
            c if c & 0x80 == 0 => {
                let end = data.iter().rposition(|b| *b != 0).map_or(0, |at| at + 1);
                self.changes.push((command, data[..end.max(2)].to_vec()));
                if self.fault != Fault::Forgetful {
                    let old = self.says[&(command | 0x80)].len();
                    let new = if command == 0x0101 { 25 } else { old };
                    self.says.insert(command | 0x80, data[1..=new].to_vec());
                }
                said.extend(data);
            }
            _ => match self.says.get(&command) {
                Some(value) => {
                    said.push(data[0]);
                    said.extend(value);
                }
                None => said[0] = 0xA2,
            },
        }
        said.resize(64, 0);
        said
    }

    fn exchange(&mut self, next: &Exchange) -> Option<Vec<u8>> {
        if let Some(frame) = &next.frame {
            self.asked += 1;
            let old = std::mem::take(&mut self.ready);
            self.ready = self.hear(frame.bytes());
            let older =
                self.fault == Fault::Older && self.asked.is_multiple_of(3) && !old.is_empty();
            self.older = older.then_some(old);
            self.busy = 2;
        }
        next.read.then(|| {
            if let Some(old) = self.older.take() {
                return old;
            }
            if self.busy > 0 {
                self.busy -= 1;
                let mut busy = self.ready.clone();
                busy[0] = 0xA0;
                return busy;
            }
            self.ready.clone()
        })
    }

    fn talk(&mut self, mut dialog: Box<dyn Dialog>) -> Settings {
        for _ in 0..3000 {
            let Some(next) = dialog.next() else {
                return dialog.settings();
            };
            if let Some(said) = self.exchange(&next) {
                dialog.answer(&said);
            }
        }
        panic!("it never ends");
    }

    fn read(&mut self, (vendor, product): (u16, u16)) -> Settings {
        self.talk(read(model(vendor, product), 0).unwrap())
    }

    /// Reads it and then changes it. What it says of the setting afterwards.
    fn set(&mut self, ids: (u16, u16), wanted: &InputSetting) -> Option<InputSetting> {
        let known = self.read(ids);
        let dialog = change(model(ids.0, ids.1), 0, &known, wanted)?;
        let after = self.talk(dialog);
        after.values.first()?.1.clone().ok()
    }

    fn found(&mut self, (vendor, product): (u16, u16)) -> Found {
        let mut talk = ask(model(vendor, product));
        for _ in 0..500 {
            let Some(next) = talk.next() else {
                return talk.found().remove(0);
            };
            if let Some(said) = self.exchange(&next) {
                talk.answer(&said);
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
