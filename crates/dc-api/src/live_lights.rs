//! Lights that change by themselves: a colour of the person's own sequence, of the screen or of the sound, sent to the
//! mice and keyboards that are **known not to store** such a change (`InputSettings::unstored`). A device that stores
//! its lights is left alone: its memory would wear out.
//!
//! Only the colour of a light is changed. Each change is confirmed by the device as any other; one that is not ends it
//! for that light, and nothing is tried again by itself.

use std::collections::BTreeMap;

use dc_core::input::{Colour, InputField, InputSetting, Light, LightEffect, LightZone, Unstored};
use dc_core::{DeviceId, Reading, WriteState};

use crate::input_devices::{InputSnapshot, InputState};

/// The shortest time between two changes of one device.
pub const APART_MS: u64 = 500;
/// A colour that differs less than this, over red, green and blue together, is not sent.
const LEAST: u16 = 12;
/// The most colours of a sequence.
pub const MAX_COLOURS: usize = 8;

/// How long one colour of a sequence lasts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Pace {
    /// Four seconds.
    Slow,
    /// Two seconds.
    #[default]
    Medium,
    /// One second.
    Fast,
}

impl Pace {
    /// All of them, as the page lists them.
    pub const ALL: [Self; 3] = [Self::Slow, Self::Medium, Self::Fast];

    fn lasts_ms(self) -> u64 {
        match self {
            Self::Slow => 4000,
            Self::Medium => 2000,
            Self::Fast => 1000,
        }
    }
}

/// A sequence of colours of the person's own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sequence {
    /// In their order; one at least, [`MAX_COLOURS`] at most.
    pub colours: Vec<Colour>,
    /// How long each lasts.
    pub pace: Pace,
    /// Whether one turns into the next, or changes at once.
    pub fade: bool,
}

/// A value between `from` and `to`, `part` of `whole` of the way.
fn between(from: u8, to: u8, part: u64, whole: u64) -> u8 {
    let (from, to, whole) = (u64::from(from), u64::from(to), whole.max(1));
    let part = part.min(whole);
    let mixed = from
        .saturating_mul(whole.saturating_sub(part))
        .saturating_add(to.saturating_mul(part));
    u8::try_from(mixed.checked_div(whole).unwrap_or(0)).unwrap_or(u8::MAX)
}

impl Sequence {
    /// The colour after `ms` milliseconds; `None` for an empty sequence.
    #[must_use]
    pub fn at(&self, ms: u64) -> Option<Colour> {
        let count = u64::try_from(self.colours.len()).ok().filter(|n| *n > 0)?;
        let lasts = self.pace.lasts_ms();
        let step = ms.checked_div(lasts)?;
        let index = usize::try_from(step.checked_rem(count)?).ok()?;
        let now = *self.colours.get(index)?;
        if !self.fade {
            return Some(now);
        }
        let next = index.checked_add(1).and_then(|i| self.colours.get(i));
        let next = *next.or_else(|| self.colours.first())?;
        let into = ms.checked_rem(lasts)?;
        Some(Colour {
            r: between(now.r, next.r, into, lasts),
            g: between(now.g, next.g, into, lasts),
            b: between(now.b, next.b, into, lasts),
        })
    }
}

/// `colour` as loud as `level` (0 to 100): silence leaves a faint glow, so that the light does not look broken.
#[must_use]
pub fn loudness(colour: Colour, level: u8) -> Colour {
    const FAINT: u64 = 8;
    let level = u64::from(level.min(100)).max(FAINT);
    let scaled = |v: u8| between(0, v, level, 100);
    Colour {
        r: scaled(colour.r),
        g: scaled(colour.g),
        b: scaled(colour.b),
    }
}

fn apart(a: Colour, b: Colour) -> u16 {
    let d = |x: u8, y: u8| u16::from(x.abs_diff(y));
    d(a.r, b.r)
        .saturating_add(d(a.g, b.g))
        .saturating_add(d(a.b, b.b))
}

fn colour_light(colour: Colour) -> Light {
    Light {
        effect: LightEffect::Static,
        colour: Some(colour),
        second: None,
        speed: None,
    }
}

/// What `zone` of this device shows and whether it can follow: it is on, its light takes a colour, and a change is not
/// stored.
fn lights_of(s: &InputSnapshot) -> Vec<(LightZone, &Reading<WriteState<InputSetting>>)> {
    let Some(settings) = &s.settings else {
        return Vec::new();
    };
    if s.state != InputState::On {
        return Vec::new();
    }
    let volatile = |field| {
        settings
            .unstored
            .iter()
            .any(|(f, how)| *f == field && *how == Unstored::Any)
    };
    let any = Colour { r: 1, g: 1, b: 1 };
    settings
        .offers
        .iter()
        .filter_map(|offer| {
            let InputField::Light(zone) = offer.field else {
                return None;
            };
            let takes = offer.takes(&InputSetting::Light(zone, colour_light(any)));
            let value = settings.values.get(&offer.field)?;
            (takes && volatile(offer.field)).then_some((zone, value))
        })
        .collect()
}

/// Whether a light of this device can follow.
#[must_use]
pub fn can_follow(s: &InputSnapshot) -> bool {
    !lights_of(s).is_empty()
}

#[derive(Debug, Clone)]
struct Followed {
    /// What it showed before, to go back to.
    before: Light,
    asked: Option<Colour>,
    /// When it was last asked.
    at_ms: u64,
    /// It did not take a colour: nothing more is sent to it.
    failed: bool,
}

/// What follows and what was sent to it.
#[derive(Debug, Default)]
pub struct Follower {
    lights: BTreeMap<(DeviceId, LightZone), Followed>,
}

impl Follower {
    /// The changes to ask for now, so that every light that can follow shows `colour`. At most one for each device, and
    /// none while one waits.
    pub fn step(
        &mut self,
        devices: &[InputSnapshot],
        colour: Colour,
        now_ms: u64,
    ) -> Vec<(DeviceId, InputSetting)> {
        let mut out = Vec::new();
        for s in devices {
            let id = s.peripheral.id;
            let all = lights_of(s);
            let waits = s
                .settings
                .iter()
                .flat_map(|x| x.values.values())
                .any(|r| matches!(r.value(), Some(WriteState::Pending { .. })));
            let recently = self.lights.iter().any(|((d, _), f)| {
                *d == id && f.asked.is_some() && now_ms.saturating_sub(f.at_ms) < APART_MS
            });
            if waits || recently {
                continue;
            }
            // The one that waited longest.
            let mut due: Option<(LightZone, u64)> = None;
            for (zone, value) in all {
                let Some(state) = value.value() else { continue };
                let light = match state {
                    WriteState::Confirmed(InputSetting::Light(_, light)) => light,
                    WriteState::NotConfirmed { .. } => {
                        if let Some(f) = self.lights.get_mut(&(id, zone))
                            && f.asked.is_some()
                        {
                            f.failed = true;
                        }
                        continue;
                    }
                    WriteState::Confirmed(_) | WriteState::Pending { .. } => continue,
                };
                let followed = self.lights.entry((id, zone)).or_insert_with(|| Followed {
                    before: *light,
                    asked: None,
                    at_ms: 0,
                    failed: false,
                });
                let same = light.effect == LightEffect::Static
                    && light.colour.is_some_and(|c| apart(c, colour) < LEAST);
                if followed.failed || same {
                    continue;
                }
                if due.is_none_or(|(_, at)| followed.at_ms < at) {
                    due = Some((zone, followed.at_ms));
                }
            }
            if let Some((zone, _)) = due
                && let Some(f) = self.lights.get_mut(&(id, zone))
            {
                f.asked = Some(colour);
                f.at_ms = now_ms;
                out.push((id, InputSetting::Light(zone, colour_light(colour))));
            }
        }
        out
    }

    /// The person chose again: a light that did not take a colour is tried once more.
    pub fn try_again(&mut self) {
        for f in self.lights.values_mut() {
            f.failed = false;
        }
    }

    /// The person set the lights of this device themselves: it is left as they made it.
    pub fn forget(&mut self, id: DeviceId) {
        self.lights.retain(|(d, _), _| *d != id);
    }

    /// The devices with a light that did not take a colour.
    #[must_use]
    pub fn failed(&self) -> Vec<DeviceId> {
        let mut ids: Vec<DeviceId> = self
            .lights
            .iter()
            .filter(|(_, f)| f.failed)
            .map(|((id, _), _)| *id)
            .collect();
        ids.dedup();
        ids
    }

    /// Ends it: what puts back what each light showed before, for those that were changed. One device has one change at a
    /// time, so this is called until it is empty.
    pub fn restore(&mut self, devices: &[InputSnapshot]) -> Vec<(DeviceId, InputSetting)> {
        let mut out = Vec::new();
        let mut seen = Vec::new();
        self.lights.retain(|(id, zone), f| {
            if f.asked.is_none() {
                return false;
            }
            let device = devices.iter().find(|s| s.peripheral.id == *id);
            // One that is gone gets its stored light back when it has power again.
            let Some(device) = device.filter(|s| s.state == InputState::On) else {
                return false;
            };
            let waits = device
                .settings
                .iter()
                .flat_map(|x| x.values.values())
                .any(|r| matches!(r.value(), Some(WriteState::Pending { .. })));
            if waits || seen.contains(id) {
                return true;
            }
            seen.push(*id);
            out.push((*id, InputSetting::Light(*zone, f.before)));
            false
        });
        out
    }

    /// Whether anything is still to be put back or followed.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.lights.is_empty()
    }
}

#[cfg(test)]
mod tests;
