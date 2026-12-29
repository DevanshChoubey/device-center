//! Tests with mice that behave as the sources saw real ones. Where a test names no other source:
//!
//! - L7 Pro+: observed there, `OpenMouse-Project/mouse-protocol` `da38edb5` `captures/mchose-l7-pro-plus/` (firmware 5.32.5.0,
//!   the maker's web app over cable and receiver).
//! - K7 Ultra: observed there, `aipno/mchose-linux` `6711102e` `docs/PROTOCOL.md` 2 and 4 (firmware 5.28.5.0, Linux).
//! - L7 Pro, what the maker's app sent: `Bagareal/myL7PRO` `3e825fd8` `PROTOCOL.md` 10.6 to 10.19 (firmware 5.12.5.0).
//! - G3 V2: observed there, `alexfrih/mchose-linux` `9d6ee203` `src/g3.rs` (firmware 2.3.5, Linux, by cable).
//! - A7 V3 Ultra+: observed there, `OpenMouse` `docs/mchose-protocol.md`, "What the hardware said" (by receiver).
//! - A5: derived from `Wangpinglan/mchose-linux` `5f5ad5fa` `PROTOCOL.md`; its numbers are made up.

#![expect(
    clippy::arithmetic_side_effects,
    reason = "small numbers of a made-up mouse"
)]

use dc_core::input::{Dpi, DpiStages, InputField, InputSetting};

use super::super::settings::{Dialog, Settings, change, read};
use super::super::{Found, Model, ask, find};
use super::{a5, g3, hub, v3};

mod guard;
mod keys;
mod listing;
mod power;
mod settings;

/// The configuration of the L7 Pro+ on its receiver.
const L7_BLOCK: hub::Block = [
    0x00, 0x20, 0x20, 0x00, 0x20, 0x03, 0x20, 0x03, 0x40, 0x06, 0x80, 0x0c, 0x00, 0x19, 0x90, 0x65,
    0x01, 0x81, 0x00, 0x02, 0x00, 0x00, 0x00, 0x00, 0x10, 0x00, 0x00, 0x00, 0x20, 0x00, 0x00, 0x00,
    0x30, 0x00, 0x00, 0x00, 0x40, 0x00, 0x00, 0x00, 0x50, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x80, 0x20, 0x03, 0x20, 0x03, 0x40, 0x06, 0x80, 0x0c, 0x00, 0x19, 0x90, 0x65,
];
/// Its battery answer by cable and by receiver: ids, firmware, flags, level, charging.
const L7_CABLE: [u8; 11] = [
    0x37, 0x38, 0x15, 0x40, 0x20, 0x05, 0x05, 0x00, 0x00, 0x39, 0x01,
];
const L7_RECEIVER: [u8; 11] = [
    0x37, 0x38, 0x15, 0x40, 0x20, 0x05, 0x05, 0x00, 0x09, 0x64, 0x00,
];
/// The configuration of a K7 Ultra, and its battery answer by receiver.
const K7_BLOCK: hub::Block = [
    0x00, 0x22, 0x22, 0x02, 0x90, 0x01, 0x20, 0x03, 0x40, 0x06, 0x80, 0x0c, 0x00, 0x19, 0x10, 0xa4,
    0x06, 0x0e, 0x08, 0x03, 0x00, 0x00, 0x00, 0x00, 0x10, 0x00, 0x00, 0x00, 0x20, 0x00, 0x00, 0x00,
    0x30, 0x00, 0x00, 0x00, 0x40, 0x00, 0x00, 0x00, 0x50, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x80, 0x90, 0x01, 0x20, 0x03, 0x40, 0x06, 0x80, 0x0c, 0x00, 0x19, 0x10, 0xa4,
];
const K7_RECEIVER: [u8; 11] = [
    0x37, 0x38, 0x50, 0x41, 0x1c, 0x05, 0x05, 0x00, 0x09, 0x1c, 0x00,
];
/// The configuration answer of a wired G3 V2.
const G3_CONFIG: g3::Block = [
    0xaa, 0x0e, 0xa5, 0xf5, 0x2e, 0x01, 0x01, 0x01, 0x00, 0x00, 0x02, 0x06, 0x03, 0x90, 0x01, 0x20,
    0x03, 0x40, 0x06, 0x80, 0x0c, 0x00, 0x19, 0xe0, 0x2e, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0xff, 0x01, 0x0a, 0x03, 0xff, 0x64, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
];
/// What an A7 V3 Ultra+ said of itself, of its settings and of its resolutions.
const V3_INFO: [u8; 16] = [
    0x37, 0x38, 0x26, 0x40, 0x04, 0x00, 0x00, 0x00, 0x00, 0x10, 0x02, 0x01, 0x55, 0x00, 0x08, 0xe4,
];
const V3_SETTINGS: [u8; 19] = [
    0x00, 0x41, 0x41, 0x03, 0x00, 0x41, 0x00, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08,
    0x08, 0x08, 0x08,
];
const V3_DPI: [u8; 17] = [
    0x00, 0x00, 0x06, 0x01, 0x00, 0x90, 0x01, 0x20, 0x03, 0x40, 0x06, 0x80, 0x0c, 0x00, 0x19, 0x50,
    0xc3,
];

fn model(vendor: u16, product: u16) -> &'static Model {
    find(vendor, product).unwrap()
}

/// The report of a command as the maker's app was seen to send it, given before it is inverted, without the zeros behind.
fn plain(number: u8, body: &[u8]) -> Vec<u8> {
    let length = if number == 0x11 { 20 } else { 64 };
    let mut report = vec![number];
    report.extend(body.iter().map(|b| !b));
    report.resize(length + 1, 0xFF);
    report
}

fn hub_reply(command: u16, data: &[u8]) -> Vec<u8> {
    hub::report(command, data)
}

/// A mouse of the first protocol that keeps what is written to it. It takes a change only after `late` further questions.
struct Hub {
    power: Vec<u8>,
    block: hub::Block,
    next: hub::Block,
    late: u8,
    left: u8,
    asked: u16,
}

impl Hub {
    fn new(power: [u8; 11], block: hub::Block) -> Self {
        Self {
            power: power.to_vec(),
            block,
            next: block,
            late: 0,
            left: 0,
            asked: 0,
        }
    }

    fn set(&mut self, command: u16, a: &[u8]) {
        let b = &mut self.next;
        match command {
            hub::SLEEP => b[19] = a[1],
            hub::RATE => {
                for (at, index) in [(1, a[0]), (2, a[1])] {
                    if index != 0 {
                        b[at] = b[at] & 0x0F | index << 4;
                    }
                }
            }
            hub::SENSOR => {
                b[17] = b[17] & !3 | a[0];
                for (switch, bit) in [(a[1], 4), (a[2], 8), (a[3], 0x10)] {
                    match switch {
                        1 => b[17] |= bit,
                        2 => b[17] &= !bit,
                        _ => {}
                    }
                }
                // The mode is stored as its number, but for the first, which is 0.
                match a[6] {
                    0 => {}
                    mode => b[17] = b[17] & 0x3F | [0, 0, 2, 3][usize::from(mode)] << 6,
                }
                if a[7] == 1 {
                    b[49] = a[8];
                }
            }
            hub::DEBOUNCE => b[18] = a[0],
            hub::DPI => {
                b[1] = b[1] & 0xF0 | a[0];
                b[2] = b[2] & 0xF0 | a[1];
                // The mouse has its own mind about this one.
                b[3] ^= 2;
                b[4..17].copy_from_slice(&a[3..16]);
                b[51..63].copy_from_slice(&a[17..29]);
            }
            hub::BUTTON => {
                let at = 20 + 4 * usize::from(a[0]);
                b[at] = a[0] << 4 | a[2];
                b[at + 1..at + 4].copy_from_slice(&a[3..6]);
            }
            other => panic!("{other:04x} was sent"),
        }
        self.left = self.late;
    }
}

impl Device for Hub {
    fn hear(&mut self, report: &[u8]) {
        let command = u16::from_be_bytes([report[0], !report[1]]);
        let arguments: Vec<u8> = report[2..].iter().map(|b| !b).collect();
        self.asked = command;
        if command != hub::BATTERY && command != hub::CONFIG {
            self.set(command, &arguments);
        }
    }

    fn say(&mut self) -> Vec<u8> {
        match self.asked {
            hub::BATTERY => hub_reply(hub::BATTERY, &self.power),
            hub::CONFIG => {
                if self.left == 0 {
                    self.block = self.next;
                }
                self.left = self.left.saturating_sub(1);
                hub_reply(hub::CONFIG, &self.block)
            }
            _ => Vec::new(),
        }
    }
}

/// What a dialog talks to.
trait Device {
    /// A report comes.
    fn hear(&mut self, report: &[u8]);
    /// A report is read; empty when there is none.
    fn say(&mut self) -> Vec<u8>;
}

/// One that says the same to everything.
struct Always(Vec<u8>);

impl Device for Always {
    fn hear(&mut self, _report: &[u8]) {}
    fn say(&mut self) -> Vec<u8> {
        self.0.clone()
    }
}

/// Asks for the battery.
fn power(model: &'static Model, device: &mut dyn Device) -> Found {
    let mut talk = ask(model);
    while let Some(next) = talk.next() {
        if let Some(frame) = next.frame {
            device.hear(frame.bytes());
        }
        if next.read {
            talk.answer(&device.say());
        }
    }
    talk.found().remove(0)
}

/// Runs a dialog; the reports that were sent are returned too.
fn run(mut dialog: Box<dyn Dialog>, device: &mut dyn Device) -> (Settings, Vec<Vec<u8>>) {
    let mut sent = Vec::new();
    while let Some(next) = dialog.next() {
        assert!(sent.len() < 100, "it never ends");
        if let Some(frame) = next.frame {
            sent.push(frame.bytes().to_vec());
            device.hear(frame.bytes());
        }
        if next.read {
            dialog.answer(&device.say());
        }
    }
    (dialog.settings(), sent)
}

fn read_all(model: &'static Model, device: &mut dyn Device) -> Settings {
    run(read(model, 0).unwrap(), device).0
}

/// Makes a change, as a person would after a reading; what the mouse then says, and the reports that changed something.
fn make(
    model: &'static Model,
    device: &mut dyn Device,
    wanted: &InputSetting,
) -> (Settings, Vec<Vec<u8>>) {
    let known = read_all(model, device);
    let dialog = change(model, 0, &known, wanted).unwrap();
    let (after, sent) = run(dialog, device);
    let writes = |r: &Vec<u8>| {
        let purpose = super::command_of(r).map(|c| super::SENT.iter().find(|s| s.command == c));
        !matches!(purpose.flatten().unwrap().purpose, super::Purpose::Ask)
    };
    (after, sent.into_iter().filter(writes).collect())
}

fn value(settings: &Settings, field: InputField) -> InputSetting {
    let found = settings.values.iter().find(|(f, _)| *f == field);
    found.unwrap().1.clone().unwrap()
}

fn one_each(all: &[u16], active: u8) -> InputSetting {
    InputSetting::DpiStages(DpiStages {
        stages: all.iter().map(|d| Dpi { x: *d, y: *d }).collect(),
        active,
    })
}

/// A G3 V2 on its cable. It says something of its own before each answer.
struct G3 {
    block: g3::Block,
    asked: u8,
    own: bool,
}

impl Device for G3 {
    fn hear(&mut self, report: &[u8]) {
        self.asked = report[2];
        self.own = true;
        if report[2] == 0x0F {
            self.block[10..].copy_from_slice(&report[11..]);
        }
    }

    fn say(&mut self) -> Vec<u8> {
        let mut report = vec![0];
        if std::mem::take(&mut self.own) {
            report.extend([0xAA, 0xFA, 1]);
        } else if self.asked == 0x0E {
            report.extend(self.block);
        } else {
            report.extend([0xAA, self.asked, 0, 0, 0, 0, 0, 0, 88, 1]);
        }
        report.resize(65, 0);
        report
    }
}

/// A V3 mouse that keeps what is written to it.
struct Modern {
    info: Vec<u8>,
    settings: Vec<u8>,
    dpi: Vec<u8>,
    answer: Vec<u8>,
}

impl Modern {
    fn new() -> Self {
        Self {
            info: V3_INFO.to_vec(),
            settings: V3_SETTINGS.to_vec(),
            dpi: V3_DPI.to_vec(),
            answer: Vec::new(),
        }
    }
}

impl Device for Modern {
    fn hear(&mut self, report: &[u8]) {
        let command = u16::from_le_bytes([report[4], report[5]]);
        let data = &report[8..8 + usize::from(report[3])];
        self.answer = match command {
            v3::INFO => v3::report(command, &self.info),
            v3::SETTINGS => v3::report(command, &self.settings),
            v3::DPI => v3::report(command, &self.dpi),
            v3::SET_SETTINGS => {
                self.settings = data.to_vec();
                Vec::new()
            }
            v3::SET_DPI => {
                // Written: profile, axis, separate, count, active. Read: profile, axis, count, active, separate.
                self.dpi = [data[0], data[1], data[3], data[4], data[2]].to_vec();
                self.dpi.extend(&data[5..]);
                Vec::new()
            }
            other => panic!("{other:04x} was sent"),
        };
    }

    fn say(&mut self) -> Vec<u8> {
        self.answer.clone()
    }
}

/// An A5 that keeps what is written to it: page, number, what follows them.
struct First {
    kept: Vec<(u16, Vec<u8>)>,
    asked: Vec<u8>,
}

impl First {
    /// An A5 Pro behind a receiver: 73 %, 800 and 1600, the second in use.
    fn new() -> Self {
        let kept = vec![
            (a5::FIRMWARE, vec![2, 0, 1, 5, 0xF0, 0x17]),
            (a5::BATTERY, vec![0, 73]),
            (a5::PROFILE, vec![1]),
            (a5::SLEEP, vec![0x03, 0x84]),
            (a5::DEBOUNCE, vec![1, 4]),
            (a5::RATE, vec![0x01]),
            (
                a5::DPI,
                vec![1, 2, 0x03, 0x20, 0x03, 0x20, 0x06, 0x40, 0x06, 0x40],
            ),
            (a5::ACTIVE, vec![1, 2]),
            (a5::STRAIGHT, vec![0]),
            (a5::LIFT, vec![1]),
        ];
        Self {
            kept,
            asked: Vec::new(),
        }
    }

    fn put(&mut self, command: u16, data: Vec<u8>) {
        self.kept.retain(|(c, _)| *c != command);
        self.kept.push((command, data));
    }
}

impl Device for First {
    fn hear(&mut self, report: &[u8]) {
        self.asked = report.to_vec();
        let command = 0xA000 | u16::from_be_bytes([report[4], report[5]]);
        if command & 0x80 == 0 {
            let length = usize::from(report[3]);
            self.put(command | 0x80, report[6..6 + length].to_vec());
        }
    }

    fn say(&mut self) -> Vec<u8> {
        let command = 0xA000 | u16::from_be_bytes([self.asked[4], self.asked[5]]);
        let Some((_, data)) = self.kept.iter().find(|(c, _)| *c == command) else {
            return self.asked.clone();
        };
        let mut report = vec![0xA1, 0, 2, self.asked[3], self.asked[4], self.asked[5]];
        report.extend(data);
        report.resize(64, 0);
        report
    }
}
