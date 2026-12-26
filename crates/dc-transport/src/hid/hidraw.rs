//! Linux: dongles through `hidraw` and `sysfs`.
//!
//! Everything about a dongle is read from `sysfs`, which needs no permission, before its node is
//! opened. A node that is not the listed interface of a listed dongle is never opened.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read as _, Write as _};
use std::os::unix::fs::{MetadataExt as _, OpenOptionsExt as _};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use dc_protocol::headsets::BatteryReport;
use dc_protocol::headsets::descriptor;
use dc_protocol::headsets::guard::Frame;
use dc_protocol::headsets::kernel::{self, PowerSupply};
use dc_protocol::headsets::models::{Model, find};
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::fs::OFlags;
use rustix::io::Errno;

use super::{Dongle, HidBus, HidError, HidLink, SystemEntry};

/// `HID_MAX_BUFFER_SIZE` is larger; no headset report is.
const MAX_REPORT: usize = 4096;
/// The bus number of USB in `HID_ID`.
const BUS_USB: &str = "0003";

/// The dongles of a Linux system.
#[derive(Debug)]
pub struct Hidraw {
    sys: PathBuf,
    dev: PathBuf,
}

impl Hidraw {
    /// Those of this computer.
    #[must_use]
    pub fn system() -> Self {
        Self::at("/sys", "/dev")
    }

    /// Those of the `sysfs` and device directories given (for tests).
    pub fn at(sys: impl Into<PathBuf>, dev: impl Into<PathBuf>) -> Self {
        Self {
            sys: sys.into(),
            dev: dev.into(),
        }
    }

    /// The HID device directory of a node.
    fn device(&self, node: &str) -> Option<PathBuf> {
        fs::canonicalize(self.sys.join("class/hidraw").join(node).join("device")).ok()
    }

    /// The dongle behind a node, if it is the listed interface of a listed one.
    fn inspect(&self, node: &str) -> Option<Dongle> {
        let hid = self.device(node)?;
        let (vendor, product) = usb_ids(&fs::read_to_string(hid.join("uevent")).ok()?)?;
        let model = find(vendor, product)?;
        let interface = hid.parent()?;
        let number = u8::from_str_radix(&text(interface, "bInterfaceNumber")?, 16).ok()?;
        if model.interface.is_some_and(|listed| listed != number) {
            return None;
        }
        let report_len = listed_report(model, &fs::read(hid.join("report_descriptor")).ok()?)?;
        let usb = interface.parent()?;
        Some(Dongle {
            model,
            product,
            identity: identity(vendor, product, usb)?,
            node: node.to_owned(),
            interface: number,
            report_len,
        })
    }
}

/// The vendor and product id in a HID device's `uevent`, when it is on USB.
pub(crate) fn usb_ids(uevent: &str) -> Option<(u16, u16)> {
    let id = uevent.lines().find_map(|l| l.strip_prefix("HID_ID="))?;
    let mut parts = id.trim().split(':');
    if parts.next()? != BUS_USB {
        return None;
    }
    let mut number = || {
        u32::from_str_radix(parts.next()?, 16)
            .ok()
            .and_then(|n| u16::try_from(n).ok())
    };
    Some((number()?, number()?))
}

/// The length of the report we send, when the descriptor has the listed collection and report.
fn listed_report(model: &Model, bytes: &[u8]) -> Option<usize> {
    let d = descriptor::parse(bytes)?;
    d.collections
        .iter()
        .any(|c| model.is_on(c.page, c.usage))
        .then_some(())?;
    let reports = if model.asks_in_a_feature() {
        &d.features
    } else {
        &d.outputs
    };
    reports
        .iter()
        .find(|o| o.id == model.report)
        .map(descriptor::OutputReport::len)
}

/// A file's text without the line end. `None` when it is missing, empty or not readable.
pub(crate) fn text(dir: &Path, name: &str) -> Option<String> {
    let text = fs::read_to_string(dir.join(name)).ok()?;
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

/// See [`Dongle::identity`]. The port is part of it because some makers give every dongle the same
/// serial number.
pub(crate) fn identity(vendor: u16, product: u16, usb: &Path) -> Option<Vec<u8>> {
    let port = usb.file_name()?.to_string_lossy();
    let serial = text(usb, "serial").unwrap_or_default();
    Some(format!("{vendor:04x}:{product:04x} port {port} serial {serial}").into_bytes())
}

/// The names in a directory, sorted. Empty when it is not there.
pub(crate) fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .collect();
    names.sort();
    names
}

impl Hidraw {
    /// The kernel's batteries of a dongle: name, HID device and directory. The driver may sit on
    /// another interface of the same dongle.
    fn supplies(&self, dongle: &Dongle) -> Vec<(String, PathBuf, PathBuf)> {
        let hid = self.device(&dongle.node);
        let Some(usb) = hid.as_deref().and_then(Path::parent).and_then(Path::parent) else {
            return Vec::new();
        };
        let mut found = Vec::new();
        for interface in names(usb) {
            for device in names(&usb.join(&interface)) {
                let hid = usb.join(&interface).join(device);
                let supplies = hid.join("power_supply");
                for name in names(&supplies) {
                    let dir = supplies.join(&name);
                    found.push((name, hid.clone(), dir));
                }
            }
        }
        found
    }
}

impl HidBus for Hidraw {
    fn dongles(&self) -> Result<Vec<Dongle>, HidError> {
        let class = self.sys.join("class/hidraw");
        match fs::read_dir(&class) {
            Ok(_) => {}
            // No HID device at all, or a kernel without hidraw.
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(HidError::Os(e.kind().to_string())),
        }
        let mut found: Vec<Dongle> = names(&class)
            .iter()
            .filter_map(|node| self.inspect(node))
            .collect();
        found.sort_by(|a, b| a.identity.cmp(&b.identity));
        // One dongle is one headset, also where two of its interfaces fit for a moment.
        found.dedup_by(|a, b| a.identity == b.identity);
        Ok(found)
    }

    fn system_battery(&self, dongle: &Dongle) -> Option<BatteryReport> {
        self.supplies(dongle).iter().find_map(|(_, _, dir)| {
            let [status, capacity, online, present] =
                ["status", "capacity", "online", "present"].map(|f| text(dir, f));
            let supply = PowerSupply {
                status: status.as_deref(),
                capacity: capacity.as_deref(),
                online: online.as_deref(),
                present: present.as_deref(),
            };
            kernel::battery(dongle.model.family, supply)
        })
    }

    fn system_entries(&self, dongle: &Dongle) -> Vec<SystemEntry> {
        let entry = |(name, hid, dir): (String, PathBuf, PathBuf)| {
            // The driver's number; without one, some lists take the input device's.
            let serials = if let Some(serial) = text(&dir, "serial_number") {
                vec![serial]
            } else {
                let inputs = hid.join("input");
                let uniq = names(&inputs)
                    .iter()
                    .find_map(|i| text(&inputs.join(i), "uniq"));
                uniq.into_iter().chain([String::new()]).collect()
            };
            SystemEntry { name, serials }
        };
        self.supplies(dongle).into_iter().map(entry).collect()
    }

    fn open(&self, dongle: &Dongle) -> Result<Box<dyn HidLink>, HidError> {
        let same = |bus: &Self| match bus.inspect(&dongle.node) {
            Some(now) if now == *dongle => Ok(()),
            Some(_) => Err(HidError::NotTheListedInterface),
            None => Err(HidError::Unplugged),
        };
        same(self)?;
        let flags = OFlags::NONBLOCK | OFlags::CLOEXEC | OFlags::NOCTTY | OFlags::NOFOLLOW;
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .custom_flags(i32::try_from(flags.bits()).unwrap_or(0))
            .open(self.dev.join(&dongle.node))
            .map_err(|e| failure(&e))?;
        // The number may have gone to another device since: what was opened must be the node that
        // sysfs describes, and that must still be the listed dongle. Nothing was written yet.
        let opened = file.metadata().map_err(|e| failure(&e))?.rdev();
        let class = self.sys.join("class/hidraw").join(&dongle.node);
        let expected = format!(
            "{}:{}",
            rustix::fs::major(opened),
            rustix::fs::minor(opened)
        );
        if text(&class, "dev").as_deref() != Some(&expected) {
            return Err(HidError::NotTheListedInterface);
        }
        same(self)?;
        Ok(Box::new(RawLink {
            file,
            report_len: dongle.report_len,
        }))
    }
}

/// An open node.
struct RawLink {
    file: File,
    report_len: usize,
}

/// What an I/O error on a node means.
pub(crate) fn failure(e: &io::Error) -> HidError {
    match e.raw_os_error().map(Errno::from_raw_os_error) {
        Some(Errno::ACCESS | Errno::PERM) => HidError::PermissionDenied,
        Some(Errno::NODEV | Errno::NXIO | Errno::NOENT | Errno::IO | Errno::SHUTDOWN) => {
            HidError::Unplugged
        }
        // The kind and number only: a path could name the device.
        Some(errno) => HidError::Os(format!("{} ({})", e.kind(), errno.raw_os_error())),
        None => HidError::Os(e.kind().to_string()),
    }
}

impl HidLink for RawLink {
    fn write(&mut self, frame: &Frame) -> Result<(), HidError> {
        let bytes = frame
            .padded(self.report_len)
            .ok_or(HidError::NotTheListedInterface)?;
        write_report(&mut self.file, &bytes)
    }

    fn read(&mut self, limit: Duration) -> Result<Option<Vec<u8>>, HidError> {
        next_report(&mut self.file, limit)
    }

    fn set_feature(&mut self, frame: &Frame) -> Result<(), HidError> {
        let bytes = frame
            .padded(self.report_len)
            .ok_or(HidError::NotTheListedInterface)?;
        dc_transport_linux::set_feature(&self.file, &bytes).map_err(|e| failure(&e))?;
        Ok(())
    }

    fn feature_report(&mut self, report: u8, after: Duration) -> Result<Option<Vec<u8>>, HidError> {
        std::thread::sleep(after);
        let mut buffer = vec![0u8; self.report_len.saturating_add(1).min(MAX_REPORT)];
        if let Some(id) = buffer.first_mut() {
            *id = report;
        }
        let got =
            dc_transport_linux::get_feature(&self.file, &mut buffer).map_err(|e| failure(&e))?;
        buffer.truncate(got);
        Ok(Some(buffer))
    }

    fn input_report(&mut self, report: u8, after: Duration) -> Result<Option<Vec<u8>>, HidError> {
        std::thread::sleep(after);
        // As long as the report we send: a device that is read this way declares both alike.
        let length = self.report_len.saturating_add(1);
        let mut buffer = vec![0u8; length.min(MAX_REPORT)];
        if let Some(id) = buffer.first_mut() {
            *id = report;
        }
        let got =
            dc_transport_linux::get_input(&self.file, &mut buffer).map_err(|e| failure(&e))?;
        buffer.truncate(got);
        Ok(Some(buffer))
    }
}

/// Writes one output report, which starts with its number.
pub(crate) fn write_report(file: &mut File, bytes: &[u8]) -> Result<(), HidError> {
    match file.write(bytes) {
        Ok(n) if n == bytes.len() => Ok(()),
        Ok(n) => Err(HidError::Os(format!(
            "only {n} of {} bytes were written",
            bytes.len()
        ))),
        Err(e) => Err(failure(&e)),
    }
}

/// The next input report, waiting at most `limit`.
pub(crate) fn next_report(file: &mut File, limit: Duration) -> Result<Option<Vec<u8>>, HidError> {
    let until = Instant::now().checked_add(limit);
    let mut buffer = vec![0u8; MAX_REPORT];
    loop {
        let left = until.map_or(limit, |u| u.saturating_duration_since(Instant::now()));
        let timeout = Timespec::try_from(left).map_err(|e| HidError::Os(e.to_string()))?;
        let mut fds = [PollFd::new(&*file, PollFlags::IN)];
        match poll(&mut fds, Some(&timeout)) {
            Ok(0) => return Ok(None),
            Ok(_) => {}
            Err(Errno::INTR) => continue,
            Err(e) => return Err(failure(&e.into())),
        }
        match file.read(&mut buffer) {
            // hidraw never ends a file; an unplugged one answers with an error.
            Ok(0) => return Err(HidError::Unplugged),
            Ok(n) => {
                buffer.truncate(n);
                return Ok(Some(buffer));
            }
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
                ) => {}
            Err(e) => return Err(failure(&e)),
        }
    }
}

#[cfg(test)]
mod tests;
