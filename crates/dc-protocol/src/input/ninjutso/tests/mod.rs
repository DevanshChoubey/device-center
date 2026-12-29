//! Tests with mice that answer in the way that the sources describe, and keep what is written to them.
//!
//! The answers for the battery of a TEN are `observed`: `DrStopor/ninjutso-battery-tray` `4c11f581`, `docs/hid-protocol.md` (its receiver, Windows,
//! 2026-07-04), and so are its rate and resolution (2026-11-16). What a receiver says while its mouse sleeps is that of a Sora V3:
//! `luxiaosaki-alt/SoraV3Battery` `dd67cfdc`, `protocol.py` 20-25. The rest is made up from the sources in `ninjutso/mod.rs`.

#![expect(
    clippy::arithmetic_side_effects,
    reason = "small numbers of a made-up mouse"
)]

use std::collections::BTreeMap;

use dc_core::ReadError;
use dc_core::input::{Dpi, DpiStages, InputField, InputSetting, LiftOff, Limits};

use super::super::guard::Frame;
use super::super::settings::{Dialog, Settings, change, read};
use super::super::{Exchange, Family, Found, Model, Plug, Presence, ask, find};
use super::*;

mod listing;
mod power;
mod settings;

const TEN_RECEIVER: u16 = 0xEB01;
const V3_RECEIVER: u16 = 0xEB02;
const TEN: u16 = 0xE020;
const V3: u16 = 0xE010;

fn model(product: u16) -> &'static Model {
    find(0x093A, product).unwrap()
}

fn bytes(text: &str) -> Vec<u8> {
    let all = text.split_whitespace();
    all.map(|b| u8::from_str_radix(b, 16).unwrap()).collect()
}

/// What a mouse does wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fault {
    None,
    /// The receiver says that it does not reach the mouse.
    Off,
    /// The receiver says zeros for the mouse.
    Asleep,
    /// Nothing answers.
    Gone,
    /// It keeps the old value.
    Forgetful,
    /// The question itself, and then the answer before it, come first.
    Older,
}

struct Mouse {
    /// Its product id by its cable, as its receiver says it.
    paired: u16,
    /// What it says to each question, by the command and the stage.
    says: BTreeMap<(u16, u8), Vec<u8>>,
    profile: u8,
    fault: Fault,
    /// The answer that lies ready, and what comes before it.
    ready: Vec<u8>,
    before: Vec<Vec<u8>>,
    asked: usize,
    changes: Vec<Vec<u8>>,
}

impl Mouse {
    fn new(paired: u16, says: &[(u16, u8, &str)]) -> Self {
        Self {
            paired,
            says: says
                .iter()
                .map(|(c, stage, text)| ((*c, *stage), bytes(text)))
                .collect(),
            profile: 1,
            fault: Fault::None,
            ready: Vec::new(),
            before: Vec::new(),
            asked: 0,
            changes: Vec::new(),
        }
    }

    /// 93 %, 1100 DPI in stage 2 and 1000 Hz are observed.
    fn ten() -> Self {
        Self::new(
            TEN,
            &[
                (BATTERY, 0, "5d"),
                (CHARGING, 0, "00"),
                (COUNT, 0, "03"),
                (STAGE, 0, "02"),
                (DPI, 0, "07 00 00"),
                (DPI, 1, "0f 00 00"),
                (DPI, 2, "15 00 00"),
                (RATE, 0, "01"),
                (LIFT, 0, "01"),
                (SYNC, 0, "01"),
                (SLEEP, 0, "02"),
            ],
        )
    }

    fn v3() -> Self {
        Self::new(
            V3,
            &[
                (BATTERY, 0, "50"),
                (CHARGING, 0, "01"),
                (COUNT, 0, "02"),
                (STAGE, 0, "00"),
                (DPI, 0, "20 03 00"),
                (DPI, 1, "41 06 00"),
                (RATE, 0, "04"),
                (LIFT, 0, "00"),
                (SLEEP, 0, "05"),
            ],
        )
    }

    fn hear(&mut self, asked: &[u8]) -> Vec<u8> {
        let command = u16::from(asked[1]);
        let mut said = vec![6, asked[1], 0, 0, 0, 0, 1, 0];
        let zeros = {
            let mut zeros = vec![6];
            zeros.resize(16, 0);
            zeros
        };
        let value = match command {
            ONLINE => vec![u8::from(self.fault != Fault::Off)],
            PAIRED if self.fault != Fault::Off => self.paired.to_le_bytes().to_vec(),
            _ if matches!(self.fault, Fault::Off | Fault::Asleep) => return zeros,
            PROFILE => vec![self.profile],
            DPI => self.says[&(DPI, asked[8])].clone(),
            c if SENT
                .iter()
                .any(|s| s.command == c && s.purpose == Purpose::Ask) =>
            {
                match self.says.get(&(c, 0)) {
                    Some(value) => value.clone(),
                    None => return zeros,
                }
            }
            c => {
                self.changes.push(asked[1..12].to_vec());
                assert_eq!(asked[7], self.profile);
                if self.fault != Fault::Forgetful {
                    let (key, value) = if c == change_of(DPI) {
                        ((DPI, asked[8]), asked[9..12].to_vec())
                    } else {
                        ((c + 1, 0), vec![asked[8]])
                    };
                    self.says.insert(key, value);
                }
                return zeros;
            }
        };
        said.extend(value);
        said.resize(16, 0);
        said
    }

    fn exchange(&mut self, next: &Exchange) -> Option<Vec<u8>> {
        if let Some(frame) = &next.frame {
            let old = std::mem::take(&mut self.ready);
            self.ready = self.hear(frame.bytes());
            self.asked += 1;
            if self.fault == Fault::Older && self.asked % 4 == 1 {
                self.before = vec![old, frame.bytes().to_vec()];
            }
        }
        next.read.then(|| {
            if self.fault == Fault::Gone {
                return Vec::new();
            }
            self.before.pop().unwrap_or_else(|| self.ready.clone())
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
