use std::collections::BTreeMap;

use super::*;
use crate::headsets::models::MODELS as HEADSETS;
use crate::input::corsair::MODELS as INPUTS;

/// What goes wrong with the made-up device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Wrong {
    Nothing,
    /// It answers nothing from this many reports on.
    SilentFrom(usize),
    /// It refuses every change but that of the mode.
    Refuses,
    /// It takes a change and forgets it on the way back.
    Forgets,
    /// It never goes back.
    Stays,
    /// It says nothing to the way back, and goes.
    QuietBack,
    /// Another program has it.
    Taken,
}

/// A made-up device that obeys the rules of the real ones: no change in its own mode.
struct Fake {
    device: Device,
    values: BTreeMap<u8, u32>,
    before: BTreeMap<u8, u32>,
    wrong: Wrong,
    log: Vec<String>,
    noted: bool,
}

impl Fake {
    fn new(device: Device, wrong: Wrong) -> Self {
        let mode = if wrong == Wrong::Taken { TAKEN } else { OWN };
        let values: BTreeMap<u8, u32> = [
            (MODE, mode),
            (0x02, 1000),
            (0x4F, 1),
            (0x1F, 0x8000_0007),
            (0x46, 1),
            (0x47, 300),
            (0x0D, 1),
            (0x0E, 900_000),
        ]
        .into();
        Self {
            device,
            before: values.clone(),
            values,
            wrong,
            log: Vec::new(),
            noted: false,
        }
    }

    fn answer(&mut self, frame: &Frame) -> Option<Vec<u8>> {
        let bytes = frame.bytes();
        let (command, number) = (bytes[2], bytes[3]);
        let value = u32::from_le_bytes(*bytes[5..].first_chunk().unwrap());
        let sent = self.log.iter().filter(|l| *l != "note").count();
        self.log.push(if command == SET {
            format!("set {number:02x} {value}")
        } else {
            format!("ask {number:02x}")
        });
        if matches!(self.wrong, Wrong::SilentFrom(n) if sent >= n) {
            return None;
        }
        let own = self.values[&MODE] == OWN;
        let mut status = 0;
        let mut said = 0;
        if command == GET {
            said = self.values[&number];
        } else if number == MODE {
            assert!(value == OWN || self.noted, "mode 2 without a note");
            if value == OWN && self.wrong == Wrong::Stays {
                status = 3;
            } else {
                self.values.insert(MODE, value);
                if value == OWN && self.wrong == Wrong::Forgets {
                    self.values.clone_from(&self.before);
                }
                if value == OWN && self.wrong == Wrong::QuietBack {
                    return None;
                }
            }
        } else if own || self.wrong == Wrong::Refuses {
            status = if self.device == Device::Ironclaw {
                3
            } else {
                9
            };
        } else {
            self.values.insert(number, value);
        }
        let head = if self.device == Device::Ironclaw {
            [0, 0]
        } else {
            [1, 1]
        };
        Some([&head[..], &[command, status], &said.to_le_bytes(), &[0; 8]].concat())
    }

    fn run(&mut self, visit: &mut Visit) -> End {
        for _ in 0..100 {
            match visit.step() {
                Step::Send(frame) => match self.answer(&frame) {
                    Some(report) => {
                        // The volume wheel and another report come between.
                        assert!(!visit.heard(&[0x0E, 1, 2, 0, 1, 0, 0, 0]));
                        assert!(visit.heard(&report));
                    }
                    None => visit.silence(),
                },
                Step::Note => {
                    self.noted = true;
                    self.log.push("note".to_owned());
                    visit.noted(true);
                }
                Step::Forget => {
                    assert_eq!(self.values[&MODE], OWN, "let go of the note too early");
                    self.noted = false;
                    visit.forgotten();
                }
                Step::End(end) => return end,
            }
        }
        panic!("the visit has no end: {:?}", self.log);
    }
}

fn visit(wrong: Wrong) -> (End, Fake) {
    let mut fake = Fake::new(Device::Ironclaw, wrong);
    let mut visit = Visit::new(Device::Ironclaw, Change::Brightness(60)).unwrap();
    let end = fake.run(&mut visit);
    assert_eq!(visit.owes(), fake.noted, "{wrong:?}");
    (end, fake)
}

// derived-doc: the frames of OpenMouse mouse-protocol ef29e64, `src/corsair/bragi.ts` L17-L21, and of HeadsetControl 17fc34f,
// `corsair_virtuoso_xt.hpp` L24-L37.
#[test]
fn the_reports_are_those_of_the_sources() {
    let start = |f: &Frame, n: usize| f.bytes()[..n].to_vec();
    let mouse = frame(Device::Ironclaw, SET, 0x02, 600);
    assert_eq!(start(&mouse, 8), [0, 8, 1, 2, 0, 0x58, 2, 0]);
    assert_eq!(mouse.bytes().len(), 65);
    let head = frame(Device::VirtuosoXt, SET, 0x0E, 900_000);
    assert_eq!(start(&head, 9), [2, 9, 1, 0x0E, 0, 0xA0, 0xBB, 0x0D, 0]);
    assert_eq!(head.bytes().len(), 64);
    assert_eq!(start(&way_back(Device::Ironclaw), 6), [0, 8, 1, 3, 0, 1]);
    assert_eq!(start(&way_back(Device::VirtuosoXt), 6), [2, 9, 1, 3, 0, 1]);
    assert_eq!(start(&ask_mode(Device::VirtuosoXt), 5), [2, 9, 2, 3, 0]);
}

#[test]
fn a_visit_saves_its_note_first_and_reads_again_in_the_devices_own_mode() {
    let (end, fake) = visit(Wrong::Nothing);
    assert_eq!(end, End::Confirmed);
    assert_eq!(
        fake.log,
        [
            "ask 03",
            "ask 03",
            "ask 02",
            "ask 02",
            "note",
            "set 03 2",
            "set 02 600",
            "set 03 1",
            "ask 03",
            "ask 03",
            "ask 02",
            "ask 02"
        ]
    );
}

#[test]
fn a_change_of_two_numbers_is_one_visit() {
    for (change, sets) in [
        (Change::Sidetone(45), &["set 46 1", "set 47 450"][..]),
        // Off leaves the level as it was.
        (Change::Sidetone(0), &["set 46 0"]),
        (Change::PowerOff(30), &["set 0d 1", "set 0e 1800000"]),
        (Change::PowerOff(0), &["set 0d 0"]),
        (Change::Brightness(0), &["set 02 0"]),
    ] {
        let mut fake = Fake::new(Device::VirtuosoXt, Wrong::Nothing);
        let mut visit = Visit::new(Device::VirtuosoXt, change).unwrap();
        assert_eq!(fake.run(&mut visit), End::Confirmed);
        let sent = fake.log.iter().filter(|l| l.starts_with("set"));
        let sent: Vec<&str> = sent.map(String::as_str).collect();
        assert_eq!(sent, [&["set 03 2"], sets, &["set 03 1"]].concat());
        assert_eq!(visit.old().len(), sets.len());
    }
}

#[test]
fn whatever_goes_wrong_leads_to_the_way_back() {
    assert_eq!(visit(Wrong::Refuses).0, End::NotConfirmed);
    assert_eq!(visit(Wrong::Forgets).0, End::NotConfirmed);
    // The device says that it is back, although it was silent about the way.
    assert_eq!(visit(Wrong::QuietBack).0, End::Confirmed);
    let (end, fake) = visit(Wrong::Stays);
    assert_eq!(end, End::Owed);
    assert!(fake.noted, "the note stays");
    assert_eq!(fake.log.iter().filter(|l| *l == "set 03 1").count(), 3);
    // Silence at every single place.
    for from in 0..11 {
        let (end, fake) = visit(Wrong::SilentFrom(from));
        let switched = fake.log.iter().any(|l| l == "set 03 2");
        assert_eq!(switched, from >= 4, "{from}");
        if switched {
            assert!(fake.log.iter().any(|l| l == "set 03 1"), "{from}");
        }
        assert_eq!(
            end,
            match from {
                0..=3 => End::NoAnswer,
                4..=8 => End::Owed,
                _ => End::NotConfirmed,
            },
            "{from}: {:?}",
            fake.log
        );
    }
}

#[test]
fn nothing_is_sent_to_a_device_that_another_program_has_or_without_a_note() {
    let (end, fake) = visit(Wrong::Taken);
    assert_eq!(end, End::AnotherProgram);
    assert_eq!(fake.log, ["ask 03", "ask 03"]);
    let mut fake = Fake::new(Device::Ironclaw, Wrong::Nothing);
    let mut visit = Visit::new(Device::Ironclaw, Change::Stage(2)).unwrap();
    while visit.step() != Step::Note {
        let Step::Send(frame) = visit.step() else {
            panic!("{:?}", visit.step())
        };
        let report = fake.answer(&frame).unwrap();
        assert!(visit.heard(&report));
    }
    visit.noted(false);
    assert_eq!(visit.step(), Step::End(End::NoNote));
    assert!(!fake.log.iter().any(|l| l.starts_with("set")));
}

#[test]
fn hurrying_ends_on_the_way_back_at_every_place() {
    for stop in 0..14 {
        let mut fake = Fake::new(Device::Ironclaw, Wrong::Nothing);
        let mut visit = Visit::new(Device::Ironclaw, Change::Brightness(60)).unwrap();
        for _ in 0..stop {
            match visit.step() {
                Step::Send(frame) => {
                    let report = fake.answer(&frame).unwrap();
                    visit.heard(&report);
                }
                Step::Note => {
                    fake.noted = true;
                    visit.noted(true);
                }
                Step::Forget => {
                    fake.noted = false;
                    visit.forgotten();
                }
                Step::End(_) => break,
            }
        }
        visit.hurry();
        fake.run(&mut visit);
        assert_eq!(fake.values[&MODE], OWN, "{stop}");
        assert!(!fake.noted, "{stop}");
        assert!(!visit.owes(), "{stop}");
    }
}

#[test]
fn what_is_owed_is_sent_first_and_only_that() {
    let mut fake = Fake::new(Device::Ironclaw, Wrong::Nothing);
    (fake.noted, _) = (true, fake.values.insert(MODE, TAKEN));
    let mut visit = Visit::way_back(Device::Ironclaw);
    assert!(visit.owes());
    assert_eq!(fake.run(&mut visit), End::Back);
    let asked = ["ask 03", "ask 03"];
    assert_eq!(fake.log, [&asked[..], &["set 03 1"], &asked].concat());
    assert!(!fake.noted);
    // Another one of the same model, or one that went back by itself: nothing is changed on it.
    let mut fake = Fake::new(Device::Ironclaw, Wrong::Nothing);
    assert_eq!(fake.run(&mut Visit::way_back(Device::Ironclaw)), End::Back);
    assert_eq!(fake.log, asked);
    // One that says nothing is sent it all the same, and the note stays.
    let mut fake = Fake::new(Device::Ironclaw, Wrong::SilentFrom(0));
    fake.noted = true;
    assert_eq!(fake.run(&mut Visit::way_back(Device::Ironclaw)), End::Owed);
    assert_eq!(fake.log.iter().filter(|l| *l == "set 03 1").count(), 3);
    assert!(fake.noted);
}

#[test]
fn only_the_two_devices_and_only_their_settings() {
    for (device, change) in [
        (Device::Ironclaw, Change::Sidetone(1)),
        (Device::Ironclaw, Change::PowerOff(1)),
        (Device::VirtuosoXt, Change::Stage(0)),
    ] {
        assert_eq!(Visit::new(device, change).unwrap_err(), Refused::NotHere);
    }
    for (device, change) in [
        (Device::Ironclaw, Change::Brightness(101)),
        (Device::Ironclaw, Change::Stage(5)),
        (Device::VirtuosoXt, Change::Sidetone(101)),
        (Device::VirtuosoXt, Change::PowerOff(91)),
    ] {
        assert_eq!(Visit::new(device, change).unwrap_err(), Refused::Value);
    }
    assert_eq!(
        question(Device::VirtuosoXt, Property::Stages),
        Err(Refused::NotHere)
    );
    let stages = SENT.iter().find(|s| s.property == Some(Property::Stages));
    assert!(!stages.unwrap().changes, "only asked");
    // Every id there can be, those of all our models among them.
    let open: Vec<u16> = (0..=u16::MAX)
        .filter(|p| device(CORSAIR, *p).is_some())
        .collect();
    assert_eq!(open, [0x0A64, 0x1B4C]);
    let inputs = INPUTS.iter().map(|m| (m.vendor, m.product));
    let headsets = HEADSETS
        .iter()
        .flat_map(|m| m.products.iter().map(|p| (m.vendor, *p)));
    for (vendor, product) in inputs.chain(headsets) {
        let is = (vendor, product) == (CORSAIR, 0x0A64) || (vendor, product) == (CORSAIR, 0x1B4C);
        assert_eq!(
            device(vendor, product).is_some(),
            is,
            "{vendor:04x}:{product:04x}"
        );
    }
}

#[test]
fn every_number_has_its_run_on_a_real_one() {
    for s in SENT {
        let number = s.property.map_or(MODE, Property::number);
        assert_eq!(s.basis.lacks(u16::from(number)), None, "{s:?}");
    }
    // Polling rate and lift-off of the mouse: closed, for the reasons above.
    for closed in [0x01, 0x06] {
        assert!(
            SENT.iter()
                .all(|s| s.property.is_none_or(|p| p.number() != closed))
        );
    }
}
