//! Tests with mice that answer as the sources saw real ones, and keep what is written to them.
//!
//! The memory of the VT2 is `observed`: `baoru0908/rapoo-vt2-hid-protocol` `132cb3c5`, `evidence/runtime-2026-12-11.json` (firmware 1.45,
//! macOS, 2026-12-11). That of the VT9 Pro HSDM too: `OpenMouse` `ef29e64d`, `captures/rapoo-vt9-pro/sweep-2026-09-29.txt` (Windows,
//! 2026-09-29). The answers of the VT7 MAX to the questions for its id: `matheusgomes062/rvt` `e0454e07`, `docs/PROTOCOL.md` 48-107 (firmware
//! 1.45, Windows 11). How each hands its answer over is in [`super::super::fetched`].

#![expect(
    clippy::arithmetic_side_effects,
    reason = "small numbers of a made-up mouse"
)]

use std::collections::BTreeMap;

use dc_core::input::{Dpi, DpiStages, InputField, InputSetting};

use super::super::fetched::{Fetch, Fetcher};
use super::super::settings::{Dialog, Settings, change, read};
use super::super::{Channel, Exchange, Found, Model, ask, find};

mod buttons;
mod guard;
mod listing;
mod power;
mod settings;

fn bytes(text: &str) -> Vec<u8> {
    let all = text.split_whitespace();
    all.map(|b| u8::from_str_radix(b, 16).unwrap()).collect()
}

fn model(product: u16) -> &'static Model {
    find(0x24AE, product).unwrap()
}

/// What a mouse does wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fault {
    None,
    /// The receiver refuses for it.
    Asleep,
    /// It stays busy.
    Busy,
    /// It says it took a change and keeps the old value.
    Forgetful,
    /// Every answer is that to the question before.
    Late,
    /// It does not take the first questions, so many.
    Loses(u8),
}

struct Mouse {
    memory: BTreeMap<u32, u8>,
    /// The id it says of itself.
    says: u16,
    /// What it answers when it is asked for its battery, from the state on.
    battery: Vec<u8>,
    fault: Fault,
    /// The answer that lies ready.
    ready: Vec<u8>,
    /// Every change: address and bytes.
    changes: Vec<(u32, Vec<u8>)>,
    asked: usize,
}

impl Mouse {
    fn new(says: u16, parts: &[(u32, &str)]) -> Self {
        let mut memory = BTreeMap::new();
        for (from, text) in parts {
            for (place, byte) in (*from..).zip(bytes(text)) {
                memory.insert(place, byte);
            }
        }
        Self {
            memory,
            says,
            battery: bytes("01 01 64"),
            fault: Fault::None,
            ready: Vec::new(),
            changes: Vec::new(),
            asked: 0,
        }
    }

    fn vt2() -> Self {
        let dpi = "b0 04 40 06 20 03 20 03 20 03 20 03 20 03 02 00";
        Self::new(
            0x4622,
            &[
                (0x010C, "00 00 ff ff"),
                (0x0880, "84 03 ff ff 02 01 ff ff"),
                (0x0888, dpi),
                (0x0898, "00 00 00 00"),
                (0x08C0, "04 08 0a 03 00 00 00 00"),
                (0x08C8, dpi),
            ],
        )
    }

    fn vt9() -> Self {
        let dpi = "90 01 20 03 b0 04 40 06 80 0c 00 19 90 65 02 00";
        let mut mouse = Self::new(
            0,
            &[
                (0x0880, "82 00 82 ff 01 01 01 00"),
                (0x0888, dpi),
                (0x0898, "01 00 02 01"),
                (0x08C0, "04 04 78 03 00 00 01 00"),
                (0x08C8, dpi),
            ],
        );
        mouse.battery = bytes("01 01 62");
        mouse
    }

    /// The same mouse with another profile in use, which has the settings of the first.
    fn using(mut self, profile: u8) -> Self {
        let shift = 0x400 * u32::from(profile);
        let first: Vec<(u32, u8)> = self
            .memory
            .range(0x600..0xA00)
            .map(|(a, b)| (*a, *b))
            .collect();
        self.memory
            .extend(first.iter().map(|(a, b)| (a + shift, *b)));
        self.memory.insert(0x010C, profile);
        self
    }

    fn at(&self, address: u32) -> u8 {
        self.memory[&address]
    }

    /// What the mouse makes of a report.
    fn hear(&mut self, report: &[u8]) -> Vec<u8> {
        let (length, address) = (usize::from(report[3]), report[4..8].try_into().unwrap());
        let address = u32::from_le_bytes(address);
        match report[2] {
            _ if self.fault == Fault::Asleep => vec![0, report[1], report[2]],
            _ if self.fault == Fault::Busy => vec![2],
            0xA3 => {
                let [low, high] = self.says.to_le_bytes();
                vec![1, 0x91, 0, 0, 0, low, high, 0x0F, 2, 1]
            }
            0xAA => self.battery.clone(),
            0xA4 => {
                let mut said = vec![1, 0, 0, 0];
                let end = address + u32::try_from(length).unwrap();
                said.extend((address..end).map(|a| self.memory.get(&a).copied().unwrap_or(0xFF)));
                said
            }
            0xA5 => {
                let data = report[8..8 + length].to_vec();
                if self.fault != Fault::Forgetful {
                    self.memory.extend((address..).zip(data.iter().copied()));
                }
                self.changes.push((address, data));
                vec![1, 0, 0, 0]
            }
            other => panic!("{other:02x} is not sent"),
        }
    }

    /// What is fetched after a report, as the systems hand it over.
    fn fetch(&mut self, model: &Model, report: &[u8]) -> Vec<u8> {
        let Channel::Fetched {
            how,
            report: listed,
        } = model.channel
        else {
            panic!("{}", model.name);
        };
        let old = std::mem::take(&mut self.ready);
        let lost = matches!(self.fault, Fault::Loses(n) if n > 0);
        if let Fault::Loses(n) = &mut self.fault {
            *n = n.saturating_sub(1);
        }
        self.ready = if lost { old.clone() } else { self.hear(report) };
        let late = self.fault == Fault::Late && !old.is_empty();
        let answer = if late {
            old.clone()
        } else {
            self.ready.clone()
        };
        let padded = |mut said: Vec<u8>| {
            said.resize(listed.1 + 1, 0);
            said
        };
        let mut fetcher = Fetcher::new(how, listed.0);
        // The old answer, then busy, then the new one; a lost question changes nothing.
        let busy = if lost {
            padded(old.clone())
        } else {
            padded(vec![2])
        };
        let first = if how == super::super::fetched::Fetching::Emptied {
            vec![0; 33]
        } else {
            padded(old)
        };
        let once = how == super::super::fetched::Fetching::Once;
        let before = if once { Vec::new() } else { vec![first, busy] };
        let mut all = before.into_iter().chain(std::iter::repeat(padded(answer)));
        loop {
            match fetcher.take(&all.next().unwrap()) {
                Fetch::Again => {}
                Fetch::Said(said) => return said,
                Fetch::Lost => return Vec::new(),
            }
        }
    }

    fn exchange(&mut self, model: &Model, next: &Exchange) -> Option<Vec<u8>> {
        let said = next.frame.as_ref().map(|frame| {
            self.asked += 1;
            self.fetch(model, frame.bytes())
        });
        next.read.then(|| said.unwrap_or_default())
    }

    fn talk(&mut self, model: &Model, mut dialog: Box<dyn Dialog>) -> Settings {
        for _ in 0..500 {
            let Some(next) = dialog.next() else {
                return dialog.settings();
            };
            if let Some(said) = self.exchange(model, &next) {
                dialog.answer(&said);
            }
        }
        panic!("it never ends");
    }

    fn read(&mut self, product: u16) -> Settings {
        let model = model(product);
        self.talk(model, read(model, 0).unwrap())
    }

    /// Reads it and then changes it. What it says of the setting afterwards.
    fn set(&mut self, product: u16, wanted: &InputSetting) -> Option<InputSetting> {
        let known = self.read(product);
        let model = model(product);
        let dialog = change(model, 0, &known, wanted)?;
        let after = self.talk(model, dialog);
        after.values.first()?.1.clone().ok()
    }

    fn found(&mut self, product: u16) -> Found {
        let model = model(product);
        let mut talk = ask(model);
        for _ in 0..200 {
            let Some(next) = talk.next() else {
                return talk.found().remove(0);
            };
            if let Some(said) = self.exchange(model, &next) {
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
