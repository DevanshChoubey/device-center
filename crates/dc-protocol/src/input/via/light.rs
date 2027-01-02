//! Changes a light of a VIA keyboard.
//!
//! What is set lasts until the power goes. So the light is read, set, read again, and only when it then is what was
//! asked for, it is kept: once for each change, because the memory wears out. When the light already is as asked, or did
//! not become so, nothing is kept.
//!
//! The light below the keys, the LED matrix and the light up to version 10: what was read before is also set again when the
//! change did not become what was asked for. Their firmware ignores some changes, such as a brightness while the light is off.
//!
//! A keyboard rounds the brightness down to what it can do: 44 became 42 and 120 became 119 on a Keychron Q1 HE
//! (Sora-bluesky/kbd-signal 09a3e26f, `kbd_signal/via.py` L104-L110). [`LOSS`] allows for that. A backlight may have only
//! a few steps; there any step towards what was asked counts.

use dc_core::ReadError;
use dc_core::input::{InputField, InputSetting, Light, LightEffect, LightZone, Limits, Offer};

use super::read::{
    BREATHING, OFF, ONE_COLOUR, STEADY, brightness, effect, hue_and_saturation, raw,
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
    /// Which of the writes that set it as it was.
    Back(usize),
    /// The light after those.
    Restored,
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
    /// Whether it is kept: not, when it is to be gone with the power.
    keeps: bool,
}

/// Which light `field` is of, by what the keyboard offers.
fn form(offers: &[Offer], field: InputField) -> Option<LightForm> {
    let (InputField::Brightness(zone) | InputField::Light(zone)) = field else {
        return None;
    };
    match zone {
        LightZone::Whole => return Some(LightForm::One),
        LightZone::Below => return Some(LightForm::Below),
        LightZone::Keys => {}
        LightZone::Logo
        | LightZone::Wheel
        | LightZone::Strip
        | LightZone::Sides
        | LightZone::Stages => return None,
    }
    let light = offers
        .iter()
        .find(|o| o.field == InputField::Light(zone) && o.read_only.is_none())?;
    match &light.limits {
        Limits::Light { colours: true, .. } => Some(LightForm::Matrix),
        Limits::Light { speeds: 0, .. } => Some(LightForm::Backlight),
        Limits::Light { .. } => Some(LightForm::Leds),
        Limits::Fixed | Limits::Choices(_) | Limits::Range { .. } | Limits::Dpi { .. } => None,
    }
}

/// The bytes for what the light should do; `None` when it cannot do that.
fn wanted(form: LightForm, light: Light) -> Option<Vec<(LightValue, Value)>> {
    use LightEffect::{
        Breathing, BreathingRandom, BreathingTwo, Off, Other, Reactive, Ripple, Spectrum,
        Starlight, Static, Unknown, Wave, WaveBack,
    };
    let matrix = form != LightForm::Backlight;
    let coloured = matrix && form != LightForm::Leds;
    // Its number, and whether it has a colour and a speed.
    let (number, tint, moves) = match light.effect {
        Off if matrix => (OFF, false, false),
        Static if matrix => (ONE_COLOUR, coloured, false),
        Static => (STEADY, false, false),
        Breathing if !matrix => (BREATHING, false, false),
        Unknown(number) => (number, coloured, matrix),
        Off | Breathing | BreathingTwo | BreathingRandom | Spectrum | Wave | WaveBack
        | Reactive | Starlight | Ripple | Other => return None,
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
        let form = form(&known.offers, setting.field())?;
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
            keeps: true,
        })
    }

    /// The same change, never kept: the firmware changes the light in its working memory (`super::super::unstored`).
    pub(in crate::input) fn for_now(mut self) -> Self {
        self.keeps = false;
        self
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

    /// What sets the light as it was before. A light that is off may take nothing else, so it goes off last.
    fn way_back(&self) -> Vec<(LightValue, Value)> {
        let values = self.form.values().iter().copied();
        let both = self.before.iter().zip(&self.now);
        let mut back: Vec<_> = values
            .zip(both)
            .filter(|(_, (before, now))| before != now)
            .map(|(value, (before, _))| (value, *before))
            .collect();
        back.sort_by_key(|(value, before)| match (value, before[0]) {
            (LightValue::Effect, OFF) => 2,
            (LightValue::Effect, _) => 0,
            (LightValue::Brightness | LightValue::Speed | LightValue::Colour, _) => 1,
        });
        back
    }

    fn set_back(&mut self, index: usize) -> Option<Ask> {
        let Some((value, bytes)) = self.writes.get(index).copied() else {
            return self.read_from(Step::Restored);
        };
        self.step = Step::Back(index);
        Some(Ask::SetLight(self.form, value, bytes))
    }

    /// Takes in what came of the last question, and says what is next.
    fn after(&mut self, outcome: &Outcome) -> Option<Ask> {
        match self.step {
            Step::Version => {
                version(outcome).filter(|v| self.form.is_of(*v))?;
                self.read_from(Step::Before)
            }
            Step::Before | Step::After | Step::Restored => {
                let Outcome::Values(values) = outcome else {
                    self.now.clear();
                    return None;
                };
                self.now.push(*values.first_chunk()?);
                if let Some(next) = self.next_value() {
                    return Some(next);
                }
                if self.step == Step::Restored {
                    return None;
                }
                if self.step == Step::After {
                    if self.is_as_asked() {
                        if !self.keeps {
                            self.taken = true;
                            return None;
                        }
                        self.step = Step::Keep;
                        return Some(Ask::SaveLight(self.form));
                    }
                    if !self.form.is_put_back() {
                        return None;
                    }
                    self.writes = self.way_back();
                    return if self.writes.is_empty() {
                        None
                    } else {
                        self.set_back(0)
                    };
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
            Step::Back(index) => {
                self.now.clear();
                self.set_back(index.saturating_add(1))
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
                if let Step::Set(_) | Step::Back(_) = self.step {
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
            new_effects: Vec::new(),
            offers: vec![self.offer.clone()],
            values: vec![(self.offer.field, self.value().ok_or(ReadError::NoReply))],
            not_tried: Vec::new(),
            stored: None,
            unstored: Vec::new(),
            stage_by_button: false,
            by_hand_only: false,
        }
    }

    fn taken_as(&self) -> Option<InputSetting> {
        self.value().filter(|_| self.taken)
    }
}

#[cfg(test)]
mod tests;
