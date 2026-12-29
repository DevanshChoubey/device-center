//! The lights of a keyboard that never says which colours they have: they are only told, by "One colour on all devices"
//! ([`crate::one_colour`]). Nothing here is shown as what the keyboard has.

use std::sync::Arc;

use dc_core::{DeviceId, Timestamp};
pub use dc_protocol::input::unread::Lights;
use dc_protocol::input::unread::{can_be_told, only_told, own_lights_tried, tell};

use super::keys::refused;
use super::more::More;
use super::settings::Desk;
use super::{InputDevices, Known, Order, Worker, exchange};
use crate::{ApiError, Ticket};

const BROKE_OFF: &str = "the connection broke while it was sent. Nobody can say what its lights show. Unplug it and plug it in again to have its own lights back";

/// Whether the lights of a device can only be told, and never say what they show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToldLights {
    /// They are not of this kind.
    No,
    /// They are, and its firmware was not looked at yet: [`InputDevices::read_settings`] does that.
    NotLooked,
    /// They can be told now.
    Can {
        /// Whether somebody is known to have told this model to show its own lights again.
        own_tried: bool,
    },
    /// They cannot, for this reason.
    Cannot(&'static str),
}

impl InputDevices {
    /// Tells a keyboard what its lights show, once. The answer is when that went out, never that the keyboard took it.
    #[must_use]
    pub fn tell_lights(&self, id: DeviceId, lights: Lights) -> Ticket<Timestamp> {
        if !self.shared.changing().insert(id) {
            return Ticket::ready(Err(ApiError::WritePending));
        }
        let (ticket, done) = Ticket::pending(Arc::clone(&self.shared.repaint));
        self.order(Order::More(More::Tell { id, lights, done }));
        ticket
    }
}

impl Desk<'_> {
    /// Looks at the firmware of a keyboard whose lights can only be told. It is asked nothing for that.
    pub(super) fn look_at_told(&self, known: &mut Known, slot: u8) -> Result<(), ApiError> {
        let model = known.interface.model;
        if !only_told(model) {
            return Ok(());
        }
        let firmware = match self.bus.open(&known.interface) {
            Ok(link) => link.firmware(),
            Err(error) => return Err(self.lost(known, slot, error)),
        };
        let told = match can_be_told(model, firmware) {
            Ok(()) => ToldLights::Can {
                own_tried: own_lights_tried(model),
            },
            Err(why) => ToldLights::Cannot(why),
        };
        if let Some(snapshot) = known.snapshots.get_mut(&slot) {
            snapshot.told_lights = told;
        }
        self.shared.publish(known);
        Ok(())
    }
}

impl Worker {
    pub(super) fn tell_lights(
        &mut self,
        id: DeviceId,
        lights: Lights,
    ) -> Result<Timestamp, ApiError> {
        let shared = Arc::clone(&self.shared);
        shared.no_other_trial_on(id)?;
        let (desk, known) = self.at(id)?;
        let slot = desk.awake(known, id)?;
        let mut link = match desk.bus.open(&known.interface) {
            Ok(link) => link,
            Err(error) => return Err(desk.lost(known, slot, error)),
        };
        let model = known.interface.model;
        can_be_told(model, link.firmware()).map_err(refused)?;
        let all = tell(model, link.firmware(), lights);
        for (at, next) in all
            .ok_or(refused(super::settings::NOT_SENT))?
            .iter()
            .enumerate()
        {
            if let Err(error) = exchange(&mut *link, next, desk.stop()) {
                let lost = desk.lost(known, slot, error);
                // Of several reports some may have come.
                return Err(if at == 0 { lost } else { refused(BROKE_OFF) });
            }
        }
        Ok(desk.clock.now())
    }
}
