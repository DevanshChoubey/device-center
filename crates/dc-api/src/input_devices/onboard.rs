//! A single explicit lighting operation on a supported Aerox. Never use the general settings save.

use std::sync::atomic::{AtomicBool, Ordering};

use dc_protocol::input::steelseries::onboard::{Answer, Lighting, Program, Request};
use dc_protocol::input::{Model, unread};
use dc_transport::input::InputLink;

use super::keys::refused;
use super::settings::Desk;
use super::{Known, LiveLights, exchange};
use crate::ApiError;

const UNKNOWN: &str = "the lighting layout is unfamiliar. No settings changed";
const NO_REPLY: &str =
    "could not read the lighting program. Wake the mouse and close other lighting apps";
const SINGLE: &str =
    "choose All zones and send a colour or Off first. Then you can change individual zones";
const UNVERIFIED: &str =
    "the staged lighting could not be verified. The lights may have changed, but no save was sent";
const UNCERTAIN: &str =
    "could not confirm the lighting save. Quit Device Center and restart the mouse to check";
const RELEASE: &str = "the lighting save was acknowledged, but live colours may still be active. Quit Device Center and restart the mouse to check";

impl Desk<'_> {
    pub(super) fn onboard(
        &self,
        known: &mut Known,
        slot: u8,
        lighting: Lighting,
        choice: LiveLights,
    ) -> Result<(), ApiError> {
        let model = known.interface.model;
        let mut link = self
            .bus
            .open(&known.interface)
            .map_err(|error| self.lost(known, slot, error))?;
        let mut session = Session {
            lighting,
            link: &mut *link,
            stop: self.stop(),
        };
        let mouse = session.inspect(false)?;
        let receiver = lighting
            .mirrored()
            .then(|| session.inspect(true))
            .transpose()?;
        let next = mouse.with_lights(choice).ok_or(refused(SINGLE))?;
        if receiver.is_some_and(|other| other.with_lights(choice) != Some(next)) {
            return Err(refused(SINGLE));
        }
        session.save(next)?;
        session.release(model)
    }
}

struct Session<'a> {
    lighting: Lighting,
    link: &'a mut dyn InputLink,
    stop: &'a AtomicBool,
}

impl Session<'_> {
    /// Send once. A stale or unrelated report can only lead to another fetch, never a repeated write.
    fn ask(&mut self, request: Request, mirror: bool) -> Result<Answer, ApiError> {
        let mut step = self
            .lighting
            .request(request, mirror)
            .ok_or(refused(UNKNOWN))?;
        for _ in 0..4 {
            if self.stop.load(Ordering::Relaxed) {
                return Err(ApiError::Shutdown);
            }
            let report = exchange(self.link, &step, self.stop)
                .map_err(|_| refused(NO_REPLY))?
                .ok_or(ApiError::Shutdown)?;
            step.frame = None;
            match self.lighting.answer(request, mirror, &report) {
                Answer::Other => (),
                Answer::Asleep | Answer::Refused => return Err(refused(NO_REPLY)),
                Answer::Unknown => return Err(refused(UNKNOWN)),
                answer @ (Answer::Program(_) | Answer::Accepted) => return Ok(answer),
            }
        }
        Err(refused(NO_REPLY))
    }

    fn read(&mut self, mirror: bool) -> Result<Program, ApiError> {
        let Answer::Program(program) = self.ask(Request::Read, mirror)? else {
            return Err(refused(UNKNOWN));
        };
        Ok(program)
    }

    fn inspect(&mut self, mirror: bool) -> Result<Program, ApiError> {
        if self.ask(Request::Layout, mirror)? != Answer::Accepted {
            return Err(refused(UNKNOWN));
        }
        self.read(mirror)
    }

    fn verified(&mut self, program: Program) -> bool {
        self.read(false) == Ok(program)
            && (!self.lighting.mirrored() || self.read(true) == Ok(program))
    }

    fn save(&mut self, program: Program) -> Result<(), ApiError> {
        // A matching active program alone does not establish persistence after an interrupted save.
        if self.ask(Request::Stage(program), false) != Ok(Answer::Accepted)
            || !self.verified(program)
        {
            return Err(refused(UNVERIFIED));
        }
        if self.ask(Request::Commit, false) != Ok(Answer::Accepted) || !self.verified(program) {
            return Err(refused(UNCERTAIN));
        }
        Ok(())
    }

    // The existing live effect command releases any preview masking the new onboard colours.
    fn release(&mut self, model: &'static Model) -> Result<(), ApiError> {
        let mut deliveries = unread::lights(model, LiveLights::Rainbow).ok_or(refused(RELEASE))?;
        let [delivery] = deliveries.as_mut_slice() else {
            return Err(refused(RELEASE));
        };
        while !self.stop.load(Ordering::Relaxed)
            && let Some(step) = delivery.step()
        {
            let report = exchange(self.link, &step, self.stop)
                .map_err(|_| refused(RELEASE))?
                .ok_or(refused(RELEASE))?;
            delivery.answer(&report);
        }
        if delivery.end() == unread::Delivered::Received {
            Ok(())
        } else {
            Err(refused(RELEASE))
        }
    }
}
