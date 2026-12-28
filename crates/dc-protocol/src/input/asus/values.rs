//! What the answers of a mouse say of its settings, and what is sent to change one.
//!
//! Places are counted from the first byte of the command, as `squire-gear` and `libratbag` count them; G-Helper counts from the number
//! of the report, one more.

use dc_core::input::{
    Colour, Dpi, DpiStages, InputField, InputSetting, LiftOff, Light, LightEffect, LightZone,
    Limits, Offer,
};

use super::models::{COUNT, FASTER, Fields, Item, Lights, STAGE, Traits};
use super::report::{CHOSEN, NEVER, NO_SURFACE};
use super::talk::{Ask, Got, said};
use super::{
    BOOSTER, FIELD, LIFT, LIGHT, POWER, PROFILE, SENSOR, SET_LIFT, SET_LIGHT, SET_POWER,
    SET_PROFILE,
};

/// The parts of an answer to [`SENSOR`]: everything with one resolution for each stage; both resolutions of each; the colours.
const ALL: u8 = 0;
const BOTH: u8 = 2;
const COLOURS: u8 = 3;
/// The rates by their number.
const RATES: [u16; 7] = [125, 250, 500, 1000, 2000, 4000, 8000];
/// What the rates are with a booster, for a mouse that is offered them.
const BOOSTED: &[u16] = &RATES;
/// The sleep times in seconds, by their number.
const SLEEPS: [u16; 5] = [60, 120, 180, 300, 600];
/// The shortest delay that both sources offer, and the longest, by their number: 12 and 32 ms.
const DELAYS: (u8, u8) = (2, 7);
/// Where one light begins in an answer.
const LIGHTS: usize = 4;
/// The bytes of a zone where one answer has all of them.
const ZONE: usize = 5;

const NOT_ALIKE: &str = "its resolutions left-right and forward-back differ, and a change here would make them the same";
const WITH_BOOSTER: &str = "the receiver has its polling rate booster on, and nobody describes how this model is changed then";
const OWN_SURFACE: &str =
    "it was calibrated for a surface of its own, and a change of the distance could undo that";

/// A mouse with what it said.
#[derive(Debug, Clone, Copy)]
pub(super) struct Said<'a> {
    pub(super) traits: &'a Traits,
    /// Whether the Omni receiver carries it.
    pub(super) omni: bool,
    pub(super) got: &'a Got,
}

fn offer(field: InputField, limits: Limits) -> Offer {
    Offer {
        field,
        limits,
        read_only: None,
        kept: true,
    }
}

fn choices<T: Into<u16> + Copy>(all: &[T]) -> Limits {
    Limits::Choices(all.iter().map(|v| (*v).into()).collect())
}

fn word(block: &[u8], at: usize) -> Option<u16> {
    let bytes = block.get(at..at.checked_add(2)?)?;
    Some(u16::from_le_bytes([*bytes.first()?, *bytes.get(1)?]))
}

/// The place of number `i` in a table that begins at `start`, with `size` bytes for each.
fn at(start: usize, i: usize, size: usize) -> usize {
    start.saturating_add(i.saturating_mul(size))
}

/// What has to be asked to know `item`.
fn needed(traits: &Traits, omni: bool, item: Item) -> Vec<(u16, u8)> {
    match item {
        Item::Profile => vec![(PROFILE, 0)],
        Item::Stages | Item::Colours => {
            let resolutions = if traits.both_ways { BOTH } else { ALL };
            let colours = traits.coloured.then_some((SENSOR, COLOURS));
            let all = [(PROFILE, 0), (SENSOR, resolutions)];
            all.into_iter().chain(colours).collect()
        }
        Item::Rate if omni => vec![(BOOSTER, 0), (SENSOR, ALL)],
        Item::Rate | Item::Delay | Item::Straight => {
            vec![(SENSOR, ALL)]
        }
        Item::Lift => vec![(LIFT, 0)],
        Item::Sleep => vec![(POWER, 0)],
        Item::Light(zone) | Item::Brightness(zone) => {
            let of = traits.lights.zones.iter().filter(|z| z.0 == zone);
            let part = |asked: u8| if traits.lights.together { 0 } else { asked };
            of.map(|(_, asked, _)| (LIGHT, part(*asked))).collect()
        }
    }
}

/// The next question about `items`; `None` when each was asked.
pub(super) fn question(mouse: Said<'_>, items: &[Item]) -> Option<Ask> {
    let mut all = items
        .iter()
        .flat_map(|f| needed(mouse.traits, mouse.omni, *f));
    let next = all.find(|what| !mouse.got.contains_key(what))?;
    Some(Ask::question(next.0, next.1))
}

/// The resolution of a number of its own, and back.
fn resolution(traits: &Traits, number: u16) -> Option<u16> {
    number.checked_add(1)?.checked_mul(traits.dpi.step)
}

fn number(traits: &Traits, resolution: u16) -> Option<u16> {
    resolution.checked_div(traits.dpi.step)?.checked_sub(1)
}

/// How many stages are used. Only a mouse with the newer answers says it: 2 to 4.
fn used(mouse: Said<'_>) -> usize {
    let most = usize::from(mouse.traits.stages);
    if !mouse.traits.both_ways {
        return most;
    }
    let says = said(mouse.got, PROFILE, 0).and_then(|a| a.get(18));
    match says {
        Some(n @ 2..=4) => usize::from(*n),
        _ => most,
    }
}

/// Every stage the mouse keeps, also those that are not used.
fn resolutions(mouse: Said<'_>) -> Option<Vec<Dpi>> {
    let traits = mouse.traits;
    let part = if traits.both_ways { BOTH } else { ALL };
    let answer = said(mouse.got, SENSOR, part)?;
    (0..usize::from(traits.stages))
        .map(|i| {
            let (x, y) = if traits.both_ways {
                let at = at(4, i, 4);
                (word(answer, at)?, word(answer, at.checked_add(2)?)?)
            } else {
                let one = word(answer, at(4, i, 2))?;
                (one, one)
            };
            let fits = |n: u16| resolution(traits, n).filter(|d| *d <= traits.dpi.max);
            Some(Dpi {
                x: fits(x)?,
                y: fits(y)?,
            })
        })
        .collect()
}

/// The colour of every stage it keeps.
fn colours(mouse: Said<'_>) -> Option<Vec<Colour>> {
    let answer = said(mouse.got, SENSOR, COLOURS)?;
    (0..usize::from(mouse.traits.stages))
        .map(|i| {
            let start = at(4, i, 3);
            let [r, g, b] = answer.get(start..start.checked_add(3)?)? else {
                return None;
            };
            Some(Colour {
                r: *r,
                g: *g,
                b: *b,
            })
        })
        .collect()
}

fn stages(mouse: Said<'_>) -> Option<DpiStages> {
    let mut stages = resolutions(mouse)?;
    stages.truncate(used(mouse));
    let active = said(mouse.got, PROFILE, 0)?.get(11)?.checked_sub(1)?;
    (usize::from(active) < stages.len()).then_some(DpiStages { stages, active })
}

/// Whether the receiver has its booster on; `None` when it did not say.
fn boosted(mouse: Said<'_>) -> Option<bool> {
    if !mouse.omni {
        return Some(false);
    }
    match said(mouse.got, BOOSTER, 0)?.get(4)? {
        0 => Some(false),
        1 => Some(true),
        _ => None,
    }
}

/// Where the settings of the sensor are: behind the resolutions, and one with two stages has them earlier.
fn place(traits: &Traits, item: Item) -> (usize, u16) {
    let after = match item {
        Item::Rate => 0,
        Item::Delay => 1,
        Item::Profile
        | Item::Stages
        | Item::Colours
        | Item::Lift
        | Item::Sleep
        | Item::Straight
        | Item::Light(_)
        | Item::Brightness(_) => 2,
    };
    let first = usize::from(traits.stages).saturating_mul(2);
    let at = at(first.saturating_add(4), after, 2);
    let number = u16::from(traits.stages).saturating_add(after.to_le_bytes()[0].into());
    (at, FIELD.saturating_add(number))
}

fn sensor(mouse: Said<'_>, item: Item) -> Option<u8> {
    let answer = said(mouse.got, SENSOR, ALL)?;
    answer.get(place(mouse.traits, item).0).copied()
}

fn rate(mouse: Said<'_>) -> Option<u16> {
    let byte = sensor(mouse, Item::Rate)?;
    // Without a booster only the last three bits are the rate: a mouse at 1000 Hz said 63 (`squire-gear`, `protocol.json` 133).
    let number = if boosted(mouse)? { byte >> 4 } else { byte & 7 };
    RATES.get(usize::from(number)).copied()
}

/// The ten bytes of a zone: effect, brightness, colour, one that is not known, direction, colours and speed. Where one answer has all
/// zones only the first five are of this one.
fn light(mouse: Said<'_>, zone: LightZone) -> Option<([u8; 5], [u8; 3])> {
    let lights = mouse.traits.lights;
    let (_, asked, _) = lights.zones.iter().find(|z| z.0 == zone)?;
    let (part, start) = if lights.together {
        (0, at(LIGHTS, usize::from(*asked), ZONE))
    } else {
        (*asked, LIGHTS)
    };
    let answer = said(mouse.got, LIGHT, part)?;
    let own = answer.get(start..start.checked_add(ZONE)?)?;
    let motion = if lights.together {
        [0; 3]
    } else {
        *answer.get(10..13)?.first_chunk()?
    };
    Some((*own.first_chunk()?, motion))
}

fn effect_of(lights: &Lights, number: u8) -> LightEffect {
    let known = lights.effects.iter().find(|(_, n)| *n == number);
    known.map_or(LightEffect::Other, |(effect, _)| *effect)
}

/// Whether `effect` is shown in the colour it has.
fn uses_colour(effect: LightEffect) -> bool {
    matches!(
        effect,
        LightEffect::Static | LightEffect::Breathing | LightEffect::Reactive
    )
}

fn percent(lights: &Lights, brightness: u8) -> Option<u8> {
    let percent = if lights.percent {
        brightness
    } else {
        brightness.checked_mul(25)?
    };
    (percent <= 100).then_some(percent)
}

/// What the mouse says for `item`.
pub(super) fn value(mouse: Said<'_>, item: Item) -> Option<InputSetting> {
    let traits = mouse.traits;
    Some(match item {
        Item::Profile => {
            let profile = *said(mouse.got, PROFILE, 0)?.get(10)?;
            (profile < traits.profiles).then_some(InputSetting::Profile(profile))?
        }
        Item::Stages => InputSetting::DpiStages(stages(mouse)?),
        Item::Colours => {
            let mut all = colours(mouse)?;
            all.truncate(used(mouse));
            InputSetting::StageColours(all)
        }
        Item::Lift => InputSetting::LiftOff(match said(mouse.got, LIFT, 0)?.get(7)? {
            0 => LiftOff::Low,
            1 => LiftOff::High,
            _ => return None,
        }),
        Item::Rate => InputSetting::PollingRate(rate(mouse)?),
        Item::Sleep => {
            let seconds = match *said(mouse.got, POWER, 0)?.get(5)? {
                NEVER => 0,
                number => *SLEEPS.get(usize::from(number))?,
            };
            InputSetting::SleepAfter(seconds)
        }
        Item::Delay => {
            let number = sensor(mouse, item).filter(|n| *n <= DELAYS.1)?;
            InputSetting::Debounce(number.checked_add(1)?.checked_mul(4)?)
        }
        Item::Straight => match sensor(mouse, item)? {
            0 => InputSetting::StraightLines(false),
            1 => InputSetting::StraightLines(true),
            _ => return None,
        },
        Item::Light(zone) => {
            let ([number, _, r, g, b], _) = light(mouse, zone)?;
            let effect = effect_of(&traits.lights, number);
            let colour = uses_colour(effect).then_some(Colour { r, g, b });
            let speed = None;
            InputSetting::Light(
                zone,
                Light {
                    effect,
                    colour,
                    speed,
                },
            )
        }
        Item::Brightness(zone) => {
            let brightness = light(mouse, zone)?.0[1];
            InputSetting::Brightness(zone, percent(&traits.lights, brightness)?)
        }
    })
}

/// How `item` can be changed on this mouse, by what it said.
pub(super) fn offer_of(mouse: Said<'_>, item: Item) -> Offer {
    let traits = mouse.traits;
    let limits = match item {
        Item::Profile => {
            let all: Vec<u8> = (0..traits.profiles).collect();
            choices(&all)
        }
        Item::Stages => {
            let used = u8::try_from(used(mouse)).unwrap_or(traits.stages);
            let (fewest, most) = if traits.can(COUNT) {
                (2, traits.stages)
            } else {
                (used, used)
            };
            Limits::Dpi {
                min: traits.dpi.min,
                max: traits.dpi.max,
                step: traits.dpi.step,
                stages: most,
                fewest,
            }
        }
        Item::Rate if boosted(mouse) == Some(true) => choices(BOOSTED),
        Item::Rate => choices(traits.rates),
        Item::Sleep => {
            let mut all = vec![0];
            all.extend(SLEEPS);
            choices(&all)
        }
        Item::Delay => Limits::Range {
            min: 12,
            max: 32,
            step: 4,
        },
        Item::Lift => choices(&[LiftOff::Low.number(), LiftOff::High.number()]),
        Item::Light(_) => Limits::Light {
            effects: traits.lights.effects.iter().map(|(e, _)| *e).collect(),
            speeds: 0,
            colours: true,
        },
        Item::Brightness(_) => Limits::Range {
            min: 0,
            max: 100,
            step: if traits.lights.percent { 1 } else { 25 },
        },
        Item::Colours | Item::Straight => Limits::Fixed,
    };
    let mut offer = offer(item.field(), limits);
    offer.read_only = read_only(mouse, item).map(str::to_owned);
    offer
}

fn read_only(mouse: Said<'_>, item: Item) -> Option<&'static str> {
    match item {
        Item::Stages | Item::Colours => {
            let differ = resolutions(mouse)?.iter().any(|d| d.x != d.y);
            differ.then_some(NOT_ALIKE)
        }
        Item::Rate => {
            (boosted(mouse) != Some(false) && !mouse.traits.can(FASTER)).then_some(WITH_BOOSTER)
        }
        Item::Lift => surface(mouse).is_none().then_some(OWN_SURFACE),
        Item::Profile
        | Item::Sleep
        | Item::Delay
        | Item::Straight
        | Item::Light(_)
        | Item::Brightness(_) => None,
    }
}

/// The surface that the height was set for, as it goes back: one from the maker's list, or none. `None` for one that the person
/// calibrated: writing that back would start another calibration.
fn surface(mouse: Said<'_>) -> Option<(u8, u8, [u8; 3])> {
    let answer = said(mouse.got, LIFT, 0)?;
    let own: [u8; 3] = *answer.get(8..11)?.first_chunk()?;
    match (*answer.get(5)?, *answer.get(6)?) {
        (NO_SURFACE | CHOSEN, NO_SURFACE) if own == [0; 3] => Some((NO_SURFACE, NO_SURFACE, own)),
        (CHOSEN, surface) if surface != NO_SURFACE => Some((CHOSEN, surface, own)),
        _ => None,
    }
}

/// What is sent so that the mouse has `wanted`; empty when it has that already. `None` when it cannot be asked for that.
pub(super) fn writes(mouse: Said<'_>, wanted: &InputSetting) -> Option<Vec<Ask>> {
    let one = |command, rest| Some(vec![Ask::change(command, rest)]);
    match wanted {
        InputSetting::Profile(profile) => one(SET_PROFILE, vec![*profile]),
        InputSetting::DpiStages(wanted) => write_stages(mouse, wanted),
        InputSetting::StageColours(wanted) => write_colours(mouse, wanted),
        InputSetting::PollingRate(rate) => {
            let number = RATES.iter().position(|r| r == rate)?;
            Some(set(mouse.traits, Item::Rate, u8::try_from(number).ok()?))
        }
        InputSetting::Debounce(ms) => {
            Some(set(mouse.traits, Item::Delay, (ms / 4).checked_sub(1)?))
        }
        InputSetting::StraightLines(on) => Some(set(mouse.traits, Item::Straight, u8::from(*on))),
        InputSetting::SleepAfter(seconds) => {
            let number = match seconds {
                0 => NEVER,
                s => u8::try_from(SLEEPS.iter().position(|t| t == s)?).ok()?,
            };
            let answer = said(mouse.got, POWER, 0)?;
            // The warning, what kind of battery it is and what its light does when it is full go back as they were.
            let [warning, kind, full] = [answer.get(6)?, answer.get(10)?, answer.get(11)?];
            one(SET_POWER, vec![0, 0, number, 0, *warning, *kind, *full])
        }
        InputSetting::LiftOff(height) => {
            let high = match height {
                LiftOff::Low => 0,
                LiftOff::High => 1,
                LiftOff::Medium | LiftOff::Height(_) => return None,
            };
            let (kind, surface, [a, b, c]) = surface(mouse)?;
            one(SET_LIFT, vec![kind, 0, surface, high, 0, a, b, c])
        }
        InputSetting::Light(zone, wanted) => write_light(mouse, *zone, *wanted),
        InputSetting::Brightness(zone, percent) => {
            let (mut own, motion) = light(mouse, *zone)?;
            // One that has no name here is not written back.
            if effect_of(&mouse.traits.lights, own[0]) == LightEffect::Other {
                return None;
            }
            own[1] = if mouse.traits.lights.percent {
                *percent
            } else {
                percent / 25
            };
            glow(mouse.traits, *zone, own, motion)
        }
        InputSetting::Dpi(_)
        | InputSetting::DpiShift(_)
        | InputSetting::DpiStart(_)
        | InputSetting::Sleep(..)
        | InputSetting::Wheel(_)
        | InputSetting::WheelAcceleration(_)
        | InputSetting::SmartReel(_)
        | InputSetting::MotionSync(_)
        | InputSetting::RippleControl(_)
        | InputSetting::WheelRelease(_)
        | InputSetting::WheelForce(_)
        | InputSetting::WheelStage(_)
        | InputSetting::KeyLight(_)
        | InputSetting::KeysLit(_)
        | InputSetting::PerformanceMode(_)
        | InputSetting::ScrollReversed(_)
        | InputSetting::ThumbWheelReversed(_)
        | InputSetting::PointerSpeed(_)
        | InputSetting::FnKeysFirst(_)
        | InputSetting::OnboardProfiles(_)
        | InputSetting::ArrowSwap(_)
        | InputSetting::Layers(_)
        | InputSetting::LayoutOptions(_) => None,
    }
}

fn set(traits: &Traits, item: Item, value: u8) -> Vec<Ask> {
    vec![Ask::change(place(traits, item).1, vec![0, value, 0])]
}

/// The change of stage `i`, both directions alike, with its colour.
fn stage(traits: &Traits, i: usize, dpi: u16, colour: Option<Colour>) -> Option<Ask> {
    let [low, high] = number(traits, dpi)?.to_le_bytes();
    let mut rest = vec![0, low, high];
    if let Some(colour) = colour {
        rest.extend([colour.r, colour.g, colour.b]);
    }
    Some(Ask::change(
        FIELD.checked_add(u16::try_from(i).ok()?)?,
        rest,
    ))
}

fn write_stages(mouse: Said<'_>, wanted: &DpiStages) -> Option<Vec<Ask>> {
    let traits = mouse.traits;
    let now = stages(mouse)?;
    let kept = resolutions(mouse)?;
    if wanted.stages.iter().any(|d| d.x != d.y) || kept.iter().any(|d| d.x != d.y) {
        return None;
    }
    let count = u8::try_from(wanted.stages.len()).ok()?;
    let mut writes = Vec::new();
    if wanted.stages.len() != now.stages.len() {
        allowed(traits, COUNT)?;
        writes.push(Ask::change(FIELD.checked_add(10)?, vec![0, count, 0]));
    }
    let colours = if traits.coloured {
        Some(colours(mouse)?)
    } else {
        None
    };
    for (i, dpi) in wanted.stages.iter().enumerate() {
        if kept.get(i) != Some(dpi) {
            let colour = match &colours {
                Some(all) => Some(*all.get(i)?),
                None => None,
            };
            writes.push(stage(traits, i, dpi.x, colour)?);
        }
    }
    if wanted.active != now.active {
        allowed(traits, STAGE)?;
        let number = wanted.active.checked_add(1)?;
        writes.push(Ask::change(FIELD.checked_add(9)?, vec![0, number, 0]));
    }
    Some(writes)
}

fn allowed(traits: &Traits, part: Fields) -> Option<()> {
    traits.can(part).then_some(())
}

fn write_colours(mouse: Said<'_>, wanted: &[Colour]) -> Option<Vec<Ask>> {
    let dpi = resolutions(mouse)?;
    let now = colours(mouse)?;
    if wanted.len() != used(mouse) {
        return None;
    }
    let changed = wanted
        .iter()
        .enumerate()
        .filter(|(i, c)| now.get(*i) != Some(*c));
    changed
        .map(|(i, colour)| stage(mouse.traits, i, dpi.get(i)?.x, Some(*colour)))
        .collect()
}

fn write_light(mouse: Said<'_>, zone: LightZone, wanted: Light) -> Option<Vec<Ask>> {
    let lights = &mouse.traits.lights;
    let (_, number) = lights.effects.iter().find(|(e, _)| *e == wanted.effect)?;
    let (mut own, motion) = light(mouse, zone)?;
    own[0] = *number;
    match (uses_colour(wanted.effect), wanted.colour) {
        (true, Some(colour)) => own[2..].copy_from_slice(&[colour.r, colour.g, colour.b]),
        (false, None) => {}
        (true, None) | (false, Some(_)) => return None,
    }
    glow(mouse.traits, zone, own, motion)
}

/// The change of the light of `zone`, with how it moves as that was read.
fn glow(traits: &Traits, zone: LightZone, own: [u8; 5], motion: [u8; 3]) -> Option<Vec<Ask>> {
    let (_, _, number) = traits.lights.zones.iter().find(|z| z.0 == zone)?;
    let mut rest = vec![*number, 0];
    rest.extend(own);
    rest.extend(motion);
    Some(vec![Ask::change(SET_LIGHT, rest)])
}
