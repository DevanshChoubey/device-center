//! Asks a VIA keyboard for what it has: its light, its layers and its layout options.

use dc_core::ReadError;
use dc_core::input::{
    Colour, InputField, InputSetting, Light, LightEffect, LightZone, Limits, Offer,
};

use super::{Ask, LightForm, LightValue, Outcome, Question, version};
use crate::input::Exchange;
use crate::input::settings::{Dialog, Settings};

/// Why nothing can be changed.
const READ_ONLY: &str = "Device Center only reads the settings of VIA keyboards for now";

/// The dialog. It asks for the version first, and for nothing else unless the answer is right.
#[derive(Debug)]
pub struct Read {
    question: Option<Question>,
    version: Option<u8>,
    layers: Option<Outcome>,
    layout: Option<Outcome>,
    /// The first two bytes of each value of the light, in order, up to the first that did not come.
    light: Vec<[u8; 2]>,
}

impl Read {
    /// Starts asking.
    #[must_use]
    pub fn new() -> Self {
        Self {
            question: Some(Question::new(Ask::Version)),
            version: None,
            layers: None,
            layout: None,
            light: Vec::new(),
        }
    }

    fn form(&self) -> LightForm {
        if self.version.is_some_and(|v| v >= 11) {
            LightForm::Matrix
        } else {
            LightForm::One
        }
    }

    /// Keeps what came of `ask`, and says what to ask next.
    fn after(&mut self, ask: Ask, outcome: Outcome) -> Option<Ask> {
        match ask {
            Ask::Version => {
                self.version = version(&outcome);
                self.version.map(|_| Ask::Layers)
            }
            Ask::Layers => {
                self.layers = Some(outcome);
                Some(Ask::LayoutOptions)
            }
            Ask::LayoutOptions => {
                self.layout = Some(outcome);
                Some(Ask::Light(self.form(), LightValue::Brightness))
            }
            Ask::Light(form, _) => match outcome {
                Outcome::Values(values) => {
                    self.light.push(*values.first_chunk()?);
                    let next = LightValue::ALL.get(self.light.len())?;
                    Some(Ask::Light(form, *next))
                }
                // It has no such light, or none that it tells of.
                Outcome::Refused | Outcome::Silent => None,
            },
        }
    }

    fn done(&mut self, ask: Ask, outcome: Outcome) {
        self.question = self.after(ask, outcome).map(Question::new);
    }

    /// The light. Firmware that does not know a value may send the question back as it was, with zeros: only a
    /// value that is not 0 shows that there is a light, and then a 0 beside it is a real one.
    fn light(&self) -> Vec<(Limits, InputField, Result<InputSetting, ReadError>)> {
        if self.light.iter().flatten().all(|b| *b == 0) {
            return Vec::new();
        }
        let zone = match self.form() {
            LightForm::One => LightZone::Whole,
            LightForm::Matrix => LightZone::Keys,
        };
        let value = |v: LightValue| self.light.get(usize::from(v.place())).copied();
        let brightness = value(LightValue::Brightness)
            .map(|[raw, _]| InputSetting::Brightness(zone, percent(raw)))
            .ok_or(ReadError::NoReply);
        let light = value(LightValue::Effect).map(|[effect, _]| match effect {
            0 => Light {
                effect: LightEffect::Off,
                colour: None,
                speed: None,
            },
            number => Light {
                effect: LightEffect::Unknown(number),
                colour: value(LightValue::Colour).map(|[hue, saturation]| colour(hue, saturation)),
                speed: value(LightValue::Speed).map(|[speed, _]| speed),
            },
        });
        vec![
            (
                Limits::Range {
                    min: 0,
                    max: 100,
                    step: 1,
                },
                InputField::Brightness(zone),
                brightness,
            ),
            (
                Limits::Light {
                    effects: Vec::new(),
                    speeds: u8::MAX,
                    colours: true,
                },
                InputField::Light(zone),
                light
                    .map(|l| InputSetting::Light(zone, l))
                    .ok_or(ReadError::NoReply),
            ),
        ]
    }
}

impl Default for Read {
    fn default() -> Self {
        Self::new()
    }
}

/// `raw` of 255, in percent. One that is on is never 0.
fn percent(raw: u8) -> u8 {
    let raw = u32::from(raw);
    u8::try_from(raw.saturating_mul(100).div_ceil(255)).unwrap_or(100)
}

/// The colour of a hue and a saturation, both of 255, at full brightness.
fn colour(hue: u8, saturation: u8) -> Colour {
    let six = u16::from(hue).saturating_mul(6);
    let [sector, along] = six.to_be_bytes();
    // 255 without `part` of 255 of the saturation.
    let less = |part: u8| {
        let taken = u16::from(saturation).saturating_mul(u16::from(part)) / 255;
        u8::MAX.saturating_sub(u8::try_from(taken).unwrap_or(u8::MAX))
    };
    let (low, falling, rising) = (
        less(u8::MAX),
        less(along),
        less(u8::MAX.saturating_sub(along)),
    );
    let (r, g, b) = match sector {
        0 => (u8::MAX, rising, low),
        1 => (falling, u8::MAX, low),
        2 => (low, u8::MAX, rising),
        3 => (low, falling, u8::MAX),
        4 => (rising, low, u8::MAX),
        _ => (u8::MAX, low, falling),
    };
    Colour { r, g, b }
}

/// The value in what came of a question. `read` gives `None` for one that says nothing.
fn value(
    outcome: &Outcome,
    read: impl Fn(&[u8]) -> Option<InputSetting>,
) -> Result<InputSetting, ReadError> {
    match outcome {
        Outcome::Values(values) => read(values).ok_or(ReadError::NotReported),
        Outcome::Refused => Err(ReadError::NotReported),
        Outcome::Silent => Err(ReadError::NoReply),
    }
}

impl Dialog for Read {
    fn next(&mut self) -> Option<Exchange> {
        loop {
            let question = self.question.as_mut()?;
            let ask = question.ask;
            if let Some(exchange) = question.next() {
                return Some(exchange);
            }
            self.done(ask, Outcome::Silent);
        }
    }

    fn answer(&mut self, report: &[u8]) {
        let Some(question) = self.question.as_mut() else {
            return;
        };
        let ask = question.ask;
        if let Some(outcome) = question.answer(report) {
            self.done(ask, outcome);
        }
    }

    fn settings(&self) -> Settings {
        let mut all = self.light();
        if let Some(outcome) = &self.layers {
            // 0 layers cannot be: it is the question sent back.
            let layers = value(outcome, |v| match v {
                [0, ..] | [] => None,
                [count, ..] => Some(InputSetting::Layers(*count)),
            });
            all.push((Limits::Fixed, InputField::Layers, layers));
        }
        if let Some(outcome) = &self.layout {
            let layout = value(outcome, |v| {
                let raw = u32::from_be_bytes(*v.first_chunk()?);
                Some(InputSetting::LayoutOptions(raw))
            });
            all.push((Limits::Fixed, InputField::LayoutOptions, layout));
        }
        let mut settings = Settings::default();
        for (limits, field, value) in all {
            settings.offers.push(Offer {
                field,
                limits,
                read_only: Some(READ_ONLY.to_owned()),
                kept: true,
            });
            settings.values.push((field, value));
        }
        settings
    }
}
