//! The mice of this computer: found in `sysfs`, opened through `hidraw`.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read as _, Write as _};
use std::os::unix::fs::{FileTypeExt as _, MetadataExt as _, OpenOptionsExt as _};
use std::path::{Path, PathBuf};
use std::time::Duration;

use dc_protocol::headsets::descriptor::{self, Descriptor, OutputReport};
use dc_protocol::input::Channel;
use rustix::fs::OFlags;
use rustix::io::Errno;

use crate::exchange::{Door, Node};
use crate::makers::{self, Mouse, OWN_PAGES};
use crate::serve::readable;
use crate::wire::{Hello, Refusal};

/// The bus number of USB in `HID_ID`.
const USB: &str = "0003";
/// The mice on USB.
pub struct Usb {
    sys: PathBuf,
    dev: PathBuf,
}

impl Usb {
    /// Those of this computer.
    #[must_use]
    pub fn system() -> Self {
        Self::at("/sys", "/dev")
    }

    /// Those of these directories, for tests.
    pub fn at(sys: impl Into<PathBuf>, dev: impl Into<PathBuf>) -> Self {
        let (sys, dev) = (sys.into(), dev.into());
        Self { sys, dev }
    }

    /// The node of the mouse that `hello` means, by its name in the kernel's own list. Nothing of what the caller said is
    /// in a path.
    fn find(&self, hello: &Hello) -> Result<String, Refusal> {
        let mouse = makers::mouse(hello.ids).ok_or(Refusal::NotListed)?;
        let list = fs::read_dir(self.sys.join("class/hidraw")).map_err(|_| Refusal::Unplugged)?;
        let nodes = list
            .flatten()
            .filter_map(|e| e.file_name().into_string().ok());
        let mut there = false;
        let mut found = Vec::new();
        for node in nodes.filter(|n| is_node(n)) {
            match self.look(&node, hello, mouse) {
                Some(true) => found.push(node),
                Some(false) => there = true,
                None => {}
            }
        }
        match (found.pop(), found.is_empty(), there) {
            (Some(node), true, _) => Ok(node),
            // Two that look alike: neither is taken.
            (Some(_), false, _) | (None, _, true) => Err(Refusal::NotListed),
            (None, _, false) => Err(Refusal::Unplugged),
        }
    }

    /// Whether this node is the interface of `mouse` that may be opened. `None` when it is of another device.
    fn look(&self, node: &str, hello: &Hello, mouse: Mouse) -> Option<bool> {
        let hid = fs::canonicalize(self.class(node).join("device")).ok()?;
        let interface = hid.parent()?;
        let port = interface.parent()?.file_name()?;
        let uevent = fs::read_to_string(hid.join("uevent")).ok()?;
        let same = usb_ids(&uevent) == Some(hello.ids) && port.to_str() == Some(hello.port());
        same.then_some(())?;
        let number = text(interface, "bInterfaceNumber")?;
        let number = u8::from_str_radix(&number, 16).ok()?;
        let descriptor = fs::read(hid.join("report_descriptor")).ok()?;
        let descriptor = descriptor::parse(&descriptor);
        Some(mouse.model.is_on(number) && descriptor.is_some_and(|d| is_the_listed_one(mouse, &d)))
    }

    fn class(&self, node: &str) -> PathBuf {
        self.sys.join("class/hidraw").join(node)
    }
}

/// Whether an interface has the settings of `mouse`, beside them only what is known to be on such a mouse, and in the reports
/// with the settings, in, out and feature, nothing but the maker's own: no key, no media or system key, no movement.
fn is_the_listed_one(mouse: Mouse, d: &Descriptor) -> bool {
    let has = |all: &[OutputReport], (number, length): (u8, usize)| {
        all.iter().any(|o| (o.id, o.len()) == (number, length))
    };
    let reports = match mouse.model.channel {
        Channel::Interrupt { reports, .. } => reports.iter().all(|r| has(&d.outputs, *r)),
        Channel::Numbered(reports) => reports.iter().all(|r| has(&d.features, *r)),
        Channel::Feature(length) => has(&d.features, (0, length)),
        // The answer is an input report of the same number and length.
        Channel::Fetched { report, .. } => has(&d.outputs, report) && has(&d.inputs, report),
        Channel::Both { .. } | Channel::Commands { .. } => false,
    };
    d.collections
        .iter()
        .any(|c| (c.page, c.usage) == mouse.model.usage)
        && d.collections.iter().all(|c| mouse.may_have(*c))
        && mouse.numbers().all(|n| d.has_only_pages_from(n, OWN_PAGES))
        && reports
}

fn is_node(name: &str) -> bool {
    let number = name.strip_prefix("hidraw").unwrap_or_default();
    !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit())
}

/// The vendor and product id in a HID device's `uevent`, when it is on USB.
fn usb_ids(uevent: &str) -> Option<(u16, u16)> {
    let id = uevent.lines().find_map(|l| l.strip_prefix("HID_ID="))?;
    let mut parts = id.trim().split(':');
    (parts.next()? == USB).then_some(())?;
    let mut number = || u16::try_from(u32::from_str_radix(parts.next()?, 16).ok()?).ok();
    Some((number()?, number()?))
}

fn text(dir: &Path, name: &str) -> Option<String> {
    let text = fs::read_to_string(dir.join(name)).ok()?;
    Some(text.trim().to_owned())
}

/// Our word for an error of the system. Its own text goes nowhere.
fn refusal(error: &io::Error) -> Refusal {
    let gone = [Errno::NODEV, Errno::NXIO, Errno::NOENT, Errno::IO];
    let is = |e: &Errno| Some(e.raw_os_error()) == error.raw_os_error();
    if gone.iter().any(is) {
        Refusal::Unplugged
    } else {
        Refusal::Failed
    }
}

impl Door for Usb {
    fn check(&self, hello: &Hello) -> Result<(), Refusal> {
        self.find(hello).map(|_| ())
    }

    fn open(&self, hello: &Hello) -> Result<Box<dyn Node>, Refusal> {
        let node = self.find(hello)?;
        let flags = OFlags::NONBLOCK | OFlags::CLOEXEC | OFlags::NOCTTY | OFlags::NOFOLLOW;
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .custom_flags(i32::try_from(flags.bits()).unwrap_or(0))
            .open(self.dev.join(&node))
            .map_err(|e| refusal(&e))?;
        // Its number may have gone to another device since: what was opened must be a device with the two numbers, of `hidraw`
        // and of this node, that sysfs has for it, and that must still be the mouse. Nothing was sent or read yet.
        let opened = file.metadata().map_err(|e| refusal(&e))?;
        let number = opened.rdev();
        let number = format!(
            "{}:{}",
            rustix::fs::major(number),
            rustix::fs::minor(number)
        );
        let described = text(&self.class(&node), "dev") == Some(number);
        if !opened.file_type().is_char_device() || !described || self.find(hello)? != node {
            return Err(Refusal::NotListed);
        }
        Ok(Box::new(Hidraw(file)))
    }
}

struct Hidraw(File);

impl Node for Hidraw {
    fn set_feature(&mut self, report: &[u8]) -> Result<(), Refusal> {
        match dc_transport_linux::set_feature(&self.0, report) {
            Ok(n) if n == report.len() => Ok(()),
            Ok(_) => Err(Refusal::Failed),
            Err(e) => Err(refusal(&e)),
        }
    }

    fn get_feature(&mut self, report: &mut [u8]) -> Result<usize, Refusal> {
        dc_transport_linux::get_feature(&self.0, report).map_err(|e| refusal(&e))
    }

    fn get_input(&mut self, report: &mut [u8]) -> Result<usize, Refusal> {
        dc_transport_linux::get_input(&self.0, report).map_err(|e| refusal(&e))
    }

    fn send(&mut self, report: &[u8]) -> Result<(), Refusal> {
        match self.0.write(report) {
            Ok(n) if n == report.len() => Ok(()),
            Ok(_) => Err(Refusal::Failed),
            Err(e) => Err(refusal(&e)),
        }
    }

    fn next(&mut self, into: &mut [u8], limit: Duration) -> Result<Option<usize>, Refusal> {
        if !readable(&self.0, limit).ok_or(Refusal::Failed)? {
            return Ok(None);
        }
        match self.0.read(into) {
            Ok(n) => Ok(Some(n)),
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => Ok(Some(0)),
            Err(e) => Err(refusal(&e)),
        }
    }
}

#[cfg(test)]
mod tests;
