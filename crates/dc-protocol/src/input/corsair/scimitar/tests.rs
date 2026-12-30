//! The questions and their answers are those of `OpenMouse` mouse-protocol 76b1b26,
//! `captures/corsair-scimitar-rgb-elite/properties.hex` (iCUE with a real one), where a comment says so; the rest is synthetic.

use std::collections::BTreeMap;

use dc_core::ReadError;
use dc_core::input::{Dpi, InputField, InputSetting, LightZone};

use super::*;
use crate::input::settings::{Settings, change, read};
use crate::input::{Conversation, Presence, has_battery};

/// A mouse that keeps what is written to it. Each property is its value; a missing one is refused.
struct Mouse {
    properties: BTreeMap<u8, u16>,
    deaf: bool,
    written: Vec<Vec<u8>>,
    last: Vec<u8>,
}

impl Mouse {
    fn new() -> Self {
        Self {
            // `properties.hex`: mode 1, report rate 4, brightness 1000, angle snapping, DPI 1500.
            properties: BTreeMap::from([
                (0x12, 0x1BE3),
                (0x03, 1),
                (0x01, 4),
                (0x02, 1000),
                (0x21, 1500),
                (0x22, 1500),
                (0x07, 0),
            ]),
            deaf: false,
            written: Vec::new(),
            last: Vec::new(),
        }
    }

    fn take(&mut self, report: &[u8]) {
        assert_eq!(report.len(), 129, "reports of 128 bytes and no number");
        assert_eq!(&report[..2], &[0, 0x08]);
        let (command, property) = (report[2], report[3]);
        let mut answer = vec![0, 0, command, 0];
        if command == 0x01 {
            self.written.push(report[..8].to_vec());
            if !self.deaf {
                let value = u16::from_le_bytes([report[5], report[6]]);
                self.properties.insert(property, value);
            }
        } else if let Some(value) = self.properties.get(&property) {
            answer.extend(value.to_le_bytes());
        } else {
            answer[3] = 5;
        }
        answer.resize(129, 0);
        self.last = answer;
    }

    fn play(&mut self, mut dialog: Box<dyn Dialog>) -> Settings {
        let mut exchanges = 0_usize;
        while let Some(next) = dialog.next() {
            exchanges = exchanges.saturating_add(1);
            assert!(exchanges < 100, "it never ends");
            if let Some(frame) = next.frame {
                self.take(frame.bytes());
            }
            if next.read {
                dialog.answer(&self.last);
            }
        }
        dialog.settings()
    }
}

fn snapping(on: bool) -> InputSetting {
    InputSetting::StraightLines(on)
}

#[test]
fn it_is_listed_without_a_battery() {
    assert!(!has_battery(&MODEL));
    let mut mouse = Mouse::new();
    let mut talk = crate::input::corsair::Battery::new(&MODEL);
    let mut asked = Vec::new();
    while let Some(next) = talk.next() {
        if let Some(frame) = next.frame {
            asked.push(frame.bytes()[3]);
            mouse.take(frame.bytes());
        }
        if next.read {
            talk.answer(&mouse.last);
        }
    }
    assert_eq!(asked, [0x12]);
    assert_eq!(talk.found()[0].presence, Presence::On);
    assert_eq!(talk.found()[0].percent, None);
}

#[test]
fn its_settings_are_read_and_only_snapping_can_be_changed() {
    let said = Mouse::new().play(read(&MODEL, 0).unwrap());
    let fields: Vec<_> = said
        .offers
        .iter()
        .map(|o| (o.field, o.read_only.is_none()))
        .collect();
    assert_eq!(
        fields,
        [
            (InputField::PollingRate, false),
            (InputField::Brightness(LightZone::Whole), false),
            (InputField::Dpi, false),
            (InputField::StraightLines, true),
        ]
    );
    assert_eq!(said.values[0].1, Ok(InputSetting::PollingRate(1000)));
    assert_eq!(
        said.values[2].1,
        Ok(InputSetting::Dpi(Dpi { x: 1500, y: 1500 }))
    );
    assert_eq!(said.values[3].1, Ok(snapping(false)));
    assert_eq!(said.not_tried, []);
}

#[test]
fn snapping_is_written_in_hardware_mode_and_read_back() {
    let mut mouse = Mouse::new();
    let before = mouse.play(read(&MODEL, 0).unwrap());
    let after = mouse.play(change(&MODEL, 0, &before, &snapping(true)).unwrap());
    assert_eq!(
        after.values,
        [(InputField::StraightLines, Ok(snapping(true)))]
    );
    // `properties.hex`: `08 01 07 00 01`.
    assert_eq!(mouse.written, [[0, 0x08, 0x01, 0x07, 0, 1, 0, 0]]);
    mouse.deaf = true;
    let after = mouse.play(change(&MODEL, 0, &before, &snapping(false)).unwrap());
    assert_eq!(after.values[0].1, Ok(snapping(true)));
}

#[test]
fn a_mouse_that_another_program_holds_is_not_written_to() {
    let mut mouse = Mouse::new();
    let before = mouse.play(read(&MODEL, 0).unwrap());
    mouse.properties.insert(0x03, 2);
    let held = mouse.play(read(&MODEL, 0).unwrap());
    assert!(held.offers.iter().all(|o| o.read_only.is_some()));
    let after = mouse.play(change(&MODEL, 0, &before, &snapping(true)).unwrap());
    assert_eq!(after.values, []);
    assert_eq!(mouse.written, Vec::<Vec<u8>>::new());
}

#[test]
fn silence_after_the_write_is_not_a_value() {
    let mut mouse = Mouse::new();
    let before = mouse.play(read(&MODEL, 0).unwrap());
    let mut dialog = change(&MODEL, 0, &before, &snapping(true)).unwrap();
    let mut wrote = false;
    while let Some(next) = dialog.next() {
        if let Some(frame) = next.frame {
            wrote |= frame.bytes()[2] == 0x01;
            mouse.take(frame.bytes());
        }
        if next.read {
            dialog.answer(if wrote { &[] } else { &mouse.last });
        }
    }
    assert_eq!(dialog.settings().values[0].1, Err(ReadError::NoReply));
}

#[test]
fn only_this_mouse_gets_only_this_write() {
    let frame = write(&MODEL, 1).unwrap();
    assert!(crate::input::guard::Frame::new(Family::Corsair, frame.bytes().to_vec()).is_err());
    for other in crate::input::corsair::MODELS
        .iter()
        .filter(|m| m.product != 0x1BE3)
    {
        assert!(write(other, 1).is_err(), "{:04X}", other.product);
    }
    assert!(write(&MODEL, 2).is_err());
    for (at, byte) in [(3, 0x02), (3, 0x21), (3, 0x03), (1, 0x09), (7, 1)] {
        let mut wrong = frame.bytes().to_vec();
        wrong[at] = byte;
        assert!(write_command(&MODEL, &wrong).is_none(), "{at} {byte}");
    }
    // The other settings have no encoder, and the angle snapping of another model has none either.
    for product in [0x1B4C, 0x1BA6] {
        let other = crate::input::corsair::MODELS
            .iter()
            .find(|m| m.product == product)
            .unwrap();
        assert!(
            change(
                other,
                0,
                &Mouse::new().play(read(&MODEL, 0).unwrap()),
                &snapping(true)
            )
            .is_none()
        );
    }
}

#[test]
fn the_write_has_the_makers_app_and_two_more_sources() {
    let proofs = CHANGE.proofs;
    assert!(proofs.iter().any(|p| p.real) && proofs[0].url.contains("properties.hex"));
    assert!(proofs.iter().all(|p| p.url.contains("/blob/")));
    let owner = |url: &str| url.split('/').nth(3).map(str::to_owned);
    assert_ne!(owner(proofs[0].url), owner(proofs[1].url));
}
