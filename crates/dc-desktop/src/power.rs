//! The batteries of the wireless devices the system knows: mice, keyboards, game controllers,
//! headsets on a USB dongle, and Bluetooth devices the app does not run itself.
//!
//! - Linux: `UPower` over D-Bus, with its change signals; where it is missing, the kernel's own list
//!   (`/sys/class/power_supply`), looked at every two minutes.
//! - Windows and macOS: not available yet ([`for_this_system`] is `None`). Game controllers are read there by `dc-api`,
//!   which gives them in the same form ([`Via::Controllers`]).
//!
//! The computer's own battery, its mains supply and any UPS are never listed. Only the list the
//! system already keeps is read: nothing is sent to a device from here.
//!
//! A serial number or an address reaches `dc-api` as an [`Identity`], which prints nothing of
//! itself, and becomes an opaque id there (rule D7). Nothing here is logged but counts.

#[cfg(target_os = "linux")]
use std::collections::BTreeSet;
use std::fmt;
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, TrySendError, sync_channel};
use std::time::Duration;

use dc_core::peripheral::{Kind, PeripheralBattery};
use dc_core::{Reading, Timestamp};

use crate::DesktopError;

#[cfg(target_os = "linux")]
mod sysfs;
#[cfg(target_os = "linux")]
mod upower;

/// More devices than this are not read (what the system lists is outside data, rule D5).
#[cfg(target_os = "linux")]
const MOST_DEVICES: usize = 64;

/// What tells a device from the others, across runs where the system allows it. `Debug` shows
/// none of it.
#[derive(Clone, PartialEq, Eq)]
pub struct Identity {
    address: Option<[u8; 6]>,
    key: String,
}

impl Identity {
    /// From the serial number and the name of the system's entry (`hidpp_battery_3`,
    /// `hid-<address>-battery`, `dev_<address>`). The address is taken from either; without one the
    /// serial number tells the device, and without that the entry's name.
    ///
    /// A device with several batteries has one entry for each, `…-battery-<number>`, under one
    /// serial number: the number stays part of the identity.
    #[must_use]
    pub fn new(serial: &str, entry: &str) -> Self {
        let serial = serial.trim();
        let address = address_in(serial).or_else(|| address_in(entry));
        let mut key = match address {
            Some(a) => a
                .iter()
                .fold(String::new(), |key, b| format!("{key}{b:02x}")),
            None if serial.is_empty() => format!("entry {entry}"),
            None => format!("serial {serial}"),
        };
        if let Some((_, number)) = entry.rsplit_once("-battery-")
            && !number.is_empty()
            && number.bytes().all(|b| b.is_ascii_digit())
        {
            key.push_str(" battery ");
            key.push_str(number);
        }
        Self { address, key }
    }

    /// Of a device that is not from this system's own list: what tells it from others, and its address if it has one.
    #[must_use]
    pub fn of(key: String, address: Option<[u8; 6]>) -> Self {
        Self { address, key }
    }

    /// The Bluetooth address, for a device that has one.
    #[must_use]
    pub fn address(&self) -> Option<[u8; 6]> {
        self.address
    }

    /// What the id is made from. Personal: never shown, logged or stored.
    #[must_use]
    pub fn key(&self) -> &[u8] {
        self.key.as_bytes()
    }
}

impl fmt::Debug for Identity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Identity")
    }
}

/// The first Bluetooth address written in `text`, not one cut out of a longer run of hex pairs.
fn address_in(text: &str) -> Option<[u8; 6]> {
    let longer = |c: char| c.is_ascii_hexdigit() || c == ':';
    text.char_indices().find_map(|(at, _)| {
        let (before, rest) = text.split_at_checked(at)?;
        if before.ends_with(longer) || rest.get(17..).is_some_and(|r| r.starts_with(longer)) {
            return None;
        }
        crate::mic::parse_address(rest)
    })
}

/// One battery the system lists.
#[derive(Clone, PartialEq, Eq)]
pub struct Supply {
    /// Which device it is.
    pub identity: Identity,
    /// The device's name, if the system has one.
    pub name: Option<String>,
    /// What kind of device it is.
    pub kind: Kind,
    /// Its battery.
    pub battery: Reading<PeripheralBattery>,
    /// Whether the device may be off, and its battery from when it was last on.
    pub may_be_off: bool,
}

impl fmt::Debug for Supply {
    // The name is personal data (rule D7).
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Supply")
            .field("kind", &self.kind)
            .field("battery", &self.battery)
            .finish_non_exhaustive()
    }
}

/// Where a list came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Via {
    /// The system's battery service.
    Service,
    /// The kernel's list, because the service is missing. Bluetooth devices whose battery only the
    /// Bluetooth service knows are not in it.
    Kernel,
    /// Only game controllers, read by this app, on a system whose own list is not read yet.
    Controllers,
}

/// The batteries the system lists now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    /// Where the list came from.
    pub via: Via,
    /// The batteries, in no particular order.
    pub supplies: Vec<Supply>,
}

/// One way to read the system's list. Blocking: never called on the UI thread.
pub trait Supplies: Send {
    /// The batteries now; `now` dates what is read and tells what is too old to be current.
    ///
    /// # Errors
    /// [`DesktopError::NoService`] when the system has no such list; [`DesktopError::Refused`]
    /// or [`DesktopError::Io`] when it could not be read this time.
    fn read(&mut self, now: Timestamp) -> Result<Listed, DesktopError>;

    /// Calls [`Changed::notify`] whenever the list may have changed, until this is dropped. A list
    /// that cannot say is looked at every [`Supplies::look_again`].
    fn watch(&mut self, changed: Changed);

    /// How long a read list may stand without a change being reported.
    fn look_again(&self) -> Duration;
}

/// Says that something may have changed. Any number of calls before the next look count as one.
#[derive(Debug, Clone)]
pub struct Changed(SyncSender<()>);

/// The other end of [`Changed`].
#[derive(Debug)]
pub struct Changes(Receiver<()>);

/// A [`Changed`] and where it arrives.
#[must_use]
pub fn changes() -> (Changed, Changes) {
    let (tx, rx) = sync_channel(1);
    (Changed(tx), Changes(rx))
}

impl Changed {
    /// Something may have changed. `false` when nobody listens any more.
    pub fn notify(&self) -> bool {
        match self.0.try_send(()) {
            Ok(()) | Err(TrySendError::Full(())) => true,
            Err(TrySendError::Disconnected(())) => false,
        }
    }
}

impl Changes {
    /// Waits for a change, at most `limit`. `false` when every [`Changed`] is gone.
    pub fn wait(&self, limit: Duration) -> bool {
        match self.0.recv_timeout(limit) {
            Ok(()) | Err(RecvTimeoutError::Timeout) => true,
            Err(RecvTimeoutError::Disconnected) => false,
        }
    }
}

/// This system's list, or `None` where it is not available yet (Windows and macOS). Nothing is
/// asked of the system here.
#[must_use]
pub fn for_this_system() -> Option<Box<dyn Supplies>> {
    #[cfg(target_os = "linux")]
    {
        Some(Box::new(Linux {
            service: upower::UPower::new(),
            kernel: sysfs::Kernel::new(sysfs::CLASS_DIR.into()),
            via: Via::Service,
        }))
    }
    #[cfg(not(target_os = "linux"))]
    {
        None
    }
}

/// `UPower`, or the kernel's list where it is missing.
#[cfg(target_os = "linux")]
struct Linux<S, K> {
    service: S,
    kernel: K,
    /// Where the last list came from.
    via: Via,
}

#[cfg(target_os = "linux")]
impl<S: Supplies, K: Supplies> Supplies for Linux<S, K> {
    fn read(&mut self, now: Timestamp) -> Result<Listed, DesktopError> {
        let listed = match self.service.read(now) {
            Err(DesktopError::NoService | DesktopError::NoBus(_)) => self.kernel.read(now),
            read => read,
        }?;
        self.via = listed.via;
        Ok(listed)
    }

    fn watch(&mut self, changed: Changed) {
        self.service.watch(changed);
    }

    fn look_again(&self) -> Duration {
        match self.via {
            Via::Service | Via::Controllers => self.service.look_again(),
            Via::Kernel => self.kernel.look_again(),
        }
    }
}

/// Each battery once. Two entries for one device are told apart by the entry's name.
#[cfg(target_os = "linux")]
fn told_apart(supplies: Vec<(String, Supply)>) -> Vec<Supply> {
    let mut seen = BTreeSet::new();
    supplies
        .into_iter()
        .map(|(entry, mut supply)| {
            if !seen.insert(supply.identity.key.clone()) {
                supply.identity.key.push_str(" entry ");
                supply.identity.key.push_str(&entry);
            }
            supply
        })
        .collect()
}

/// A name the system gives, without the space around it; `None` when empty.
#[cfg(target_os = "linux")]
fn named(text: &str) -> Option<String> {
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

#[cfg(all(test, target_os = "linux"))]
mod tests;
