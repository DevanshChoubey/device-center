//! Answers are those captured from an Ironclaw RGB (`OpenMouse` mouse-protocol da38edb5,
//! `captures/corsair-ironclaw-rgb/README.md` 15-23) where a comment says so; the rest is synthetic.

use std::collections::BTreeMap;

use dc_core::ReadError;
use dc_core::input::{Colour, Dpi, DpiStages, InputField, InputSetting, Unstored};
use proptest::prelude::*;

use super::*;
use crate::input::settings::{Dialog, Settings, change, read};
use crate::input::unstored;

/// A mouse that keeps what is written to it.
struct Mouse {
    product: u16,
    firmware: u16,
    mask: u8,
    current: u8,
    stages: BTreeMap<u8, Stage>,
    /// Angle snapping.
    snap: u8,
    /// Whether writes do nothing.
    deaf: bool,
    written: Vec<Vec<u8>>,
    last: Vec<u8>,
}

impl Mouse {
    /// The captured state: stage 0 and stage 1 at 1600, stages 0 and 1 on, stage 1 in use.
    fn ironclaw() -> Self {
        let stage = |colour| Stage {
            x: 1600,
            y: 1600,
            colour,
        };
        Self {
            product: 0x1B5D,
            firmware: 0x0324,
            mask: 0x03,
            current: 1,
            stages: BTreeMap::from([(0, stage([0xFF, 0xFF, 0])), (1, stage([0, 0xBF, 0xFF]))]),
            // Off, as captured: `captures/corsair-ironclaw-rgb/README.md` 20.
            snap: 0,
            deaf: false,
            written: Vec::new(),
            last: vec![0; REPORT],
        }
    }

    /// The Nightsword of the capture, after it was plugged in again.
    fn nightsword() -> Self {
        let blue = [0, 0xBF, 0xFF];
        let stage = |n: u8, x, colour| (n, Stage { x, y: x, colour });
        Self {
            product: 0x1B5C,
            firmware: 0x0341,
            mask: 0x0F,
            stages: BTreeMap::from([
                stage(0, 800, [0xFF, 0xFF, 0]),
                stage(1, 1500, blue),
                stage(2, 3000, blue),
                stage(3, 6000, blue),
            ]),
            ..Self::ironclaw()
        }
    }

    fn take(&mut self, report: &[u8]) {
        assert!(command_of(report).is_some(), "{report:?}");
        if report[0] == SET {
            self.written.push(report[..12].to_vec());
            if self.deaf {
                return;
            }
            match report[2] {
                CURRENT => self.current = report[4],
                MASK => self.mask = report[4],
                SNAP => self.snap = report[4],
                part if self.mask & (1 << (part ^ STAGE)) == 0 => {}
                part => {
                    let value =
                        |at: usize| u16::from_le_bytes(*report[at..].first_chunk().unwrap());
                    let stage = Stage {
                        x: value(5),
                        y: value(7),
                        colour: [report[9], report[10], report[11]],
                    };
                    self.stages.insert(part ^ STAGE, stage);
                }
            }
            return;
        }
        let mut answer = report[..4].to_vec();
        match (report[1], report[2]) {
            (IDENT, _) => {
                let [fl, fh] = self.firmware.to_le_bytes();
                let [pl, ph] = self.product.to_le_bytes();
                answer.extend([1, 1, 0, 1, fl, fh, 5, 3, 0x1C, 0x1B, pl, ph, 1]);
            }
            (_, MASK) => answer.push(self.mask),
            (_, SNAP) => answer.push(self.snap),
            (_, part) => {
                let stage = if part == CURRENT {
                    answer.push(self.current);
                    self.stages.get(&self.current)
                } else {
                    answer.push(0);
                    self.stages.get(&(part ^ STAGE))
                };
                if let Some(s) = stage {
                    answer.extend(s.x.to_be_bytes());
                    answer.extend(s.y.to_be_bytes());
                    answer.extend(s.colour);
                }
            }
        }
        answer.resize(REPORT, 0);
        self.last = answer;
    }

    fn play(&mut self, mut dialog: Box<dyn Dialog>) -> Settings {
        let mut exchanges = 0_usize;
        while let Some(next) = dialog.next() {
            exchanges = exchanges.saturating_add(1);
            assert!(exchanges < 200, "it never ends");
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

fn stages(values: &[u16], active: u8) -> InputSetting {
    InputSetting::DpiStages(DpiStages {
        stages: values.iter().map(|&v| Dpi { x: v, y: v }).collect(),
        active,
    })
}

#[test]
fn the_captured_mouse_is_read() {
    let said = Mouse::ironclaw().play(read(&MODELS[0], 0).unwrap());
    assert_eq!(said.values[0].1, Ok(stages(&[1600], 0)));
    assert_eq!(said.values[1].1, Ok(InputSetting::PollingRate(1000)));
    assert!(said.offers[0].read_only.is_none());
    assert!(said.offers[1].read_only.is_some());
}

#[test]
fn a_change_is_written_and_then_read_back() {
    let mut mouse = Mouse::ironclaw();
    let before = mouse.play(read(&MODELS[0], 0).unwrap());
    let wanted = stages(&[400, 800, 3200], 2);
    let after = mouse.play(change(&MODELS[0], 0, &before, &wanted).unwrap());
    assert_eq!(after.values, [(wanted.field(), Ok(wanted))]);
    assert_eq!((mouse.mask, mouse.current), (0x0F, 3));
    // The held stage is left as it was; new stages get the first stage's colour.
    assert_eq!(mouse.stages[&0].x, 1600);
    assert_eq!(mouse.stages[&3].colour, [0, 0xBF, 0xFF]);
    // Low byte first.
    assert_eq!(
        mouse.written[1],
        [
            0x07, 0x13, 0xD1, 0, 0, 0x90, 0x01, 0x90, 0x01, 0, 0xBF, 0xFF
        ]
    );
}

#[test]
fn a_mouse_that_does_not_keep_it_says_the_old_value() {
    let mut mouse = Mouse::ironclaw();
    let before = mouse.play(read(&MODELS[0], 0).unwrap());
    mouse.deaf = true;
    let after = mouse.play(change(&MODELS[0], 0, &before, &stages(&[800], 0)).unwrap());
    assert_eq!(after.values[0].1, Ok(stages(&[1600], 0)));
}

#[test]
fn silence_after_a_write_is_not_a_value() {
    let mut mouse = Mouse::ironclaw();
    let before = mouse.play(read(&MODELS[0], 0).unwrap());
    let mut dialog = change(&MODELS[0], 0, &before, &stages(&[800], 0)).unwrap();
    let mut wrote = false;
    while let Some(next) = dialog.next() {
        if let Some(frame) = next.frame {
            wrote |= frame.bytes()[0] == SET;
            mouse.take(frame.bytes());
        }
        if next.read {
            dialog.answer(if wrote { &[] } else { &mouse.last });
        }
    }
    assert_eq!(dialog.settings().values[0].1, Err(ReadError::NoReply));
}

#[test]
fn another_firmware_is_not_decoded_and_nothing_is_written() {
    let mut mouse = Mouse::ironclaw();
    let before = mouse.play(read(&MODELS[0], 0).unwrap());
    mouse.firmware = 0x0400;
    let said = mouse.play(read(&MODELS[0], 0).unwrap());
    assert_eq!(said.offers.len(), 1, "the report rate only");
    let after = mouse.play(change(&MODELS[0], 0, &before, &stages(&[800], 0)).unwrap());
    assert_eq!(after.values, []);
    assert_eq!(mouse.written, Vec::<Vec<u8>>::new());
}

// derived-upstream: mouse-protocol da38edb5, captures/corsair-nightsword/PROTOCOL.md 93-99 (three stages on, mask 0F, the
// fourth and fifth empty) and 132: a stage that is off ignores its resolution, so it is switched on first.
#[test]
fn a_nightsword_gets_more_stages_and_each_is_on_before_it_is_written() {
    let model = &MODELS[1];
    let mut mouse = Mouse::nightsword();
    let before = mouse.play(read(model, 0).unwrap());
    assert_eq!(before.values[0].1, Ok(stages(&[1500, 3000, 6000], 0)));
    // Nobody was seen to do it; on the Ironclaw somebody was.
    assert_eq!(before.not_tried, [dc_core::input::InputField::DpiStages]);
    let ironclaw = Mouse::ironclaw().play(read(&MODELS[0], 0).unwrap());
    assert_eq!(ironclaw.not_tried, []);
    for wanted in [stages(&[400, 800, 1600, 3200, 6400], 4), stages(&[800], 0)] {
        let after = mouse.play(change(model, 0, &before, &wanted).unwrap());
        assert_eq!(after.values, [(wanted.field(), Ok(wanted))]);
        assert_eq!(mouse.mask & 1, 1, "the held stage stays on");
        assert_eq!(mouse.stages[&0].x, 800);
    }
    let mut six = stages(&[800; 5], 0);
    if let InputSetting::DpiStages(s) = &mut six {
        s.stages.push(Dpi { x: 800, y: 800 });
    }
    assert!(change(model, 0, &before, &six).is_none());
}

#[test]
fn values_outside_the_limits_send_nothing() {
    let mut mouse = Mouse::ironclaw();
    let before = mouse.play(read(&MODELS[0], 0).unwrap());
    for wrong in [
        stages(&[199], 0),
        stages(&[18_001], 0),
        stages(&[], 0),
        stages(&[800], 1),
        stages(&[800; 4], 0),
    ] {
        assert!(
            change(&MODELS[0], 0, &before, &wrong).is_none(),
            "{wrong:?}"
        );
    }
}

#[test]
fn the_guard_takes_only_what_is_built() {
    let frame = |start: &[u8]| Frame::new(Family::CorsairNxp, packet(start));
    let refused: [&[u8]; 17] = [
        &[0x07, 0x02, 0xAA],                         // bootloader
        &[0x07, 0x02],                               // reset
        &[0x07, 0x04, 0x02],                         // software mode
        &[0x07, 0x05, 0x02, 0, 1],                   // software lights
        &[0x07, 0x0C],                               // firmware
        &[0x07, 0x0A, 0, 0, 1],                      // report rate
        &[0x07, 0x13, 0xD1, 1],                      // a stored profile
        &[0x07, 0x13, 0x02, 1, 1],                   // a stored profile
        &[0x07, 0x13, 0x02, 0, 6],                   // no such stage
        &[0x07, 0x13, 0x05, 0, 1],                   // only the held stage
        &[0x07, 0x13, 0xD0, 0, 0, 0x20, 3, 0x20, 3], // the held stage
        &[0x07, 0x13, 0xD1, 0, 0, 99, 0, 99, 0],     // too slow
        &[0x07, 0x13, 0xD1, 0, 1, 0x20, 3, 0x20, 3], // a wrong flag
        &[0x0E, 0x13, 0xD6],                         // no such stage
        &[0x07, 0x13, 0x04, 0, 2],                   // snapping is on or off
        &[0x07, 0x13, 0x04, 1, 1],                   // a stored profile
        &[0x07, 0x13, 0x03, 0, 1],                   // lift height, one source
    ];
    for start in refused {
        assert!(frame(start).is_err(), "{start:?}");
    }
    assert!(frame(&[0x07, 0x13, 0x02, 0, 1]).is_ok());
    assert!(frame(&[0x07, 0x13, 0x04, 0, 1]).is_ok());
}

proptest! {
    #[test]
    fn any_answers_end(
        answers in proptest::collection::vec(proptest::collection::vec(any::<u8>(), 0..70), 0..60),
    ) {
        let mut dialog = read(&MODELS[0], 0).unwrap();
        let mut answers = answers.iter();
        let mut exchanges = 0_usize;
        while let Some(next) = dialog.next() {
            exchanges = exchanges.saturating_add(1);
            prop_assert!(exchanges < 200);
            if next.read {
                dialog.answer(answers.next().map_or(&[], Vec::as_slice));
            }
        }
        prop_assert!(dialog.settings().offers.iter().all(|o| o.read_only.is_some()));
    }
}

#[test]
fn only_the_stages_of_the_nightsword_are_open_to_games() {
    let open = |mouse: &mut Mouse, model: &'static Model| {
        let known = mouse.play(read(model, 0).unwrap());
        (unstored::of(model, &known), known)
    };
    let nightsword = MODELS.iter().find(|m| m.product == 0x1B5C).unwrap();
    let mut mouse = Mouse::nightsword();
    let (all, known) = open(&mut mouse, nightsword);
    assert_eq!(all, [(InputField::DpiStages, Unstored::Any)]);
    let wanted = stages(&[400, 800], 0);
    let after = mouse.play(unstored::change(nightsword, 0, &known, &wanted).unwrap());
    assert_eq!(after.values, [(wanted.field(), Ok(wanted))]);
    assert_eq!(open(&mut Mouse::ironclaw(), &MODELS[0]).0, []);
}

fn colour(red: u8, green: u8, blue: u8) -> Colour {
    Colour {
        r: red,
        g: green,
        b: blue,
    }
}

fn value(said: &Settings, field: InputField) -> InputSetting {
    let found = said.values.iter().find(|v| v.0 == field);
    found.unwrap().1.clone().unwrap()
}

// derived-upstream: mouse-protocol da38edb5, `captures/corsair-nightsword/write-probe.txt` L6 and L14-L17 (snapping
// read, switched on and off, read back), and `captures/corsair-ironclaw-rgb/README.md` 28-29 (stage colour, snapping).
#[test]
fn snapping_and_the_colour_of_each_stage_are_read() {
    let said = Mouse::nightsword().play(read(&MODELS[1], 0).unwrap());
    let blue = colour(0, 0xBF, 0xFF);
    assert_eq!(
        value(&said, InputField::StageColours),
        InputSetting::StageColours(vec![blue; 3])
    );
    assert_eq!(
        value(&said, InputField::StraightLines),
        InputSetting::StraightLines(false)
    );
    let fields = [InputField::StageColours, InputField::StraightLines];
    for offer in said.offers.iter().filter(|o| fields.contains(&o.field)) {
        assert_eq!(offer.read_only, None, "{:?}", offer.field);
        assert!(!offer.kept, "lost when unplugged");
    }
}

#[test]
fn snapping_is_one_value_and_is_read_back() {
    let mut mouse = Mouse::nightsword();
    let before = mouse.play(read(&MODELS[1], 0).unwrap());
    let wanted = InputSetting::StraightLines(true);
    let after = mouse.play(change(&MODELS[1], 0, &before, &wanted).unwrap());
    assert_eq!(after.values, [(InputField::StraightLines, Ok(wanted))]);
    assert_eq!(
        mouse.written,
        [[0x07, 0x13, 0x04, 0, 1, 0, 0, 0, 0, 0, 0, 0]]
    );
    mouse.deaf = true;
    let after =
        mouse.play(change(&MODELS[1], 0, &before, &InputSetting::StraightLines(false)).unwrap());
    assert_eq!(after.values[0].1, Ok(InputSetting::StraightLines(true)));
}

#[test]
fn a_colour_is_written_with_the_resolution_the_stage_has() {
    let mut mouse = Mouse::nightsword();
    let before = mouse.play(read(&MODELS[1], 0).unwrap());
    let red = colour(0xFF, 0, 0);
    let blue = colour(0, 0xBF, 0xFF);
    let wanted = InputSetting::StageColours(vec![blue, red, blue]);
    let after = mouse.play(change(&MODELS[1], 0, &before, &wanted).unwrap());
    assert_eq!(after.values, [(InputField::StageColours, Ok(wanted))]);
    // Only the stage whose colour changed, with its resolution of 3000 as it was.
    assert_eq!(
        mouse.written,
        [[0x07, 0x13, 0xD2, 0, 0, 0xB8, 0x0B, 0xB8, 0x0B, 0xFF, 0, 0]]
    );
    assert_eq!((mouse.mask, mouse.current), (0x0F, 1));
    // As many colours as there are stages, or nothing is sent.
    let mut other = mouse.play(read(&MODELS[1], 0).unwrap());
    other.values.retain(|v| v.0 == InputField::StageColours);
    let two = InputSetting::StageColours(vec![red; 2]);
    let after = mouse.play(change(&MODELS[1], 0, &other, &two).unwrap());
    assert_eq!(mouse.written.len(), 1);
    assert_eq!(after.values, []);
}
