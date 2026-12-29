//! The kernel's own list of batteries, `/sys/class/power_supply`, where `UPower` is missing.
//!
//! Facts, from the kernel (v6.18, read 2026-12-22): `Documentation/ABI/testing/sysfs-class-power`
//! for the files and their words, and the drivers named where they are used. The kernel tells
//! programs of a change only over a netlink socket, so the list is looked at now and then.

use std::ffi::OsStr;
use std::fs;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::time::Duration;

use dc_core::peripheral::{Charge, Kind, Level, PeripheralBattery};
use dc_core::{Freshness, Percent, ReadError, Reading, Timestamp};

use super::{Changed, Identity, Listed, MOST_DEVICES, Supplies, Supply, Via, named, told_apart};
use crate::DesktopError;

/// Where the kernel lists what powers what.
pub(super) const CLASS_DIR: &str = "/sys/class/power_supply";
/// Reading a battery can make the kernel ask the device (`drivers/hid/hid-input.c`,
/// `hidinput_query_battery_capacity`), so it is not done often (rule D9).
const LOOK_AGAIN: Duration = Duration::from_mins(2);
/// Every file read here is one short line.
const MOST_BYTES: u64 = 4096;

/// The kernel's list.
pub(super) struct Kernel {
    dir: PathBuf,
}

impl Kernel {
    pub(super) fn new(dir: PathBuf) -> Self {
        Self { dir }
    }
}

impl Supplies for Kernel {
    fn read(&mut self, now: Timestamp) -> Result<Listed, DesktopError> {
        let entries = fs::read_dir(&self.dir).map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                DesktopError::NoService
            } else {
                e.into()
            }
        })?;
        let mut paths: Vec<PathBuf> = entries.filter_map(|e| Some(e.ok()?.path())).collect();
        // The same order every time (rule A7).
        paths.sort();
        let supplies = paths
            .iter()
            .take(MOST_DEVICES)
            .filter_map(|p| Some((p.file_name()?.to_str()?.to_owned(), supply(p, now)?)))
            .collect();
        Ok(Listed {
            via: Via::Kernel,
            supplies: told_apart(supplies),
        })
    }

    fn watch(&mut self, _changed: Changed) {}

    fn look_again(&self) -> Duration {
        LOOK_AGAIN
    }
}

/// The word or number in a file, or `None` when there is none.
fn line(dir: &Path, name: &str) -> Option<String> {
    let mut text = String::new();
    fs::File::open(dir.join(name))
        .ok()?
        .take(MOST_BYTES)
        .read_to_string(&mut text)
        .ok()?;
    named(&text)
}

/// The battery at `dir`, or `None` when it is not one of a device: `scope` is `Device` for those,
/// and `System` or absent for the computer's own battery; a UPS has the type `UPS`.
fn supply(dir: &Path, now: Timestamp) -> Option<Supply> {
    if line(dir, "type")? != "Battery" || line(dir, "scope")? != "Device" {
        return None;
    }
    let status = line(dir, "status");
    let known = status.as_deref().is_some_and(|s| s != "Unknown");
    // The link to the device is down. Logitech's driver also says 0 while the mouse charges, then
    // with a known status (`drivers/hid/hid-logitech-hidpp.c`: online is discharging or full;
    // UPower's `up_device_supply_refresh_device` has the same exception).
    let logitech = || line(dir, "manufacturer").is_some_and(|m| m.contains("Logitech"));
    if line(dir, "online").as_deref() == Some("0") && !(known && logitech()) {
        return None;
    }
    let input = inputs(dir);
    let serial = line(dir, "serial_number")
        .or_else(|| input.iter().find_map(|i| line(i, "uniq")))
        .unwrap_or_default();
    Some(Supply {
        identity: Identity::new(&serial, dir.file_name()?.to_str()?),
        name: line(dir, "model_name").or_else(|| input.iter().find_map(|i| line(i, "name"))),
        kind: if is_mouse_with_keys(dir) {
            Kind::Mouse
        } else {
            kind(&input)
        },
        battery: if is_flags(dir) {
            Reading::Error(ReadError::NotReported)
        } else {
            battery(dir, status.as_deref(), now)
        },
        may_be_off: false,
    })
}

fn battery(dir: &Path, status: Option<&str>, now: Timestamp) -> Reading<PeripheralBattery> {
    let charging = match status {
        Some("Charging") => Some(true),
        Some("Discharging" | "Not charging" | "Full") => Some(false),
        _ => None,
    };
    let percent = line(dir, "capacity")
        .and_then(|c| c.parse().ok())
        .and_then(Percent::new);
    let level = line(dir, "capacity_level");
    // A driver with both files may leave `capacity` at 0: then the word is what it knows.
    let charge = match (percent, level) {
        (Some(p), None) => Some(Charge::Percent(p)),
        (Some(p), Some(_)) if p.get() > 0 => Some(Charge::Percent(p)),
        (_, Some(word)) => coarse(&word).map(Charge::Level),
        (None, None) => None,
    };
    let absent = line(dir, "present").as_deref() == Some("0");
    let held = status == Some("Not charging");
    match charge {
        Some(charge) if !absent && is_reported(charge, charging, held) => Reading::Value {
            value: PeripheralBattery { charge, charging },
            freshness: Freshness::Snapshot { read_at: now },
        },
        Some(_) | None => Reading::Error(ReadError::NotReported),
    }
}

/// Whether a kernel driver's level is one the device reported. With an unknown charging state it is
/// not: the driver has only its starting value, or the device reported a fault
/// (`drivers/hid/hid-input.c`, `HID_BATTERY_UNKNOWN`; `drivers/hid/hid-playstation.c`: 100 "initial
/// value until `parse_report`", and 0 for a charging error; `drivers/hid/hid-steelseries.c`: the
/// headset is off). `hid-playstation.c` also gives 0 and "Not charging" when the battery is too hot
/// or cold, so 0% does not count while the battery is held (`held`: neither charged nor used).
pub(super) fn is_reported(charge: Charge, charging: Option<bool>, held: bool) -> bool {
    let empty = match charge {
        Charge::Percent(percent) => percent.get() == 0,
        Charge::Level(_) => false,
    };
    charging.is_some() && !(empty && held)
}

/// `capacity_level`, in sysfs-class-power. "Unknown" and any other word is no level.
fn coarse(word: &str) -> Option<Level> {
    match word {
        "Critical" => Some(Level::Critical),
        "Low" => Some(Level::Low),
        "Normal" => Some(Level::Normal),
        "High" => Some(Level::High),
        "Full" => Some(Level::Full),
        _ => None,
    }
}

/// The input devices beside the battery (`<battery>/device/input/input<n>`), in order.
fn inputs(dir: &Path) -> Vec<PathBuf> {
    let mut found = children(&dir.join("device/input"), "input");
    found.sort();
    found
}

/// The bus, vendor and product of a HID device, from its `uevent`.
fn ids(hid: &Path) -> Option<(u16, u16, u16)> {
    let mut uevent = String::new();
    let file = fs::File::open(hid.join("uevent")).ok()?;
    file.take(MOST_BYTES).read_to_string(&mut uevent).ok()?;
    let id = uevent.lines().find_map(|l| l.strip_prefix("HID_ID="))?;
    let mut parts = id.trim().split(':');
    let mut number = || u16::try_from(u32::from_str_radix(parts.next()?, 16).ok()?).ok();
    Some((number()?, number()?, number()?))
}

/// Whether the percentage at `dir` is made from flags ([`dc_core::peripheral::is_battery_flags`]): only that of the kernel's
/// general HID driver, whose entries start with `hid-` (`hidinput_setup_battery`). A driver of its own, such as xpadneo,
/// reads the flags.
pub(super) fn is_flags(dir: &Path) -> bool {
    const BLUETOOTH: u16 = 0x0005;
    let general = dir
        .file_name()
        .and_then(OsStr::to_str)
        .is_some_and(|n| n.starts_with("hid-"));
    general
        && ids(&dir.join("device")).is_some_and(|(bus, vendor, product)| {
            bus == BLUETOOTH && dc_core::peripheral::is_battery_flags(vendor, product)
        })
}

/// Whether the battery at `dir` is of a mouse that the kernel also gives a keyboard, for its macros
/// ([`dc_core::peripheral::is_mouse_with_keys`]).
pub(super) fn is_mouse_with_keys(dir: &Path) -> bool {
    let of_receiver = || {
        let hid = fs::canonicalize(dir.join("device")).ok()?;
        let (_, _, product) = ids(&hid)?;
        let (_, vendor, receiver) = ids(hid.parent()?)?;
        Some(dc_core::peripheral::is_mouse_with_keys(
            (vendor, receiver),
            product,
        ))
    };
    // `REL_X` and `REL_Y` of the kernel's `input-event-codes.h` are the lowest two bits of the last word.
    let moves = |bits: &str| {
        let last = bits.split_whitespace().last();
        last.and_then(|word| u64::from_str_radix(word, 16).ok())
            .is_some_and(|word| word & 0b11 == 0b11)
    };
    let points = || {
        let rel = |i: &PathBuf| line(i, "capabilities/rel");
        inputs(dir).iter().filter_map(rel).any(|bits| moves(&bits))
    };
    of_receiver() == Some(true) && points()
}

fn children(dir: &Path, prefix: &str) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .filter_map(|e| Some(e.ok()?.path()))
        .filter(|p| {
            p.file_name()
                .and_then(OsStr::to_str)
                .is_some_and(|n| n.starts_with(prefix))
        })
        .take(MOST_DEVICES)
        .collect()
}

/// What the input devices are, by what the kernel attached to them
/// (`Documentation/input/input.rst`): `js<n>` is a joystick, keyboard lights belong to a keyboard,
/// `mouse<n>` is a pointer. A controller can also have a touchpad and a keyboard a pointer, so in
/// that order. `Other` when none says.
fn kind(inputs: &[PathBuf]) -> Kind {
    let has = |prefix: &str| inputs.iter().any(|i| !children(i, prefix).is_empty());
    let lights = || {
        inputs
            .iter()
            .filter_map(|i| line(i, "capabilities/led"))
            .any(|bits| bits != "0")
    };
    if has("js") {
        Kind::GameController
    } else if lights() {
        Kind::Keyboard
    } else if has("mouse") {
        Kind::Mouse
    } else {
        Kind::Other
    }
}
