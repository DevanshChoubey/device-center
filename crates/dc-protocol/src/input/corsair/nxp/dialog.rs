//! Reading and changing the resolutions of an NXP mouse.
//!
//! A write is not answered. After a change the mouse is asked again, and only what it then says is the value
//! (rule H5). Before one, it is read in full: each stage keeps the colour it has.

use std::collections::VecDeque;
use std::time::Duration;

use dc_core::ReadError;
use dc_core::input::{Colour, Dpi, DpiStages, InputField, InputSetting, Limits, Offer};

use super::{
    CURRENT, IDENT, Ident, Known, MASK, MOUSE, READS, SENDS, SETTLE, SNAP, STAGE, Stage, answers,
    ident, known, packet, read_packet, stage_packet,
};
use crate::input::settings::{Dialog, Settings};
use crate::input::{Exchange, Family, Frame, Model};

const POLL_ONLY: &str =
    "The mouse starts again when this changes, so the change could not be confirmed";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Ident,
    Mask,
    Stage(u8),
    Snap,
    Current,
    /// A write, which is not answered.
    Write,
}

/// What was read of the mouse.
#[derive(Debug, Clone, Default)]
struct Seen {
    ident: Option<Ident>,
    mask: u8,
    stages: Vec<(u8, Stage)>,
    current: u8,
    snap: u8,
}

/// The change that was asked for.
#[derive(Debug, Clone)]
enum Change {
    Stages(DpiStages),
    Colours(Vec<Colour>),
    Snap(bool),
}

impl Change {
    fn of(setting: &InputSetting) -> Option<Self> {
        if let InputSetting::DpiStages(wanted) = setting {
            Some(Self::Stages(wanted.clone()))
        } else if let InputSetting::StageColours(wanted) = setting {
            Some(Self::Colours(wanted.clone()))
        } else if let InputSetting::StraightLines(on) = setting {
            Some(Self::Snap(*on))
        } else {
            None
        }
    }

    const fn field(&self) -> InputField {
        match self {
            Self::Stages(_) => InputField::DpiStages,
            Self::Colours(_) => InputField::StageColours,
            Self::Snap(_) => InputField::StraightLines,
        }
    }
}

impl Seen {
    fn on(&self, number: u8) -> bool {
        1u8.checked_shl(u32::from(number))
            .is_some_and(|bit| self.mask & bit != 0)
    }

    fn stage(&self, number: u8) -> Option<Stage> {
        self.stages.iter().find(|s| s.0 == number).map(|s| s.1)
    }

    /// The stages that are on, with their numbers.
    fn used(&self) -> Vec<(u8, Stage)> {
        self.stages
            .iter()
            .copied()
            .filter(|s| self.on(s.0))
            .collect()
    }

    fn colours(&self) -> Vec<Colour> {
        let used = self.used();
        used.iter()
            .map(|(_, s)| Colour {
                r: s.colour[0],
                g: s.colour[1],
                b: s.colour[2],
            })
            .collect()
    }

    fn snapping(&self) -> Result<bool, ReadError> {
        match self.snap {
            0 => Ok(false),
            1 => Ok(true),
            other => Err(ReadError::InvalidValue {
                what: "angle snapping",
                raw: u32::from(other),
            }),
        }
    }

    fn setting(&self, limits: (u16, u16)) -> Result<DpiStages, ReadError> {
        let used = self.used();
        let fits = |v: u16| (limits.0..=limits.1).contains(&v);
        if let Some((_, bad)) = used.iter().find(|(_, s)| !fits(s.x) || !fits(s.y)) {
            return Err(ReadError::InvalidValue {
                what: "resolution",
                raw: u32::from(if fits(bad.x) { bad.y } else { bad.x }),
            });
        }
        let active = used
            .iter()
            .position(|s| s.0 == self.current)
            .and_then(|at| u8::try_from(at).ok())
            .ok_or(ReadError::InvalidValue {
                what: "stage in use",
                raw: u32::from(self.current),
            })?;
        Ok(DpiStages {
            stages: used.iter().map(|(_, s)| Dpi { x: s.x, y: s.y }).collect(),
            active,
        })
    }
}

/// Reads, and for a change writes and reads again.
#[derive(Debug)]
struct Talk {
    model: &'static Model,
    known: &'static Known,
    steps: VecDeque<(Step, Vec<u8>)>,
    change: Option<Change>,
    /// Whether anything was written.
    wrote: bool,
    sends: u8,
    reads: u8,
    seen: Seen,
    failed: bool,
}

/// Asks `model` for its settings.
#[must_use]
pub fn read(model: &'static Model) -> Option<Box<dyn Dialog>> {
    Talk::new(model, None).map(|t| Box::new(t) as Box<dyn Dialog>)
}

/// Changes `setting`; `None` for one this module does not change.
#[must_use]
pub fn change(
    model: &'static Model,
    before: &Settings,
    setting: &InputSetting,
) -> Option<Box<dyn Dialog>> {
    let wanted = Change::of(setting)?;
    let field = wanted.field();
    if !before.values.iter().any(|(f, v)| *f == field && v.is_ok()) {
        return None;
    }
    Talk::new(model, Some(wanted)).map(|t| Box::new(t) as Box<dyn Dialog>)
}

impl Talk {
    fn new(model: &'static Model, change: Option<Change>) -> Option<Self> {
        Some(Self {
            model,
            known: known(model)?,
            steps: VecDeque::from([(Step::Ident, read_packet(IDENT, 0))]),
            change,
            wrote: false,
            sends: 0,
            reads: 0,
            seen: Seen::default(),
            failed: false,
        })
    }

    /// The questions for everything that can change.
    fn ask_all(&mut self) {
        self.seen.stages.clear();
        self.steps.push_back((Step::Mask, read_packet(MOUSE, MASK)));
        for number in 1..=self.model.variant {
            let step = (Step::Stage(number), read_packet(MOUSE, STAGE | number));
            self.steps.push_back(step);
        }
        self.steps.push_back((Step::Snap, read_packet(MOUSE, SNAP)));
        self.steps
            .push_back((Step::Current, read_packet(MOUSE, CURRENT)));
    }

    /// The writes of the change, then the same questions again.
    fn write_all(&mut self) {
        match self.change.clone() {
            None => return,
            Some(Change::Stages(wanted)) => self.write_stages(&wanted),
            Some(Change::Colours(wanted)) => self.write_colours(&wanted),
            Some(Change::Snap(on)) => {
                let write = packet(&[super::SET, MOUSE, SNAP, 0, u8::from(on)]);
                self.steps.push_back((Step::Write, write));
            }
        }
        if !self.failed {
            self.ask_all();
        }
    }

    /// Writes every stage whose colour differs, with the resolution it has.
    fn write_colours(&mut self, wanted: &[Colour]) {
        let used = self.seen.used();
        if used.len() != wanted.len() {
            self.failed = true;
            return;
        }
        for ((number, stage), colour) in used.into_iter().zip(wanted) {
            let new = Stage {
                colour: [colour.r, colour.g, colour.b],
                ..stage
            };
            if new != stage {
                self.steps
                    .push_back((Step::Write, stage_packet(number, new)));
            }
        }
    }

    fn write_stages(&mut self, wanted: &DpiStages) {
        let used: Vec<u8> = self.seen.used().iter().map(|s| s.0).collect();
        let numbers: Vec<u8> = (1..=self.model.variant).take(wanted.stages.len()).collect();
        let Some(&chosen) = numbers.get(usize::from(wanted.active)) else {
            self.failed = true;
            return;
        };
        if numbers.len() != wanted.stages.len() {
            self.failed = true;
            return;
        }
        if numbers != used {
            let mask = numbers.iter().fold(self.seen.mask & 1, |mask, n| {
                mask | 1u8.checked_shl(u32::from(*n)).unwrap_or(0)
            });
            let write = packet(&[super::SET, MOUSE, MASK, 0, mask]);
            self.steps.push_back((Step::Write, write));
        }
        let spare = self.seen.used().first().map_or([0; 3], |s| s.1.colour);
        for (&number, dpi) in numbers.iter().zip(&wanted.stages) {
            let old = self.seen.stage(number);
            // One that was off may have no colour: it gets the first stage's.
            let colour = old
                .map(|s| s.colour)
                .filter(|c| *c != [0; 3])
                .unwrap_or(spare);
            let new = Stage {
                x: dpi.x,
                y: dpi.y,
                colour,
            };
            if old != Some(new) || !used.contains(&number) {
                self.steps
                    .push_back((Step::Write, stage_packet(number, new)));
            }
        }
        let select = packet(&[super::SET, MOUSE, CURRENT, 0, chosen]);
        self.steps.push_back((Step::Write, select));
    }

    fn take(&mut self, step: Step, report: &[u8]) -> bool {
        let at = |i: usize| report.get(i).copied();
        match step {
            Step::Ident => {
                let Some(said) = ident(report, self.model) else {
                    return false;
                };
                self.seen.ident = Some(said);
                if said.firmware == self.known.firmware {
                    self.ask_all();
                }
            }
            Step::Mask => self.seen.mask = at(4).unwrap_or(0),
            Step::Stage(number) => {
                let Some(&[xh, xl, yh, yl, r, g, b]) =
                    report.get(5..12).and_then(<[u8]>::first_chunk::<7>)
                else {
                    return false;
                };
                let stage = Stage {
                    x: u16::from_be_bytes([xh, xl]),
                    y: u16::from_be_bytes([yh, yl]),
                    colour: [r, g, b],
                };
                self.seen.stages.push((number, stage));
            }
            Step::Snap => self.seen.snap = at(4).unwrap_or(u8::MAX),
            Step::Current => self.seen.current = at(4).unwrap_or(0),
            Step::Write => {}
        }
        true
    }

    /// The front question is over; after the last one of the first reading, the writes are queued.
    fn advance(&mut self) {
        let done = self.steps.pop_front().map(|s| s.0);
        (self.sends, self.reads) = (0, 0);
        if done == Some(Step::Current) && !self.wrote {
            self.write_all();
        }
    }

    fn rate(&self) -> Option<Result<InputSetting, ReadError>> {
        let interval = self.seen.ident?.interval;
        Some(match interval {
            1 => Ok(InputSetting::PollingRate(1000)),
            2 => Ok(InputSetting::PollingRate(500)),
            4 => Ok(InputSetting::PollingRate(250)),
            8 => Ok(InputSetting::PollingRate(125)),
            other => Err(ReadError::InvalidValue {
                what: "report rate",
                raw: u32::from(other),
            }),
        })
    }

    fn stages_offer(&self) -> Offer {
        let (min, max) = self.known.dpi;
        Offer {
            field: InputField::DpiStages,
            limits: Limits::Dpi {
                fewest: 1,
                min,
                max,
                step: 1,
                stages: self.model.variant,
            },
            read_only: None,
            kept: false,
        }
    }
}

impl Dialog for Talk {
    fn next(&mut self) -> Option<Exchange> {
        if self.failed {
            return None;
        }
        let (step, report) = self.steps.front()?;
        let (step, report) = (*step, report.clone());
        let again = self.reads > 0 && self.reads < READS;
        if !again && self.sends >= SENDS {
            self.failed = true;
            return None;
        }
        let frame = if again {
            None
        } else {
            let Ok(frame) = Frame::new(Family::CorsairNxp, report) else {
                self.failed = true;
                return None;
            };
            self.sends = self.sends.saturating_add(1);
            self.reads = 0;
            Some(frame)
        };
        let read = step != Step::Write;
        if !read {
            self.wrote = true;
            self.advance();
        }
        Some(Exchange {
            frame,
            wait: if again {
                Duration::from_millis(10)
            } else {
                SETTLE
            },
            read,
        })
    }

    fn answer(&mut self, report: &[u8]) {
        let Some((step, asked)) = self.steps.front() else {
            return;
        };
        let (step, ours) = (*step, answers(report, asked));
        self.reads = self.reads.saturating_add(1);
        if ours && self.take(step, report) {
            self.advance();
        }
    }

    fn settings(&self) -> Settings {
        let mut settings = Settings::default();
        let complete = !self.failed && self.steps.is_empty();
        let same_firmware = self
            .seen
            .ident
            .is_some_and(|i| i.firmware == self.known.firmware);
        let change = self.change.as_ref().map(Change::field);
        // What was read before a failure is shown, but never as the outcome of a change.
        let shown = same_firmware && (complete || self.wrote);
        if shown {
            self.put_mouse(&mut settings, complete, change, &[InputField::DpiStages]);
        }
        if let Some(rate) = self.rate().filter(|_| change.is_none()) {
            settings.offers.push(Offer {
                field: InputField::PollingRate,
                limits: Limits::Choices(vec![125, 250, 500, 1000]),
                read_only: Some(POLL_ONLY.to_owned()),
                kept: true,
            });
            settings.values.push((InputField::PollingRate, rate));
        }
        if shown {
            let more = [InputField::StageColours, InputField::StraightLines];
            self.put_mouse(&mut settings, complete, change, &more);
        }
        settings
    }
}

impl Talk {
    /// The offers and values of the stages and of angle snapping; after a change, only what was changed.
    fn put_mouse(
        &self,
        settings: &mut Settings,
        complete: bool,
        change: Option<InputField>,
        wanted: &[InputField],
    ) {
        let value = |found: Result<InputSetting, ReadError>| {
            if complete {
                found
            } else {
                Err(ReadError::NoReply)
            }
        };
        let stages = self
            .seen
            .setting(self.known.dpi)
            .map(InputSetting::DpiStages);
        let colours = Ok(InputSetting::StageColours(self.seen.colours()));
        let snap = self.seen.snapping().map(InputSetting::StraightLines);
        let fixed = |field| Offer {
            field,
            limits: Limits::Fixed,
            read_only: None,
            kept: false,
        };
        let all = [
            (self.stages_offer(), stages),
            (fixed(InputField::StageColours), colours),
            (fixed(InputField::StraightLines), snap),
        ];
        for (offer, found) in all {
            let field = offer.field;
            if !wanted.contains(&field) || change.is_some_and(|changed| changed != field) {
                continue;
            }
            settings.offers.push(offer);
            if field == InputField::DpiStages && !self.known.counts_seen && change.is_none() {
                settings.not_tried.push(field);
            }
            settings.values.push((field, value(found)));
        }
    }
}
