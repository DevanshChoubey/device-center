//! Changes the light of a VIA keyboard, from version 11.
//!
//! What is set lasts until the power goes. So the light is read, set, read again, and only when it then is what was
//! asked for, it is kept: once for each change, because the memory wears out. When the light already is as asked, or did
//! not become so, nothing is kept.
//!
//! A keyboard rounds the brightness down to what it can do: 44 became 42 and 120 became 119 on a Keychron Q1 HE
//! (Sora-bluesky/kbd-signal 09a3e26f, `kbd_signal/via.py` L104-L110). [`LOSS`] allows for that. A backlight may have only
//! a few steps; there any step towards what was asked counts.

use dc_core::ReadError;
use dc_core::input::{InputField, InputSetting, Light, LightEffect, Limits, Offer};

use super::read::{
    BREATHING, CHANNELS, OFF, ONE_COLOUR, STEADY, brightness, effect, hue_and_saturation, raw,
};
use super::{Ask, LightForm, LightValue, Outcome, Question, version};
use crate::input::Exchange;
use crate::input::settings::{Dialog, Settings};

/// How much of 255 an RGB matrix may lose of a brightness.
const LOSS: u8 = 5;

type Value = [u8; 2];

/// Where the dialog stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Version,
    /// The light before the change.
    Before,
    /// Which of the writes.
    Set(usize),
    /// The light after it.
    After,
    Keep,
}

/// The dialog.
#[derive(Debug)]
pub(in crate::input) struct Change {
    form: LightForm,
    offer: Offer,
    wanted: Vec<(LightValue, Value)>,
    writes: Vec<(LightValue, Value)>,
    step: Step,
    question: Option<Question>,
    before: Vec<Value>,
    /// The values as they were read last; empty when they are not known.
    now: Vec<Value>,
    /// Whether the light is what was asked for, and is kept if it was changed.
    taken: bool,
}

/// Which light the keyboard has, by what it offers.
fn form(offers: &[Offer]) -> Option<LightForm> {
    offers.iter().find_map(|o| match &o.limits {
        Limits::Light { effects, .. } if o.read_only.is_none() => {
            Some(if effects.contains(&LightEffect::Off) {
                LightForm::Matrix
            } else {
                LightForm::Backlight
            })
        }
        Limits::Light { .. }
        | Limits::Fixed
        | Limits::Choices(_)
        | Limits::Range { .. }
        | Limits::Dpi { .. } => None,
    })
}

/// The bytes for what the light should do; `None` when it cannot do that.
fn wanted(form: LightForm, light: Light) -> Option<Vec<(LightValue, Value)>> {
    use LightEffect::{Breathing, Off, Other, Reactive, Spectrum, Static, Unknown, Wave};
    let matrix = form == LightForm::Matrix;
    // Its number, and whether it has a colour and a speed.
    let (number, tint, moves) = match light.effect {
        Off if matrix => (OFF, false, false),
        Static if matrix => (ONE_COLOUR, true, false),
        Static => (STEADY, false, false),
        Breathing if !matrix => (BREATHING, false, false),
        Unknown(number) => (number, matrix, matrix),
        Off | Breathing | Spectrum | Wave | Reactive | Other => return None,
    };
    if light.colour.is_some() && !tint || light.speed.is_some() && !moves {
        return None;
    }
    let mut wanted = vec![(LightValue::Effect, [number, 0])];
    if let Some(speed) = light.speed {
        wanted.push((LightValue::Speed, [speed, 0]));
    }
    if let Some(colour) = light.colour {
        wanted.push((LightValue::Colour, hue_and_saturation(colour)?));
    }
    Some(wanted)
}

impl Change {
    /// Changes the light to `setting`, which one of the offers in `known` takes. `None` when the light cannot do it.
    #[must_use]
    pub(in crate::input) fn new(known: &Settings, setting: &InputSetting) -> Option<Self> {
        let form = form(&known.offers)?;
        let offer = known.offers.iter().find(|o| o.takes(setting))?.clone();
        let wanted = if let InputSetting::Brightness(_, percent) = setting {
            vec![(LightValue::Brightness, [raw(*percent), 0])]
        } else if let InputSetting::Light(_, light) = setting {
            wanted(form, *light)?
        } else {
            return None;
        };
        Some(Self {
            form,
            offer,
            wanted,
            writes: Vec::new(),
            step: Step::Version,
            question: Some(Question::new(Ask::Version)),
            before: Vec::new(),
            now: Vec::new(),
            taken: false,
        })
    }

    /// Whether the light is what was asked for.
    fn is_as_asked(&self) -> bool {
        let of = |values: &[Value], value: LightValue| {
            let found = values.get(usize::from(value.place()));
            found.copied()
        };
        self.wanted.iter().all(|(value, want)| {
            let Some(now) = of(&self.now, *value) else {
                return false;
            };
            match value {
                LightValue::Brightness => self.is_near(want[0], now[0]),
                LightValue::Colour => now == *want,
                LightValue::Effect | LightValue::Speed => now[0] == want[0],
            }
        })
    }

    /// Whether a keyboard that was told `want` may say `now`.
    fn is_near(&self, want: u8, now: u8) -> bool {
        let Some(lost) = want.checked_sub(now) else {
            return false;
        };
        if now == 0 || lost == 0 {
            return lost == 0;
        }
        let before = self.before.first().map_or(want, |b| b[0]);
        let few_steps = self.form == LightForm::Backlight && now != before;
        // Rounding is down, so from below it must have gone up.
        lost <= LOSS || few_steps && (before > want || now > before)
    }

    fn read_from(&mut self, step: Step) -> Option<Ask> {
        self.step = step;
        self.now.clear();
        self.next_value()
    }

    /// The next value of the light; `None` when all are read.
    fn next_value(&self) -> Option<Ask> {
        let value = self.form.values().get(self.now.len())?;
        Some(Ask::Light(self.form, *value))
    }

    fn set(&mut self, index: usize) -> Option<Ask> {
        let Some((value, bytes)) = self.writes.get(index).copied() else {
            return self.read_from(Step::After);
        };
        self.step = Step::Set(index);
        Some(Ask::SetLight(self.form, value, bytes))
    }

    /// Takes in what came of the last question, and says what is next.
    fn after(&mut self, outcome: &Outcome) -> Option<Ask> {
        match self.step {
            Step::Version => {
                version(outcome).filter(|v| *v >= CHANNELS)?;
                self.read_from(Step::Before)
            }
            Step::Before | Step::After => {
                let Outcome::Values(values) = outcome else {
                    self.now.clear();
                    return None;
                };
                self.now.push(*values.first_chunk()?);
                if let Some(next) = self.next_value() {
                    return Some(next);
                }
                if self.step == Step::After {
                    return self.is_as_asked().then(|| {
                        self.step = Step::Keep;
                        Ask::SaveLight(self.form)
                    });
                }
                self.before.clone_from(&self.now);
                self.taken = self.is_as_asked();
                if self.taken {
                    return None;
                }
                let differs = |(value, want): &&(LightValue, Value)| {
                    self.now.get(usize::from(value.place())) != Some(want)
                };
                self.writes = self.wanted.iter().filter(differs).copied().collect();
                self.set(0)
            }
            // What the keyboard says to a change shows nothing, so the light is read in any case.
            Step::Set(index) => {
                self.now.clear();
                self.set(index.saturating_add(1))
            }
            Step::Keep => {
                self.taken = matches!(outcome, Outcome::Values(_));
                None
            }
        }
    }

    fn done(&mut self, outcome: &Outcome) {
        self.question = self.after(outcome).map(Question::new);
    }

    /// The setting as it is now.
    fn value(&self) -> Option<InputSetting> {
        if matches!(self.offer.field, InputField::Brightness(_)) {
            brightness(self.form, &self.now)
        } else {
            effect(self.form, &self.now)
        }
    }
}

impl Dialog for Change {
    fn next(&mut self) -> Option<Exchange> {
        loop {
            if let Some(exchange) = self.question.as_mut()?.next() {
                if let Step::Set(_) = self.step {
                    // From here on the light is not what was read before.
                    self.now.clear();
                }
                return Some(exchange);
            }
            self.done(&Outcome::Silent);
        }
    }

    fn answer(&mut self, report: &[u8]) {
        let outcome = self.question.as_mut().and_then(|q| q.answer(report));
        if let Some(outcome) = outcome {
            self.done(&outcome);
        }
    }

    fn settings(&self) -> Settings {
        Settings {
            offers: vec![self.offer.clone()],
            values: vec![(self.offer.field, self.value().ok_or(ReadError::NoReply))],
            not_tried: Vec::new(),
            stored: None,
        }
    }

    fn taken_as(&self) -> Option<InputSetting> {
        self.value().filter(|_| self.taken)
    }
}

#[cfg(test)]
mod tests;
