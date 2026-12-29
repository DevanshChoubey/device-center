//! The settings of a Logitech device: resolution, report rate, wheel mode and lights.
//!
//! What a device has is found at run time, and its offers are built from what it says itself: its resolutions, its
//! rates, the effects of each light zone. The conversation is a walk over the answers so far; the first question
//! without one is sent next. A change is sent once, after the same checks as a read, and the setting is then asked
//! for again. A device that stops answering is asked nothing more.
//!
//! While the onboard profiles of a mouse are on, its resolution and rate are those of the profile in use. They are then
//! changed in that profile (`in_profile`), and only with a copy of it.

use dc_core::input::{
    Colour, Dpi, InputField, InputSetting, Light, LightEffect, LightZone, Limits, Offer, Unstored,
    WheelMode,
};
use dc_core::{ReadError, Timestamp};

use super::line::{Line, Walk, first, word};
use super::sector;
use super::stored::{AFTER, BLANK, DAMAGED, Decides, Held, Part, was_seen};
use super::wire::{
    ADJUSTABLE_DPI, BREATHE, BRIGHTNESS, COLOR_LED_EFFECTS, CYCLE, DPI_PAGES, DPI_STEP, EFFECTS,
    EXTENDED_DPI, EXTENDED_RATE, LEVELS, OFF, ONBOARD_PROFILES, REPORT_RATE, SENSOR, SMART_SHIFT,
    SMART_SHIFT_ENHANCED, STATIC, ZONES,
};
use crate::input::keys::{KeyBackup, Layout, NotChanged};
use crate::input::settings::{Dialog, Settings};
use crate::input::{Exchange, Model, Plug};

/// Why the lights of a device with onboard profiles cannot be changed.
pub(super) const PROFILE_LIGHTS: &str = "the device has onboard profiles, which keep its lights; Device Center does not \
                                  change them";
const UNEVEN: &str = "its resolutions are not evenly spaced, so they can only be read here";
/// The period of an effect when the device names none, in milliseconds.
const PERIOD: u16 = 5000;
/// Where a light zone sits: the main one, and the logo.
const PRIMARY: u16 = 1;
const LOGO: u16 = 2;
/// The widest grid a resolution is chosen on, where the steps of a sensor get wider further up.
const GRID: u16 = 100;
/// The rates of the extended feature, by their number.
const RATES: [u16; 7] = [125, 250, 500, 1000, 2000, 4000, 8000];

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
    pub(super) line: Line,
    change: Option<InputSetting>,
    /// The profile the change may be stored in: there is a copy of it.
    copy: Option<Copied>,
    /// The change is to be gone with the power: of the resolutions only those of the steps can be chosen then.
    for_now: bool,
}

/// A part of the resolutions of a sensor: its first, its last and what is between two of them.
#[derive(Debug, Clone, Copy)]
struct Stretch {
    from: u16,
    to: u16,
    step: u16,
    /// It was named as a range, so that everything on its steps is there.
    range: bool,
}

/// The parts of a list of resolutions. `None` when it does not end in the answer, or makes no sense.
fn stretches(list: &[u8]) -> Option<(u16, Vec<Stretch>)> {
    let mut all: Vec<Stretch> = Vec::new();
    let (mut lowest, mut before, mut range) = (None, None, None);
    for pair in list.as_chunks::<2>().0 {
        let value = u16::from_be_bytes(*pair);
        if value == 0 {
            return Some((lowest?, all));
        }
        if value >= DPI_STEP {
            range = value.checked_sub(DPI_STEP);
            continue;
        }
        if let Some(from) = before {
            let gap = value.checked_sub(from)?;
            all.push(Stretch {
                from,
                to: value,
                step: range.unwrap_or(gap),
                range: range.is_some(),
            });
        }
        range = None;
        lowest.get_or_insert(value);
        before = Some(value);
    }
    None
}

fn divides(step: u16, distance: u16) -> bool {
    distance.checked_rem(step) == Some(0)
}

/// Lowest, highest and step of a sensor's resolutions, and whether it takes all of them. `None` when there is nothing
/// to go by: an empty list, or one that does not end in the answer.
///
/// Where the steps get wider further up, a grid that fits all of them is used, as far up as there is one.
fn resolutions(list: &[u8]) -> Option<(u16, u16, u16, bool)> {
    let (min, all) = stretches(list)?;
    let highest = all.last().map_or(min, |s| s.to);
    let step = all.first().map_or(1, |s| s.step);
    let even = step != 0
        && all.iter().all(|s| s.step == step)
        && all.iter().all(|s| divides(step, s.to.abs_diff(min)));
    if even {
        return Some((min, highest, step, true));
    }
    let on_grid = |grid: u16, s: &&Stretch| {
        s.range && divides(s.step, grid) && divides(s.step, s.from.abs_diff(min))
    };
    let widest = all.iter().map(|s| s.step).filter(|s| *s <= GRID).max();
    for grid in [widest.unwrap_or(GRID), GRID] {
        let fits: Vec<&Stretch> = all.iter().take_while(|s| on_grid(grid, s)).collect();
        // From the lowest on, whole steps up to the end of the last part that fits.
        let whole = |s: &Stretch| {
            let steps = s.to.abs_diff(min).checked_div(grid)?;
            steps.checked_mul(grid)?.checked_add(min)
        };
        if fits.len() == all.len() || grid == GRID {
            let max = fits.last().and_then(|s| whole(s)).filter(|m| *m > min);
            if let Some(max) = max {
                return Some((min, max, grid, true));
            }
        }
    }
    Some((min, highest, 1, false))
}

/// Milliseconds between reports, 1 to 8, as reports per second.
fn hertz(ms: u8) -> Option<u16> {
    (1..=8)
        .contains(&ms)
        .then(|| 1000_u16.checked_div(u16::from(ms)))
        .flatten()
}

/// The steps of a brightness up to 100, each twice the one before; the lowest is off where the device goes down to 0.
fn marks(steps: u8, min: u16) -> Vec<u16> {
    let halves = (0..u32::from(steps).saturating_sub(1)).map(|n| {
        let part = 1_u32.checked_shl(n).unwrap_or(u32::MAX);
        // Half up, as the device counts them: 100, 50, 25, 13.
        let double = 200_u32.checked_div(part).unwrap_or(0);
        u16::try_from(double.saturating_add(1).div_euclid(2)).unwrap_or(0)
    });
    let mut all: Vec<u16> = halves.filter(|v| *v > min).collect();
    if min == 0 {
        all.push(0);
    }
    all.sort_unstable();
    all.dedup();
    all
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
        | LightEffect::BreathingTwo
        | LightEffect::BreathingRandom
        | LightEffect::WaveBack
        | LightEffect::Starlight
        | LightEffect::Ripple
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

/// The copy of the profile that a change may be stored in.
#[derive(Debug, Clone, Copy)]
struct Copied {
    layout: Layout,
    number: u8,
}

/// How a setting that the profile in use has can be changed.
enum Way<'a> {
    /// By asking for it: the computer decides.
    Live,
    /// In this profile.
    InProfile(&'a Held),
    /// Not at all, for this reason.
    None(&'static str),
}

impl Decides {
    fn way(&self) -> Way<'_> {
        match self {
            Self::Computer { .. } => Way::Live,
            Self::Profile(held) if held.whole => Way::InProfile(held),
            Self::Profile(_) => Way::None(DAMAGED),
            Self::Factory => Way::None(BLANK),
            Self::Other(why) => Way::None(why),
        }
    }
}

impl Way<'_> {
    fn read_only(&self) -> Option<String> {
        match self {
            Way::Live | Way::InProfile(_) => None,
            Way::None(why) => Some((*why).to_owned()),
        }
    }

    /// The same for a setting that only a profile with two axes is known to store.
    fn read_only_if_wide(&self) -> Option<String> {
        match self {
            Way::InProfile(held) if !held.shape.is_wide() => Some(super::stored::FORMAT.to_owned()),
            Way::InProfile(_) | Way::Live | Way::None(_) => self.read_only(),
        }
    }
}

impl Talk {
    fn new(model: &'static Model, slot: u8, change: Option<InputSetting>) -> Option<Self> {
        Some(Self {
            model,
            line: Line::new(model, slot)?,
            change,
            copy: None,
            for_now: false,
        })
    }

    pub(super) fn wants(&self, field: InputField) -> bool {
        self.change.as_ref().is_none_or(|c| c.field() == field)
    }

    /// Whether two separate sources say how `field` is changed, but nobody was seen to do it on this device
    /// (`docs/input-id-audit.md`, "Logitech").
    fn not_tried(&self, field: InputField) -> bool {
        if self.model.plug == Plug::Bluetooth {
            return true;
        }
        let lacks = |feature| matches!(self.line.has(feature), Ok(false));
        // The name of the mouse, while a profile of its own decides.
        let name = match self.line.decides() {
            Ok(Decides::Profile(held)) => Some(held.name),
            Ok(Decides::Computer { .. } | Decides::Factory | Decides::Other(_)) | Err(_) => None,
        };
        let unseen = |part| name.as_ref().is_some_and(|name| !was_seen(name, part));
        match field {
            InputField::OnboardProfiles
            | InputField::Brightness(_)
            | InputField::LitFor(_)
            | InputField::KeySystem
            | InputField::WheelForce
            | InputField::WheelRelease
            | InputField::ScrollReversed
            | InputField::KeysLit
            | InputField::KeyOff(_)
            | InputField::PerformanceMode
            | InputField::ThumbWheelReversed
            | InputField::Rotation
            | InputField::DynamicSensitivity
            | InputField::SensitivityCurve
            | InputField::ReceiverLamp
            | InputField::ReceiverLamps
            | InputField::ScreenBrightness
            | InputField::More(_)
            | InputField::CrownSmooth
            | InputField::PointerSpeed
            | InputField::RapidAllTheWay
            | InputField::FnKeysFirst => true,
            InputField::Dpi if name.is_none() && lacks(ADJUSTABLE_DPI) => true,
            InputField::PollingRate if name.is_none() && lacks(REPORT_RATE) => true,
            InputField::Profile => unseen(Part::Profile),
            InputField::Dpi | InputField::DpiStages => unseen(Part::Resolution),
            InputField::DpiShift | InputField::DpiStart => unseen(Part::Steps),
            InputField::KeyLight => !self.light_was_seen(),
            InputField::LiftOff => unseen(Part::LiftOff),
            InputField::PollingRate => unseen(Part::Rate),
            InputField::Light(_) => unseen(Part::Lights),
            // Seen on a real MX Master 4 through its receiver, the only mouse that has it: `docs/input-id-audit.md`.
            InputField::Haptics
            | InputField::SleepAfter
            | InputField::Sleep(_)
            | InputField::StageColours
            | InputField::ArrowSwap
            | InputField::StraightLines
            | InputField::MotionSync
            | InputField::RippleControl
            | InputField::SensorAngle
            | InputField::SensorMode
            | InputField::Layers
            | InputField::LayoutOptions
            | InputField::Debounce
            | InputField::Wheel
            | InputField::WheelAcceleration
            | InputField::WheelStage
            | InputField::SmartReel => false,
        }
    }

    /// The setting to write now: the one asked for, when `offer` takes it.
    pub(super) fn wanted_of(&self, offer: &Offer) -> Option<&InputSetting> {
        self.change.as_ref().filter(|c| offer.takes(c))
    }

    fn dpi(&self, out: &mut Settings) -> Walk<()> {
        if !self.line.has(ADJUSTABLE_DPI)? {
            return self.extended_dpi(out);
        }
        let decides = self.line.decides()?;
        let way = decides.way();
        let Ok(list) = self.line.call(ADJUSTABLE_DPI, 1, vec![SENSOR, 0, 0])? else {
            return Ok(());
        };
        let Some((min, max, step, even)) = list.get(1..).and_then(resolutions) else {
            return Ok(());
        };
        let offer = |field, stages| Offer {
            field,
            limits: Limits::Dpi {
                fewest: 1,
                min,
                max,
                step,
                stages,
            },
            read_only: way
                .read_only()
                .or_else(|| (!even).then(|| UNEVEN.to_owned())),
            kept: true,
        };
        if self.wants(InputField::Dpi) {
            self.one_dpi(out, offer(InputField::Dpi, 1), &way)?;
        }
        if let (Way::InProfile(held), true) = (&way, self.wants(InputField::DpiStages)) {
            self.stages(out, offer(InputField::DpiStages, LEVELS), held)?;
        }
        Ok(())
    }

    /// The resolution now.
    fn dpi_now(&self, round: u8) -> Walk<Result<Dpi, ReadError>> {
        let now = self
            .line
            .call_in(round, ADJUSTABLE_DPI, 2, vec![SENSOR, 0, 0])?;
        Ok(now.and_then(|p| {
            // Sensor, resolution, default: 0 means the default.
            let dpi = Some(word(&p, 1)).filter(|d| *d != 0).unwrap_or(word(&p, 3));
            (dpi != 0)
                .then_some(Dpi { x: dpi, y: dpi })
                .ok_or(ReadError::NotReported)
        }))
    }

    fn one_dpi(&self, out: &mut Settings, mut offer: Offer, way: &Way<'_>) -> Walk<()> {
        let mut round = 0;
        match way {
            Way::Live => {
                if let Some(InputSetting::Dpi(dpi)) = self.wanted_of(&offer) {
                    let [high, low] = dpi.x.to_be_bytes();
                    // What counts is what the device says next.
                    let _ = self.line.call(ADJUSTABLE_DPI, 3, vec![SENSOR, high, low])?;
                }
            }
            Way::InProfile(held) => {
                let now = self.dpi_now(0)?;
                round = self.step_in_use(held, &mut offer, now)?;
                steps_can_be_chosen(out, &offer);
            }
            Way::None(_) => {}
        }
        let value = self.dpi_now(round)?.map(InputSetting::Dpi);
        push(out, offer, value);
        Ok(())
    }

    /// The resolution now of a sensor with the extended feature, whose abilities are `bits`: bit 0 two axes, bit 1 the
    /// distance at which it lifts off.
    fn extended_dpi_now(&self, round: u8, bits: u8) -> Walk<Result<Dpi, ReadError>> {
        let now = self
            .line
            .call_in(round, EXTENDED_DPI, 5, vec![SENSOR, 0, 0])?;
        Ok(now.and_then(|p| {
            let or_default = |at, default| {
                let now = Some(word(&p, at)).filter(|d| *d != 0);
                now.unwrap_or(word(&p, default))
            };
            let x = or_default(1, 3);
            let y = if bits & 1 == 0 { x } else { or_default(5, 7) };
            (p.first() == Some(&SENSOR) && x != 0 && y != 0)
                .then_some(Dpi { x, y })
                .ok_or(ReadError::NotReported)
        }))
    }

    /// The resolution of a sensor with the extended feature. In a stored profile it is changed only where that keeps two
    /// axes ([`Shape::is_wide`](super::sector::Shape::is_wide)).
    fn extended_dpi(&self, out: &mut Settings) -> Walk<()> {
        if !self.line.has(EXTENDED_DPI)? {
            return Ok(());
        }
        let decides = self.line.decides()?;
        let Ok(can) = self.line.call(EXTENDED_DPI, 1, vec![SENSOR, 0, 0])? else {
            return Ok(());
        };
        // Sensor, steps, what it can.
        let bits = can.get(2).copied().unwrap_or(0);
        let mut list = Vec::new();
        for page in 0..DPI_PAGES {
            match self.line.call(EXTENDED_DPI, 2, vec![SENSOR, 0, page])? {
                Ok(p) if p.first_chunk::<3>() == Some(&[SENSOR, 0, page]) => {
                    list.extend(p.iter().skip(3));
                }
                Ok(_) | Err(_) => return Ok(()),
            }
            if list.as_chunks::<2>().0.contains(&[0, 0]) {
                break;
            }
        }
        let Some((min, max, step, even)) = resolutions(&list) else {
            return Ok(());
        };
        let way = decides.way();
        let read_only = way
            .read_only_if_wide()
            .or_else(|| (!even).then(|| UNEVEN.to_owned()));
        let offer = |field, stages| Offer {
            field,
            limits: Limits::Dpi {
                fewest: 1,
                min,
                max,
                step,
                stages,
            },
            read_only: read_only.clone(),
            kept: true,
        };
        if self.wants(InputField::Dpi) {
            self.one_extended_dpi(out, offer(InputField::Dpi, 1), &way, bits)?;
        }
        if let (Way::InProfile(held), true) = (&way, self.wants(InputField::DpiStages))
            && held.shape.is_wide()
        {
            self.stages(out, offer(InputField::DpiStages, LEVELS), held)?;
        }
        Ok(())
    }

    fn one_extended_dpi(
        &self,
        out: &mut Settings,
        mut offer: Offer,
        way: &Way<'_>,
        bits: u8,
    ) -> Walk<()> {
        let mut round = 0;
        if let Way::InProfile(held) = way
            && held.shape.is_wide()
        {
            let now = self.extended_dpi_now(0, bits)?;
            round = self.step_in_use(held, &mut offer, now)?;
            steps_can_be_chosen(out, &offer);
        } else if let Some(InputSetting::Dpi(dpi)) = self.wanted_of(&offer)
            && let Ok(before) = self.line.call(EXTENDED_DPI, 5, vec![SENSOR, 0, 0])?
        {
            let [xh, xl] = dpi.x.to_be_bytes();
            let [yh, yl] = if bits & 1 == 0 { [0, 0] } else { [xh, xl] };
            // How far it is lifted stays as it is.
            let height = before.get(9).copied().filter(|_| bits & 2 != 0);
            let params = vec![SENSOR, xh, xl, yh, yl, height.unwrap_or(0)];
            let _ = self.line.call(EXTENDED_DPI, 6, params)?;
            round = AFTER;
        }
        let value = self.extended_dpi_now(round, bits)?.map(InputSetting::Dpi);
        push(out, offer, value);
        Ok(())
    }

    fn rate(&self, out: &mut Settings) -> Walk<()> {
        if !self.line.has(REPORT_RATE)? {
            return self.extended_rate(out);
        }
        let decides = self.line.decides()?;
        let way = decides.way();
        let Ok(list) = self.line.call(REPORT_RATE, 0, vec![0; 3])? else {
            return Ok(());
        };
        // Bit 0 is 1 ms, bit 7 is 8 ms.
        let listed = |ms: &u8| first(&list) & (1 << ms.saturating_sub(1)) != 0;
        let mut choices: Vec<u16> = (1..=8).filter(listed).filter_map(hertz).collect();
        choices.sort_unstable();
        if choices.is_empty() {
            return Ok(());
        }
        let mut offer = Offer {
            field: InputField::PollingRate,
            limits: Limits::Choices(choices),
            read_only: way.read_only(),
            kept: true,
        };
        let mut round = 0;
        if let Some(InputSetting::PollingRate(rate)) = self.wanted_of(&offer)
            && let Some(ms) = (1..=8).filter(listed).find(|ms| hertz(*ms) == Some(*rate))
        {
            if let Way::InProfile(held) = &way {
                let mut new = held.sector.clone();
                sector::set_rate(&mut new, false, ms);
                self.store(held, new, &mut offer)?;
            } else {
                let _ = self.line.call(REPORT_RATE, 2, vec![ms, 0, 0])?;
            }
            round = AFTER;
        }
        let value = self.line.call_in(round, REPORT_RATE, 1, vec![0; 3])?;
        let value = value.and_then(|p| {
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

    /// The report rate of a mouse with the extended feature.
    fn extended_rate(&self, out: &mut Settings) -> Walk<()> {
        if !self.line.has(EXTENDED_RATE)? {
            return Ok(());
        }
        let decides = self.line.decides()?;
        // Of the way it is connected now.
        let Ok(list) = self.line.call(EXTENDED_RATE, 1, vec![0; 3])? else {
            return Ok(());
        };
        let bits = list.get(1).copied().unwrap_or(0);
        let rates = (0_u8..).zip(RATES);
        let listed: Vec<(u8, u16)> = rates.filter(|(n, _)| bits & (1 << n) != 0).collect();
        if listed.is_empty() {
            return Ok(());
        }
        let way = decides.way();
        let mut offer = Offer {
            field: InputField::PollingRate,
            limits: Limits::Choices(listed.iter().map(|(_, rate)| *rate).collect()),
            read_only: way.read_only_if_wide(),
            kept: true,
        };
        let mut round = 0;
        if let Some(InputSetting::PollingRate(rate)) = self.wanted_of(&offer)
            && let Some((number, _)) = listed.iter().find(|(_, r)| r == rate)
        {
            if let Way::InProfile(held) = &way {
                let mut new = held.sector.clone();
                sector::set_rate(&mut new, self.model.plug == Plug::Cable, *number);
                self.store(held, new, &mut offer)?;
            } else {
                let _ = self.line.call(EXTENDED_RATE, 3, vec![*number, 0, 0])?;
            }
            round = AFTER;
        }
        let by = match self.model.plug {
            Plug::Cable => 0,
            Plug::Receiver | Plug::Bluetooth => 1,
        };
        let value = self.line.call_in(round, EXTENDED_RATE, 2, vec![by, 0, 0])?;
        let value = value.and_then(|p| {
            RATES
                .get(usize::from(first(&p)))
                .map(|r| InputSetting::PollingRate(*r))
                .ok_or(ReadError::InvalidValue {
                    what: "report rate",
                    raw: u32::from(first(&p)),
                })
        });
        push(out, offer, value);
        Ok(())
    }

    /// Which of the mouse's own profiles is used.
    fn profile(&self, out: &mut Settings) -> Walk<()> {
        let Decides::Profile(held) = self.line.decides()? else {
            return Ok(());
        };
        let mut on: Vec<u16> = held
            .on
            .iter()
            .map(|n| u16::from(*n).saturating_sub(1))
            .collect();
        on.sort_unstable();
        if on.len() < 2 || !held.whole {
            return Ok(());
        }
        let offer = Offer {
            field: InputField::Profile,
            limits: Limits::Choices(on),
            read_only: None,
            kept: true,
        };
        let mut round = 0;
        if let Some(InputSetting::Profile(index)) = self.wanted_of(&offer) {
            self.line.use_profile(0, index.saturating_add(1))?;
            round = AFTER;
        }
        let value = self.line.used(round)?.and_then(|number| {
            let index = number.and_then(|n| n.checked_sub(1));
            index
                .map(InputSetting::Profile)
                .ok_or(ReadError::NotReported)
        });
        push(out, offer, value);
        Ok(())
    }

    /// Whether the onboard profiles decide, or the computer. Offered only where nothing is lost by it: a mouse with
    /// profiles of its own can lose what they hold, until it is stored again.
    fn onboard(&self, out: &mut Settings) -> Walk<()> {
        let on = match self.line.decides()? {
            Decides::Factory => true,
            Decides::Computer { profiles: true } if self.line.has_none_of_its_own()? => false,
            Decides::Computer { .. } | Decides::Profile(_) | Decides::Other(_) => {
                return Ok(());
            }
        };
        let offer = Offer {
            field: InputField::OnboardProfiles,
            limits: Limits::Fixed,
            read_only: None,
            kept: false,
        };
        let mut value = Ok(on);
        if let Some(InputSetting::OnboardProfiles(wanted)) = self.wanted_of(&offer) {
            let mode = if *wanted { 1 } else { 2 };
            let _ = self.line.call(ONBOARD_PROFILES, 1, vec![mode, 0, 0])?;
            let now = self.line.call_in(AFTER, ONBOARD_PROFILES, 2, vec![0; 3])?;
            value = now.and_then(|p| match first(&p) {
                1 => Ok(true),
                2 => Ok(false),
                other => Err(ReadError::InvalidValue {
                    what: "profile mode",
                    raw: u32::from(other),
                }),
            });
        }
        push(out, offer, value.map(InputSetting::OnboardProfiles));
        Ok(())
    }

    /// The brightness of a keyboard's light.
    fn brightness(&self, out: &mut Settings) -> Walk<()> {
        if !self.line.has(BRIGHTNESS)? {
            return Ok(());
        }
        let Ok(info) = self.line.call(BRIGHTNESS, 0, vec![0; 3])? else {
            return Ok(());
        };
        // Highest, steps, what it can (bit 2: on and off apart, bit 4: it does not store what is set), lowest.
        let steps = info.get(2).copied().unwrap_or(0) & 0x0F;
        let can = info.get(3).copied().unwrap_or(0);
        let apart = can & 4 != 0;
        if word(&info, 0) != 100 || steps < 2 || apart {
            return Ok(());
        }
        let field = InputField::Brightness(LightZone::Keys);
        let offer = Offer {
            field,
            limits: Limits::Choices(marks(steps, word(&info, 4))),
            read_only: None,
            kept: true,
        };
        if can & 0x10 != 0 {
            out.unstored.push((field, Unstored::Any));
        }
        let mut round = 0;
        if let Some(InputSetting::Brightness(_, percent)) = self.wanted_of(&offer) {
            let _ = self.line.call(BRIGHTNESS, 2, vec![0, *percent, 0])?;
            round = AFTER;
        }
        let now = self.line.call_in(round, BRIGHTNESS, 1, vec![0; 3])?;
        let value = now.and_then(|p| {
            let percent = u8::try_from(word(&p, 0)).ok().filter(|v| *v <= 100);
            percent
                .map(|v| InputSetting::Brightness(LightZone::Keys, v))
                .ok_or(ReadError::InvalidValue {
                    what: "brightness",
                    raw: u32::from(word(&p, 0)),
                })
        });
        push(out, offer, value);
        Ok(())
    }

    fn wheel(&self, out: &mut Settings) -> Walk<()> {
        // The enhanced feature asks and sets one function further on.
        let (feature, get) = if self.line.has(SMART_SHIFT_ENHANCED)? {
            (SMART_SHIFT_ENHANCED, 1_u8)
        } else if self.line.has(SMART_SHIFT)? {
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
                // The offer has no fine steps.
                WheelMode::Steps | WheelMode::FineSteps => 2,
            };
            let _ = self
                .line
                .call(feature, get.saturating_add(1), vec![mode, 0, 0])?;
        }
        let value = self
            .line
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
            let Ok(p) = self.line.call(COLOR_LED_EFFECTS, 2, vec![zone, index, 0])? else {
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
        let profiles =
            self.line.has(ONBOARD_PROFILES)? || self.line.index(ONBOARD_PROFILES)?.is_err();
        let offer = Offer {
            field: InputField::Light(at),
            limits: Limits::Light {
                effects: effects.iter().map(|e| e.kind).collect(),
                speeds: 0,
                timed: Vec::new(),
                colours: true,
            },
            read_only: profiles.then(|| PROFILE_LIGHTS.to_owned()),
            kept: true,
        };
        // From version 2 on the last byte of a change says where it is kept, and 0 is: not in the device.
        let version = self.line.version(COLOR_LED_EFFECTS)?;
        if offer.read_only.is_none() && version.is_some_and(|v| v >= 2) {
            out.unstored.push((offer.field, Unstored::Any));
        }
        if let Some(InputSetting::Light(_, light)) = self.wanted_of(&offer)
            && let Some(effect) = effects.iter().find(|e| e.kind == light.effect)
            && let Some(params) = light_params(zone, *effect, *light)
        {
            let _ = self.line.call(COLOR_LED_EFFECTS, 3, params)?;
        }
        let value = self
            .line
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
                    second: None,
                    speed: None,
                };
                Ok(InputSetting::Light(at, light))
            });
        push(out, offer, value);
        Ok(())
    }

    fn lights(&self, out: &mut Settings) -> Walk<()> {
        if !self.line.has(COLOR_LED_EFFECTS)? {
            return Ok(());
        }
        let Ok(info) = self.line.call(COLOR_LED_EFFECTS, 0, vec![0; 3])? else {
            return Ok(());
        };
        // Zones, what is stored, what else it can: bit 0, say which effect a zone has. Without that a change
        // could not be confirmed, and what it shows is not known.
        if word(&info, 3) & 1 == 0 {
            return Ok(());
        }
        let mut seen = Vec::new();
        for zone in 0..first(&info).min(ZONES) {
            let Ok(p) = self.line.call(COLOR_LED_EFFECTS, 1, vec![zone, 0, 0])? else {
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
        if !self.line.modern()? {
            return Ok(());
        }
        if self.wants(InputField::OnboardProfiles) {
            self.onboard(out)?;
        }
        if self.wants(InputField::Profile) {
            self.profile(out)?;
        }
        if self.wants(InputField::Dpi) || self.wants(InputField::DpiStages) {
            self.dpi(out)?;
        }
        if self.wants(InputField::PollingRate) {
            self.rate(out)?;
        }
        if self.wants(InputField::Wheel) {
            self.wheel(out)?;
        }
        self.office(out)?;
        if self.wants(InputField::Brightness(LightZone::Keys)) {
            self.brightness(out)?;
        }
        self.in_profile(out)?;
        let light = |z| self.wants(InputField::Light(z));
        let in_profile = |o: &Offer| matches!(o.field, InputField::Light(_));
        if (light(LightZone::Whole) || light(LightZone::Logo)) && !out.offers.iter().any(in_profile)
        {
            self.lights(out)?;
        }
        Ok(())
    }
}

/// One of the steps that the mouse has stored can be chosen, as its own button does, without storing anything.
fn steps_can_be_chosen(out: &mut Settings, offer: &Offer) {
    if offer.read_only.is_none() {
        out.unstored.push((offer.field, Unstored::Steps));
    }
}

pub(super) fn push(out: &mut Settings, offer: Offer, value: Result<InputSetting, ReadError>) {
    out.values.push((offer.field, value));
    out.offers.push(offer);
}

impl Dialog for Talk {
    fn next(&mut self) -> Option<Exchange> {
        if let Some(waiting) = self.line.waiting() {
            return Some(waiting);
        }
        let question = self.walk(&mut Settings::default()).err()?;
        self.line.send(question)
    }

    fn answer(&mut self, bytes: &[u8]) {
        self.line.answer(bytes);
    }

    fn settings(&self) -> Settings {
        let mut settings = Settings::default();
        // As far as it got; a question that was never answered ends it.
        let _ = self.walk(&mut settings);
        if let Ok(Decides::Profile(held)) = self.line.decides() {
            settings.stored = held.whole.then_some(held.number);
        }
        let fields = settings.offers.iter().map(|o| o.field);
        settings.not_tried = fields.filter(|f| self.not_tried(*f)).collect();
        settings
    }
}

/// Asks the device in `slot` of `model` for its settings.
pub(crate) fn read_all(model: &'static Model, slot: u8) -> Option<Box<dyn Dialog>> {
    Some(Box::new(Talk::new(model, slot, None)?))
}

/// Whether `setting` is stored in the profile in use, when that decides on it.
pub(crate) fn is_stored(field: InputField) -> bool {
    matches!(
        field,
        InputField::Dpi
            | InputField::DpiStages
            | InputField::DpiShift
            | InputField::DpiStart
            | InputField::LiftOff
            | InputField::PollingRate
            | InputField::Light(_)
    )
}

/// Whether there are bytes for `setting`: not for two resolutions that differ, or an effect with a colour without one.
fn sendable(setting: &InputSetting) -> bool {
    match setting {
        InputSetting::Dpi(dpi) => dpi.x == dpi.y,
        InputSetting::DpiStages(steps) => steps.stages.iter().all(|d| d.x == d.y),
        InputSetting::Light(_, light) => !coloured(light.effect) || light.colour.is_some(),
        InputSetting::PollingRate(_)
        | InputSetting::Wheel(_)
        | InputSetting::Profile(_)
        | InputSetting::OnboardProfiles(_)
        | InputSetting::DpiShift(_)
        | InputSetting::DpiStart(_)
        | InputSetting::LiftOff(_)
        | InputSetting::LitFor(..)
        | InputSetting::KeySystem(_)
        | InputSetting::Haptics(_)
        | InputSetting::WheelForce(_)
        | InputSetting::WheelRelease(_)
        | InputSetting::KeyLight(_)
        | InputSetting::ScrollReversed(_)
        | InputSetting::KeysLit(_)
        | InputSetting::KeyOff(..)
        | InputSetting::PerformanceMode(_)
        | InputSetting::ThumbWheelReversed(_)
        | InputSetting::Rotation(_)
        | InputSetting::DynamicSensitivity(_)
        | InputSetting::SensitivityCurve(_)
        | InputSetting::ReceiverLamp(_)
        | InputSetting::ReceiverLamps(_)
        | InputSetting::ScreenBrightness(_)
        | InputSetting::More(..)
        | InputSetting::CrownSmooth(_)
        | InputSetting::PointerSpeed(_)
        | InputSetting::RapidAllTheWay(_)
        | InputSetting::FnKeysFirst(_)
        | InputSetting::Brightness(..) => true,
        InputSetting::SleepAfter(_)
        | InputSetting::Sleep(..)
        | InputSetting::StageColours(_)
        | InputSetting::ArrowSwap(_)
        | InputSetting::StraightLines(_)
        | InputSetting::MotionSync(_)
        | InputSetting::RippleControl(_)
        | InputSetting::SensorAngle(_)
        | InputSetting::SensorMode(_)
        | InputSetting::Layers(_)
        | InputSetting::LayoutOptions(_)
        | InputSetting::Debounce(_)
        | InputSetting::WheelAcceleration(_)
        | InputSetting::WheelStage(_)
        | InputSetting::SmartReel(_) => false,
    }
}

/// Changes `setting`, which an offer of the device takes. `None` when there are no bytes for it, or when it would be
/// stored in a profile: that needs a copy ([`change_stored`]).
pub(crate) fn change(
    model: &'static Model,
    slot: u8,
    known: &Settings,
    setting: &InputSetting,
) -> Option<Box<dyn Dialog>> {
    let stored = known.stored.is_some() && is_stored(setting.field());
    if stored || !sendable(setting) {
        return None;
    }
    Some(Box::new(Talk::new(model, slot, Some(setting.clone()))?))
}

/// Changes `setting` in the form that the device does not store ([`super::super::unstored`]). It is known already that this device
/// has such a form of it.
pub(crate) fn change_for_now(
    model: &'static Model,
    slot: u8,
    setting: &InputSetting,
) -> Option<Box<dyn Dialog>> {
    if !sendable(setting) {
        return None;
    }
    let mut talk = Talk::new(model, slot, Some(setting.clone()))?;
    talk.for_now = true;
    Some(Box::new(talk))
}

/// Changes `setting` in the stored profile that `copy` is of, which must still be the one in use.
///
/// The change counts against the limit of `copy` from here on: keep it again before the dialog runs.
///
/// # Errors
/// [`NotChanged`]: then nothing is sent.
pub(crate) fn change_stored(
    model: &'static Model,
    slot: u8,
    setting: &InputSetting,
    copy: &mut KeyBackup,
    now: Timestamp,
) -> Result<Box<dyn Dialog>, NotChanged> {
    if !is_stored(setting.field()) || !sendable(setting) {
        return Err(NotChanged::NotPossible);
    }
    let mut talk = Talk::new(model, slot, Some(setting.clone())).ok_or(NotChanged::Model)?;
    talk.copy = Some(Copied {
        layout: copy.layout(),
        number: copy.profile(),
    });
    copy.count(now)?;
    Ok(Box::new(talk))
}

mod in_profile;
#[cfg(test)]
mod tests;
