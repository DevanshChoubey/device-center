//! Tests with mice that answer in the way that the sources describe, and keep what is written to them. The values are made up; how each is written is
//! that of a Model O 3 in `andrewandneil/glorious-model-o3-tools` `518282c7`, `o3.py` 4-36, and of the tests in `Virel0/glorious-linux` `821955be`,
//! `src/v3.rs`.

#![expect(
    clippy::arithmetic_side_effects,
    reason = "small numbers of a made-up mouse"
)]

use std::collections::BTreeMap;

use dc_core::ReadError;
use dc_core::input::{Dpi, DpiStages, InputField, InputSetting, LiftOff, Limits};

use super::super::guard::Frame;
use super::super::settings::{Dialog, Settings, change, read};
use super::super::{Exchange, Family, Found, Model, Presence, ask, find};
use super::*;

mod buttons;
mod listing;
mod power;
mod settings;

const AIR: u16 = 0xA300;
const O3: u16 = 0xA312;
const D3: u16 = 0xA322;

fn model(product: u16) -> &'static Model {
    find(0x3794, product).unwrap()
}

fn bytes(text: &str) -> Vec<u8> {
    let all = text.split_whitespace();
    all.map(|b| u8::from_str_radix(b, 16).unwrap()).collect()
}

/// What a mouse does wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fault {
    None,
    /// The receiver answers for itself, and says zeros for the mouse.
    Asleep,
    /// Nothing answers.
    Gone,
    /// It keeps the old value.
    Forgetful,
    /// It does not hear one question in three; what lies there is then the question itself or the answer before it.
    Deaf,
}

struct Mouse {
    /// What it says to each question, and for a stage by its place.
    says: BTreeMap<u16, Vec<u8>>,
    stages: Vec<Vec<u8>>,
    fault: Fault,
    ready: Vec<u8>,
    asked: usize,
    changes: Vec<Vec<u8>>,
    /// What each button does: five bytes.
    buttons: BTreeMap<u8, Vec<u8>>,
}

impl Mouse {
    /// Stages 1, 2 and 4 are on, and the last one is used.
    fn new(name: &str) -> Self {
        let mut says: BTreeMap<u16, Vec<u8>> = [
            (BATTERY, "02 50 0f a0 01 4c 0f a0"),
            (RECEIVER, "01 03 03"),
            (SLEEP, "00 04 93 e0 00 00 ea 60"),
            (LIFT, "01"),
            (RATE_BY_CABLE, "03 e8"),
            (RATE_THROUGH_AIR, "0f a0"),
            (STAGE, "03"),
            (SYNC, "01"),
        ]
        .into_iter()
        .map(|(c, text)| (c, bytes(text)))
        .collect();
        let mut name = name.as_bytes().to_vec();
        name.resize(30, 0);
        says.insert(NAME, name);
        let stages = [
            "00 01 90 64 19 00 64 19 00",
            "01 03 20 00 00 ff 00 00 ff",
            "02 00 00 00 00 00 00 00 00",
            "03 06 40 00 ff 00 00 ff 01",
            "04 00 00 00 00 00 00 00 00",
            "05 00 00 00 00 00 00 00 00",
        ];
        Self {
            says,
            stages: stages.map(bytes).to_vec(),
            fault: Fault::None,
            ready: Vec::new(),
            asked: 0,
            changes: Vec::new(),
            buttons: BTreeMap::new(),
        }
    }

    fn o3() -> Self {
        Self::new("MOUSE_O3_WIRELESS")
    }

    fn hear(&mut self, asked: &[u8]) -> Vec<u8> {
        let command = u16::from_be_bytes([asked[1], asked[2]]);
        let data = asked[4..4 + usize::from(asked[3])].to_vec();
        let value = match command {
            _ if self.fault == Fault::Asleep && command != RECEIVER => return vec![0; 64],
            DPI => self.stages[usize::from(data[0])].clone(),
            BUTTON => {
                let mut said = vec![data[0]];
                said.extend(&self.buttons[&data[0]]);
                said
            }
            c if c & ASKS != 0 => self.says[&c].clone(),
            c => {
                self.changes.push(asked[1..4 + data.len()].to_vec());
                if self.fault != Fault::Forgetful {
                    if c == BUTTON ^ ASKS {
                        self.buttons.insert(data[0], data[1..].to_vec());
                    } else if c == DPI ^ ASKS {
                        let stage = usize::from(data[0]);
                        self.stages[stage] = data;
                    } else {
                        self.says.insert(c | ASKS, data);
                    }
                }
                return vec![0; 64];
            }
        };
        let mut said = asked[..3].to_vec();
        said.push(u8::try_from(value.len()).unwrap());
        said.extend(value);
        said.resize(64, 0);
        said
    }

    fn exchange(&mut self, next: &Exchange) -> Option<Vec<u8>> {
        if let Some(frame) = &next.frame {
            self.asked = self.asked.wrapping_add(1);
            let deaf = self.fault == Fault::Deaf && self.asked.is_multiple_of(3);
            if !deaf {
                self.ready = self.hear(frame.bytes());
            } else if self.asked.is_multiple_of(2) {
                self.ready = frame.bytes().to_vec();
            }
        }
        next.read.then(|| match self.fault {
            Fault::Gone => Vec::new(),
            Fault::None | Fault::Asleep | Fault::Forgetful | Fault::Deaf => self.ready.clone(),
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

    fn read(&mut self, product: u16) -> Settings {
        self.talk(read(model(product), 0).unwrap())
    }

    /// Reads it and then changes it. What it says of the setting afterwards.
    fn set(&mut self, product: u16, wanted: &InputSetting) -> Option<InputSetting> {
        let known = self.read(product);
        let dialog = change(model(product), 0, &known, wanted)?;
        let after = self.talk(dialog);
        after.values.first()?.1.clone().ok()
    }

    fn found(&mut self, product: u16) -> Found {
        let mut talk = ask(model(product));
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

fn values(settings: &Settings) -> Vec<InputSetting> {
    let values = settings.values.iter();
    values.filter_map(|v| v.1.clone().ok()).collect()
}

fn stages(all: &[u16], active: u8) -> InputSetting {
    let stages = all.iter().map(|d| Dpi { x: *d, y: *d }).collect();
    InputSetting::DpiStages(DpiStages { stages, active })
}
