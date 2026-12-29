//! The settings that a stored profile keeps: each is changed in the profile in use, which is stored again as one piece
//! (`stored`), and only with a copy of it.

use dc_core::ReadError;
use dc_core::input::{Dpi, DpiStages, InputField, InputSetting, LightZone, Limits, Offer};

use super::super::glow::{self, Lamp};
use super::super::line::Walk;
use super::super::sector;
use super::super::stored::{AFTER, DAMAGED, Decides, Held, Stored};
use super::{Copied, Talk, push};
use crate::input::settings::Settings;

/// The profile is another one than the copy is of.
const ANOTHER: &str = "the mouse changed to another profile meanwhile; try again";
/// A resolution that is not the one of the step in use.
const NO_STEP: &str = "the mouse did not say which of its DPI steps it uses";
const GAPS: &str = "the steps of the stored profile have gaps, so they can only be read here";
const AXES: &str = "the steps of the stored profile have gaps, or differ for the two directions, so they can only be \
                    read here";

/// A setting that is only a few bytes of the profile: what it takes, how it is read, and how it is put there.
struct Small<'a> {
    offer: Offer,
    read: &'a dyn Fn(&[u8]) -> Option<InputSetting>,
    /// Whether there are bytes for it.
    put: &'a dyn Fn(&mut [u8], &InputSetting) -> bool,
}

fn offer(field: InputField, limits: Limits) -> Offer {
    Offer {
        field,
        limits,
        read_only: None,
        kept: true,
    }
}

impl Talk {
    /// Stores `new` in place of the profile in use. What it holds then, as far as that is known; why not is then the
    /// reason of `offer`.
    pub(super) fn store(
        &self,
        held: &Held,
        mut new: Vec<u8>,
        offer: &mut Offer,
    ) -> Walk<Option<Vec<u8>>> {
        let ours = |c: Copied| c.layout == held.layout() && c.number == held.number;
        if !self.copy.is_some_and(ours) {
            offer.read_only = Some(ANOTHER.to_owned());
            return Ok(None);
        }
        sector::seal(&mut new);
        Ok(match self.line.store(held, &new)? {
            Stored::Done => Some(new),
            Stored::AsBefore => Some(held.sector.clone()),
            Stored::Damaged(_) => {
                offer.read_only = Some(DAMAGED.to_owned());
                None
            }
            Stored::Unknown(_) => None,
        })
    }

    /// Changes the step in use to the resolution that was asked for. `now` is what the sensor works with: it must be that
    /// step, or another one would be changed. The round to ask in what it is then.
    pub(super) fn step_in_use(
        &self,
        held: &Held,
        offer: &mut Offer,
        now: Result<Dpi, ReadError>,
    ) -> Walk<u8> {
        let steps = held.shape.resolutions(&held.sector);
        let used = self.line.step(0)?.map(usize::from).zip(steps);
        let now = now.ok().filter(|d| d.x == d.y).map(|d| d.x);
        let used = used.filter(|(at, all)| now.as_ref() == all.get(*at) && now.is_some());
        if used.is_none() {
            offer.read_only.get_or_insert_with(|| NO_STEP.to_owned());
        }
        if let Some(InputSetting::Dpi(dpi)) = self.wanted_of(offer).cloned()
            && let Some((at, mut steps)) = used
        {
            if self.for_now {
                let step = steps.iter().position(|s| *s == dpi.x);
                if let Some(step) = step.and_then(|s| u8::try_from(s).ok()) {
                    self.line.use_step(step)?;
                }
                return Ok(AFTER);
            }
            if let Some(step) = steps.get_mut(at) {
                *step = dpi.x;
            }
            let mut new = held.sector.clone();
            held.shape.set_resolutions(&mut new, &steps);
            self.store(held, new, offer)?;
            return Ok(AFTER);
        }
        Ok(0)
    }

    /// The steps of the DPI buttons, in the profile in use.
    pub(super) fn stages(&self, out: &mut Settings, mut offer: Offer, held: &Held) -> Walk<()> {
        let mut steps = held.shape.resolutions(&held.sector);
        let mut round = 0;
        if steps.is_none() {
            let why = if held.shape.is_wide() { AXES } else { GAPS };
            offer.read_only.get_or_insert_with(|| why.to_owned());
        }
        if let Some(InputSetting::DpiStages(wanted)) = self.wanted_of(&offer).cloned() {
            let all: Vec<u16> = wanted.stages.iter().map(|d| d.x).collect();
            let mut new = held.sector.clone();
            held.shape.set_resolutions(&mut new, &all);
            if self
                .store(held, new.clone(), &mut offer)?
                .is_some_and(|now| held.shape.resolutions(&now).as_ref() == Some(&all))
            {
                self.line.use_step(wanted.active)?;
                steps = Some(all);
            }
            round = AFTER;
        }
        let active = self.line.step(round)?;
        let value = steps.zip(active).ok_or(ReadError::NotReported);
        let value = value.and_then(|(steps, active)| {
            let stages: Vec<Dpi> = steps.iter().map(|d| Dpi { x: *d, y: *d }).collect();
            (usize::from(active) < stages.len())
                .then_some(InputSetting::DpiStages(DpiStages { stages, active }))
                .ok_or(ReadError::NotReported)
        });
        push(out, offer, value);
        Ok(())
    }

    fn small(&self, out: &mut Settings, held: &Held, small: Small<'_>) -> Walk<()> {
        let Small {
            mut offer,
            read,
            put,
        } = small;
        if !self.wants(offer.field) {
            return Ok(());
        }
        let mut now = Some(held.sector.clone());
        if let Some(wanted) = self.wanted_of(&offer).cloned() {
            let mut new = held.sector.clone();
            if put(&mut new, &wanted) {
                now = self.store(held, new, &mut offer)?;
            }
        }
        let value = now.and_then(|now| read(&now));
        push(out, offer, value.ok_or(ReadError::NotReported));
        Ok(())
    }

    fn light(&self, out: &mut Settings, held: &Held, lamp: Lamp) -> Walk<()> {
        let limits = Limits::Light {
            effects: glow::EFFECTS.to_vec(),
            speeds: 0,
            timed: Vec::new(),
            colours: true,
        };
        let small = Small {
            offer: offer(InputField::Light(lamp.zone), limits),
            read: &|s| glow::light(s, lamp).map(|l| InputSetting::Light(lamp.zone, l)),
            put: &|s, wanted| matches!(wanted, InputSetting::Light(_, light) if glow::set_light(s, lamp, *light)),
        };
        self.small(out, held, small)
    }

    /// What the profile in use keeps beside the resolutions and the rate.
    pub(super) fn in_profile(&self, out: &mut Settings) -> Walk<()> {
        let fields = [
            InputField::DpiShift,
            InputField::DpiStart,
            InputField::LiftOff,
            InputField::Light(LightZone::Whole),
            InputField::Light(LightZone::Logo),
            InputField::Light(LightZone::Stages),
        ];
        if !fields.into_iter().any(|f| self.wants(f)) {
            return Ok(());
        }
        let Decides::Profile(held) = self.line.decides()? else {
            return Ok(());
        };
        if !held.whole {
            return Ok(());
        }
        let (held, shape) = (&*held, held.shape);
        let steps = shape.resolutions(&held.sector).map_or(0, |r| r.len());
        let steps = (0_u16..5).take(steps).collect::<Vec<_>>();
        if steps.len() > 1 && shape.shifts {
            let small = Small {
                offer: offer(InputField::DpiShift, Limits::Choices(steps.clone())),
                read: &|s| shape.shift(s).map(InputSetting::DpiShift),
                put: &|s, wanted| {
                    if let InputSetting::DpiShift(step) = wanted {
                        shape.set_shift(s, *step);
                        true
                    } else {
                        false
                    }
                },
            };
            self.small(out, held, small)?;
        }
        if steps.len() > 1 {
            let small = Small {
                offer: offer(InputField::DpiStart, Limits::Choices(steps)),
                read: &|s| shape.first(s).map(InputSetting::DpiStart),
                put: &|s, wanted| {
                    if let InputSetting::DpiStart(step) = wanted {
                        shape.set_first(s, *step);
                        true
                    } else {
                        false
                    }
                },
            };
            self.small(out, held, small)?;
        }
        if shape.is_wide() && shape.lift_off(&held.sector).is_some() {
            let small = Small {
                offer: offer(InputField::LiftOff, Limits::Fixed),
                read: &|s| shape.lift_off(s).map(InputSetting::LiftOff),
                put: &|s, wanted| {
                    if let InputSetting::LiftOff(height) = wanted {
                        shape.set_lift_off(s, *height);
                        true
                    } else {
                        false
                    }
                },
            };
            self.small(out, held, small)?;
        }
        for lamp in glow::lamps(&held.name) {
            self.light(out, held, *lamp)?;
        }
        Ok(())
    }
}
