//! Every mouse and keyboard that is connected, by its name: also one that Device Center cannot control yet.
//!
//! [`ConnectedInputs`] reads the system's list from time to time on a thread of its own. It opens no device and asks
//! none anything. [`ConnectedInputs::list`] joins it with the devices that [`crate::input_devices`] and the system's
//! list of batteries already have, so that a front end shows each device once. Linux only for now.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, sync_channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::Duration;

use dc_core::DeviceId;
use dc_protocol::input::{Family, rule_comes_along};
use dc_transport::input::{HidError, Listed};

pub use dc_transport::input::Way;

use crate::headsets::{SystemEntryIds, system_entry_ids};
use crate::input_devices::{
    InputSnapshot, InputState, NO_ACCESS, VIA_NO_ACCESS, kind_of, plugged_id, why_no_access,
};
use crate::peripherals::{Kind, Peripheral, Source};
use crate::{ApiError, Repaint};

/// How often the system's list is read. That asks no device anything (rule D9).
const RESCAN: Duration = Duration::from_secs(5);

/// What to say about a device that is only listed.
pub const NOT_YET: &str = "Device Center can't control this device yet";

/// What Device Center can do with a device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Control {
    /// It talks with this model. What the device said is in [`crate::input_devices`].
    Ours,
    /// It could, and the system does not let this user open the device. The text says what to do.
    NoAccess(&'static str),
    /// It can't be controlled yet.
    NotYet,
}

impl Control {
    /// What to tell the user; `None` when there is nothing to tell.
    #[must_use]
    pub fn message(self) -> Option<&'static str> {
        match self {
            Self::Ours => None,
            Self::NoAccess(todo) => Some(todo),
            Self::NotYet => Some(NOT_YET),
        }
    }
}

/// A mouse or keyboard that is connected.
#[derive(Clone, PartialEq, Eq)]
pub struct ConnectedInput {
    /// Stable, opaque id. For one on USB it is that of [`InputSnapshot::plugged`].
    pub id: DeviceId,
    /// The name the system has for it, on one line and not too long; `None` when it has none.
    pub name: Option<String>,
    /// A mouse or a keyboard. For one that is both, or a receiver of both, what the system names first.
    pub kind: Kind,
    /// How it is connected.
    pub way: Way,
    /// Its vendor and product id.
    pub ids: (u16, u16),
    /// What Device Center can do with it.
    pub control: Control,
    /// The entries that already stand for it, in [`crate::input_devices`] or in the system's list of batteries. Only
    /// one without any needs a row of its own.
    pub shown_as: Vec<DeviceId>,
}

impl std::fmt::Debug for ConnectedInput {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Without the name (rule D7).
        f.debug_struct("ConnectedInput")
            .field("id", &self.id)
            .field("kind", &self.kind)
            .field("way", &self.way)
            .field("control", &self.control)
            .finish_non_exhaustive()
    }
}

/// The list, as far as it is known.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputList {
    /// It has not been read yet.
    NotReadYet,
    /// The devices that are connected now, in a stable order.
    Listed(Vec<ConnectedInput>),
    /// The system could not be asked, so nothing is known.
    Failed(String),
}

/// A device of the system's list, with ids in place of what they are made from.
#[derive(Clone, PartialEq, Eq)]
struct Device {
    entry: ConnectedInput,
    receiver: Option<DeviceId>,
    slot: Option<u8>,
    family: Option<Family>,
    /// Why no rule for it comes along: it tells every program how deep its keys are, or no source shows its interface.
    no_rule: Option<&'static str>,
    batteries: Vec<SystemEntryIds>,
}

impl Device {
    fn new(key: &[u8; 32], listed: Listed) -> Self {
        let batteries = listed.batteries.iter();
        Self {
            receiver: listed.receiver.map(|r| plugged_id(key, &r)),
            slot: listed.slot,
            family: listed.model.map(|m| m.family),
            no_rule: listed
                .model
                .filter(|m| !rule_comes_along(m))
                .map(why_no_access),
            batteries: batteries.map(|e| system_entry_ids(key, e)).collect(),
            entry: ConnectedInput {
                id: plugged_id(key, &listed.identity),
                name: listed.name,
                kind: kind_of(listed.kind),
                way: listed.way,
                ids: listed.ids,
                control: Control::NotYet,
                shown_as: Vec::new(),
            },
        }
    }

    /// Whether `input` is this device.
    fn is(&self, input: &InputSnapshot) -> bool {
        if input.state == InputState::Unplugged {
            return false;
        }
        match self.receiver {
            None => input.plugged == self.entry.id,
            Some(receiver) => {
                let theirs = &input.peripheral;
                let same = || match self.slot {
                    Some(slot) => input.slot == slot,
                    // The system does not say which is which, so the name does.
                    None => {
                        theirs.kind == self.entry.kind
                            && one_name(theirs.name.as_deref(), self.entry.name.as_deref())
                    }
                };
                input.plugged == receiver && same()
            }
        }
    }

    fn joined(&self, inputs: &[InputSnapshot], system: &[Peripheral]) -> ConnectedInput {
        let mut device = self.entry.clone();
        let ours: Vec<&InputSnapshot> = inputs.iter().filter(|i| self.is(i)).collect();
        device.control = match self.family {
            _ if ours.iter().any(|i| i.state == InputState::NoAccess) => {
                Control::NoAccess(match (self.no_rule, self.family) {
                    (Some(why), _) => why,
                    (None, Some(Family::Via)) => VIA_NO_ACCESS,
                    (None, Some(
                        Family::Razer
                        | Family::RongYuan
                        | Family::Logitech
                        | Family::SteelSeries
                        | Family::Corsair
                        | Family::CorsairNxp
                        | Family::Lamzu
                        | Family::Glorious
                        | Family::Wooting
                        | Family::MchoseHe,
                    )
                    | None) => NO_ACCESS,
                    (None, Some(Family::Atk | Family::Mchose | Family::Asus | Family::Rapoo | Family::Ninjutso | Family::Aula)) => {
                        let left = ours.iter().find_map(|i| i.left_alone());
                        left.unwrap_or(NO_ACCESS)
                    }
                })
            }
            _ if !ours.is_empty() => Control::Ours,
            // Its ids say which model it is.
            Some(
                Family::Razer
                | Family::RongYuan
                | Family::SteelSeries
                | Family::Corsair
                | Family::CorsairNxp
                | Family::Mchose
                | Family::Asus
                | Family::Lamzu
                | Family::Rapoo
                | Family::Ninjutso
                | Family::Glorious | Family::Aula
                | Family::Wooting
                | Family::MchoseHe,
            ) if self.receiver.is_none() => Control::Ours,
            // Only its answer says that it speaks VIA; what a receiver of ours carries may be another model. A
            // Logitech one that is not in our list is left to the kernel.
            Some(
                Family::Razer
                | Family::RongYuan
                | Family::SteelSeries
                | Family::Corsair
                | Family::CorsairNxp
                | Family::Mchose
                | Family::Asus
                | Family::Lamzu
                | Family::Rapoo
                | Family::Ninjutso
                | Family::Glorious | Family::Aula
                | Family::Wooting
                | Family::MchoseHe
                | Family::Logitech
                | Family::Via
                // Which mouse it is only its answer says, and it may be one that is not opened here.
                | Family::Atk,
            )
            | None => Control::NotYet,
        };
        device.shown_as = ours.iter().map(|i| i.peripheral.id).collect();
        for entry in &self.batteries {
            let in_system = |id: &&DeviceId| {
                system
                    .iter()
                    .any(|p| p.source == Source::System && p.id == **id)
            };
            device.shown_as.extend(entry.0.iter().find(in_system));
        }
        device
    }
}

/// Whether two names are the same, or one is the other with its maker in front.
fn one_name(a: Option<&str>, b: Option<&str>) -> bool {
    let words =
        |name: &str| -> Vec<String> { name.split_whitespace().map(str::to_lowercase).collect() };
    let (Some(a), Some(b)) = (a.map(words), b.map(words)) else {
        return false;
    };
    !a.is_empty() && !b.is_empty() && (a.ends_with(&b) || b.ends_with(&a))
}

type State = Option<Result<Vec<Device>, String>>;

struct Shared {
    state: Mutex<State>,
    stop: AtomicBool,
    repaint: Repaint,
}

/// The mice and keyboards that are connected, followed on a background thread until this is dropped.
pub struct ConnectedInputs {
    shared: Arc<Shared>,
    wake: Option<SyncSender<()>>,
    thread: Option<JoinHandle<()>>,
}

impl std::fmt::Debug for ConnectedInputs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ConnectedInputs").finish_non_exhaustive()
    }
}

impl ConnectedInputs {
    /// Follows the list of this computer. `key` is the one that [`crate::input_devices::InputDevices::start`] gets;
    /// `repaint` is called on every change.
    ///
    /// # Errors
    /// [`ApiError::NotSupported`] on Windows and macOS, [`ApiError::Startup`] when the thread cannot start.
    pub fn start(key: [u8; 32], repaint: Repaint) -> Result<Self, ApiError> {
        if cfg!(not(target_os = "linux")) {
            return Err(ApiError::NotSupported {
                reason: "the connected mice and keyboards are only listed on Linux for now",
            });
        }
        Self::on(dc_transport::input::connected, key, repaint)
    }

    fn on(
        read: impl FnMut() -> Result<Vec<Listed>, HidError> + Send + 'static,
        key: [u8; 32],
        repaint: Repaint,
    ) -> Result<Self, ApiError> {
        let shared = Arc::new(Shared {
            state: Mutex::default(),
            stop: AtomicBool::new(false),
            repaint,
        });
        let (wake, woken) = sync_channel(1);
        let ours = Arc::clone(&shared);
        let thread = std::thread::Builder::new()
            .name("connected-inputs".to_owned())
            .spawn(move || ours.follow(read, &key, &woken))
            .map_err(|e| ApiError::Startup(e.to_string()))?;
        Ok(Self {
            shared,
            wake: Some(wake),
            thread: Some(thread),
        })
    }

    /// The list now, joined with what [`crate::input_devices::InputDevices::snapshots`] (`inputs`) and the system's
    /// list of batteries (`system`) have. Never waits for a device.
    #[must_use]
    pub fn list(&self, inputs: &[InputSnapshot], system: &[Peripheral]) -> InputList {
        let state = self.shared.state.lock();
        match &*state.unwrap_or_else(PoisonError::into_inner) {
            None => InputList::NotReadYet,
            Some(Ok(devices)) => {
                InputList::Listed(devices.iter().map(|d| d.joined(inputs, system)).collect())
            }
            Some(Err(error)) => InputList::Failed(error.clone()),
        }
    }

    /// Reads the list again now.
    pub fn refresh(&self) {
        if let Some(wake) = &self.wake {
            // When one is waiting already, that one is enough.
            let _ = wake.try_send(());
        }
    }
}

impl Drop for ConnectedInputs {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
        self.wake = None;
        if let Some(thread) = self.thread.take() {
            // Not longer than one read of the list.
            let _ = thread.join();
        }
    }
}

impl Shared {
    fn follow(
        &self,
        mut read: impl FnMut() -> Result<Vec<Listed>, HidError>,
        key: &[u8; 32],
        woken: &Receiver<()>,
    ) {
        while !self.stop.load(Ordering::Relaxed) {
            let now = match read() {
                Ok(listed) => Ok(listed.into_iter().map(|l| Device::new(key, l)).collect()),
                Err(error) => {
                    tracing::warn!(%error, "the connected mice and keyboards could not be listed");
                    // An old list would not be current (rule A2).
                    Err(error.to_string())
                }
            };
            let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            let news = state.as_ref() != Some(&now);
            *state = Some(now);
            drop(state);
            if news {
                (self.repaint)();
            }
            match woken.recv_timeout(RESCAN) {
                Ok(()) | Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }
}

#[cfg(test)]
mod tests;
