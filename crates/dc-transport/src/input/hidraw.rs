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
use dc_protocol::input::{Channel, Family, Frame, Plug, ReportKind, find, logitech, recognise};
use rustix::fs::OFlags;

use super::bluetooth::BluetoothInput;
use super::listed::{answer_with_number, is_the_listed_one, keys_come_along, layout};
use super::listing::{batteries, hid_name, slot_of, uevent, unique};
use super::{HidError, InputBus, InputLink, Interface, SystemDevice};
use crate::hid::hidraw::{failure, identity, names, next_report, text, usb_ids, write_report};

/// The mice and keyboards of a Linux system.
#[derive(Debug)]
pub struct HidrawInput {
    sys: PathBuf,
    dev: PathBuf,
}

impl HidrawInput {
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
            Some(model) if number == model.interface => (model, None),
            Some(_) => return None,
            None => (recognise(&descriptor)?, hid_name(&uevent)),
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
        interface.model.family == Family::Logitech
            && usb.is_some_and(|usb| kernel_reads_battery(&hid, usb))
    }

    fn system_devices(&self, interface: &Interface) -> Option<Vec<SystemDevice>> {
        if interface.model.plug == Plug::Bluetooth {
            let device = BluetoothInput::at(&self.sys).system_device(interface)?;
            return Some(vec![device]);
        }
        let class = self.sys.join("class/hidraw").join(&interface.node);
        let hid = fs::canonicalize(class.join("device")).ok()?;
        let usb = hid.parent()?.parent()?;
        match interface.model.plug {
            // Answered above.
            Plug::Bluetooth => None,
            Plug::Cable => {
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
            Plug::Receiver => (driver_of(&hid).as_deref() == Some(SPLITS))
                .then(|| split_devices(usb))
                .flatten(),
        }
    }

    fn open(&self, interface: &Interface) -> Result<Box<dyn InputLink>, HidError> {
        if interface.model.plug == Plug::Bluetooth {
            return BluetoothInput::at(&self.sys).open(interface);
        }
        let same = |bus: &Self| match bus.inspect(&interface.node) {
            Some(now) if now == *interface => Ok(()),
            Some(_) => Err(HidError::NotTheListedInterface),
            None => Err(HidError::Unplugged),
        };
        same(self)?;
        // It hands over everything the interface sends, also the keys.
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
        let class = self.sys.join("class/hidraw").join(&interface.node);
        let expected = format!(
            "{}:{}",
            rustix::fs::major(opened),
            rustix::fs::minor(opened)
        );
        if text(&class, "dev").as_deref() != Some(&expected) {
            return Err(HidError::NotTheListedInterface);
        }
        same(self)?;
        Ok(Box::new(Node {
            file,
            channel: interface.model.channel,
            asked: 0,
        }))
    }
}

/// An open node.
struct Node {
    file: File,
    channel: Channel,
    /// The number of the feature report that was last sent, for a channel that numbers them.
    asked: u8,
}

/// The most input reports that are dropped before a question: a device that never stops must not hold us there.
const DROPPED: usize = 64;

impl InputLink for Node {
    fn send(&mut self, frame: &Frame) -> Result<(), HidError> {
        let bytes = frame.bytes();
        let kind = self.channel.kind_of(bytes);
        match kind.ok_or(HidError::NotTheListedInterface)? {
            ReportKind::Feature if matches!(self.channel, Channel::Numbered(_)) => {
                self.asked = bytes.first().copied().unwrap_or(0);
                dc_transport_linux::set_feature(&self.file, bytes).map_err(|e| failure(&e))?;
                Ok(())
            }
            ReportKind::Feature => {
                // Number 0: the interface numbers no reports.
                let mut report = vec![0];
                report.extend_from_slice(bytes);
                dc_transport_linux::set_feature(&self.file, &report).map_err(|e| failure(&e))?;
                Ok(())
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
            Channel::Interrupt { reports, limit } => Ok(answer_with_number(
                reports,
                next_report(&mut self.file, limit)?,
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::symlink;

    use super::*;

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
        let keys = [&[0x05, 0x01, 0x09, 0x06, 0xA1, 0x01, 0xC0], MCHOSE].concat();
        let dir = mchose(0x4019, &keys);
        let bus = HidrawInput::at(dir.path(), dir.path());
        let found = bus.interfaces().unwrap().remove(0);
        let layout = found.layout.clone().unwrap();
        let collections = vec![(1, 6), (0xFF01, 1)];
        assert_eq!((layout.number, layout.collections), (2, collections));
        assert_eq!(bus.open(&found).err(), Some(HidError::PermissionDenied));
        // Without keys it is opened, if this person has access; the node here is a plain file.
        let dir = mchose(0x4019, MCHOSE);
        let bus = HidrawInput::at(dir.path(), dir.path());
        let found = bus.interfaces().unwrap().remove(0);
        assert_eq!(
            bus.open(&found).err(),
            Some(HidError::NotTheListedInterface)
        );
        // The receiver of a K7 Ultra is known to have none: with them it is another device.
        let dir = mchose(0x1001, &keys);
        let bus = HidrawInput::at(dir.path(), dir.path());
        assert_eq!(bus.interfaces().unwrap(), []);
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
