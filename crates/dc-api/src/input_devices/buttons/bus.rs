//! By Bluetooth on Linux only one program can hear a device at a time, and so one thread of ours: the thread that
//! listens lets go of it while the other one talks with it.

use std::collections::BTreeMap;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use dc_protocol::input::{Frame, Plug};
use dc_transport::input::{HidError, InputBus, InputLink, Interface, SystemDevice};

/// Who has each Bluetooth device, by its identity.
#[derive(Debug, Default)]
pub(in crate::input_devices) struct Gate {
    devices: Mutex<BTreeMap<Vec<u8>, Has>>,
    let_go: Condvar,
}

#[derive(Debug, Default, Clone, Copy)]
struct Has {
    /// How many conversations want or have it.
    wanted: usize,
    /// Whether the listening thread has it open.
    heard: bool,
}

/// How long a conversation waits for the listener to let go.
const PATIENCE: Duration = Duration::from_secs(5);

impl Gate {
    fn lock(&self) -> MutexGuard<'_, BTreeMap<Vec<u8>, Has>> {
        self.devices.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether the listener may have this device open.
    pub(super) fn free(&self, device: &[u8]) -> bool {
        self.lock().get(device).is_none_or(|h| h.wanted == 0)
    }

    /// The listener has it now, when nobody wants it.
    pub(super) fn hear(&self, device: &[u8]) -> bool {
        let mut all = self.lock();
        let has = all.entry(device.to_vec()).or_default();
        has.heard = has.wanted == 0;
        has.heard
    }

    /// The listener does not have it any more.
    pub(super) fn let_go(&self, device: &[u8]) {
        if let Some(has) = self.lock().get_mut(device) {
            has.heard = false;
        }
        self.let_go.notify_all();
    }

    fn enter(self: &Arc<Self>, device: &[u8]) -> Entered {
        let mut all = self.lock();
        let has = all.entry(device.to_vec()).or_default();
        has.wanted = has.wanted.saturating_add(1);
        while all.get(device).is_some_and(|h| h.heard) {
            let (next, out) = self
                .let_go
                .wait_timeout(all, PATIENCE)
                .unwrap_or_else(PoisonError::into_inner);
            all = next;
            if out.timed_out() {
                break;
            }
        }
        Entered(Arc::clone(self), device.to_vec())
    }
}

#[derive(Debug)]
struct Entered(Arc<Gate>, Vec<u8>);

impl Drop for Entered {
    fn drop(&mut self) {
        if let Some(has) = self.0.lock().get_mut(&self.1) {
            has.wanted = has.wanted.saturating_sub(1);
        }
    }
}

/// The bus of the thread that talks with devices: a device on Bluetooth is opened only while the listener lets go.
pub(in crate::input_devices) struct Gated {
    pub(in crate::input_devices) bus: Box<dyn InputBus>,
    pub(in crate::input_devices) gate: Arc<Gate>,
}

struct Held {
    link: Box<dyn InputLink>,
    _entered: Entered,
}

impl InputLink for Held {
    fn send(&mut self, frame: &Frame) -> Result<(), HidError> {
        self.link.send(frame)
    }

    fn fetch(&mut self) -> Result<Vec<u8>, HidError> {
        self.link.fetch()
    }

    fn listen(&mut self, wait: Duration) -> Result<Vec<u8>, HidError> {
        self.link.listen(wait)
    }

    fn firmware(&self) -> Option<u16> {
        self.link.firmware()
    }
}

impl InputBus for Gated {
    fn interfaces(&self) -> Result<Vec<Interface>, HidError> {
        self.bus.interfaces()
    }

    fn system_has_battery(&self, interface: &Interface) -> bool {
        self.bus.system_has_battery(interface)
    }

    fn system_devices(&self, interface: &Interface) -> Option<Vec<SystemDevice>> {
        self.bus.system_devices(interface)
    }

    fn may_open(&self, interface: &Interface) -> Result<(), HidError> {
        self.bus.may_open(interface)
    }

    fn open(&self, interface: &Interface) -> Result<Box<dyn InputLink>, HidError> {
        if interface.model.plug != Plug::Bluetooth {
            return self.bus.open(interface);
        }
        let entered = self.gate.enter(&interface.identity);
        let link = self.bus.open(interface)?;
        Ok(Box::new(Held {
            link,
            _entered: entered,
        }))
    }

    fn open_screen(&self, interface: &Interface) -> Result<Box<dyn InputLink>, HidError> {
        self.bus.open_screen(interface)
    }
}
