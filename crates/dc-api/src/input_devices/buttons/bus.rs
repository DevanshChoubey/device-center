//! By Bluetooth on Linux only one program can hear a device at a time, and so one thread of ours: the thread that
//! listens lets go of it while the other one talks with it.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::Duration;

use dc_protocol::input::{Frame, Plug};
use dc_transport::input::{HidError, InputBus, InputLink, Interface, SystemDevice};

/// Who has the Bluetooth devices.
#[derive(Debug, Default)]
pub(in crate::input_devices) struct Gate {
    /// How many conversations want or have a device.
    wanted: AtomicUsize,
    /// Whether the listening thread has one open.
    heard: Mutex<bool>,
    let_go: Condvar,
}

/// How long a conversation waits for the listener to let go.
const PATIENCE: Duration = Duration::from_secs(5);

impl Gate {
    /// Whether the listener may have a device open.
    pub(super) fn free(&self) -> bool {
        self.wanted.load(Ordering::SeqCst) == 0
    }

    /// The listener has one now, when nobody wants it.
    pub(super) fn hear(&self) -> bool {
        let mut heard = self.heard.lock().unwrap_or_else(PoisonError::into_inner);
        if !self.free() {
            return false;
        }
        *heard = true;
        true
    }

    /// The listener has none any more.
    pub(super) fn let_go(&self) {
        *self.heard.lock().unwrap_or_else(PoisonError::into_inner) = false;
        self.let_go.notify_all();
    }

    fn enter(self: &Arc<Self>) -> Entered {
        self.wanted.fetch_add(1, Ordering::SeqCst);
        let mut heard = self.heard.lock().unwrap_or_else(PoisonError::into_inner);
        while *heard {
            let (next, out) = self
                .let_go
                .wait_timeout(heard, PATIENCE)
                .unwrap_or_else(PoisonError::into_inner);
            heard = next;
            if out.timed_out() {
                break;
            }
        }
        Entered(Arc::clone(self))
    }
}

#[derive(Debug)]
struct Entered(Arc<Gate>);

impl Drop for Entered {
    fn drop(&mut self) {
        self.0.wanted.fetch_sub(1, Ordering::SeqCst);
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
        let entered = self.gate.enter();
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
