//! Game controllers on Windows and macOS, in the form of the system's own list, which is not read there yet.

use std::time::Duration;

use dc_core::peripheral::{Kind, PeripheralBattery};
use dc_core::{Freshness, Reading, Timestamp};
use dc_desktop::DesktopError;
use dc_desktop::power::{Changed, Identity, Listed, Supplies, Supply, Via};
use dc_protocol::controllers::{Told, Why};
use dc_transport::pads::{self, Pad, Pads};

/// As often as a headset is asked. Neither system tells of a change in a way that also works for the others.
const LOOK_AGAIN: Duration = Duration::from_mins(1);

const SHORT_REPORTS: &str = "it tells its battery only while a game or another program has switched it to its full reports. \
                             Device Center does not do that, because it changes how the controller works";
const FAULT: &str = "the controller reports a fault of its battery or of charging, such as a battery that is too hot or too cold";
const NO_LEVEL: &str = "the controller gives no level now";
const NOT_TRUSTED: &str = "Windows has a level for this controller, but controllers of this kind are known to report one that \
                           never changes";
const SHARED_ID: &str = "controllers of other makers have the same id as this one, and some of them report a level that never \
                         changes";

/// The controllers of this system, or `None` where the system's own list has them.
pub(super) fn for_this_system() -> Option<Box<dyn Supplies>> {
    pads::for_this_system().map(|pads| Box::new(Controllers(pads)) as Box<dyn Supplies>)
}

struct Controllers(Box<dyn Pads>);

impl Supplies for Controllers {
    fn read(&mut self, now: Timestamp) -> Result<Listed, DesktopError> {
        let pads = self
            .0
            .read()
            .map_err(|pads::NoList| DesktopError::NotOnThisSystem)?;
        Ok(Listed {
            via: Via::Controllers,
            supplies: pads.into_iter().map(|p| supply(p, now)).collect(),
        })
    }

    fn watch(&mut self, _changed: Changed) {}

    fn look_again(&self) -> Duration {
        LOOK_AGAIN
    }
}

fn supply(pad: Pad, now: Timestamp) -> Supply {
    Supply {
        identity: Identity::of(pad.identity, pad.address),
        name: pad.name,
        kind: Kind::GameController,
        battery: reading(pad.told, now),
        may_be_off: pad.may_be_off,
    }
}

fn reading(told: Told, now: Timestamp) -> Reading<PeripheralBattery> {
    let why = match told {
        Told::Level { charge, charging } => {
            return Reading::Value {
                value: PeripheralBattery { charge, charging },
                freshness: Freshness::Snapshot { read_at: now },
            };
        }
        Told::NotKnown(Why::ShortReports) => SHORT_REPORTS,
        Told::NotKnown(Why::Fault) => FAULT,
        Told::NotKnown(Why::NoLevel) => NO_LEVEL,
        Told::NotKnown(Why::NotTrusted) => NOT_TRUSTED,
        Told::NotKnown(Why::SharedId) => SHARED_ID,
    };
    Reading::Unsupported {
        reason: why.to_owned(),
    }
}

#[cfg(test)]
mod tests;
