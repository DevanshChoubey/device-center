//! Asks a VIA keyboard for what it has: its light, its layers and its layout options.

use dc_core::ReadError;
use dc_core::input::{
    Colour, InputField, InputSetting, Light, LightEffect, LightZone, Limits, Offer,
};

use super::keychron::{More, Reading};
use super::{Ask, LightForm, LightValue, Outcome, Question, version};
use crate::input::Exchange;
use crate::input::settings::{Dialog, Settings};

/// Why these can only be read.
const READ_ONLY: &str = "Device Center only reads this setting of VIA keyboards";

/// From this version on, each light has a channel.
pub(super) const CHANNELS: u8 = 11;
/// The effect that is no light.
pub(super) const OFF: u8 = 0;
/// The effect of an RGB matrix that is one colour all over: Sora-bluesky/kbd-signal 09a3e26f, `README.md` L249, on two
/// Keychron keyboards, and `FrameworkComputer/qmk_hid` 621ef711, `README.md` L177-L181. The other numbers depend on what
/// the maker built in.
pub(super) const ONE_COLOUR: u8 = 1;
/// The two effects of a backlight: linder3hs/lofree-flow-2 ebf12833, `Sources/Flow2Kit/ViaReport.swift` L32-L48, and
/// remap-keys/remap 6f41d2f4, `src/services/hid/WebHid.ts` L643-L650.
pub(super) const STEADY: u8 = 0;
pub(super) const BREATHING: u8 = 1;
/// The steps the brightness is chosen in, in percent. A keyboard rounds what it is told, by up to 2 percent.
const STEP: u16 = 5;

/// The dialog. It asks for the version first, and for nothing else unless the answer is right.
#[derive(Debug)]
pub struct Read {
    question: Option<Question>,
    version: Option<u8>,
    layers: Option<Outcome>,
    layout: Option<Outcome>,
    form: LightForm,
    /// The first two bytes of each value of the light of that form, in order, up to the first that did not come.
    light: Vec<[u8; 2]>,
    /// The lights that said something, each with its values.
    lights: Vec<(LightForm, Vec<[u8; 2]>)>,
    /// What a Keychron keyboard has beside; `None` for any other, which is not asked.
    more: Option<Reading>,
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
            form: LightForm::One,
            light: Vec::new(),
            lights: Vec::new(),
            more: None,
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
                if self.version.is_some_and(|v| v >= CHANNELS) {
                    self.form = LightForm::Matrix;
                }
                Some(Ask::Light(self.form, LightValue::Brightness))
            }
            Ask::Light(form, _) => {
                if let Outcome::Values(values) = outcome {
                    self.light.push(*values.first_chunk()?);
                    if let Some(next) = form.values().get(self.light.len()) {
                        return Some(Ask::Light(form, *next));
                    }
                }
                self.next_light().or_else(|| {
                    self.more.as_ref()?;
                    Some(Ask::More(More::Which))
                })
            }
            Ask::More(more) => {
                let next = self.more.as_mut()?.after(more, &outcome)?;
                Some(Ask::More(next))
            }
            // Not asked here.
            Ask::Keys(..)
            | Ask::Key(_)
            | Ask::Vial(_)
            | Ask::SetKey(..)
            | Ask::SetLight(..)
            | Ask::SaveLight(_)
            | Ask::Knob(..)
            | Ask::Settings(_)
            | Ask::Setting(_)
            | Ask::SetKnob(..)
            | Ask::SetLayout(_)
            | Ask::SetSetting(..)
            | Ask::Colours(_)
            | Ask::Hall(_) => None,
        }
    }

    /// Keeps the light that was asked for, when it said something, and goes to the next one.
    fn next_light(&mut self) -> Option<Ask> {
        let light = std::mem::take(&mut self.light);
        let there = says_something(&light);
        if there {
            self.lights.push((self.form, light));
        }
        // The keys have one light. Without the first it may be one of the simpler ones.
        self.form = match self.form {
            LightForm::Matrix if !there => LightForm::Backlight,
            LightForm::Backlight
                if !there && self.version.is_some_and(|v| LightForm::Leds.is_of(v)) =>
            {
                LightForm::Leds
            }
            LightForm::Matrix | LightForm::Backlight | LightForm::Leds => LightForm::Below,
            LightForm::One | LightForm::Below => return None,
        };
        Some(Ask::Light(self.form, LightValue::Brightness))
    }

    /// The lights so far, with the one that is being asked for.
    fn all_lights(&self) -> impl Iterator<Item = (LightForm, &[[u8; 2]])> {
        let done = self
            .lights
            .iter()
            .map(|(form, light)| (*form, light.as_slice()));
        done.chain([(self.form, self.light.as_slice())])
    }

    fn done(&mut self, ask: Ask, outcome: Outcome) {
        self.question = self.after(ask, outcome).map(Question::new);
    }
}

/// Whether these values are of a light. Firmware that does not know a value may send the question back as it was, with
/// zeros: only one that is not 0 shows that there is a light, and then a 0 beside it is a real one.
fn says_something(light: &[[u8; 2]]) -> bool {
    light.iter().flatten().any(|b| *b != 0)
}

/// Which part of the keyboard a light is.
pub(super) fn zone(form: LightForm) -> LightZone {
    match form {
        LightForm::One => LightZone::Whole,
        LightForm::Matrix | LightForm::Backlight | LightForm::Leds => LightZone::Keys,
        LightForm::Below => LightZone::Below,
    }
}

/// How bright the light is, from its values.
pub(super) fn brightness(form: LightForm, light: &[[u8; 2]]) -> Option<InputSetting> {
    let [raw, _] = light.first()?;
    Some(InputSetting::Brightness(zone(form), percent(*raw)))
}

/// What the light does, from its values.
pub(super) fn effect(form: LightForm, light: &[[u8; 2]]) -> Option<InputSetting> {
    let value = |v: LightValue| light.get(usize::from(v.place())).copied();
    let [number, _] = value(LightValue::Effect)?;
    let plain = |effect| Light {
        effect,
        colour: None,
        second: None,
        speed: None,
    };
    let tint = value(LightValue::Colour).map(|[hue, saturation]| colour(hue, saturation));
    let light = match (form, number) {
        (LightForm::Backlight, STEADY) => plain(LightEffect::Static),
        (LightForm::Backlight, BREATHING) => plain(LightEffect::Breathing),
        (LightForm::Backlight, number) => plain(LightEffect::Unknown(number)),
        (_, OFF) => plain(LightEffect::Off),
        (_, ONE_COLOUR) => Light {
            colour: tint,
            ..plain(LightEffect::Static)
        },
        (_, number) => Light {
            effect: LightEffect::Unknown(number),
            colour: tint,
            second: None,
            // It is kept for the light below the keys, and none of its effects uses it.
            speed: value(LightValue::Speed)
                .map(|[speed, _]| speed)
                .filter(|_| form != LightForm::Below),
        },
    };
    Some(InputSetting::Light(zone(form), light))
}

type Offered = (Offer, Result<InputSetting, ReadError>);

/// The brightness and the effect of the light, and what they can be.
fn light(form: LightForm, light: &[[u8; 2]]) -> Vec<Offered> {
    if !says_something(light) {
        return Vec::new();
    }
    let does = effect(form, light);
    let (mut effects, speeds) = match form {
        LightForm::Matrix => (vec![LightEffect::Off, LightEffect::Static], u8::MAX),
        LightForm::Below => (vec![LightEffect::Off, LightEffect::Static], 0),
        // Such firmware never says that its light is off, and it knows four speeds (diude1/Matrix-Vial-Light 6d85506,
        // `README.md` lines 264 to 283, measured; QMK before bc6f8dc8, `quantum/via.c`).
        LightForm::One => (vec![LightEffect::Static], 3),
        // Which numbers mean what has one source.
        LightForm::Leds => (Vec::new(), u8::MAX),
        LightForm::Backlight => (vec![LightEffect::Static, LightEffect::Breathing], 0),
    };
    // Only the number of the others is known. The one it has now can keep it with another colour or speed.
    if let Some(InputSetting::Light(_, now)) = &does
        && !effects.contains(&now.effect)
    {
        effects.push(now.effect);
    }
    let bright = Offer {
        field: InputField::Brightness(zone(form)),
        limits: Limits::Range {
            min: 0,
            max: 100,
            step: STEP,
        },
        read_only: None,
        kept: form.survives_unplugging(),
    };
    let does_what = Offer {
        field: InputField::Light(zone(form)),
        limits: Limits::Light {
            effects,
            speeds,
            timed: Vec::new(),
            // The others have one colour of their own.
            colours: form.values().contains(&LightValue::Colour),
        },
        read_only: None,
        kept: form.survives_unplugging(),
    };
    vec![
        (bright, brightness(form, light).ok_or(ReadError::NoReply)),
        (does_what, does.ok_or(ReadError::NoReply)),
    ]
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

/// The byte for a brightness; [`percent`] gives the same percent back.
pub(super) fn raw(percent: u8) -> u8 {
    let percent = u32::from(percent.min(100));
    u8::try_from(percent.saturating_mul(255) / 100).unwrap_or(u8::MAX)
}

/// The hue and the saturation of a colour. How dark it is, is lost: that is the brightness. `None` for black.
pub(super) fn hue_and_saturation(Colour { r, g, b }: Colour) -> Option<[u8; 2]> {
    let (most, least) = (r.max(g).max(b), r.min(g).min(b));
    let range = i32::from(most.saturating_sub(least));
    let near = |part: i32, whole: i32| {
        let half = whole / 2;
        part.saturating_add(half).checked_div_euclid(whole)
    };
    let saturation = near(range.saturating_mul(255), i32::from(most))?;
    if range == 0 {
        return Some([0, 0]);
    }
    let [red, green, blue] = [r, g, b].map(i32::from);
    // 256 for each sixth of the circle.
    let (from, part) = if most == r {
        (0, green.saturating_sub(blue))
    } else if most == g {
        (512, blue.saturating_sub(red))
    } else {
        (1024, red.saturating_sub(green))
    };
    let along = near(part.saturating_mul(256), range)?.saturating_add(from);
    let hue = near(along, 6)?.rem_euclid(256);
    Some([u8::try_from(hue).ok()?, u8::try_from(saturation).ok()?])
}

/// The colour the light shows for `wanted`, at full brightness. `None` for black.
pub(in crate::input) fn nearest(wanted: Colour) -> Option<Colour> {
    let [hue, saturation] = hue_and_saturation(wanted)?;
    Some(colour(hue, saturation))
}

/// The colour of a hue and a saturation, both of 255, at full brightness.
pub(in crate::input) fn colour(hue: u8, saturation: u8) -> Colour {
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
    fn is_of(&mut self, ids: (u16, u16)) {
        self.more = Reading::of(ids);
    }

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
        let mut settings = Settings::default();
        for (form, values) in self.all_lights() {
            for (offer, value) in light(form, values) {
                if form.not_tried() {
                    settings.not_tried.push(offer.field);
                }
                settings.values.push((offer.field, value));
                settings.offers.push(offer);
            }
        }
        let mut all = Vec::new();
        if let Some(outcome) = &self.layers {
            // 0 layers cannot be: it is the question sent back.
            let layers = value(outcome, |v| match v {
                [0, ..] | [] => None,
                [count, ..] => Some(InputSetting::Layers(*count)),
            });
            all.push((InputField::Layers, layers));
        }
        if let Some(outcome) = &self.layout {
            let layout = value(outcome, |v| {
                let raw = u32::from_be_bytes(*v.first_chunk()?);
                Some(InputSetting::LayoutOptions(raw))
            });
            all.push((InputField::LayoutOptions, layout));
        }
        for (field, value) in all {
            settings.offers.push(Offer {
                field,
                limits: Limits::Fixed,
                read_only: Some(READ_ONLY.to_owned()),
                kept: true,
            });
            settings.values.push((field, value));
        }
        if let Some(more) = &self.more {
            more.add_to(&mut settings);
        }
        settings
    }
}
