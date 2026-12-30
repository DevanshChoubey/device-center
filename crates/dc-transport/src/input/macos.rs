//! macOS: mice and keyboards through `IOKit` (`dc_transport_macos`'s `hid_rule` and `sys::hid`).
//!
//! As on Linux, everything is read from the system's registry before a device is opened, and one that is not the
//! listed interface of a listed device is never opened. It is opened shared, for its feature reports, or for the
//! input reports of a device whose every collection is the maker's own: what is typed or moved is never read.
//!
//! macOS wants the "Input Monitoring" permission for each interface that has a mouse, keyboard or touchpad
//! collection, whatever is asked of it. Without the permission such a device is
//! [`HidError::PermissionDenied`], before anything that would make macOS ask for it.

use dc_protocol::headsets::descriptor;
use dc_protocol::input::{Channel, Family, Model, find};
#[cfg(target_os = "macos")]
use dc_protocol::input::{Frame, ReportKind};
use dc_transport_macos::{HidFailure, HidUse, RawHid};
#[cfg(target_os = "macos")]
use dc_transport_macos::{HidLink, hid_device, hid_devices};

#[cfg(target_os = "macos")]
use super::listed::answer_with_number;
#[cfg(any(target_os = "macos", test))]
use super::listed::keys_come_along;
use super::listed::{is_the_listed_one, layout};
#[cfg(target_os = "macos")]
use super::unread::only_ours;
use super::{HidError, Interface};
#[cfg(target_os = "macos")]
use super::{InputBus, InputLink};

/// The listed interface that `device` is, if it is one.
fn inspect(device: &RawHid) -> Option<Interface> {
    let model = find(device.vendor, device.product)?;
    let number = device.interface.filter(|n| model.is_on(*n))?;
    let descriptor = descriptor::parse(&device.descriptor)?;
    if !device.usb || !is_the_listed_one(model, &descriptor) {
        return None;
    }
    Some(Interface {
        model,
        ids: (device.vendor, device.product),
        name: None,
        identity: identity(device)?,
        node: device.entry.to_string(),
        layout: Some(layout(number, &descriptor)),
    })
}

/// See [`Interface::identity`]. The place is part of it because some makers give every device the same serial number.
fn identity(device: &RawHid) -> Option<Vec<u8>> {
    let RawHid {
        vendor, product, ..
    } = device;
    let location = device.location?;
    let serial = device.serial.as_deref().map_or("", str::trim);
    Some(format!("{vendor:04x}:{product:04x} location {location:08x} serial {serial}").into_bytes())
}

/// What a failure means for the device's state.
fn problem(failure: HidFailure) -> HidError {
    match failure {
        HidFailure::NeedsPermission => HidError::PermissionDenied,
        HidFailure::Gone => HidError::Unplugged,
        HidFailure::CarriesInput => HidError::NotTheListedInterface,
        HidFailure::InUse
        | HidFailure::TimedOut
        | HidFailure::Stopped
        | HidFailure::IoReturn(_) => HidError::Os(failure.to_string()),
    }
}

/// What a device is opened for.
fn purpose(model: &Model) -> HidUse {
    match model.channel {
        // Found only because nothing that is typed or moved is in its descriptor.
        Channel::Commands { .. } if model.family == Family::MchoseHe => HidUse::UndefinedReports,
        Channel::Feature(_) | Channel::Numbered(_) => HidUse::Features,
        // Output reports can only be sent to a device that is listened to; what it sends is dropped.
        Channel::Interrupt { .. }
        | Channel::Both { .. }
        | Channel::Commands { .. }
        | Channel::Fetched { .. } => HidUse::Reports,
    }
}

/// Whether what is at a node `now` is still the interface that was found before.
fn same(now: Option<Interface>, before: &Interface) -> Result<(), HidError> {
    match now {
        Some(now) if now == *before => Ok(()),
        Some(_) => Err(HidError::NotTheListedInterface),
        None => Err(HidError::Unplugged),
    }
}

/// The mice and keyboards of a Mac.
#[cfg(target_os = "macos")]
#[derive(Debug, Clone, Copy)]
pub struct MacInput;

#[cfg(target_os = "macos")]
impl InputBus for MacInput {
    fn interfaces(&self) -> Result<Vec<Interface>, HidError> {
        let devices = hid_devices(|vendor, product| find(vendor, product).is_some());
        let mut found: Vec<Interface> = devices
            .map_err(problem)?
            .iter()
            .filter_map(inspect)
            .collect();
        found.sort_by(|a, b| a.identity.cmp(&b.identity));
        Ok(found)
    }

    fn open(&self, interface: &Interface) -> Result<Box<dyn InputLink>, HidError> {
        Self::open_as(interface, interface.model)
    }

    fn open_screen(&self, interface: &Interface) -> Result<Box<dyn InputLink>, HidError> {
        Self::open_as(interface, super::for_screen(interface)?)
    }
}

#[cfg(target_os = "macos")]
impl MacInput {
    fn open_as(
        interface: &Interface,
        model: &'static Model,
    ) -> Result<Box<dyn InputLink>, HidError> {
        let entry: u64 = interface.node.parse().map_err(|_| HidError::Unplugged)?;
        // A registry entry never becomes another device, so nothing can change between this and opening it.
        let device = hid_device(entry);
        same(device.as_ref().and_then(inspect), interface)?;
        // macOS has one device for all collections of an interface, also the keys.
        if keys_come_along(interface) {
            return Err(HidError::PermissionDenied);
        }
        if model != interface.model {
            super::listed::check_screen(model, device.as_ref().map(|d| d.descriptor.as_slice()))?;
        }
        let channel = model.channel;
        // Every mouse of this kind has keys beside its settings, so none came this far.
        if let Channel::Fetched { .. } = channel {
            return Err(HidError::PermissionDenied);
        }
        let link = HidLink::open(entry, purpose(model)).map_err(problem)?;
        Ok(Box::new(Device {
            link,
            model,
            channel,
            firmware: device.and_then(|d| d.version),
            asked: 0,
        }))
    }
}

/// An open device.
#[cfg(target_os = "macos")]
struct Device {
    link: HidLink,
    model: &'static Model,
    channel: Channel,
    /// See [`InputLink::firmware`].
    firmware: Option<u16>,
    /// The number of the feature report that was last sent, for a channel that numbers them.
    asked: u8,
}

#[cfg(target_os = "macos")]
impl InputLink for Device {
    fn firmware(&self) -> Option<u16> {
        self.firmware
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
                self.link.set_numbered_feature(bytes)
            }
            ReportKind::Feature => self.link.set_feature(bytes),
            ReportKind::Output => self.link.write(bytes),
        }
        .map_err(problem)
    }

    fn fetch(&mut self) -> Result<Vec<u8>, HidError> {
        if dc_protocol::input::unread::is_screen_link(self.model) {
            return Err(HidError::NotTheListedInterface);
        }
        match self.channel {
            Channel::Feature(length)
            | Channel::Both {
                feature: length, ..
            } => self.link.feature(length),
            Channel::Numbered(reports) => {
                let longest = reports.iter().map(|r| r.1).max().unwrap_or(0);
                self.link
                    .numbered_feature(self.asked, longest.saturating_add(1))
            }
            Channel::Fetched { .. } => return Err(HidError::PermissionDenied),
            Channel::Interrupt { reports, limit } | Channel::Commands { reports, limit, .. } => {
                let link = &mut self.link;
                let next = |left| Ok(link.read(left)?.into_iter().collect());
                only_ours(self.model, limit, next)
                    .map(|mut came| answer_with_number(reports, came.pop()))
            }
        }
        .map_err(problem)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Synthetic, as in `hidraw.rs`: a mouse collection with an unnumbered feature report of `length` bytes.
    fn descriptor(length: u8) -> Vec<u8> {
        vec![
            0x05, 0x01, 0x09, 0x02, 0xA1, 0x01, 0x06, 0x00, 0xFF, 0x09, 0x02, 0x15, 0x00, 0x25,
            0x01, 0x75, 0x08, 0x95, length, 0xB1, 0x01, 0xC0,
        ]
    }

    /// A made-up Basilisk V3 Pro receiver.
    fn mouse() -> RawHid {
        RawHid {
            entry: 4_294_968_000,
            vendor: 0x1532,
            product: 0x00AB,
            usb: true,
            interface: Some(0),
            location: Some(0x0114_0000),
            serial: Some("MADE-UP".to_owned()),
            version: Some(0x0100),
            descriptor: descriptor(90),
            usages: vec![(1, 2)],
        }
    }

    // macOS gives the keys of an interface to who opens its other collections.
    #[test]
    fn a_mouse_with_keys_beside_its_settings_says_what_is_on_its_interface() {
        let descriptor = [
            [0x05, 0x01, 0x09, 0x06, 0xA1, 0x01, 0xC0].as_slice(),
            &[0x06, 0x01, 0xFF, 0x09, 0x01, 0xA1, 0x01, 0x75, 0x08],
            &[0x85, 0x11, 0x95, 0x14, 0x09, 0x02, 0xB1, 0x02],
            &[0x85, 0x12, 0x95, 0x40, 0x09, 0x03, 0xB1, 0x02, 0xC0],
        ]
        .concat();
        let mut device = RawHid {
            vendor: 0x3837,
            product: 0x4019,
            interface: Some(2),
            descriptor,
            ..mouse()
        };
        let found = inspect(&device).unwrap();
        assert!(keys_come_along(&found));
        assert_eq!(found.layout.unwrap().collections, [(1, 6), (0xFF01, 1)]);
        device.descriptor.drain(..7);
        assert!(!keys_come_along(&inspect(&device).unwrap()));
    }

    #[test]
    fn only_the_listed_interface_with_the_listed_report_is_found() {
        let found = inspect(&mouse()).unwrap();
        assert_eq!(found.model.name, "Basilisk V3 Pro");
        assert_eq!(found.node, "4294968000");
        let others: [fn(&mut RawHid); 6] = [
            |d| d.product = 0xFFFF,
            |d| d.usb = false,
            |d| d.interface = Some(1),
            |d| d.interface = None,
            |d| d.descriptor = descriptor(32),
            |d| d.descriptor.clear(),
        ];
        for (at, change) in others.iter().enumerate() {
            let mut device = mouse();
            change(&mut device);
            assert_eq!(inspect(&device), None, "{at}");
        }
    }

    // macOS gives the keys of an interface to who opens its other collections, so the settings must be alone.
    #[test]
    fn a_mouse_that_sends_keys_with_its_settings_says_what_is_on_its_interface() {
        // `Usage Page, Usage, Collection, End` of a keyboard, then FF05:0001 with report 8 of 63 bytes.
        let descriptor = [
            [0x05, 0x01, 0x09, 0x06, 0xA1, 0x01, 0xC0].as_slice(),
            &[0x06, 0x05, 0xFF, 0x09, 0x01, 0xA1, 0x01, 0x75, 0x08],
            &[0x85, 0x08, 0x95, 0x3F, 0x09, 0x01, 0x91, 0x02, 0xC0],
        ]
        .concat();
        let mut device = RawHid {
            vendor: 0x373B,
            product: 0x1216,
            interface: Some(2),
            descriptor,
            ..mouse()
        };
        let found = inspect(&device).unwrap();
        assert!(dc_protocol::input::sends_keys_too(found.model));
        let layout = found.layout.unwrap();
        assert_eq!(
            (layout.number, layout.collections),
            (2, vec![(1, 6), (0xFF05, 1)])
        );
        // The one that is opened must have no keys beside them.
        device.product = 0x124C;
        assert_eq!(inspect(&device), None);
    }

    #[test]
    fn the_identity_is_of_the_port_and_the_device_and_not_of_the_run() {
        let identity = |change: fn(&mut RawHid)| {
            let mut device = mouse();
            change(&mut device);
            inspect(&device).map(|i| i.identity)
        };
        let ours = identity(|_| {});
        assert!(ours.is_some());
        assert_eq!(identity(|d| d.entry = 7), ours);
        assert_ne!(identity(|d| d.location = Some(1)), ours);
        assert_ne!(identity(|d| d.serial = None), ours);
        // Without a place two of one model could not be told apart.
        assert_eq!(identity(|d| d.location = None), None);
        let shown = format!("{:?}", inspect(&mouse()).unwrap());
        assert!(!shown.contains("MADE-UP"), "{shown}");
    }

    #[test]
    fn a_device_that_was_plugged_in_again_is_not_the_one_that_was_found() {
        let before = inspect(&mouse()).unwrap();
        assert_eq!(same(inspect(&mouse()), &before), Ok(()));
        let mut again = mouse();
        again.entry = 7;
        assert_eq!(
            same(inspect(&again), &before),
            Err(HidError::NotTheListedInterface)
        );
        assert_eq!(same(None, &before), Err(HidError::Unplugged));
    }

    #[test]
    fn no_permission_unplugged_and_the_rest_are_told_apart() {
        assert_eq!(
            problem(HidFailure::NeedsPermission),
            HidError::PermissionDenied
        );
        assert_eq!(problem(HidFailure::Gone), HidError::Unplugged);
        assert_eq!(
            problem(HidFailure::CarriesInput),
            HidError::NotTheListedInterface
        );
        for other in [
            HidFailure::InUse,
            HidFailure::TimedOut,
            HidFailure::Stopped,
            HidFailure::IoReturn(0xE000_02BC),
        ] {
            assert_eq!(problem(other), HidError::Os(other.to_string()));
        }
    }

    #[test]
    fn a_device_asked_by_feature_reports_is_never_listened_to() {
        let of = |vendor, product| purpose(find(vendor, product).unwrap());
        assert_eq!(of(0x1532, 0x00AB), HidUse::Features);
        assert_eq!(of(0x31E3, 0x1320), HidUse::Reports);
        // The five whose settings are on no page of a maker's.
        assert_eq!(of(0x41E4, 0x2132), HidUse::UndefinedReports);
        let others = dc_protocol::input::models().filter(|m| m.family != Family::MchoseHe);
        for model in others {
            assert_ne!(purpose(model), HidUse::UndefinedReports);
            if let Channel::Interrupt { .. } | Channel::Both { .. } = model.channel {
                assert_eq!(purpose(model), HidUse::Reports);
            }
        }
    }
}
