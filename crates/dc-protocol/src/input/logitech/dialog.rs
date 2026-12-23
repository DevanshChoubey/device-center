//! The settings of a Logitech device: resolution, report rate, wheel mode and lights.
//!
//! What a device has is found at run time, and its offers are built from what it says itself: its resolutions, its
//! rates, the effects of each light zone. The conversation is a walk over the answers so far; the first question
//! without one is sent next. A change is sent once, after the same checks as a read, and the setting is then asked
//! for again. A device that stops answering is asked nothing more.
//!
//! Onboard profiles are never switched or written: while they are on, what they decide can only be read.

use std::collections::BTreeMap;
use std::time::Duration;

use dc_core::ReadError;
use dc_core::input::{
    Colour, Dpi, InputField, InputSetting, Light, LightEffect, LightZone, Limits, Offer, WheelMode,
};

use super::wire::{
    ADJUSTABLE_DPI, BREATHE, COLOR_LED_EFFECTS, CYCLE, DIRECT, DPI_STEP, EFFECTS, Heard,
    LAST_INDEX, MARK, OFF, ONBOARD_PROFILES, REPORT_RATE, ROOT, ROOT_FEATURE, SENSOR, SLOTS,
    SMART_SHIFT, SMART_SHIFT_ENHANCED, STATIC, ZONES, long, read, short,
};
use super::{CONNECT_FAILED, READS, RESOURCE_ERROR, UNKNOWN_DEVICE};
use crate::input::guard::Frame;
use crate::input::settings::{Dialog, Settings};
use crate::input::{Exchange, Model, Plug};

/// Why the resolution and the rate cannot be changed while onboard profiles are on.
pub(super) const PROFILES_DECIDE: &str = "the device's onboard profiles are on and decide this; Device Center does not \
                                   switch or change them";
/// Why the lights of a device with onboard profiles cannot be changed.
pub(super) const PROFILE_LIGHTS: &str = "the device has onboard profiles, which keep its lights; Device Center does not \
                                  change them";
const UNEVEN: &str = "its resolutions are not evenly spaced, so they can only be read here";
/// The period of an effect when the device names none, in milliseconds.
const PERIOD: u16 = 5000;
/// Where a light zone sits: the main one, and the logo.
const PRIMARY: u16 = 1;
const LOGO: u16 = 2;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Question {
    feature: u16,
    function: u8,
    /// Three bytes make a short report, more a long one.
    params: Vec<u8>,
}

type Reply = Result<Vec<u8>, ReadError>;
/// What the walk needs next, when it cannot go on.
type Walk<T> = Result<T, Question>;

/// An effect a zone can do that both sources would ask for with the same bytes.
#[derive(Debug, Clone, Copy)]
struct Effect {
    kind: LightEffect,
    /// Its id, which is also its index in the zone: the sources disagree on which of the two is sent.
    id: u8,
    period: u16,
}

/// Talks with one device about its settings.
#[derive(Debug)]
pub(super) struct Talk {
    model: &'static Model,
    device: u8,
    change: Option<InputSetting>,
    answers: BTreeMap<Question, Reply>,
    /// The question that is out, and its report.
    asking: Option<(Question, Vec<u8>)>,
    reads: u8,
    /// Why nothing more is asked.
    gone: Option<ReadError>,
}

fn word(params: &[u8], at: usize) -> u16 {
    let byte = |i: usize| params.get(i).copied().unwrap_or(0);
    u16::from_be_bytes([byte(at), byte(at.saturating_add(1))])
}

fn first(params: &[u8]) -> u8 {
    params.first().copied().unwrap_or(0)
}

/// Lowest, highest and step of a sensor's resolutions, and whether that says all of them. `None` when there is
/// nothing to go by: an empty list, or one that does not end in the answer.
fn resolutions(list: &[u8]) -> Option<(u16, u16, u16, bool)> {
    let mut values: Vec<u16> = Vec::new();
    // The step of each gap; a range names its own.
    let mut steps: Vec<u16> = Vec::new();
    let mut range = None;
    let mut ended = false;
    for pair in list.as_chunks::<2>().0 {
        let value = u16::from_be_bytes(*pair);
        if value == 0 {
            ended = true;
            break;
        }
        if value >= DPI_STEP {
            range = value.checked_sub(DPI_STEP);
            continue;
        }
        if let Some(&before) = values.last() {
            let gap = value.checked_sub(before)?;
            steps.push(range.take().unwrap_or(gap));
        }
        values.push(value);
    }
    let (min, max) = (*values.first()?, *values.last()?);
    let step = steps.first().copied().unwrap_or(1);
    let even = step != 0
        && steps.iter().all(|s| *s == step)
        && values
            .iter()
            .all(|v| v.checked_sub(min).and_then(|d| d.checked_rem(step)) == Some(0));
    ended.then_some(if even {
        (min, max, step, true)
    } else {
        (min, max, 1, false)
    })
}

/// Milliseconds between reports, 1 to 8, as reports per second.
fn hertz(ms: u8) -> Option<u16> {
    (1..=8)
        .contains(&ms)
        .then(|| 1000_u16.checked_div(u16::from(ms)))
        .flatten()
}

fn light_effect(id: u8) -> Option<LightEffect> {
    match id {
        OFF => Some(LightEffect::Off),
        STATIC => Some(LightEffect::Static),
        BREATHE => Some(LightEffect::Breathing),
        CYCLE => Some(LightEffect::Spectrum),
        _ => None,
    }
}

/// Whether the effect has a colour.
fn coloured(effect: LightEffect) -> bool {
    match effect {
        LightEffect::Static | LightEffect::Breathing => true,
        LightEffect::Off
        | LightEffect::Spectrum
        | LightEffect::Wave
        | LightEffect::Reactive
        | LightEffect::Other
        | LightEffect::Unknown(_) => false,
    }
}

/// The parameters that set `light` on `zone`; `None` when a colour is missing. The last byte, where to keep it,
/// is 0: not stored on the device.
fn light_params(zone: u8, effect: Effect, light: Light) -> Option<Vec<u8>> {
    let colour = light.colour.map(|c| [c.r, c.g, c.b]);
    let [high, low] = effect.period.to_be_bytes();
    let values: [u8; 10] = match effect.id {
        OFF => [0; 10],
        STATIC => {
            let [r, g, b] = colour?;
            [r, g, b, 0, 0, 0, 0, 0, 0, 0]
        }
        BREATHE => {
            let [r, g, b] = colour?;
            [r, g, b, high, low, 0, 0, 0, 0, 0]
        }
        CYCLE => [0, 0, 0, 0, 0, high, low, 0, 0, 0],
        _ => return None,
    };
    let mut params = vec![zone, effect.id];
    params.extend(values);
    params.push(0);
    Some(params)
}

impl Talk {
    fn new(model: &'static Model, slot: u8, change: Option<InputSetting>) -> Option<Self> {
        let device = match model.plug {
            Plug::Cable => (slot == 0).then_some(DIRECT)?,
            Plug::Receiver => SLOTS.contains(&slot).then_some(slot)?,
        };
        Some(Self {
            model,
            device,
            change,
            answers: BTreeMap::new(),
            asking: None,
            reads: 0,
            gone: None,
        })
    }

    fn ask(&self, question: Question) -> Walk<Reply> {
        match (self.answers.get(&question), &self.gone) {
            (Some(reply), _) => Ok(reply.clone()),
            (None, Some(gone)) => Ok(Err(gone.clone())),
            (None, None) => Err(question),
        }
    }

    fn lookup(feature: u16) -> Question {
        let [high, low] = feature.to_be_bytes();
        Question {
            feature: ROOT_FEATURE,
            function: 0,
            params: vec![high, low, 0],
        }
    }

    /// The index of `feature`; `None` when the device does not have it.
    fn index(&self, feature: u16) -> Walk<Result<Option<u8>, ReadError>> {
        let reply = self.ask(Self::lookup(feature))?;
        Ok(reply.map(|p| Some(first(&p)).filter(|i| (1..=LAST_INDEX).contains(i))))
    }

    fn has(&self, feature: u16) -> Walk<bool> {
        Ok(matches!(self.index(feature)?, Ok(Some(_))))
    }

    fn call(&self, feature: u16, function: u8, params: Vec<u8>) -> Walk<Reply> {
        self.ask(Question {
            feature,
            function,
            params,
        })
    }

    /// The report of a question whose feature was looked up.
    fn report(&self, question: &Question) -> Option<Vec<u8>> {
        let index = if question.feature == ROOT_FEATURE {
            ROOT
        } else {
            let found = self.answers.get(&Self::lookup(question.feature))?;
            first(found.as_ref().ok()?)
        };
        Some(match *question.params {
            [a, b, c] => short(self.device, index, question.function, [a, b, c]),
            _ => long(self.device, index, question.function, &question.params),
        })
    }

    fn wants(&self, field: InputField) -> bool {
        self.change.as_ref().is_none_or(|c| c.field() == field)
    }

    /// Why what the onboard profiles decide cannot be changed now.
    fn profiles(&self) -> Walk<Option<String>> {
        let decide = Some(PROFILES_DECIDE.to_owned());
        match self.index(ONBOARD_PROFILES)? {
            Ok(None) => Ok(None),
            // Not known is not "off".
            Err(_) => Ok(decide),
            Ok(Some(_)) => {
                let mode = self.call(ONBOARD_PROFILES, 2, vec![0; 3])?;
                // 2: the computer decides. 1: the profiles do.
                Ok(if mode.is_ok_and(|m| first(&m) == 2) {
                    None
                } else {
                    decide
                })
            }
        }
    }

    /// The setting to write now: the one asked for, when `offer` takes it.
    fn wanted_of(&self, offer: &Offer) -> Option<&InputSetting> {
        self.change.as_ref().filter(|c| offer.takes(c))
    }

    fn dpi(&self, out: &mut Settings) -> Walk<()> {
        if !self.has(ADJUSTABLE_DPI)? {
            return Ok(());
        }
        let profiles = self.profiles()?;
        let Ok(list) = self.call(ADJUSTABLE_DPI, 1, vec![SENSOR, 0, 0])? else {
            return Ok(());
        };
        let Some((min, max, step, even)) = list.get(1..).and_then(resolutions) else {
            return Ok(());
        };
        let offer = Offer {
            field: InputField::Dpi,
            limits: Limits::Dpi {
                min,
                max,
                step,
                stages: 1,
            },
            read_only: profiles.or_else(|| (!even).then(|| UNEVEN.to_owned())),
            kept: true,
        };
        if let Some(InputSetting::Dpi(dpi)) = self.wanted_of(&offer) {
            let [high, low] = dpi.x.to_be_bytes();
            // What counts is what the device says next.
            let _ = self.call(ADJUSTABLE_DPI, 3, vec![SENSOR, high, low])?;
        }
        let value = self
            .call(ADJUSTABLE_DPI, 2, vec![SENSOR, 0, 0])?
            .and_then(|p| {
                // Sensor, resolution, default: 0 means the default.
                let dpi = Some(word(&p, 1)).filter(|d| *d != 0).unwrap_or(word(&p, 3));
                (dpi != 0)
                    .then_some(InputSetting::Dpi(Dpi { x: dpi, y: dpi }))
                    .ok_or(ReadError::NotReported)
            });
        push(out, offer, value);
        Ok(())
    }

    fn rate(&self, out: &mut Settings) -> Walk<()> {
        if !self.has(REPORT_RATE)? {
            return Ok(());
        }
        let profiles = self.profiles()?;
        let Ok(list) = self.call(REPORT_RATE, 0, vec![0; 3])? else {
            return Ok(());
        };
        // Bit 0 is 1 ms, bit 7 is 8 ms.
        let listed = |ms: &u8| first(&list) & (1 << ms.saturating_sub(1)) != 0;
        let mut choices: Vec<u16> = (1..=8).filter(listed).filter_map(hertz).collect();
        choices.sort_unstable();
        if choices.is_empty() {
            return Ok(());
        }
        let offer = Offer {
            field: InputField::PollingRate,
            limits: Limits::Choices(choices),
            read_only: profiles,
            kept: true,
        };
        if let Some(InputSetting::PollingRate(rate)) = self.wanted_of(&offer)
            && let Some(ms) = (1..=8).filter(listed).find(|ms| hertz(*ms) == Some(*rate))
        {
            let _ = self.call(REPORT_RATE, 2, vec![ms, 0, 0])?;
        }
        let value = self.call(REPORT_RATE, 1, vec![0; 3])?.and_then(|p| {
            hertz(first(&p))
                .map(InputSetting::PollingRate)
                .ok_or(ReadError::InvalidValue {
                    what: "report rate",
                    raw: u32::from(first(&p)),
                })
        });
        push(out, offer, value);
        Ok(())
    }

    fn wheel(&self, out: &mut Settings) -> Walk<()> {
        // The enhanced feature asks and sets one function further on.
        let (feature, get) = if self.has(SMART_SHIFT_ENHANCED)? {
            (SMART_SHIFT_ENHANCED, 1_u8)
        } else if self.has(SMART_SHIFT)? {
            (SMART_SHIFT, 0)
        } else {
            return Ok(());
        };
        let offer = Offer {
            field: InputField::Wheel,
            limits: Limits::Fixed,
            read_only: None,
            kept: true,
        };
        if let Some(InputSetting::Wheel(mode)) = self.wanted_of(&offer) {
            let mode = match mode {
                WheelMode::Free => 1,
                WheelMode::Steps => 2,
            };
            let _ = self.call(feature, get.saturating_add(1), vec![mode, 0, 0])?;
        }
        let value = self
            .call(feature, get, vec![0; 3])?
            .and_then(|p| match first(&p) {
                1 => Ok(InputSetting::Wheel(WheelMode::Free)),
                2 => Ok(InputSetting::Wheel(WheelMode::Steps)),
                other => Err(ReadError::InvalidValue {
                    what: "wheel mode",
                    raw: u32::from(other),
                }),
            });
        push(out, offer, value);
        Ok(())
    }

    fn effects(&self, zone: u8, count: u8) -> Walk<Vec<Effect>> {
        let mut effects = Vec::new();
        for index in 0..count.min(EFFECTS) {
            let Ok(p) = self.call(COLOR_LED_EFFECTS, 2, vec![zone, index, 0])? else {
                continue;
            };
            // Zone, index, id, what it can do, period.
            let ours = p.first() == Some(&zone) && word(&p, 2) == u16::from(index);
            if let Some(effect) = light_effect(index).filter(|_| ours) {
                let period = Some(word(&p, 6)).filter(|p| *p != 0).unwrap_or(PERIOD);
                effects.push(Effect {
                    kind: effect,
                    id: index,
                    period,
                });
            }
        }
        effects.sort_by_key(|e| e.kind);
        Ok(effects)
    }

    fn zone(&self, out: &mut Settings, zone: u8, at: LightZone, count: u8) -> Walk<()> {
        let effects = self.effects(zone, count)?;
        if effects.is_empty() {
            return Ok(());
        }
        let profiles = self.has(ONBOARD_PROFILES)? || self.index(ONBOARD_PROFILES)?.is_err();
        let offer = Offer {
            field: InputField::Light(at),
            limits: Limits::Light {
                effects: effects.iter().map(|e| e.kind).collect(),
                speeds: 0,
                colours: true,
            },
            read_only: profiles.then(|| PROFILE_LIGHTS.to_owned()),
            kept: true,
        };
        if let Some(InputSetting::Light(_, light)) = self.wanted_of(&offer)
            && let Some(effect) = effects.iter().find(|e| e.kind == light.effect)
            && let Some(params) = light_params(zone, *effect, *light)
        {
            let _ = self.call(COLOR_LED_EFFECTS, 3, params)?;
        }
        let value = self
            .call(COLOR_LED_EFFECTS, 0xE, vec![zone, 0, 0])?
            .and_then(|p| {
                // Zone, effect, its parameters.
                let byte = |i: usize| p.get(i).copied().unwrap_or(0);
                let now = effects.iter().find(|e| p.get(1) == Some(&e.id));
                let now = now.filter(|_| p.first() == Some(&zone));
                let effect = now.ok_or(ReadError::NotReported)?.kind;
                let colour = coloured(effect).then(|| Colour {
                    r: byte(2),
                    g: byte(3),
                    b: byte(4),
                });
                let light = Light {
                    effect,
                    colour,
                    speed: None,
                };
                Ok(InputSetting::Light(at, light))
            });
        push(out, offer, value);
        Ok(())
    }

    fn lights(&self, out: &mut Settings) -> Walk<()> {
        if !self.has(COLOR_LED_EFFECTS)? {
            return Ok(());
        }
        let Ok(info) = self.call(COLOR_LED_EFFECTS, 0, vec![0; 3])? else {
            return Ok(());
        };
        // Zones, what is stored, what else it can: bit 0, say which effect a zone has. Without that a change
        // could not be confirmed, and what it shows is not known.
        if word(&info, 3) & 1 == 0 {
            return Ok(());
        }
        let mut seen = Vec::new();
        for zone in 0..first(&info).min(ZONES) {
            let Ok(p) = self.call(COLOR_LED_EFFECTS, 1, vec![zone, 0, 0])? else {
                continue;
            };
            // Index, location, number of effects.
            let at = match (p.first() == Some(&zone), word(&p, 1)) {
                (true, PRIMARY) => LightZone::Whole,
                (true, LOGO) => LightZone::Logo,
                _ => continue,
            };
            if seen.contains(&at) {
                continue;
            }
            seen.push(at);
            if self.wants(InputField::Light(at)) {
                let count = p.get(3).copied().unwrap_or(0);
                self.zone(out, zone, at, count)?;
            }
        }
        Ok(())
    }

    /// Goes through everything, as far as the answers reach.
    fn walk(&self, out: &mut Settings) -> Walk<()> {
        let mark = MARK.wrapping_add(self.device);
        let ping = self.ask(Question {
            feature: ROOT_FEATURE,
            function: 1,
            params: vec![0, 0, mark],
        })?;
        // A HID++ 1.0 device has none of these.
        if !ping.is_ok_and(|p| first(&p) >= 2) {
            return Ok(());
        }
        if self.wants(InputField::Dpi) {
            self.dpi(out)?;
        }
        if self.wants(InputField::PollingRate) {
            self.rate(out)?;
        }
        if self.wants(InputField::Wheel) {
            self.wheel(out)?;
        }
        let light = |z| self.wants(InputField::Light(z));
        if light(LightZone::Whole) || light(LightZone::Logo) {
            self.lights(out)?;
        }
        Ok(())
    }

    fn take(&mut self, reply: Reply) {
        if let Some((question, _)) = self.asking.take() {
            self.answers.insert(question, reply);
        }
        self.reads = 0;
    }

    /// Nothing usable will come any more.
    fn leave(&mut self, why: ReadError) {
        self.gone = Some(why.clone());
        self.take(Err(why));
    }
}

fn push(out: &mut Settings, offer: Offer, value: Result<InputSetting, ReadError>) {
    out.values.push((offer.field, value));
    out.offers.push(offer);
}

impl Dialog for Talk {
    fn next(&mut self) -> Option<Exchange> {
        if self.asking.is_some() {
            return Some(Exchange {
                frame: None,
                wait: Duration::ZERO,
                read: true,
            });
        }
        let mut unused = Settings::default();
        let question = self.walk(&mut unused).err()?;
        let report = self.report(&question)?;
        let frame = Frame::logitech(question.feature, report.clone()).ok()?;
        self.asking = Some((question, report));
        Some(Exchange {
            frame: Some(frame),
            wait: self.model.wait,
            read: true,
        })
    }

    fn answer(&mut self, bytes: &[u8]) {
        let Some((question, report)) = &self.asking else {
            return;
        };
        if bytes.is_empty() {
            self.leave(ReadError::NoReply);
            return;
        }
        let (Some(&index), Some(&byte)) = (report.get(2), report.get(3)) else {
            return;
        };
        // A ping gives its mark back, or it answers another one.
        let ping = (question.feature == ROOT_FEATURE && question.function == 1)
            .then(|| MARK.wrapping_add(self.device));
        match read(bytes, self.device, index, byte) {
            Heard::Params(p) if ping.is_none_or(|mark| p.get(2) == Some(&mark)) => {
                let params = p.to_vec();
                self.take(Ok(params));
            }
            Heard::Error10(CONNECT_FAILED | UNKNOWN_DEVICE | RESOURCE_ERROR) => {
                self.leave(ReadError::NotConnected);
            }
            Heard::Error10(_) | Heard::Error20 => self.take(Err(ReadError::NotReported)),
            Heard::Params(_) | Heard::Other => {
                self.reads = self.reads.saturating_add(1);
                if self.reads >= READS {
                    self.leave(ReadError::NoReply);
                }
            }
        }
    }

    fn settings(&self) -> Settings {
        let mut settings = Settings::default();
        // As far as it got; a question that was never answered ends it.
        let _ = self.walk(&mut settings);
        settings
    }
}

/// Asks the device in `slot` of `model` for its settings.
pub(crate) fn read_all(model: &'static Model, slot: u8) -> Option<Box<dyn Dialog>> {
    Some(Box::new(Talk::new(model, slot, None)?))
}

/// Changes `setting`, which an offer of the device takes. `None` when there are no bytes for it: two
/// resolutions that differ, or an effect with a colour without one.
pub(crate) fn change(
    model: &'static Model,
    slot: u8,
    setting: &InputSetting,
) -> Option<Box<dyn Dialog>> {
    let sendable = match setting {
        InputSetting::Dpi(dpi) => dpi.x == dpi.y,
        InputSetting::Light(_, light) => !coloured(light.effect) || light.colour.is_some(),
        InputSetting::PollingRate(_) | InputSetting::Wheel(_) => true,
        InputSetting::DpiStages(_)
        | InputSetting::SleepAfter(_)
        | InputSetting::Sleep(..)
        | InputSetting::ArrowSwap(_)
        | InputSetting::Layers(_)
        | InputSetting::LayoutOptions(_)
        | InputSetting::Debounce(_)
        | InputSetting::WheelAcceleration(_)
        | InputSetting::SmartReel(_)
        | InputSetting::Profile(_)
        | InputSetting::Brightness(..) => false,
    };
    if !sendable {
        return None;
    }
    Some(Box::new(Talk::new(model, slot, Some(setting.clone()))?))
}

#[cfg(test)]
mod tests;
