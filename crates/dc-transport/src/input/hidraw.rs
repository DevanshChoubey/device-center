//! Linux: mice and keyboards on USB through `hidraw` and `sysfs`; those on Bluetooth are in the `bluetooth` module.
//!
//! As for the headsets (`crate::hid`), everything is read from `sysfs`, which needs no permission, before a node
//! is opened, and a node that is not the listed interface of a listed device is never opened. The node is opened
//! for its feature reports, or for the input reports of a collection of the maker's own: what is typed or moved is
//! never read.

use std::fs::{self, File, OpenOptions};
use std::io;
use std::os::unix::fs::{MetadataExt as _, OpenOptionsExt as _};
use std::path::{Path, PathBuf};
use std::time::Duration;

use dc_protocol::headsets::descriptor;
use dc_protocol::input::{
    Channel, Family, Frame, Model, Plug, ReportKind, find, logitech, recognise, through_helper,
};
use rustix::fs::OFlags;

use super::bluetooth::BluetoothInput;
use super::fetch::fetched;
use super::helper::Helper;
use super::listed::{answer_with_number, is_the_listed_one, keys_come_along, layout};
use super::listing::{batteries, hid_name, slot_of, uevent, unique};
use super::unread::only_ours;
use super::{HidError, InputBus, InputLink, Interface, SystemDevice};
use crate::hid::hidraw::{failure, identity, names, next_report, text, usb_ids, write_report};

/// The mice and keyboards of a Linux system.
#[derive(Debug)]
pub struct HidrawInput {
    sys: PathBuf,
    dev: PathBuf,
    /// Opens the mice whose settings come with their keys.
    helper: Helper,
}

impl HidrawInput {
    /// Those of this computer.
    #[must_use]
    pub fn system() -> Self {
        Self {
            helper: Helper::installed(),
            ..Self::at("/sys", "/dev")
        }
    }

    /// Those of the `sysfs` and device directories given (for tests). They have no helper program, also where this computer has
    /// one.
    pub fn at(sys: impl Into<PathBuf>, dev: impl Into<PathBuf>) -> Self {
        Self {
            sys: sys.into(),
            dev: dev.into(),
            helper: Helper::started_by(std::sync::Arc::new(|| Err(HidError::PermissionDenied))),
        }
    }

    /// With another helper program, for tests.
    #[cfg(test)]
    fn with_helper(mut self, start: super::helper::Start) -> Self {
        self.helper = Helper::started_by(start);
        self
    }

    /// The name of the USB port that the device behind a node is at.
    fn port(&self, node: &str) -> Option<String> {
        let class = self.sys.join("class/hidraw").join(node);
        let hid = fs::canonicalize(class.join("device")).ok()?;
        let usb = hid.parent()?.parent()?;
        usb.file_name()?.to_str().map(str::to_owned)
    }

    /// The device behind a node, if it is the listed interface of a listed one.
    fn inspect(&self, node: &str) -> Option<Interface> {
        let class = self.sys.join("class/hidraw").join(node);
        let hid = fs::canonicalize(class.join("device")).ok()?;
        let uevent = uevent(&hid)?;
        let (vendor, product) = usb_ids(&uevent)?;
        let interface = hid.parent()?;
        let number = u8::from_str_radix(&text(interface, "bInterfaceNumber")?, 16).ok()?;
        let descriptor = descriptor::parse(&fs::read(hid.join("report_descriptor")).ok()?)?;
        // A listed device is only what the list says, whatever its descriptor looks like.
        let (model, name) = match find(vendor, product) {
            // Its id on Bluetooth is not one it has on USB.
            Some(model) if model.plug == Plug::Bluetooth => return None,
            Some(model) if model.is_on(number) => (model, None),
            Some(_) => return None,
            None => (
                recognise((vendor, product), &descriptor)?,
                hid_name(&uevent),
            ),
        };
        // Such a receiver has what is typed arrive on this interface: it is not opened.
        if model.family == Family::Logitech
            && logitech::sends_typed_input(product)
            && driver_of(&hid).as_deref() == Some(SPLITS)
        {
            return None;
        }
        if !is_the_listed_one(model, &descriptor) {
            return None;
        }
        Some(Interface {
            model,
            ids: (vendor, product),
            name,
            identity: identity(vendor, product, interface.parent()?)?,
            node: node.to_owned(),
            layout: Some(layout(number, &descriptor)),
        })
    }
}

/// The driver of the HID device `hid`.
fn driver_of(hid: &Path) -> Option<String> {
    let driver = fs::read_link(hid.join("driver")).ok()?;
    driver.file_name()?.to_str().map(str::to_owned)
}

const SPLITS: &str = "logitech-djreceiver";

/// Whether the kernel's Logitech drivers see to the batteries of the HID device `hid` of the USB device `usb`: a
/// receiver that `logitech-djreceiver` splits into one device per slot, or a device with a battery entry.
fn kernel_reads_battery(hid: &Path, usb: &Path) -> bool {
    driver_of(hid).as_deref() == Some(SPLITS)
        || names(usb).iter().any(|interface| {
            let interface = usb.join(interface);
            names(&interface)
                .iter()
                .any(|device| !names(&interface.join(device).join("power_supply")).is_empty())
        })
}

/// The HID devices on every interface of the USB device `usb`.
fn hid_devices(usb: &Path) -> Vec<PathBuf> {
    let below = |dir: PathBuf| names(&dir).into_iter().map(move |name| dir.join(name));
    let interfaces = below(usb.to_owned()).filter(|dir| dir.join("bInterfaceNumber").exists());
    let devices = interfaces.flat_map(below);
    devices.filter(|d| d.join("uevent").exists()).collect()
}

/// The devices the driver made below the receiver `usb`. `None` when one has no slot, or two have the same.
fn split_devices(usb: &Path) -> Option<Vec<SystemDevice>> {
    let mut found: Vec<SystemDevice> = Vec::new();
    for receiver in hid_devices(usb) {
        if driver_of(&receiver).as_deref() != Some(SPLITS) {
            continue;
        }
        for name in names(&receiver) {
            let hid = receiver.join(name);
            // Not one of the receiver's other directories.
            let Some(uevent) = uevent(&hid) else { continue };
            let Some((_, product)) = usb_ids(&uevent) else {
                continue;
            };
            let slot = slot_of(&hid, &uevent)?;
            if found.iter().any(|d| d.slot == Some(slot)) {
                return None;
            }
            let serial = unique(&uevent).unwrap_or_default();
            found.push(SystemDevice {
                slot: Some(slot),
                identity: format!("{product:04x} serial {serial}").into_bytes(),
                batteries: batteries(&hid, None),
            });
        }
    }
    Some(found)
}

impl InputBus for HidrawInput {
    fn interfaces(&self) -> Result<Vec<Interface>, HidError> {
        let class = self.sys.join("class/hidraw");
        match fs::read_dir(&class) {
            Ok(_) => {}
            // No HID device at all, or a kernel without hidraw.
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(HidError::Os(e.kind().to_string())),
        }
        let mut found: Vec<Interface> = names(&class)
            .iter()
            .filter_map(|node| self.inspect(node))
            .collect();
        found.extend(BluetoothInput::at(&self.sys).interfaces());
        found.sort_by(|a, b| a.identity.cmp(&b.identity));
        Ok(found)
    }

    fn system_has_battery(&self, interface: &Interface) -> bool {
        // Ours says whether it charges, and goes with the settings; the system's entry is known by its address.
        if interface.model.plug == Plug::Bluetooth {
            return false;
        }
        let class = self.sys.join("class/hidraw").join(&interface.node);
        let Ok(hid) = fs::canonicalize(class.join("device")) else {
            return false;
        };
        let usb = hid.parent().and_then(Path::parent);
        // A mouse that only the helper program opens is not asked for what the kernel knows (`hid-kysona`, `hid-pulsar`).
        let kernels = interface.model.family == Family::Logitech || through_helper(interface.model);
        kernels && usb.is_some_and(|usb| kernel_reads_battery(&hid, usb))
    }

    fn system_devices(&self, interface: &Interface) -> Option<Vec<SystemDevice>> {
        if interface.model.plug == Plug::Bluetooth {
            let device = BluetoothInput::at(&self.sys).system_device(interface)?;
            return Some(vec![device]);
        }
        let class = self.sys.join("class/hidraw").join(&interface.node);
        let hid = fs::canonicalize(class.join("device")).ok()?;
        let usb = hid.parent()?.parent()?;
        // An ATK receiver carries one mouse, and newer kernels read its battery (`hid-kysona`, `hid-pulsar`).
        let one = interface.model.family == Family::Atk;
        match interface.model.plug {
            // Answered above.
            Plug::Bluetooth => None,
            Plug::Cable | Plug::Receiver if one || interface.model.plug == Plug::Cable => {
                let all = hid_devices(usb);
                let entries: Vec<_> = all.iter().flat_map(|hid| batteries(hid, None)).collect();
                (!entries.is_empty()).then(|| {
                    vec![SystemDevice {
                        slot: None,
                        identity: interface.identity.clone(),
                        batteries: entries,
                    }]
                })
            }
            // Of another receiver the system does not say how many devices it carries.
            Plug::Cable | Plug::Receiver => (driver_of(&hid).as_deref() == Some(SPLITS))
                .then(|| split_devices(usb))
                .flatten(),
        }
    }

    fn may_open(&self, interface: &Interface) -> Result<(), HidError> {
        if dc_protocol::input::corsair::ironclaw::is_wired(interface.model) {
            return Err(HidError::PermissionDenied);
        }
        let both = rustix::fs::Access::READ_OK | rustix::fs::Access::WRITE_OK;
        // Nobody else's either: a sandbox does not show the node at all.
        rustix::fs::access(self.dev.join(&interface.node), both)
            .map_err(|_| HidError::PermissionDenied)
    }

    fn open(&self, interface: &Interface) -> Result<Box<dyn InputLink>, HidError> {
        self.open_as(interface, interface.model)
    }

    fn open_screen(&self, interface: &Interface) -> Result<Box<dyn InputLink>, HidError> {
        self.open_as(interface, super::for_screen(interface)?)
    }
}

impl HidrawInput {
    fn open_as(
        &self,
        interface: &Interface,
        model: &'static Model,
    ) -> Result<Box<dyn InputLink>, HidError> {
        if dc_protocol::input::corsair::ironclaw::is_wired(interface.model) {
            return Err(HidError::PermissionDenied);
        }
        if interface.model.plug == Plug::Bluetooth {
            return BluetoothInput::at(&self.sys).open(interface);
        }
        let class = self.sys.join("class/hidraw").join(&interface.node);
        let same = |bus: &Self| match bus.inspect(&interface.node) {
            Some(now) if now == *interface && model != interface.model => {
                let descriptor = fs::read(class.join("device/report_descriptor")).ok();
                super::listed::check_screen(model, descriptor.as_deref())
            }
            Some(now) if now == *interface => Ok(()),
            Some(_) => Err(HidError::NotTheListedInterface),
            None => Err(HidError::Unplugged),
        };
        same(self)?;
        // It hands over everything the interface sends, also the keys: only the helper program opens it.
        if through_helper(interface.model) {
            let port = self.port(&interface.node).ok_or(HidError::Unplugged)?;
            return self.helper.open(interface.ids, &port);
        }
        if keys_come_along(interface) {
            return Err(HidError::PermissionDenied);
        }
        let flags = OFlags::NONBLOCK | OFlags::CLOEXEC | OFlags::NOCTTY | OFlags::NOFOLLOW;
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .custom_flags(i32::try_from(flags.bits()).unwrap_or(0))
            .open(self.dev.join(&interface.node))
            .map_err(|e| {
                // It is plugged in, and this program cannot see its node: a sandbox, such as a Flatpak's.
                if e.kind() == io::ErrorKind::NotFound && same(self).is_ok() {
                    HidError::PermissionDenied
                } else {
                    failure(&e)
                }
            })?;
        // The number may have gone to another device since: what was opened must be the node that sysfs describes,
        // and that must still be the listed device. Nothing was sent yet.
        let opened = file.metadata().map_err(|e| failure(&e))?.rdev();
        let expected = format!(
            "{}:{}",
            rustix::fs::major(opened),
            rustix::fs::minor(opened)
        );
        if text(&class, "dev").as_deref() != Some(&expected) {
            return Err(HidError::NotTheListedInterface);
        }
        same(self)?;
        let hid = fs::canonicalize(class.join("device")).ok();
        let usb = hid.as_deref().and_then(|hid| hid.parent()?.parent());
        let version = usb.and_then(|usb| text(usb, "bcdDevice"));
        Ok(Box::new(Node {
            file,
            firmware: version.and_then(|v| u16::from_str_radix(&v, 16).ok()),
            model,
            channel: model.channel,
            asked: 0,
        }))
    }
}

/// An open node.
struct Node {
    file: File,
    /// See [`InputLink::firmware`].
    firmware: Option<u16>,
    model: &'static Model,
    channel: Channel,
    /// The number of the feature report that was last sent, for a channel that numbers them.
    asked: u8,
}

/// The most input reports that are dropped before a question: a device that never stops must not hold us there.
const DROPPED: usize = 64;

// Linux v6.12 drivers/hid/usbhid/hid-core.c, usbhid_set_raw_report L844-L875. For report ID 0
// the kernel omits that byte on USB, then includes it again in the successful ioctl byte count.
fn send_plain_feature(
    model: &Model,
    bytes: &[u8],
    send: impl FnOnce(&[u8]) -> io::Result<usize>,
) -> Result<(), HidError> {
    let mut report = vec![0];
    report.extend_from_slice(bytes);
    let written = send(&report).map_err(|e| failure(&e))?;
    if dc_protocol::input::unread::is_screen_link(model) && written != report.len() {
        return Err(HidError::Os(format!(
            "only {written} of {} bytes were written",
            report.len()
        )));
    }
    Ok(())
}

impl InputLink for Node {
    fn firmware(&self) -> Option<u16> {
        self.firmware
    }

    fn listen(&mut self, wait: Duration) -> Result<Vec<u8>, HidError> {
        let Channel::Interrupt { .. } = self.channel else {
            return Err(HidError::NotTheListedInterface);
        };
        Ok(next_report(&mut self.file, wait)?.unwrap_or_default())
    }

    fn send(&mut self, frame: &Frame) -> Result<(), HidError> {
        if !dc_protocol::input::unread::fits_screen_link(self.model, self.firmware(), frame) {
            return Err(HidError::NotTheListedInterface);
        }
        let bytes = super::report_for(frame, self.model)?;
        let kind = self.channel.kind_of(bytes);
        match kind.ok_or(HidError::NotTheListedInterface)? {
            ReportKind::Feature
                if matches!(
                    self.channel,
                    Channel::Numbered(_) | Channel::Commands { .. }
                ) =>
            {
                self.asked = bytes.first().copied().unwrap_or(0);
                dc_transport_linux::set_feature(&self.file, bytes).map_err(|e| failure(&e))?;
                Ok(())
            }
            ReportKind::Feature => send_plain_feature(self.model, bytes, |report| {
                dc_transport_linux::set_feature(&self.file, report)
            }),
            // Releasing the screen is not a question. Do not read even to discard old answers.
            ReportKind::Output if dc_protocol::input::unread::is_screen_link(self.model) => {
                write_report(&mut self.file, bytes)
            }
            // What came before is looked at: it can say that somebody else reads the device, and then nothing is sent.
            ReportKind::Output
                if matches!(
                    self.channel,
                    Channel::Commands { .. } | Channel::Fetched { .. }
                ) =>
            {
                write_report(&mut self.file, bytes)
            }
            ReportKind::Output => {
                // What came before the question answers somebody else.
                for _ in 0..DROPPED {
                    if next_report(&mut self.file, Duration::ZERO)?.is_none() {
                        break;
                    }
                }
                write_report(&mut self.file, bytes)
            }
        }
    }

    fn fetch(&mut self) -> Result<Vec<u8>, HidError> {
        if dc_protocol::input::unread::is_screen_link(self.model) {
            return Err(HidError::NotTheListedInterface);
        }
        match self.channel {
            Channel::Feature(length)
            | Channel::Both {
                feature: length, ..
            } => {
                let mut report = vec![0; length.saturating_add(1)];
                let got = dc_transport_linux::get_feature(&self.file, &mut report)
                    .map_err(|e| failure(&e))?;
                report.truncate(got);
                Ok(report.split_off(report.len().min(1)))
            }
            Channel::Numbered(reports) => {
                let longest = reports.iter().map(|r| r.1).max().unwrap_or(0);
                let mut report = vec![0; longest.saturating_add(1)];
                if let Some(first) = report.first_mut() {
                    *first = self.asked;
                }
                let got = dc_transport_linux::get_feature(&self.file, &mut report)
                    .map_err(|e| failure(&e))?;
                report.truncate(got);
                Ok(report)
            }
            Channel::Fetched { report, how } => fetched(report, how, |buffer| {
                dc_transport_linux::get_input(&self.file, buffer).map_err(|e| failure(&e))
            }),
            Channel::Interrupt { reports, limit } | Channel::Commands { reports, limit, .. } => {
                let file = &mut self.file;
                let next = |left| Ok(next_report(file, left)?.into_iter().collect());
                let came = only_ours(self.model, limit, next)?.pop();
                Ok(answer_with_number(reports, came))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::symlink;

    use dc_mouse_helper::wire::{Hello, Refusal};

    use super::*;

    #[test]
    fn screen_writes_need_the_full_count_including_the_zero_id() {
        use dc_protocol::input::unread::{screen, screen_model};
        for (product, total) in [(0x1628, 645usize), (0x1640, 643)] {
            let model = find(0x1038, product).unwrap();
            let link = screen_model(model).unwrap();
            let frame = screen(model, Some(0x0416), Some(&[0xA5; 640])).unwrap();
            let send = |count| {
                send_plain_feature(link, frame.bytes(), |report| {
                    assert_eq!(report.len(), total);
                    assert_eq!(report[0], 0);
                    assert_eq!(&report[1..], frame.bytes());
                    Ok(count)
                })
            };
            assert!(matches!(send(0), Err(HidError::Os(_))));
            assert!(matches!(send(frame.bytes().len()), Err(HidError::Os(_))));
            assert_eq!(send(total), Ok(()));
        }
    }

    /// `Usage Page (1), Usage (2), Collection, Usage Page (FF00), Usage (2), 8 bits, 90 times, Feature, End`.
    const MOUSE: &[u8] = &[
        0x05, 0x01, 0x09, 0x02, 0xA1, 0x01, 0x06, 0x00, 0xFF, 0x09, 0x02, 0x15, 0x00, 0x25, 0x01,
        0x75, 0x08, 0x95, 0x5A, 0xB1, 0x01, 0xC0,
    ];

    /// A `sysfs` with one node per `(interface, descriptor)` of a Basilisk V3 Pro receiver.
    fn sysfs(interfaces: &[(u8, &[u8])]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let usb = dir.path().join("devices/usb1/1-4");
        fs::create_dir_all(dir.path().join("class/hidraw")).unwrap();
        for (node, (interface, descriptor)) in interfaces.iter().enumerate() {
            let hid = usb.join(format!("1-4:1.{interface}/0003:1532:00AB.{node}"));
            fs::create_dir_all(&hid).unwrap();
            fs::write(hid.join("uevent"), "HID_ID=0003:00001532:000000AB\n").unwrap();
            fs::write(hid.join("report_descriptor"), descriptor).unwrap();
            let number = format!("{interface:02x}\n");
            fs::write(hid.parent().unwrap().join("bInterfaceNumber"), number).unwrap();
            let class = dir.path().join(format!("class/hidraw/hidraw{node}"));
            fs::create_dir_all(&class).unwrap();
            symlink(&hid, class.join("device")).unwrap();
        }
        dir
    }

    // A Flatpak shows the system's devices and keeps their nodes away.
    #[test]
    fn a_device_without_a_node_is_not_one_that_was_unplugged() {
        let dir = sysfs(&[(0, MOUSE)]);
        let bus = HidrawInput::at(dir.path(), dir.path().join("nowhere"));
        let found = bus.interfaces().unwrap();
        assert_eq!(bus.open(&found[0]).err(), Some(HidError::PermissionDenied));
        fs::remove_dir_all(dir.path().join("class/hidraw/hidraw0")).unwrap();
        assert_eq!(bus.open(&found[0]).err(), Some(HidError::Unplugged));
    }

    #[test]
    fn only_the_listed_interface_with_the_listed_report_is_found() {
        let shorter: Vec<u8> = MOUSE
            .iter()
            .map(|b| if *b == 0x5A { 0x20 } else { *b })
            .collect();
        let dir = sysfs(&[(1, MOUSE), (0, MOUSE), (2, MOUSE)]);
        let found = HidrawInput::at(dir.path(), "/nowhere")
            .interfaces()
            .unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].node, "hidraw1");
        assert_eq!(found[0].model.name, "Basilisk V3 Pro");
        let dir = sysfs(&[(0, &shorter)]);
        let bus = HidrawInput::at(dir.path(), "/nowhere");
        assert_eq!(bus.interfaces(), Ok(Vec::new()));
    }

    #[test]
    fn a_node_that_is_another_device_now_is_not_used() {
        let dir = sysfs(&[(0, MOUSE)]);
        // The node "is there", and is not the one sysfs describes.
        fs::write(dir.path().join("class/hidraw/hidraw0/dev"), "240:0\n").unwrap();
        fs::write(dir.path().join("hidraw0"), "").unwrap();
        let bus = HidrawInput::at(dir.path(), dir.path());
        let interface = bus.interfaces().unwrap().remove(0);
        assert_eq!(
            bus.open(&interface).err(),
            Some(HidError::NotTheListedInterface)
        );
    }

    /// `Usage Page (FF00), Usage (1), Collection, Report ID (10), 6 bytes out, Report ID (11), 19 bytes out, End`.
    const HIDPP: &[u8] = &[
        0x06, 0x00, 0xFF, 0x09, 0x01, 0xA1, 0x01, 0x75, 0x08, 0x85, 0x10, 0x95, 0x06, 0x09, 0x01,
        0x91, 0x00, 0x85, 0x11, 0x95, 0x13, 0x09, 0x02, 0x91, 0x00, 0xC0,
    ];

    /// A `sysfs` with interface 2 of a Logitech USB device, and its HID directory.
    fn logitech(product: u16) -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let interface = dir.path().join("devices/usb1/1-4/1-4:1.2");
        let hid = interface.join(format!("0003:046D:{product:04X}.0001"));
        fs::create_dir_all(&hid).unwrap();
        let id = format!("HID_ID=0003:0000046D:0000{product:04X}\n");
        fs::write(hid.join("uevent"), id).unwrap();
        fs::write(hid.join("report_descriptor"), HIDPP).unwrap();
        fs::write(interface.join("bInterfaceNumber"), "02\n").unwrap();
        let class = dir.path().join("class/hidraw/hidraw0");
        fs::create_dir_all(&class).unwrap();
        symlink(&hid, class.join("device")).unwrap();
        (dir, hid)
    }

    /// Interface 2 of an MCHOSE device: `FF01:0001` with the feature reports 11 (20 bytes) and 12 (64), as a K7 Ultra has it.
    const MCHOSE: &[u8] = &[
        0x06, 0x01, 0xFF, 0x09, 0x01, 0xA1, 0x01, 0x75, 0x08, 0x85, 0x11, 0x95, 0x14, 0x09, 0x02,
        0xB1, 0x02, 0x85, 0x12, 0x95, 0x40, 0x09, 0x03, 0xB1, 0x02, 0xC0,
    ];

    fn mchose(product: u16, descriptor: &[u8]) -> tempfile::TempDir {
        let (dir, hid) = logitech(0xC082);
        let id = format!("HID_ID=0003:00003837:0000{product:04X}\n");
        fs::write(hid.join("uevent"), id).unwrap();
        fs::write(hid.join("report_descriptor"), descriptor).unwrap();
        fs::write(dir.path().join("hidraw0"), "").unwrap();
        dir
    }

    // An A7 V2 Ultra by cable: no source shows its interface. It is found, so that a report can.
    #[test]
    fn a_mouse_with_keys_beside_its_settings_is_found_and_never_opened() {
        // An A7e: 64 bytes in and out without a number, which the helper program does not speak.
        let a7e = [
            0x06, 0x01, 0xFF, 0x09, 0x10, 0xA1, 0x01, 0x75, 0x08, 0x95, 0x40, 0x09, 0x02, 0x81,
            0x02, 0x09, 0x03, 0x91, 0x02, 0xC0,
        ];
        let keys = [0x05, 0x01, 0x09, 0x06, 0xA1, 0x01, 0xC0];
        let dir = mchose(0x4012, &[&keys[..], &a7e].concat());
        let bus = HidrawInput::at(dir.path(), dir.path());
        let found = bus.interfaces().unwrap().remove(0);
        let layout = found.layout.clone().unwrap();
        let collections = vec![(1, 6), (0xFF01, 0x10)];
        assert_eq!((layout.number, layout.collections), (2, collections));
        assert_eq!(bus.open(&found).err(), Some(HidError::PermissionDenied));
        // Without keys it is opened, if this person has access; the node here is a plain file.
        let dir = mchose(0x4012, &a7e);
        let bus = HidrawInput::at(dir.path(), dir.path());
        let found = bus.interfaces().unwrap().remove(0);
        assert_eq!(
            bus.open(&found).err(),
            Some(HidError::NotTheListedInterface)
        );
        // A V3 mouse and an A7 V2 are asked by the helper program, which is not there: with keys or without, no node is
        // opened here.
        let v3 = [
            0x06, 0x01, 0xFF, 0x09, 0x01, 0xA1, 0x01, 0x85, 0x4D, 0x75, 0x08, 0x95, 0x3F, 0x09,
            0x02, 0x81, 0x02, 0x09, 0x03, 0x91, 0x02, 0xC0,
        ];
        for (product, descriptor) in [(0x1018, &v3[..]), (0x4019, MCHOSE)] {
            let dir = mchose(product, descriptor);
            let bus = HidrawInput::at(dir.path(), dir.path())
                .with_helper(std::sync::Arc::new(|| Err(HidError::PermissionDenied)));
            let found = bus.interfaces().unwrap().remove(0);
            assert_eq!(bus.open(&found).err(), Some(HidError::PermissionDenied));
        }
        // The receiver of a K7 Ultra is known to have none: with them it is another device.
        let dir = mchose(0x1001, &[&keys[..], MCHOSE].concat());
        let bus = HidrawInput::at(dir.path(), dir.path());
        assert_eq!(bus.interfaces().unwrap(), []);
    }

    /// The settings of a Wooting 60HE+: `FF55:0001`, output reports 1 to 6 and a feature report 1 of 7 bytes. derived-doc:
    /// eng1n88r/wooting 7d4c6ad0, `docs/protocol.md`, "Interfaces".
    fn wooting() -> Vec<u8> {
        let mut out = vec![0x06, 0x55, 0xFF, 0x09, 0x01, 0xA1, 0x01, 0x75, 0x08];
        for (number, length) in [
            (1, 32_u16),
            (2, 62),
            (3, 254),
            (4, 510),
            (5, 1022),
            (6, 2046),
        ] {
            let [low, high] = length.to_le_bytes();
            out.extend([0x85, number, 0x96, low, high, 0x09, 0x01, 0x91, 0x02]);
        }
        out.extend([0x85, 1, 0x95, 7, 0x09, 0x02, 0xB1, 0x02, 0xC0]);
        out
    }

    fn of_wooting(descriptor: &[u8]) -> tempfile::TempDir {
        let dir = mchose(0x1001, descriptor);
        let hid = fs::canonicalize(dir.path().join("class/hidraw/hidraw0/device")).unwrap();
        let id = "HID_ID=0003:000031E3:00001320\n";
        fs::write(hid.join("uevent"), id).unwrap();
        dir
    }

    #[test]
    fn a_wooting_keyboard_is_found_only_without_keys_beside_its_settings() {
        let dir = of_wooting(&wooting());
        let bus = HidrawInput::at(dir.path(), dir.path());
        let found = bus.interfaces().unwrap().remove(0);
        assert_eq!(found.model.name, "60HE+");
        assert_eq!(bus.may_open(&found), Ok(()));
        // Whether it may be opened is seen without opening it.
        fs::remove_file(dir.path().join("hidraw0")).unwrap();
        assert_eq!(bus.may_open(&found), Err(HidError::PermissionDenied));
        let keys = [0x05, 0x01, 0x09, 0x06, 0xA1, 0x01, 0xC0];
        let dir = of_wooting(&[&keys[..], &wooting()].concat());
        let bus = HidrawInput::at(dir.path(), dir.path());
        assert_eq!(bus.interfaces().unwrap(), []);
    }

    // Its page is no maker's, so everything in its descriptor counts (`dc_protocol`, `input/mchose_he`).
    #[test]
    fn an_mchose_keyboard_is_found_only_on_its_interface_with_nothing_else() {
        let its = [
            0x05, 0x01, 0x09, 0x00, 0xA1, 0x01, 0x75, 0x08, 0x95, 0x40, 0x09, 0x00, 0x81, 0x02,
            0x09, 0x00, 0x91, 0x02, 0xC0,
        ];
        let found = |descriptor: &[u8], number: &str| {
            let dir = mchose(0x3024, descriptor);
            let interface = dir.path().join("devices/usb1/1-4/1-4:1.2");
            fs::write(interface.join("bInterfaceNumber"), number).unwrap();
            let bus = HidrawInput::at(dir.path(), dir.path());
            let found = bus.interfaces().unwrap();
            found.first().map(|i| (i.model.name, bus.may_open(i)))
        };
        assert_eq!(found(&its, "01\n"), Some(("Ace 68 V2 III", Ok(()))));
        assert_eq!(found(&its, "00\n"), None);
        let keys = [0x05, 0x01, 0x09, 0x06, 0xA1, 0x01, 0xC0];
        assert_eq!(found(&[&its[..], &keys].concat(), "01\n"), None);
    }

    #[test]
    fn the_version_of_the_usb_device_is_read_when_it_is_opened() {
        let descriptor = [
            0x06, 0xC0, 0xFF, 0x09, 0x01, 0xA1, 0x01, 0x75, 0x08, 0x95, 0x40, 0x09, 0xF0, 0x81,
            0x02, 0x09, 0xF1, 0x91, 0x02, 0xC0,
        ];
        let (dir, hid) = logitech(0xC082);
        fs::write(hid.join("uevent"), "HID_ID=0003:00001038:00001640\n").unwrap();
        fs::write(hid.join("report_descriptor"), descriptor).unwrap();
        let usb = dir.path().join("devices/usb1/1-4");
        fs::write(usb.join("1-4:1.2/bInterfaceNumber"), "01\n").unwrap();
        let node = dir.path().join("hidraw0");
        fs::write(&node, "").unwrap();
        let number = fs::metadata(&node).unwrap().rdev();
        let (major, minor) = (rustix::fs::major(number), rustix::fs::minor(number));
        let class = dir.path().join("class/hidraw/hidraw0/dev");
        fs::write(class, format!("{major}:{minor}\n")).unwrap();
        let bus = HidrawInput::at(dir.path(), dir.path());
        let found = bus.interfaces().unwrap();
        let version = || bus.open(&found[0]).unwrap().firmware();
        assert_eq!(version(), None);
        fs::write(usb.join("bcdDevice"), "0416\n").unwrap();
        assert_eq!(version(), Some(0x0416));
    }

    // It can be the answer to another program's question, and then nothing may be sent: so the conversation has to see it.
    #[test]
    fn what_comes_before_a_change_of_a_wooting_keyboard_is_not_dropped() {
        use std::io::{Read as _, Write as _};
        let (ours, mut theirs) = std::os::unix::net::UnixStream::pair().unwrap();
        ours.set_nonblocking(true).unwrap();
        let model = find(0x31E3, 0x1320).unwrap();
        let mut node = Node {
            file: File::from(std::os::fd::OwnedFd::from(ours)),
            model,
            channel: model.channel,
            firmware: None,
            asked: 0,
        };
        theirs.write_all(&[3, 0xD1, 0xDA, 0x4A]).unwrap();
        let mut change = vec![1, 0xD1, 0xDA, 0x15, 1];
        change.resize(33, 0);
        let frame = Frame::new(Family::Wooting, change.clone()).unwrap();
        node.send(&frame).unwrap();
        assert_eq!(node.fetch(), Ok(vec![3, 0xD1, 0xDA, 0x4A]));
        assert_eq!(node.fetch(), Ok(Vec::new()));
        let mut sent = vec![0; 33];
        theirs.read_exact(&mut sent).unwrap();
        assert_eq!(sent, change);
    }

    /// Whether the one interface is listed, and if so whether the system reads its battery.
    fn listed(dir: &tempfile::TempDir) -> Option<bool> {
        let bus = HidrawInput::at(dir.path(), "/nowhere");
        let found = bus.interfaces().unwrap();
        found.first().map(|i| bus.system_has_battery(i))
    }

    fn split(hid: &Path) {
        let driver = "../../bus/hid/drivers/logitech-djreceiver";
        symlink(driver, hid.join("driver")).unwrap();
    }

    // What is typed reaches a Unifying receiver's interface while the kernel splits it.
    #[test]
    fn a_unifying_receiver_the_kernel_runs_is_not_opened() {
        let (dir, hid) = logitech(0xC52B);
        assert_eq!(listed(&dir), Some(false));
        symlink("../../bus/hid/drivers/hid-generic", hid.join("driver")).unwrap();
        assert_eq!(listed(&dir), Some(false));
        fs::remove_file(hid.join("driver")).unwrap();
        split(&hid);
        assert_eq!(listed(&dir), None);
    }

    #[test]
    fn a_lightspeed_receiver_the_kernel_runs_is_listed_and_its_batteries_are_the_systems() {
        let (dir, hid) = logitech(0xC539);
        assert_eq!(listed(&dir), Some(false));
        split(&hid);
        assert_eq!(listed(&dir), Some(true));
    }

    /// `Usage Page, Usage, Collection, 8 bits, Report ID (8), n bytes out, End`; `report` is the last two.
    fn collection(page: u16, usage: u8, report: Option<u8>) -> Vec<u8> {
        let [low, high] = page.to_le_bytes();
        let mut out = vec![0x06, low, high, 0x09, usage, 0xA1, 0x01, 0x75, 0x08];
        if let Some(length) = report {
            out.extend([0x85, 0x08, 0x95, length, 0x09, usage, 0x91, 0x02]);
        }
        out.push(0xC0);
        out
    }

    /// A `sysfs` with one interface of an ATK, VXE or VGN mouse, and its HID directory.
    fn atk(ids: (u16, u16), number: u8, descriptor: &[u8]) -> (tempfile::TempDir, PathBuf) {
        let (dir, _) = logitech(0xC082);
        let usb = dir.path().join("devices/usb1/1-4");
        fs::remove_dir_all(&usb).unwrap();
        let interface = usb.join(format!("1-4:1.{number}"));
        let hid = interface.join(format!("0003:{:04X}:{:04X}.0001", ids.0, ids.1));
        fs::create_dir_all(&hid).unwrap();
        let id = format!("HID_ID=0003:{:08X}:{:08X}\n", ids.0, ids.1);
        fs::write(hid.join("uevent"), id).unwrap();
        fs::write(hid.join("report_descriptor"), descriptor).unwrap();
        fs::write(
            interface.join("bInterfaceNumber"),
            format!("{number:02x}\n"),
        )
        .unwrap();
        let class = dir.path().join("class/hidraw/hidraw0/device");
        fs::remove_file(&class).unwrap();
        symlink(&hid, class).unwrap();
        fs::write(dir.path().join("hidraw0"), "").unwrap();
        (dir, hid)
    }

    fn found(dir: &tempfile::TempDir) -> Vec<Interface> {
        HidrawInput::at(dir.path(), dir.path())
            .interfaces()
            .unwrap()
    }

    // As `OpenMouse` `captures/vxe-r1-nk/receiver.json` and the A9 Plus NK have it: a keyboard, media keys and the
    // maker's collections.
    #[test]
    fn a_mouse_whose_settings_come_with_its_keys_is_found_and_not_opened_without_the_helper() {
        let keys = [collection(1, 6, None), collection(0x0C, 1, None)].concat();
        let first = [keys.clone(), collection(0xFF02, 2, Some(16))].concat();
        let second = [keys, collection(0xFF05, 1, Some(63))].concat();
        for (ids, number, descriptor) in [
            ((0x373B, 0x101B), 1, &first),
            ((0x3554, 0xF58A), 1, &first),
            ((0x373B, 0x1216), 2, &second),
        ] {
            let (dir, _) = atk(ids, number, descriptor);
            let bus = HidrawInput::at(dir.path(), dir.path());
            let found = found(&dir);
            assert_eq!(found.len(), 1, "{ids:04x?}");
            assert_eq!(bus.open(&found[0]).err(), Some(HidError::PermissionDenied));
            let layout = found[0].layout.clone().unwrap();
            assert_eq!(layout.number, number);
            assert_eq!(layout.collections[..2], [(1, 6), (0x0C, 1)]);
        }
        // The same without keys: nobody has published that it is so, and it is not opened either.
        let (dir, _) = atk((0x373B, 0x101B), 1, &collection(0xFF02, 2, Some(16)));
        let bus = HidrawInput::at(dir.path(), dir.path());
        assert_eq!(
            bus.open(&found(&dir)[0]).err(),
            Some(HidError::PermissionDenied)
        );
    }

    /// What the helper program would open: it answers one question with a battery of 80%, after a key, or in a feature report.
    #[derive(Clone, Default)]
    struct Pretend(std::sync::Arc<std::sync::Mutex<Vec<Vec<u8>>>>);

    impl dc_mouse_helper::Door for Pretend {
        fn check(&self, hello: &Hello) -> Result<(), Refusal> {
            let right = [
                (0x3554, 0xF58A),
                (0x3837, 0x4019),
                (0x2023, 0xF017),
                (0x24AE, 0x1416),
                (0x0B05, 0x1ACE),
            ];
            let right = right.contains(&hello.ids) && hello.port() == "1-4";
            right.then_some(()).ok_or(Refusal::Unplugged)
        }

        fn open(&self, hello: &Hello) -> Result<Box<dyn dc_mouse_helper::Node>, Refusal> {
            self.check(hello)?;
            Ok(Box::new(Asked(self.clone(), 0)))
        }
    }

    struct Asked(Pretend, usize);

    /// The battery of an A7 V2 Ultra: number 11, then every byte inverted.
    const POWER: [u8; 21] = {
        let mut out = [0xFF; 21];
        let plain = [6, 0x37, 0x38, 0x19, 0x40, 1, 2, 3, 4, 8, 80, 0];
        let mut i = 0;
        while i < plain.len() {
            out[i + 1] = !plain[i];
            i += 1;
        }
        out[0] = 0x11;
        out
    };
    /// That of an A5 Pro, without the number of its report.
    const FIRST_A5: [u8; 64] = {
        let mut out = [0; 64];
        (out[0], out[2], out[3], out[5], out[7]) = (0xA1, 2, 2, 0x83, 73);
        out
    };

    impl dc_mouse_helper::Node for Asked {
        fn set_feature(&mut self, report: &[u8]) -> Result<(), Refusal> {
            self.0.0.lock().unwrap().push(report.to_vec());
            Ok(())
        }

        fn get_feature(&mut self, report: &mut [u8]) -> Result<usize, Refusal> {
            match report.first() {
                Some(0) => report[1..].copy_from_slice(&FIRST_A5),
                _ => report.copy_from_slice(&POWER),
            }
            Ok(report.len())
        }

        fn get_input(&mut self, report: &mut [u8]) -> Result<usize, Refusal> {
            report[..3].copy_from_slice(&[1, 1, 0x64]);
            Ok(3)
        }

        fn send(&mut self, report: &[u8]) -> Result<(), Refusal> {
            self.0.0.lock().unwrap().push(report.to_vec());
            Ok(())
        }

        fn next(&mut self, into: &mut [u8], _: Duration) -> Result<Option<usize>, Refusal> {
            let says: [&[u8]; 2] = [&[1, 0, 0, 0x16, 0, 0, 0, 0, 0], &BATTERY];
            let report = says.get(self.1).copied();
            self.1 = self.1.saturating_add(1);
            let Some(report) = report else {
                return Ok(None);
            };
            into[..report.len()].copy_from_slice(report);
            Ok(Some(report.len()))
        }
    }

    /// `receiver-atk-hub.txt` of `OpenMouse` has answers of this form.
    const BATTERY: [u8; 17] = [8, 4, 0, 0, 0, 4, 80, 0, 0x0F, 0xA0, 0, 0, 0, 0, 0, 0, 0x46];

    #[test]
    fn such_a_mouse_is_asked_by_the_helper_program_and_its_node_stays_closed() {
        let (dir, _) = atk((0x3554, 0xF58A), 1, &collection(0xFF02, 2, Some(16)));
        let mouse = Pretend::default();
        let mut link = through(&dir, &mouse);
        let mut asked = vec![8, 4];
        asked.resize(16, 0);
        asked.push(0x49);
        let frame = Frame::new(Family::Atk, asked.clone()).unwrap();
        link.send(&frame).unwrap();
        assert_eq!(link.fetch(), Ok(BATTERY.to_vec()));
        // Another report was there, and nothing says so.
        assert_eq!(link.fetch(), Ok(Vec::new()));
        assert_eq!(*mouse.0.lock().unwrap(), [asked]);
    }

    // The bytes that the app gives and gets are the same as where it opens such a mouse itself.
    #[test]
    fn a_mouse_with_feature_reports_is_asked_by_the_helper_program_too() {
        let mouse = Pretend::default();
        let dir = mchose(0x4019, MCHOSE);
        let mut link = through(&dir, &mouse);
        let mut asked = vec![0x11, !6];
        asked.resize(21, 0xFF);
        let frame = Frame::new(Family::Mchose, asked.clone()).unwrap();
        link.send(&frame).unwrap();
        assert_eq!(link.fetch(), Ok(POWER.to_vec()));

        let a5 = [
            0x06, 0xFF, 0xFF, 0x09, 0x00, 0xA1, 0x01, 0x09, 0x00, 0x15, 0x00, 0x25, 0x01, 0x75,
            0x08, 0x95, 0x40, 0xB1, 0x02, 0xC0,
        ];
        let (dir, _) = atk((0x2023, 0xF017), 2, &a5);
        let mut link = through(&dir, &mouse);
        let mut second = vec![0, 0, 2, 2, 0, 0x83];
        second.resize(64, 0);
        let frame = Frame::new(Family::Mchose, second.clone()).unwrap();
        link.send(&frame).unwrap();
        assert_eq!(link.fetch(), Ok(FIRST_A5.to_vec()));
        let numbered = [vec![0], second].concat();
        assert_eq!(*mouse.0.lock().unwrap(), [asked, numbered]);
    }

    // A VT7 MAX, whose answers are fetched: `matheusgomes062/rvt` `e0454e07`, `docs/PROTOCOL.md` 29-41.
    #[test]
    fn a_mouse_whose_answers_are_fetched_is_asked_by_the_helper_program_too() {
        let settings = [
            0x06, 0x00, 0xFF, 0x09, 0x0E, 0xA1, 0x01, 0x85, 0x06, 0x75, 0x08, 0x95, 0x20, 0x09,
            0x0E, 0x81, 0x02, 0x09, 0x0E, 0x91, 0x02, 0xC0,
        ];
        let keys = [0x05, 0x01, 0x09, 0x06, 0xA1, 0x01, 0xC0];
        let (dir, _) = atk((0x24AE, 0x1416), 1, &[&keys[..], &settings].concat());
        // Without the helper program it is found and stays closed.
        let bus = HidrawInput::at(dir.path(), dir.path());
        let one = bus.interfaces().unwrap().remove(0);
        assert_eq!(bus.open(&one).err(), Some(HidError::PermissionDenied));
        let mouse = Pretend::default();
        let mut link = through(&dir, &mouse);
        let mut asked = vec![6, 0xA5, 0xAA];
        asked.resize(33, 0);
        let frame = Frame::new(Family::Rapoo, asked.clone()).unwrap();
        link.send(&frame).unwrap();
        assert_eq!(link.fetch(), Ok(vec![6, 1, 1, 0x64]));
        assert_eq!(*mouse.0.lock().unwrap(), [asked]);
    }

    // The ROG Omni receiver, whose three collections are the maker's own: `phifogg/squire-gear` `b1062ce2`, `CLAUDE.md` 321. It can carry
    // a keyboard.
    #[test]
    fn the_omni_receiver_is_never_opened_by_the_app_itself() {
        let part = |number: u8| {
            [
                0x06, 0x01, 0xFF, 0x09, number, 0xA1, 0x01, 0x85, number, 0x75, 0x08, 0x95, 0x3F,
                0x09, 0x02, 0x81, 0x02, 0x09, 0x03, 0x91, 0x02, 0xC0,
            ]
        };
        let all = [part(1), part(2), part(3)].concat();
        let (dir, _) = atk((0x0B05, 0x1ACE), 2, &all);
        let bus = HidrawInput::at(dir.path(), dir.path());
        let one = bus.interfaces().unwrap().remove(0);
        // The node could be opened here: it is a file of the test.
        assert_eq!(bus.open(&one).err(), Some(HidError::PermissionDenied));
        let mouse = Pretend::default();
        let mut link = through(&dir, &mouse);
        let mut asked = vec![3, 0x12, 7];
        asked.resize(64, 0);
        let frame = Frame::new(Family::Asus, asked.clone()).unwrap();
        link.send(&frame).unwrap();
        assert_eq!(*mouse.0.lock().unwrap(), [asked]);
    }

    /// The one mouse of `dir`, opened by a helper that has `mouse`. Who opens the node gets an error: it is not there.
    fn through(dir: &tempfile::TempDir, mouse: &Pretend) -> Box<dyn InputLink> {
        fs::remove_file(dir.path().join("hidraw0")).unwrap();
        let door = mouse.clone();
        let bus =
            HidrawInput::at(dir.path(), dir.path()).with_helper(std::sync::Arc::new(move || {
                let (ours, theirs) = std::os::unix::net::UnixStream::pair().unwrap();
                let (to, door) = (theirs.try_clone().unwrap(), door.clone());
                let limits = dc_mouse_helper::Limits::default();
                std::thread::spawn(move || dc_mouse_helper::serve(theirs, to, &door, limits));
                let file =
                    |s: std::os::unix::net::UnixStream| File::from(std::os::fd::OwnedFd::from(s));
                Ok(super::super::helper::Running {
                    to: Some(file(ours.try_clone().unwrap())),
                    from: file(ours),
                    child: None,
                })
            }));
        let found = bus.interfaces().unwrap();
        bus.open(&found[0]).unwrap()
    }

    #[test]
    fn the_kernels_battery_of_such_a_mouse_is_not_asked_for() {
        let (dir, hid) = atk((0x3554, 0xF58A), 1, &collection(0xFF02, 2, Some(16)));
        assert_eq!(listed(&dir), Some(false));
        fs::create_dir_all(hid.join("power_supply/kysona-0003:3554:F58A.0001-battery")).unwrap();
        assert_eq!(listed(&dir), Some(true));
    }

    #[test]
    fn another_device_with_the_id_of_such_a_mouse_is_not_taken_for_one() {
        let ids = (0x3554, 0xF58A);
        let right = collection(0xFF02, 2, Some(16));
        assert_eq!(found(&atk(ids, 1, &right).0).len(), 1);
        for (number, descriptor) in [
            (0, right.clone()),
            (1, collection(0xFF02, 1, Some(16))),
            (1, collection(0xFF03, 2, Some(16))),
            (1, collection(0xFF02, 2, Some(15))),
            (1, collection(0xFF02, 2, None)),
            (1, MOUSE.to_vec()),
        ] {
            assert_eq!(found(&atk(ids, number, &descriptor).0), []);
        }
        // An id of a maker that shares its vendor id, and that no list has.
        assert_eq!(found(&atk((0x3554, 0x0001), 1, &right).0), []);
    }

    // `OpenMouse` `captures/vxe-r1-nk/wired.json`: FFB1 and FF05 on an interface of their own.
    #[test]
    fn the_mouse_that_has_its_settings_alone_is_opened_and_only_as_long_as_they_are() {
        let alone = [collection(0xFFB1, 2, None), collection(0xFF05, 1, Some(63))].concat();
        let (dir, _) = atk((0x373B, 0x124C), 1, &alone);
        let bus = HidrawInput::at(dir.path(), dir.path());
        // A plain file is not the node of the mouse; opening it was tried.
        let refused = bus.open(&found(&dir)[0]).err();
        assert_eq!(refused, Some(HidError::NotTheListedInterface));
        let with_keys = [alone, collection(1, 6, None)].concat();
        assert_eq!(found(&atk((0x373B, 0x124C), 1, &with_keys).0), []);
    }

    #[test]
    fn the_battery_that_the_kernel_reads_is_the_one_mouse_of_its_receiver() {
        let (dir, hid) = atk((0x3554, 0xF58A), 1, &collection(0xFF02, 2, Some(16)));
        let bus = HidrawInput::at(dir.path(), dir.path());
        assert_eq!(bus.system_devices(&found(&dir)[0]), None);
        let entry = hid.join("power_supply/kysona-0003:3554:F58A.0001-battery");
        fs::create_dir_all(&entry).unwrap();
        fs::write(entry.join("type"), "Battery\n").unwrap();
        let devices = bus.system_devices(&found(&dir)[0]).unwrap();
        assert_eq!(devices.len(), 1);
    }

    #[test]
    fn a_cabled_device_with_a_kernel_battery_keeps_it() {
        let (dir, hid) = logitech(0xC082);
        assert_eq!(listed(&dir), Some(false));
        // The entry may sit on another interface of the same device.
        let other = hid.parent().unwrap().parent().unwrap().join("1-4:1.1");
        fs::create_dir_all(other.join("0003:046D:C082.0002/power_supply/hidpp_battery_0")).unwrap();
        assert_eq!(listed(&dir), Some(true));
    }
}
