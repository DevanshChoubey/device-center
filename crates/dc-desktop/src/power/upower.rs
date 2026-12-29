//! `UPower` on the system bus (`org.freedesktop.UPower`).
//!
//! Facts, from `UPower`'s own interface description and source (v1.90.3 and v1.91.6, the release
//! archives Ubuntu carries, read 2026-12-22), cited where they are used:
//! `dbus/org.freedesktop.UPower.Device.xml`, `src/linux/up-device-supply.c`,
//! `src/linux/up-device-bluez.c`, `src/linux/up-device-wup.c`, `src/up-device.c`.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use dc_core::peripheral::{Charge, Kind, Level, PeripheralBattery};
use dc_core::{Freshness, Percent, ReadError, Reading, Timestamp};
use zbus::message::Type;
use zbus::{OwnedObjectPath, OwnedVariant};

use super::{Changed, Identity, Listed, MOST_DEVICES, Supplies, Supply, Via, named, told_apart};
use crate::DesktopError;
use crate::bus::{Connection, Which, error_name};

const SERVICE: &str = "org.freedesktop.UPower";
const PATH: &str = "/org/freedesktop/UPower";
const DEVICE: &str = "org.freedesktop.UPower.Device";
const PROPERTIES: &str = "org.freedesktop.DBus.Properties";
const DBUS: &str = "org.freedesktop.DBus";
const DBUS_PATH: &str = "/org/freedesktop/DBus";
/// Of the values of `Type`, in org.freedesktop.UPower.Device.xml.
const MOUSE: u32 = 5;
const KEYBOARD: u32 = 6;
/// A call that hangs gives up after this.
const TIMEOUT: Duration = Duration::from_secs(5);
/// Changes are reported by signals; this look only finds values that have grown old.
const LOOK_AGAIN: Duration = Duration::from_mins(5);
/// `UPower` reads a kernel battery every 30 s (`UP_DAEMON_SHORT_TIMEOUT`, `up-constants.h`) and
/// dates it only when that worked (`up_device_supply_refresh`). One not dated for this long can no
/// longer be read, so its value is old.
const TOO_OLD_MS: i64 = 10 * 60 * 1000;

/// The system bus and `UPower` on it.
pub(super) struct UPower {
    bus: Option<Connection>,
    changed: Option<Changed>,
    watch: Option<Watch>,
}

/// The connection the change signals arrive on, and whether its thread still runs.
struct Watch {
    bus: Connection,
    alive: Arc<AtomicBool>,
}

impl Drop for Watch {
    // Closing the connection ends the thread that waits on it.
    fn drop(&mut self) {
        self.bus.close();
    }
}

impl UPower {
    /// Nothing is asked of the bus here.
    pub(super) fn new() -> Self {
        Self {
            bus: None,
            changed: None,
            watch: None,
        }
    }

    /// Follows the change signals, again after the bus went away.
    fn keep_watching(&mut self) {
        let Some(changed) = &self.changed else {
            return;
        };
        if let Some(watch) = &self.watch
            && watch.alive.load(Ordering::Relaxed)
        {
            return;
        }
        self.watch = start_watch(changed.clone()).ok();
        if self.watch.is_none() {
            tracing::debug!("battery changes cannot be followed; looking now and then");
        }
    }
}

impl Supplies for UPower {
    fn read(&mut self, now: Timestamp) -> Result<Listed, DesktopError> {
        // Watch before reading, so a change right after the read is not missed.
        self.keep_watching();
        let bus = match self.bus.take() {
            Some(bus) => bus,
            None => system_bus()?,
        };
        let devices = with_kinds(devices(&bus)?, Path::new(super::sysfs::CLASS_DIR));
        // Kept only while it works: a bus that went away is opened again at the next read.
        self.bus = Some(bus);
        Ok(Listed {
            via: Via::Service,
            supplies: supplies(devices, now),
        })
    }

    fn watch(&mut self, changed: Changed) {
        self.changed = Some(changed);
    }

    fn look_again(&self) -> Duration {
        LOOK_AGAIN
    }
}

fn system_bus() -> Result<Connection, DesktopError> {
    Connection::open(Which::System, Some(TIMEOUT))
        .map_err(|_| DesktopError::NoBus("the system bus could not be reached".to_owned()))
}

/// Asks the bus for `UPower`'s signals, and for word of it starting and stopping, and tells
/// `changed` of each on a thread of its own.
fn start_watch(changed: Changed) -> Result<Watch, DesktopError> {
    let bus = system_bus()?;
    let messages = bus.messages();
    for rule in [
        format!("type='signal',sender='{SERVICE}'"),
        format!("type='signal',sender='{DBUS}',member='NameOwnerChanged',arg0='{SERVICE}'"),
    ] {
        bus.call(DBUS, DBUS_PATH, (DBUS, "AddMatch"), &rule)
            .map_err(|_| refused())?;
    }
    let alive = Arc::new(AtomicBool::new(true));
    let running = Arc::clone(&alive);
    std::thread::Builder::new()
        .name("dc-batteries".to_owned())
        .spawn(move || {
            for message in messages {
                let Ok(message) = message else { break };
                if message.message_type() == Type::Signal && !changed.notify() {
                    break;
                }
            }
            running.store(false, Ordering::Relaxed);
            // Look again: what was read may no longer hold, and the bus may be back.
            changed.notify();
        })?;
    Ok(Watch { bus, alive })
}

/// No detail: an error of the bus can name an object path, which can hold an address (rule D7).
fn refused() -> DesktopError {
    DesktopError::Refused("the battery service did not answer".to_owned())
}

/// Every device `UPower` lists. One that leaves while they are read is left out.
fn devices(bus: &Connection) -> Result<Vec<Device>, DesktopError> {
    let paths: Vec<OwnedObjectPath> = bus
        .call(SERVICE, PATH, (SERVICE, "EnumerateDevices"), &())
        .map_err(|e| error_of(&e))?
        .body()
        .deserialize()
        .map_err(|_| refused())?;
    let mut devices = Vec::new();
    for path in paths.iter().take(MOST_DEVICES) {
        let reply = bus.call(SERVICE, path.as_str(), (PROPERTIES, "GetAll"), &DEVICE);
        let properties: HashMap<String, OwnedVariant> = match reply {
            Ok(reply) => reply.body().deserialize().map_err(|_| refused())?,
            Err(e) if is_gone(&e) => continue,
            Err(e) => return Err(error_of(&e)),
        };
        devices.push(Device::of(&properties));
    }
    Ok(devices)
}

fn error_of(error: &zbus::Error) -> DesktopError {
    let name = error_name(error).unwrap_or_default();
    let name = name.as_str();
    let missing = [
        "org.freedesktop.DBus.Error.ServiceUnknown",
        "org.freedesktop.DBus.Error.NameHasNoOwner",
        // A sandbox that does not let the app talk to it.
        "org.freedesktop.DBus.Error.AccessDenied",
    ];
    // `Spawn.*`: installed, and the bus could not start it.
    if missing.contains(&name) || name.starts_with("org.freedesktop.DBus.Error.Spawn.") {
        DesktopError::NoService
    } else {
        refused()
    }
}

fn is_gone(error: &zbus::Error) -> bool {
    [
        "org.freedesktop.DBus.Error.UnknownObject",
        "org.freedesktop.DBus.Error.UnknownMethod",
        "org.freedesktop.DBus.Error.UnknownInterface",
    ]
    .contains(&error_name(error).unwrap_or_default().as_str())
}

/// The properties read of one device. Absent ones are at the value `UPower` gives for "not set".
#[derive(Default)]
pub(super) struct Device {
    pub(super) native_path: String,
    pub(super) model: String,
    pub(super) serial: String,
    pub(super) kind: u32,
    pub(super) power_supply: bool,
    pub(super) present: bool,
    /// 0 to 100; `None` when missing or outside it.
    pub(super) percentage: Option<Percent>,
    pub(super) state: u32,
    pub(super) level: u32,
    /// Seconds since 1970; 0: never read.
    pub(super) update_time: u64,
    /// The percentage is no level: the kernel made it from flags ([`super::sysfs::is_flags`]).
    pub(super) made_from_flags: bool,
}

impl Device {
    pub(super) fn of(properties: &HashMap<String, OwnedVariant>) -> Self {
        let text = |name: &str| {
            properties
                .get(name)
                .and_then(|v| <&str>::try_from(v).ok())
                .unwrap_or_default()
                .to_owned()
        };
        let number = |name: &str| {
            properties
                .get(name)
                .and_then(|v| u32::try_from(v).ok())
                .unwrap_or_default()
        };
        let flag = |name: &str| {
            properties
                .get(name)
                .and_then(|v| bool::try_from(v).ok())
                .unwrap_or_default()
        };
        Self {
            native_path: text("NativePath"),
            model: text("Model"),
            serial: text("Serial"),
            kind: number("Type"),
            power_supply: flag("PowerSupply"),
            present: flag("IsPresent"),
            percentage: properties
                .get("Percentage")
                .and_then(|v| f64::try_from(v).ok())
                .and_then(percent),
            state: number("State"),
            level: number("BatteryLevel"),
            update_time: properties
                .get("UpdateTime")
                .and_then(|v| u64::try_from(v).ok())
                .unwrap_or_default(),
            made_from_flags: false,
        }
    }

    /// The last part of the path: the kernel's name of the battery, or `BlueZ`'s of the device.
    fn entry(&self) -> &str {
        self.native_path.rsplit('/').next().unwrap_or_default()
    }

    /// Whether the value comes from the Bluetooth service (`up-device-bluez.c`): it is set when the
    /// device reports it and not read again, and the device's charging state is never known.
    fn is_from_bluetooth_service(&self) -> bool {
        self.native_path.starts_with("/org/bluez/")
    }
}

/// `UPower` gives a double; a device's whole number comes back whole.
pub(super) fn percent(value: f64) -> Option<Percent> {
    if !(0.0..=100.0).contains(&value) {
        return None;
    }
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "checked just above to be from 0 to 100"
    )]
    Percent::new(value.round() as u8)
}

/// `devices`, where a mouse is one also when the service takes it for a keyboard: that goes by the keyboard the kernel
/// gives it for its macros. And a percentage that is none is marked. `class_dir` is the kernel's list of batteries.
pub(super) fn with_kinds(mut devices: Vec<Device>, class_dir: &Path) -> Vec<Device> {
    for d in devices
        .iter_mut()
        .filter(|d| !d.is_from_bluetooth_service())
    {
        let dir = class_dir.join(d.entry());
        if d.kind == KEYBOARD && super::sysfs::is_mouse_with_keys(&dir) {
            d.kind = MOUSE;
        }
        d.made_from_flags = super::sysfs::is_flags(&dir);
    }
    devices
}

/// The batteries of wireless devices among `devices`.
pub(super) fn supplies(devices: Vec<Device>, now: Timestamp) -> Vec<Supply> {
    // Where the Bluetooth service has the level of a controller whose kernel entry is no level, that one counts.
    let read: Vec<[u8; 6]> = devices
        .iter()
        .filter(|d| d.is_from_bluetooth_service())
        .filter_map(|d| Identity::new(&d.serial, d.entry()).address())
        .collect();
    let better = |d: &Device| {
        let address = || Identity::new(&d.serial, d.entry()).address();
        d.made_from_flags && address().is_some_and(|a| read.contains(&a))
    };
    let mut found: Vec<(bool, String, Supply)> = devices
        .into_iter()
        .filter(|d| !better(d))
        .filter_map(|d| {
            let kind = kind(&d)?;
            let entry = d.entry().to_owned();
            let supply = Supply {
                identity: Identity::new(&d.serial, &entry),
                name: named(&d.model),
                kind,
                battery: battery(&d, now),
                may_be_off: false,
            };
            Some((d.is_from_bluetooth_service(), entry, supply))
        })
        .collect();
    // An older UPower lists a Bluetooth mouse twice, from the kernel and from the Bluetooth
    // service (its test `test_dup_bluetooth_mouse`). The kernel's also says whether it charges.
    let kernel: Vec<[u8; 6]> = found
        .iter()
        .filter(|(bluetooth, ..)| !bluetooth)
        .filter_map(|(_, _, s)| s.identity.address())
        .collect();
    found.retain(|(bluetooth, _, s)| {
        !bluetooth || s.identity.address().is_none_or(|a| !kernel.contains(&a))
    });
    // The same order every time, whatever order the devices came in.
    found.sort_by(|(_, a, _), (_, b, _)| a.cmp(b));
    told_apart(found.into_iter().map(|(_, e, s)| (e, s)).collect())
}

/// What kind of device it is, or `None` for one that is not a wireless device: what powers the
/// computer (`PowerSupply`: its own battery, a UPS), and the types line power (1), UPS (3) and
/// monitor (4, a mains power meter: `up-device-wup.c`).
fn kind(d: &Device) -> Option<Kind> {
    if d.power_supply {
        return None;
    }
    // `Type`, in org.freedesktop.UPower.Device.xml. An open list, so the rest is `Other`.
    match d.kind {
        1 | 3 | 4 => None,
        MOUSE | 14 => Some(Kind::Mouse), // mouse, touchpad
        KEYBOARD => Some(Kind::Keyboard),
        8 => Some(Kind::Phone),
        10 => Some(Kind::Tablet),
        12 => Some(Kind::GameController),
        13 => Some(Kind::Stylus),
        17 | 19 => Some(Kind::Headset), // headset, headphones
        18 => Some(Kind::Speaker),
        _ => Some(Kind::Other),
    }
}

/// The battery reading. Whatever is not known is an error, never 0% (rule A1).
fn battery(d: &Device, now: Timestamp) -> Reading<PeripheralBattery> {
    if !d.present || d.made_from_flags {
        return Reading::Error(ReadError::NotReported);
    }
    // `BatteryLevel`: 1 is "no coarse level, use the percentage"; with any other the percentage is
    // made up by UPower (`sysfs_get_capacity_level`: "Low" is 10%, "Unknown" 50%).
    let charge = match d.level {
        1 => d.percentage.map(Charge::Percent),
        3 => Some(Charge::Level(Level::Low)),
        4 => Some(Charge::Level(Level::Critical)),
        6 => Some(Charge::Level(Level::Normal)),
        7 => Some(Charge::Level(Level::High)),
        8 => Some(Charge::Level(Level::Full)),
        _ => None,
    };
    // `State`: 1 charging, 2 discharging, 3 empty, 4 fully charged, 5 and 6 pending.
    let charging = match d.state {
        1 => Some(true),
        2..=6 => Some(false),
        _ => None,
    };
    let bluetooth = d.is_from_bluetooth_service();
    // "Not charging" is state 5 (`up_device_supply_get_state`).
    let reported = |c: &Charge| bluetooth || super::sysfs::is_reported(*c, charging, d.state == 5);
    let Some(charge) = charge.filter(reported) else {
        return Reading::Error(ReadError::NotReported);
    };
    if d.update_time == 0 {
        return Reading::Error(ReadError::NotReadYet);
    }
    let read_at = i64::try_from(d.update_time)
        .ok()
        .and_then(|s| s.checked_mul(1000))
        .map_or(now, Timestamp::from_millis);
    let age = now.as_millis().saturating_sub(read_at.as_millis());
    Reading::Value {
        value: PeripheralBattery { charge, charging },
        freshness: if !bluetooth && age > TOO_OLD_MS {
            Freshness::Stale { since: read_at }
        } else {
            Freshness::Snapshot { read_at }
        },
    }
}
