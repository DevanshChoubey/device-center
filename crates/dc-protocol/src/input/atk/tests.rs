// Fictional devices. The frames and answers are those of the sources named in `docs/input-id-audit.md`.
use dc_core::input::{Dpi, DpiStages, InputField, InputSetting};

use super::*;
use crate::input::guard::{self, Frame};
use crate::input::settings::{self, Dialog, Settings};
use crate::input::{Conversation, Found, Presence, find};

/// The X1 Pro Max by its cable (first protocol).
const CABLE: (u16, u16) = (0x373B, 0x1017);
/// Its receiver, which many mice share.
const RECEIVER: (u16, u16) = (0x373B, 0x101B);
/// A receiver of the second protocol.
const NK_RECEIVER: (u16, u16) = (0x373B, 0x1216);

fn model(ids: (u16, u16)) -> &'static Model {
    find(ids.0, ids.1).expect("listed")
}

/// A reply of the first protocol.
fn v1(command: u8, address: u16, data: &[u8]) -> Vec<u8> {
    let [high, low] = address.to_be_bytes();
    let mut report = vec![8, command, 0, high, low, data.len() as u8];
    report.extend_from_slice(data);
    report.resize(16, 0);
    let sum = report.iter().fold(0_u8, |a, b| a.wrapping_add(*b));
    report.push(0x55_u8.wrapping_sub(sum));
    report
}

/// A reply of the second.
fn v2(command: u8, payload: u8, value: &[u8]) -> Vec<u8> {
    let mut report = vec![8, 0x72, 0, 0x3B, 0, command, payload];
    report.extend_from_slice(value);
    report.resize(64, 0);
    report
}

/// An X1 Pro Max: CID 2, MID 39, its memory, and whether it is there.
struct Fake {
    memory: [u8; 256],
    online: bool,
    mid: u8,
    deaf: bool,
    written: Vec<u16>,
}

impl Fake {
    fn new() -> Self {
        let mut memory = [0; 256];
        // 1000 Hz, two stages, the second used: 800 and 1200.
        for (at, value) in [(0, 0x01), (2, 2), (4, 1), (0xA9, 4), (0xAD, 6)] {
            memory[at..at + 2].copy_from_slice(&talk::pair(value));
        }
        memory[0x0C..0x14].copy_from_slice(&[15, 15, 0, 0x37, 23, 23, 0, 0x27]);
        Self {
            memory,
            online: true,
            mid: 39,
            deaf: false,
            written: Vec::new(),
        }
    }

    fn reply(&mut self, frame: &[u8]) -> Vec<u8> {
        let address = u16::from_be_bytes([frame[3], frame[4]]);
        let at = usize::from(address);
        let length = usize::from(frame[5]);
        match frame[1] {
            ONLINE => v1(ONLINE, 0, &[u8::from(self.online)]),
            _ if !self.online => Vec::new(),
            IDENTITY_V1 => v1(IDENTITY_V1, 0, &[2, self.mid]),
            BATTERY_V1 => v1(BATTERY_V1, 0, &[100, 1, 0x10, 0x8E]),
            READ => v1(READ, address, &self.memory[at..at + length]),
            WRITE => {
                self.written.push(address);
                if !self.deaf {
                    self.memory[at..at + length].copy_from_slice(&frame[6..6 + length]);
                }
                Vec::new()
            }
            _ => Vec::new(),
        }
    }

    fn talk(&mut self, talk: &mut dyn Dialog) -> Settings {
        let mut reply = Vec::new();
        let mut exchanges = 0;
        while let Some(next) = talk.next() {
            exchanges += 1;
            assert!(exchanges < 200);
            if let Some(frame) = next.frame {
                assert!(guard::allowed(Family::Atk, frame.bytes()));
                reply = self.reply(frame.bytes());
            }
            if next.read {
                talk.answer(&reply);
            }
        }
        talk.settings()
    }

    fn battery(&mut self, ids: (u16, u16)) -> Found {
        let mut talk = Battery::new(model(ids));
        let mut reply = Vec::new();
        while let Some(next) = talk.next() {
            if let Some(frame) = next.frame {
                reply = self.reply(frame.bytes());
            }
            talk.answer(&reply);
        }
        talk.found().remove(0)
    }
}

fn run(talk: &mut Battery, replies: impl Fn(&[u8]) -> Vec<u8>) -> Found {
    let mut reply = Vec::new();
    while let Some(next) = talk.next() {
        if let Some(frame) = next.frame {
            reply = replies(frame.bytes());
        }
        talk.answer(&reply);
    }
    talk.found().remove(0)
}

#[test]
fn a_question_is_the_bytes_the_sources_recorded() {
    let identity = talk::Ask::Identity.bytes();
    assert_eq!(identity[..3], [8, 0x10, 0]);
    assert_eq!(identity[16], 0x3D);
    assert_eq!(talk::Ask::Battery.bytes()[16], 0x49);
    let firmware = talk::Ask::IdentityAt { behind: false }.bytes();
    assert_eq!(firmware[..9], [8, 0xCA, 0x72, 8, 0, 0, 0x4A, 6, 0]);
}

#[test]
fn a_mouse_says_its_name_and_battery_by_cable_and_receiver() {
    for ids in [CABLE, RECEIVER] {
        let found = Fake::new().battery(ids);
        assert_eq!(found.name.as_deref(), Some("ATK X1 PRO MAX"), "{ids:?}");
        assert_eq!(found.presence, Presence::On);
        assert_eq!((found.percent, found.charging), (Some(100), Some(true)));
    }
}

#[test]
fn a_switched_off_mouse_behind_a_receiver_is_off_and_an_unplugged_one_is_silent() {
    let mut off = Fake::new();
    off.online = false;
    assert_eq!(off.battery(RECEIVER).presence, Presence::Off);
    // By cable, or a receiver that is gone: nothing answers, and nothing is made up.
    for ids in [CABLE, RECEIVER] {
        let found = run(&mut Battery::new(model(ids)), |_| Vec::new());
        assert_eq!(found.presence, Presence::NoAnswer);
        assert_eq!((found.percent, found.name), (None, None));
    }
}

#[test]
fn a_wrong_answer_is_no_answer() {
    let mut bad = v1(IDENTITY_V1, 0, &[2, 39]);
    bad[16] ^= 1;
    for reply in [
        bad,
        v1(BATTERY_V1, 0, &[50, 0]),
        v2(IDENTITY_V2, 6, &[0, 2, 39]),
    ] {
        let found = run(&mut Battery::new(model(CABLE)), |_| reply.clone());
        assert_eq!(found.presence, Presence::NoAnswer);
    }
}

#[test]
fn a_mouse_of_the_second_protocol_is_asked_behind_its_receiver() {
    let replies = |frame: &[u8]| match frame[6] {
        LINK => v2(LINK, 1, &[1]),
        IDENTITY_V2 => v2(IDENTITY_V2, 6, &[0, 2, 13, 0, 0, 0]),
        CONFIG => v2(CONFIG, 17, &[0; 17]),
        BATTERY_V2 => v2(BATTERY_V2, 1, &[100, 0x30, 0x11]),
        CHARGING => v2(CHARGING, 1, &[0]),
        _ => Vec::new(),
    };
    let found = run(&mut Battery::new(model(NK_RECEIVER)), replies);
    assert_eq!(found.name.as_deref(), Some("ATK A9 Plus NK"));
    assert_eq!((found.percent, found.charging), (Some(100), Some(false)));
    // The receiver still knows the battery of a sleeping mouse; without its settings it is not shown.
    let asleep = |frame: &[u8]| {
        if frame[6] == CONFIG {
            Vec::new()
        } else {
            replies(frame)
        }
    };
    let found = run(&mut Battery::new(model(NK_RECEIVER)), asleep);
    assert_eq!((found.presence, found.percent), (Presence::NoAnswer, None));
    let gone = |_: &[u8]| v2(LINK, 1, &[0]);
    let found = run(&mut Battery::new(model(NK_RECEIVER)), gone);
    assert_eq!(found.presence, Presence::Off);
}

fn stages(values: &[u16], active: u8) -> InputSetting {
    InputSetting::DpiStages(DpiStages {
        stages: values.iter().map(|v| Dpi { x: *v, y: *v }).collect(),
        active,
    })
}

#[test]
fn settings_are_read_and_a_change_is_read_back() {
    let mut fake = Fake::new();
    let known = fake.talk(settings::read(model(CABLE), 0).expect("has").as_mut());
    let fields: Vec<_> = known.offers.iter().map(|o| o.field).collect();
    let wanted = [
        InputField::DpiStages,
        InputField::PollingRate,
        InputField::SleepAfter,
        InputField::Debounce,
    ];
    assert_eq!(fields, wanted);
    assert_eq!(known.values[0].1, Ok(stages(&[800, 1200], 1)));
    assert_eq!(known.values[1].1, Ok(InputSetting::PollingRate(1000)));
    assert_eq!(known.values[2].1, Ok(InputSetting::SleepAfter(60)));
    assert!(known.not_tried.is_empty());
    assert!(fake.written.is_empty());

    for setting in [
        stages(&[800, 1250], 0),
        InputSetting::PollingRate(500),
        InputSetting::SleepAfter(120),
        InputSetting::Debounce(1),
    ] {
        let mut talk = settings::change(model(CABLE), 0, &known, &setting).expect("offered");
        let after = fake.talk(talk.as_mut());
        assert_eq!(after.values, [(setting.field(), Ok(setting))]);
    }
    // Only the stage that differs, the stage in use, and each setting's own bytes.
    assert_eq!(fake.written, [0x10, 0x04, 0x00, 0xAD, 0xA9]);
}

#[test]
fn a_change_the_mouse_does_not_take_is_not_shown_as_done() {
    let mut fake = Fake::new();
    let known = fake.talk(settings::read(model(CABLE), 0).expect("has").as_mut());
    fake.deaf = true;
    let setting = InputSetting::PollingRate(500);
    let mut talk = settings::change(model(CABLE), 0, &known, &setting).expect("offered");
    let after = fake.talk(talk.as_mut());
    let old = InputSetting::PollingRate(1000);
    assert_eq!(after.values, [(InputField::PollingRate, Ok(old))]);
}

#[test]
fn a_cable_offers_no_more_than_1000_hz_unless_it_is_in_use() {
    let mut fake = Fake::new();
    let known = fake.talk(settings::read(model(CABLE), 0).expect("has").as_mut());
    let faster = InputSetting::PollingRate(2000);
    assert!(settings::change(model(CABLE), 0, &known, &faster).is_none());
    let known = fake.talk(settings::read(model(RECEIVER), 0).expect("has").as_mut());
    assert!(settings::change(model(RECEIVER), 0, &known, &faster).is_some());
}

#[test]
fn an_unlisted_mouse_has_no_settings_and_nothing_is_written() {
    let mut fake = Fake::new();
    fake.mid = 250;
    let known = fake.talk(settings::read(model(RECEIVER), 0).expect("has").as_mut());
    assert_eq!(known, Settings::default());
    // Its battery is still shown.
    assert_eq!(fake.battery(RECEIVER).percent, Some(100));
    // A mouse that changed under the same receiver gets no write meant for the other one.
    let other = Fake::new().talk(settings::read(model(RECEIVER), 0).expect("has").as_mut());
    let setting = InputSetting::PollingRate(500);
    let mut talk = settings::change(model(RECEIVER), 0, &other, &setting).expect("offered");
    fake.talk(talk.as_mut());
    assert!(fake.written.is_empty());
}

#[test]
fn a_mouse_nobody_tried_says_so() {
    let mut fake = Fake::new();
    fake.mid = 83;
    let known = fake.talk(settings::read(model(CABLE), 0).expect("has").as_mut());
    assert_eq!(known.not_tried.len(), known.offers.len());
}

#[test]
fn a_resolution_is_written_as_the_sources_write_it() {
    use super::dpi::{decode, encode};
    // Traces of the X1 Pro Max: 800 and 1200.
    let old = [15, 15, 0, 0x37];
    let same = Dpi { x: 1200, y: 1200 };
    assert_eq!(decode(Sensor::P3950, old), Some(Dpi { x: 800, y: 800 }));
    assert_eq!(encode(Sensor::P3950, same, old), Some([23, 23, 0, 0x27]));
    for sensor in [Sensor::P3395, Sensor::Ultra] {
        for v in [50, 400, 10_000, 10_050, 26_000] {
            let dpi = Dpi { x: v, y: v };
            let bytes = encode(sensor, dpi, old).expect("fits");
            assert_eq!(decode(sensor, bytes), Some(dpi), "{sensor:?} {v}");
        }
    }
    // Sensors the readings disagree about are not read or written.
    for sensor in [Sensor::Se, Sensor::P3955, Sensor::Stepped, Sensor::Unknown] {
        assert_eq!(decode(sensor, old), None);
        assert_eq!(encode(sensor, same, old), None);
    }
}

#[test]
fn nothing_that_pairs_resets_or_touches_buttons_can_be_built() {
    for command in [0x05_u8, 0x06, 0x09, 0x0D, 0x0F, 0x13, 0x5A, 0x5B] {
        let mut report = vec![8, command];
        report.resize(16, 0);
        let sum = report.iter().fold(0_u8, |a, b| a.wrapping_add(*b));
        report.push(0x55_u8.wrapping_sub(sum));
        assert!(Frame::new(Family::Atk, report).is_err(), "{command:02x}");
    }
    // A write into the buttons, or one whose check byte is wrong.
    for (address, data) in [(0x60_u16, vec![1, 0, 0, 0x54]), (0x00, vec![1, 1])] {
        let bytes = talk::Ask::Write { address, data }.bytes();
        assert!(Frame::new(Family::Atk, bytes).is_err(), "{address:#x}");
    }
}

#[test]
fn every_name_is_listed_once_and_in_order() {
    let keys: Vec<_> = identities::ROWS
        .iter()
        .map(|r| (r.0, r.1, r.2, r.3))
        .collect();
    assert!(keys.windows(2).all(|w| w[0] < w[1]));
}
