//! The wireless devices the system lists, kept up to date on a thread of their own.
//!
//! A device that leaves the list stays here, not connected and with its last values stale, until
//! the app closes (rule A2). While the list cannot be read, whether a device is there is not known:
//! its link is lost. A device the app runs itself over Bluetooth is told by its id, which
//! both sides make from its address with the same key: no address leaves this file (rule D7).

use std::collections::BTreeMap;
use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::Duration;

use dc_core::peripheral::Charge;
use dc_core::{
    Battery, Clock, DeviceId, Freshness, LinkState, Part, PartReading, Reading, Timestamp,
};
use dc_desktop::DesktopError;
use dc_desktop::power::{self, Changed, Listed, Supplies, Via, changes};
use dc_transport::BtAddr;

use super::{Peripheral, Source, SystemStatus, peripheral_id};
use crate::{DeviceSnapshot, Repaint};

/// Changes come in bursts (one signal per property and battery): the list is read once after one.
const SETTLE: Duration = Duration::from_millis(200);

/// A device the system lists, and the id a Bluetooth session of ours would have for it.
#[derive(Clone, PartialEq, Eq)]
struct Entry {
    bluetooth: Option<DeviceId>,
    peripheral: Peripheral,
}

/// What the system listed at one moment.
#[derive(Clone, PartialEq, Eq)]
pub struct SystemView {
    status: SystemStatus,
    entries: BTreeMap<DeviceId, Entry>,
}

impl fmt::Debug for SystemView {
    // The names are personal data (rule D7).
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SystemView")
            .field("status", &self.status)
            .field("devices", &self.entries.len())
            .finish()
    }
}

impl SystemView {
    fn new(status: SystemStatus) -> Self {
        Self {
            status,
            entries: BTreeMap::new(),
        }
    }

    /// Whether the list could be read.
    #[must_use]
    pub fn status(&self) -> SystemStatus {
        self.status
    }

    /// A made-up view, for front-end tests: each device, with the id of our own device it is the
    /// same as, if any.
    #[cfg(feature = "test-seams")]
    #[must_use]
    pub fn made_up(status: SystemStatus, devices: Vec<(Option<DeviceId>, Peripheral)>) -> Self {
        let entry = |(bluetooth, peripheral): (Option<DeviceId>, Peripheral)| {
            let id = peripheral.id;
            (
                id,
                Entry {
                    bluetooth,
                    peripheral,
                },
            )
        };
        Self {
            status,
            entries: devices.into_iter().map(entry).collect(),
        }
    }

    /// The devices of ours (`own`) and the system's, each device once.
    ///
    /// A device the app recognises is ours, and the system's entry for it is left out, whatever our
    /// session reads now. One it does not recognise (a paired mouse, say) has no session, so
    /// the system's entry is shown when there is one, and ours, which says why it has no level,
    /// when there is none.
    #[must_use]
    pub fn beside(&self, own: &[DeviceSnapshot]) -> (Vec<DeviceSnapshot>, Vec<Peripheral>) {
        let listed = |id: DeviceId| self.entries.values().any(|e| e.bluetooth == Some(id));
        let own: Vec<DeviceSnapshot> = own
            .iter()
            .filter(|d| d.model.is_some() || !listed(d.id))
            .cloned()
            .collect();
        let mut others: Vec<Peripheral> = self
            .entries
            .values()
            .filter(|e| !own.iter().any(|d| e.bluetooth == Some(d.id)))
            .map(|e| e.peripheral.clone())
            .collect();
        others.sort_by(|a, b| (&a.name, a.id).cmp(&(&b.name, b.id)));
        (own, others)
    }

    /// [`SystemView::beside`] while the app does not run and nothing reads our devices
    /// ([`crate::passive`]): a level the system itself reports of one of them now is its battery, as
    /// [`Part::Single`], since the system does not say which part it is of.
    #[must_use]
    pub fn beside_unread(&self, own: &[DeviceSnapshot]) -> (Vec<DeviceSnapshot>, Vec<Peripheral>) {
        let (mut own, others) = self.beside(own);
        for device in own.iter_mut().filter(|d| d.model.is_some()) {
            device.battery.clear();
            let system = self
                .entries
                .values()
                .find(|e| e.bluetooth == Some(device.id) && e.peripheral.has_current_value());
            let read = system.and_then(|e| e.peripheral.batteries.first());
            if let Some(Reading::Value { value, freshness }) = read.map(|b| &b.reading)
                && let Charge::Percent(percent) = value.charge
            {
                device.battery.push(PartReading {
                    part: Part::Single,
                    reading: Reading::Value {
                        value: Battery {
                            percent,
                            charging: value.charging,
                        },
                        freshness: *freshness,
                    },
                });
            }
        }
        (own, others)
    }

    /// Whether two views show the same, but for when a value that did not change was read.
    #[must_use]
    pub fn shows_the_same(&self, other: &Self) -> bool {
        let undated = |view: &Self| {
            let mut view = view.clone();
            for entry in view.entries.values_mut() {
                for battery in &mut entry.peripheral.batteries {
                    if let Reading::Value { freshness, .. } = &mut battery.reading {
                        *freshness = match *freshness {
                            Freshness::Live { .. } | Freshness::Snapshot { .. } => {
                                Freshness::Snapshot {
                                    read_at: Timestamp::from_millis(0),
                                }
                            }
                            Freshness::Stale { since } => Freshness::Stale { since },
                        };
                    }
                }
            }
            view
        };
        undated(self) == undated(other)
    }

    /// The view after a read.
    fn after(&self, read: Result<Listed, DesktopError>, key: &[u8; 32], now: Timestamp) -> Self {
        match read {
            Ok(listed) => self.after_list(listed, key, now),
            Err(error) => Self {
                status: status_of(&error),
                entries: self.all_out_of_reach(now),
            },
        }
    }

    fn after_list(&self, listed: Listed, key: &[u8; 32], now: Timestamp) -> Self {
        let mut entries = self.all_gone(now);
        for supply in listed.supplies {
            let id = peripheral_id(key, Source::System, supply.identity.key());
            let since = match self.entries.get(&id).map(|e| e.peripheral.link) {
                Some(LinkState::Connected { since }) => since,
                Some(
                    LinkState::Connecting
                    | LinkState::Reconnecting { .. }
                    | LinkState::Lost { .. }
                    | LinkState::NotConnected { .. },
                )
                | None => now,
            };
            let entry = Entry {
                bluetooth: supply
                    .identity
                    .address()
                    .map(|a| crate::device_id::device_id(key, BtAddr(a))),
                peripheral: Peripheral {
                    id,
                    name: supply.name,
                    kind: supply.kind,
                    source: Source::System,
                    link: LinkState::Connected { since },
                    batteries: vec![PartReading {
                        part: Part::Single,
                        reading: supply.battery,
                    }],
                },
            };
            entries.insert(id, entry);
        }
        Self {
            status: match listed.via {
                Via::Service => SystemStatus::Listed,
                Via::Kernel => SystemStatus::WithoutService,
            },
            entries,
        }
    }

    /// Every device as no longer listed: not connected since `now`, or since it already was.
    fn all_gone(&self, now: Timestamp) -> BTreeMap<DeviceId, Entry> {
        self.each(|p| match p.link {
            LinkState::NotConnected { .. } => p,
            LinkState::Connecting
            | LinkState::Connected { .. }
            | LinkState::Reconnecting { .. }
            | LinkState::Lost { .. } => p.gone(now),
        })
    }

    /// Every device as the list can no longer be read: one that was there may still be.
    fn all_out_of_reach(&self, now: Timestamp) -> BTreeMap<DeviceId, Entry> {
        self.each(|p| match p.link {
            LinkState::NotConnected { .. } | LinkState::Lost { .. } => p,
            LinkState::Connecting
            | LinkState::Connected { .. }
            | LinkState::Reconnecting { .. } => p.out_of_reach(now),
        })
    }

    fn each(&self, change: impl Fn(Peripheral) -> Peripheral) -> BTreeMap<DeviceId, Entry> {
        let mut entries = self.entries.clone();
        for entry in entries.values_mut() {
            entry.peripheral = change(entry.peripheral.clone());
        }
        entries
    }
}

fn status_of(error: &DesktopError) -> SystemStatus {
    match error {
        DesktopError::NotOnThisSystem => SystemStatus::NotOnThisSystem,
        DesktopError::NoService | DesktopError::NoBus(_) => SystemStatus::ServiceMissing,
        DesktopError::Refused(_) | DesktopError::Blocked | DesktopError::Io(_) => {
            SystemStatus::NotAnswering
        }
    }
}

/// A key nobody keeps, from the seeds the standard library draws for its hash maps.
fn key_of_this_run() -> [u8; 32] {
    use std::hash::{BuildHasher as _, RandomState};
    let mut key = [0; 32];
    for part in key.as_chunks_mut::<8>().0 {
        *part = RandomState::new().hash_one(0_u8).to_ne_bytes();
    }
    key
}

struct Shared {
    view: Mutex<SystemView>,
    stop: AtomicBool,
}

impl Shared {
    fn view(&self) -> MutexGuard<'_, SystemView> {
        self.view.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The system's wireless devices, followed on a background thread until this is dropped.
pub struct SystemBatteries {
    shared: Arc<Shared>,
    wake: Option<Changed>,
    thread: Option<JoinHandle<()>>,
}

impl fmt::Debug for SystemBatteries {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("SystemBatteries")
            .field(&*self.shared.view())
            .finish()
    }
}

impl SystemBatteries {
    /// Follows this system's list. `key` is the one the device manager uses
    /// ([`crate::load_or_create_id_key`]); `repaint` is called after every change. Returns at
    /// once: the first read is on the thread, and where the list is not available the view says so.
    #[must_use]
    pub fn start(key: [u8; 32], clock: Clock, repaint: Repaint) -> Self {
        Self::start_keyed(move || Some(key), clock, repaint)
    }

    /// [`SystemBatteries::start`] with a key that has to be read first: `key` runs on the thread, so
    /// the caller never waits for the disk. Without one (`None`) the device manager lists nothing
    /// either, and the ids are good for this run only.
    #[must_use]
    pub fn start_keyed(
        key: impl FnOnce() -> Option<[u8; 32]> + Send + 'static,
        clock: Clock,
        repaint: Repaint,
    ) -> Self {
        Self::follow(power::for_this_system(), key, clock, repaint)
    }

    /// Shows `view` and follows no system, for front-end tests.
    #[cfg(feature = "test-seams")]
    #[must_use]
    pub fn showing(view: SystemView) -> Self {
        let this = Self::none();
        *this.shared.view() = view;
        this
    }

    /// Follows no system: the view says it is not available. For replayed devices and tests.
    #[must_use]
    pub fn none() -> Self {
        Self::follow(None, || None, Clock::system(), Arc::new(|| {}))
    }

    fn follow(
        supplies: Option<Box<dyn Supplies>>,
        key: impl FnOnce() -> Option<[u8; 32]> + Send + 'static,
        clock: Clock,
        repaint: Repaint,
    ) -> Self {
        let status = if supplies.is_some() {
            SystemStatus::NotReadYet
        } else {
            SystemStatus::NotOnThisSystem
        };
        let shared = Arc::new(Shared {
            view: Mutex::new(SystemView::new(status)),
            stop: AtomicBool::new(false),
        });
        let mut this = Self {
            shared: Arc::clone(&shared),
            wake: None,
            thread: None,
        };
        let Some(mut supplies) = supplies else {
            return this;
        };
        let (changed, arrived) = changes();
        this.wake = Some(changed.clone());
        let run = move || {
            let key = key().unwrap_or_else(key_of_this_run);
            supplies.watch(changed);
            while !shared.stop.load(Ordering::SeqCst) {
                let now = clock.now();
                let read = supplies.read(now);
                let before = shared.view().clone();
                let view = before.after(read, &key, now);
                let same = view.shows_the_same(&before);
                *shared.view() = view;
                if !same {
                    repaint();
                }
                if !arrived.wait(supplies.look_again()) {
                    break;
                }
                if !shared.stop.load(Ordering::SeqCst) {
                    std::thread::sleep(SETTLE);
                }
            }
        };
        match std::thread::Builder::new()
            .name("dc-batteries".to_owned())
            .spawn(run)
        {
            Ok(thread) => this.thread = Some(thread),
            Err(_) => this.shared.view().status = SystemStatus::NotAnswering,
        }
        this
    }

    /// What the system listed last. Never blocks on the system.
    #[must_use]
    pub fn view(&self) -> SystemView {
        self.shared.view().clone()
    }
}

impl Drop for SystemBatteries {
    // Does not wait for the thread: it may be inside a call that takes seconds to give up, and it
    // ends by itself after it.
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::SeqCst);
        if let Some(wake) = &self.wake {
            wake.notify();
        }
        drop(self.thread.take());
    }
}

#[cfg(test)]
mod tests;
