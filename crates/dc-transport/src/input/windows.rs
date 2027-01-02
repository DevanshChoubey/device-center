//! Windows: mice and keyboards through the HID calls of `dc-transport-windows`, on USB and on Bluetooth Low Energy.
//!
//! Windows makes one device of every top-level collection. The one with the listed usage stands for the interface.
//! For feature reports it is opened without the right to read or write, the only way Windows allows for the
//! collection of a mouse or keyboard: what is typed or moved cannot be read through it. For input reports only
//! collections of the maker's own are opened, and as many as it takes to send every listed report: Windows splits
//! an interface whose reports sit in several collections (`docs/research/input/logitech.md`, "Finding the HID
//! interface").
//!
//! A keyboard on Bluetooth has its keys in another collection than the maker's reports, so in another device: what is
//! typed does not go through the one that is opened.
//!
//! Which collections are used is decided here, in functions that are tested on every system.

use dc_protocol::headsets::descriptor::is_typed;
use dc_protocol::input::{Channel, Family, Model, Plug, find};
use dc_transport_windows::hid::{HidCollection, HidFailure};

use super::{HidError, Interface, Layout};

/// Our word for a failure.
pub(crate) fn error(failure: HidFailure) -> HidError {
    match failure {
        HidFailure::AccessDenied => HidError::PermissionDenied,
        HidFailure::Unplugged => HidError::Unplugged,
        HidFailure::Changed | HidFailure::NotTheMakersOwn => HidError::NotTheListedInterface,
        HidFailure::TimedOut
        | HidFailure::WrongLength
        | HidFailure::Win32(_)
        | HidFailure::List(_) => HidError::Os(failure.to_string()),
    }
}

/// See [`Interface::identity`]: the ids, and the instance id Windows gives the USB device.
pub(crate) fn identity(collection: &HidCollection) -> Vec<u8> {
    let (vendor, product) = (collection.ids.vendor, collection.ids.product);
    let on = if collection.ids.bluetooth {
        "bluetooth"
    } else {
        "usb"
    };
    format!("{vendor:04x}:{product:04x} {on} {}", collection.usb).into_bytes()
}

/// The collections of the interface that `main` is on.
fn layout(main: &HidCollection, all: &[HidCollection]) -> Layout {
    let same = |c: &&HidCollection| (&c.usb, c.ids) == (&main.usb, main.ids);
    let beside = all.iter().filter(same);
    Layout {
        number: main.ids.interface,
        collections: beside.map(|c| (c.caps.page, c.caps.usage)).collect(),
    }
}

/// The listed interfaces among `all`, in a stable order, each with the collections to open; the first of those is
/// the one with the listed usage.
fn listed(all: &[HidCollection]) -> Vec<(Interface, Vec<HidCollection>)> {
    let mut found: Vec<(Interface, Vec<HidCollection>)> = all
        .iter()
        .filter_map(|main| {
            let model = find(main.ids.vendor, main.ids.product)?;
            // The ids of a device on Bluetooth are not those it has on USB.
            if main.ids.bluetooth != (model.plug == Plug::Bluetooth) {
                return None;
            }
            let interface = Interface {
                model,
                ids: (main.ids.vendor, main.ids.product),
                name: None,
                identity: identity(main),
                node: main.path.clone(),
                layout: Some(layout(main, all)),
            };
            Some((interface, to_open(model, main, all)?))
        })
        .collect();
    found.sort_by(|(a, _), (b, _)| (&a.identity, &a.node).cmp(&(&b.identity, &b.node)));
    // Two collections of one interface with the same usage are one device.
    found.dedup_by(|(a, _), (b, _)| a.identity == b.identity);
    found
}

/// The collections to open when `main` stands for `model`; `None` when it does not, or a listed report is missing.
fn to_open(
    model: &Model,
    main: &HidCollection,
    all: &[HidCollection],
) -> Option<Vec<HidCollection>> {
    if !model.is_on(main.ids.interface) || (main.caps.page, main.caps.usage) != model.usage {
        return None;
    }
    let reports = match model.channel {
        Channel::Feature(length) => {
            return main
                .caps
                .has_plain_feature(length)
                .then(|| vec![main.clone()]);
        }
        Channel::Numbered(reports) => {
            let fits = main.caps.is_the_makers_own() && main.caps.has_numbered_features(reports);
            return fits.then(|| vec![main.clone()]);
        }
        Channel::Both { feature, output } => {
            let caps = &main.caps;
            let fits = caps.is_the_makers_own()
                && caps.has_plain_feature(feature)
                && caps.takes_output(0)
                && Some(caps.output) == output.checked_add(1);
            return fits.then(|| vec![main.clone()]);
        }
        Channel::Commands {
            feature, reports, ..
        } => {
            let caps = &main.caps;
            let own = caps.is_the_makers_own() || is_the_named_exception(model, main, all);
            let features = &[(1, feature.saturating_sub(1))];
            let fits = own
                && caps.feature == feature
                && (feature == 0 || caps.has_numbered_features(features))
                && reports.iter().all(|r| caps.takes_output(r.0))
                && declares(main, reports);
            return fits.then(|| vec![main.clone()]);
        }
        Channel::Fetched { report, .. } => {
            let caps = &main.caps;
            let whole = report.1.checked_add(1);
            let fits = caps.is_the_makers_own()
                && caps.takes_output(report.0)
                && Some(caps.output) == whole
                && Some(caps.input) == whole;
            return fits.then(|| vec![main.clone()]);
        }
        Channel::Interrupt { reports, .. } => reports,
    };
    if !main.caps.is_the_makers_own() {
        return None;
    }
    let others = all.iter().filter(|c| {
        c.path != main.path && c.ids == main.ids && c.usb == main.usb && c.caps.is_the_makers_own()
    });
    let candidates: Vec<&HidCollection> = std::iter::once(main).chain(others).collect();
    let mut open = vec![main.clone()];
    for (number, _) in reports {
        let taker = candidates
            .iter()
            .find(|c| c.caps.takes_output(*number) && declares(c, reports))?;
        if open.iter().all(|c| c.path != taker.path) {
            open.push((*taker).clone());
        }
    }
    Some(open)
}

/// The settings of five MCHOSE keyboards are in 0001:0000, "undefined": on no page of the maker's own. It is taken only when it is alone on its interface, has 64 bytes in
/// and out and no feature report, and nothing in it is typed or moved.
fn is_the_named_exception(model: &Model, main: &HidCollection, all: &[HidCollection]) -> bool {
    let caps = &main.caps;
    let typed = |(page, first, last): &(u16, u16, u16)| is_typed(*page, *first, *last);
    let same = all
        .iter()
        .filter(|c| (&c.usb, c.ids) == (&main.usb, main.ids));
    model.family == Family::MchoseHe
        && (caps.page, caps.usage) == (0x01, 0x00)
        && (caps.input, caps.output, caps.feature) == (65, 65, 0)
        && !caps.usages.iter().any(typed)
        && same.count() == 1
}

/// Whether the longest of the listed `reports` that a collection takes is as long as it declares. Windows tells
/// the length of the longest one only.
fn declares(collection: &HidCollection, reports: &[(u8, usize)]) -> bool {
    let longest = reports
        .iter()
        .filter(|(number, _)| collection.caps.takes_output(*number))
        .map(|(_, length)| *length)
        .max();
    longest.and_then(|l| l.checked_add(1)) == Some(collection.caps.output)
}

#[cfg(windows)]
pub use bus::WindowsInput;

#[cfg(windows)]
mod bus {
    use std::collections::VecDeque;
    use std::time::Duration;

    use dc_protocol::input::fetched::Fetching;
    use dc_protocol::input::{Channel, Frame, Model, Plug, ReportKind, models};
    use dc_transport_windows::hid::{HidCollection, HidFailure, settle};
    use dc_transport_windows::{FeatureLink, ReportLink, hid_collections, next_reports};

    use super::{error, listed};
    use crate::input::fetch::fetched;
    use crate::input::unread::only_ours;
    use crate::input::{HidError, InputBus, InputLink, Interface};

    /// The mice and keyboards of a Windows system.
    #[derive(Debug, Clone, Copy, Default)]
    pub struct WindowsInput;

    /// The collections of the listed interfaces that are plugged in.
    fn plugged() -> Result<Vec<HidCollection>, HidError> {
        hid_collections(&|ids| {
            models().any(|m| {
                (m.vendor, m.product) == (ids.vendor, ids.product)
                    && m.is_on(ids.interface)
                    && ids.bluetooth == (m.plug == Plug::Bluetooth)
            })
        })
        .map_err(error)
    }

    /// What to open for `interface`, if it is still the one that was found.
    fn same(interface: &Interface) -> Result<Vec<HidCollection>, HidError> {
        let all = plugged()?;
        let there = all.iter().any(|c| c.path == interface.node);
        match listed(&all).into_iter().find(|(i, _)| i == interface) {
            Some((_, collections)) => Ok(collections),
            None if there => Err(HidError::NotTheListedInterface),
            None => Err(HidError::Unplugged),
        }
    }

    impl InputBus for WindowsInput {
        fn interfaces(&self) -> Result<Vec<Interface>, HidError> {
            Ok(listed(&plugged()?).into_iter().map(|(i, _)| i).collect())
        }

        fn open(&self, interface: &Interface) -> Result<Box<dyn InputLink>, HidError> {
            Self::open_as(interface, interface.model)
        }

        fn open_screen(&self, interface: &Interface) -> Result<Box<dyn InputLink>, HidError> {
            Self::open_as(interface, crate::input::for_screen(interface)?)
        }
    }

    impl WindowsInput {
        fn open_as(
            interface: &Interface,
            model: &'static Model,
        ) -> Result<Box<dyn InputLink>, HidError> {
            let collections = same(interface)?;
            if model != interface.model {
                let main = collections.first().ok_or(HidError::Unplugged)?;
                super::to_open(model, main, &collections).ok_or(HidError::NotTheListedInterface)?;
            }
            // Opening compares what each path leads to now with what was listed.
            let open = match model.channel {
                Channel::Feature(_) | Channel::Numbered(_) => {
                    let main = collections.first().ok_or(HidError::Unplugged)?;
                    Open::Feature(FeatureLink::open(main).map_err(error)?)
                }
                Channel::Both { .. } => {
                    let main = collections.first().ok_or(HidError::Unplugged)?;
                    Open::Both(
                        FeatureLink::open(main).map_err(error)?,
                        ReportLink::open(main).map_err(error)?,
                    )
                }
                Channel::Commands { limit, .. } => {
                    let main = collections.first().ok_or(HidError::Unplugged)?;
                    Open::Commands {
                        feature: FeatureLink::open(main).map_err(error)?,
                        // Only one of the two passes `listed`.
                        reports: [if main.caps.is_the_makers_own() {
                            ReportLink::open(main)
                        } else {
                            ReportLink::open_undefined(main)
                        }
                        .map_err(error)?],
                        limit,
                        waiting: VecDeque::new(),
                    }
                }
                Channel::Fetched { report, how } => {
                    let main = collections.first().ok_or(HidError::Unplugged)?;
                    Open::Fetched {
                        link: ReportLink::open(main).map_err(error)?,
                        report,
                        how,
                    }
                }
                Channel::Interrupt { limit, .. } => Open::Reports {
                    links: collections
                        .iter()
                        .map(ReportLink::open)
                        .collect::<Result<_, _>>()
                        .map_err(error)?,
                    limit,
                    waiting: VecDeque::new(),
                },
            };
            // A path belongs to one USB device; that it is still the same one, and nothing was put in its place
            // while it was opened, is looked up again before anything is sent.
            if same(interface)? != collections {
                return Err(HidError::NotTheListedInterface);
            }
            Ok(Box::new(Link {
                model,
                collections,
                open,
                asked: 0,
            }))
        }
    }

    enum Open {
        Feature(FeatureLink),
        /// The same collection twice: for its feature reports, and for its output reports.
        Both(FeatureLink, ReportLink),
        /// The same collection twice: for its feature reports, which ask, and for its output reports and the answers.
        Commands {
            feature: FeatureLink,
            reports: [ReportLink; 1],
            limit: Duration,
            waiting: VecDeque<Vec<u8>>,
        },
        /// Output reports, and one input report that is asked for.
        Fetched {
            link: ReportLink,
            report: (u8, usize),
            how: Fetching,
        },
        /// One link for each of the collections, in their order.
        Reports {
            links: Vec<ReportLink>,
            limit: Duration,
            /// Reports that came together with one that was given out.
            waiting: VecDeque<Vec<u8>>,
        },
    }

    /// The next report: one that came together with the last, or one that comes now. Empty when none does.
    fn next(
        model: &Model,
        links: &[ReportLink],
        limit: Duration,
        waiting: &mut VecDeque<Vec<u8>>,
    ) -> Result<Vec<u8>, HidFailure> {
        if let Some(report) = waiting.pop_front() {
            return Ok(report);
        }
        waiting.extend(only_ours(model, limit, |left| next_reports(links, left))?);
        Ok(waiting.pop_front().unwrap_or_default())
    }

    /// A feature report with its number, 0: the interface numbers no reports.
    fn numbered(bytes: &[u8]) -> Vec<u8> {
        let mut report = vec![0];
        report.extend_from_slice(bytes);
        report
    }

    /// An open interface.
    struct Link {
        model: &'static Model,
        collections: Vec<HidCollection>,
        open: Open,
        /// The number of the feature report that was last sent, for a channel that numbers them.
        asked: u8,
    }

    impl Link {
        /// Our word for the failure of a transfer.
        fn failed(&self, failure: HidFailure) -> HidError {
            let still_listed = plugged().map_or(true, |all| {
                self.collections
                    .iter()
                    .all(|c| all.iter().any(|a| a.path == c.path))
            });
            error(settle(failure, still_listed))
        }

        fn write(&mut self, bytes: &[u8]) -> Result<Result<(), HidFailure>, HidError> {
            match (&mut self.open, self.model.channel) {
                (Open::Feature(link), channel @ Channel::Numbered(_)) => {
                    if channel.kind_of(bytes).is_none() {
                        return Err(HidError::NotTheListedInterface);
                    }
                    self.asked = bytes.first().copied().unwrap_or(0);
                    Ok(link.set(bytes))
                }
                (Open::Feature(link), channel) => match channel.kind_of(bytes) {
                    Some(ReportKind::Feature) => Ok(link.set(&numbered(bytes))),
                    Some(ReportKind::Output) | None => Err(HidError::NotTheListedInterface),
                },
                (Open::Both(feature, output), channel) => match channel.kind_of(bytes) {
                    Some(ReportKind::Feature) => Ok(feature.set(&numbered(bytes))),
                    Some(ReportKind::Output) => Ok(output.write(bytes)),
                    None => Err(HidError::NotTheListedInterface),
                },
                // What came before is looked at: it can say that somebody else reads the device.
                (
                    Open::Commands {
                        feature,
                        reports: [link],
                        ..
                    },
                    channel,
                ) => match channel.kind_of(bytes) {
                    Some(ReportKind::Feature) => Ok(feature.set(bytes)),
                    Some(ReportKind::Output) => Ok(link.write(bytes)),
                    None => Err(HidError::NotTheListedInterface),
                },
                // Whatever the interface sends by itself stays unread.
                (Open::Fetched { link, how, .. }, channel) => match channel.kind_of(bytes) {
                    // These take it only this way (`nico2525nn/rapoo-control` `cc597229`, `docs/PROTOCOL.md` 59-66).
                    Some(ReportKind::Output) if *how != Fetching::Emptied => Ok(link.set(bytes)),
                    Some(ReportKind::Output) => Ok(link.write(bytes)),
                    Some(ReportKind::Feature) | None => Err(HidError::NotTheListedInterface),
                },
                (Open::Reports { links, waiting, .. }, Channel::Interrupt { .. })
                    if self.model.channel.kind_of(bytes).is_some() =>
                {
                    let number = bytes.first().copied().unwrap_or(0);
                    let link = self
                        .collections
                        .iter()
                        .position(|c| c.caps.takes_output(number))
                        .and_then(|at| links.get(at))
                        .ok_or(HidError::NotTheListedInterface)?;
                    // What came before the question answers somebody else.
                    waiting.clear();
                    let cleared = links.iter().try_for_each(ReportLink::forget_old);
                    Ok(cleared.and_then(|()| link.write(bytes)))
                }
                (Open::Reports { .. }, _) => Err(HidError::NotTheListedInterface),
            }
        }
    }

    impl InputLink for Link {
        fn firmware(&self) -> Option<u16> {
            let usb = !self.collections.iter().any(|c| c.ids.bluetooth);
            let first = self.collections.first().filter(|_| usb);
            first.and_then(|c| c.caps.version)
        }

        fn send(&mut self, frame: &Frame) -> Result<(), HidError> {
            if !dc_protocol::input::unread::fits_screen_link(self.model, self.firmware(), frame) {
                return Err(HidError::NotTheListedInterface);
            }
            let bytes = crate::input::report_for(frame, self.model)?;
            self.write(bytes)?.map_err(|e| self.failed(e))
        }

        fn listen(&mut self, wait: Duration) -> Result<Vec<u8>, HidError> {
            let Open::Reports { links, waiting, .. } = &mut self.open else {
                return Err(HidError::NotTheListedInterface);
            };
            let got = next(self.model, links, wait, waiting);
            got.map_err(|e| self.failed(e))
        }

        fn fetch(&mut self) -> Result<Vec<u8>, HidError> {
            if dc_protocol::input::unread::is_screen_link(self.model) {
                return Err(HidError::NotTheListedInterface);
            }
            if let Open::Fetched { link, report, how } = &self.open {
                return fetched(*report, *how, |buffer| {
                    let got = link.input(report.0).map_err(|e| self.failed(e))?;
                    let count = got.len().min(buffer.len());
                    if let (Some(to), Some(from)) = (buffer.get_mut(..count), got.get(..count)) {
                        to.copy_from_slice(from);
                    }
                    Ok(count)
                });
            }
            let numbered = matches!(self.model.channel, Channel::Numbered(_));
            let got = match &mut self.open {
                Open::Feature(link) if numbered => link.get_numbered(self.asked),
                Open::Feature(link) | Open::Both(link, _) => link.get(),
                Open::Reports {
                    links,
                    limit,
                    waiting,
                } => next(self.model, links, *limit, waiting),
                // Answered above.
                Open::Fetched { .. } => Ok(Vec::new()),
                Open::Commands {
                    reports,
                    limit,
                    waiting,
                    ..
                } => next(self.model, reports, *limit, waiting),
            };
            got.map_err(|e| self.failed(e))
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use dc_protocol::input::{Family, Kind, Plug};
    use dc_transport_windows::hid::{HidCaps, HidIds};

    use super::*;

    /// A collection of a made-up Basilisk V3 Pro receiver (1532:00AB), whose listed interface is 0 with usage
    /// 0001:0002 and a feature report of 90 bytes (docs/input-id-audit.md).
    fn collection(interface: u8, col: u8, usage: (u16, u16)) -> HidCollection {
        HidCollection {
            path: format!("path-{interface}-{col}"),
            ids: HidIds {
                vendor: 0x1532,
                product: 0x00AB,
                interface,
                bluetooth: false,
            },
            usb: r"USB\VID_1532&PID_00AB\MADE-UP-1".to_owned(),
            caps: HidCaps {
                page: usage.0,
                usage: usage.1,
                ..HidCaps::default()
            },
        }
    }

    fn mouse() -> HidCollection {
        let mut c = collection(0, 1, (1, 2));
        c.caps.feature = 91;
        c
    }

    /// `c` with output reports of these numbers, the longest of `length` bytes without the number.
    fn taking(mut c: HidCollection, numbers: &[u8], length: usize) -> HidCollection {
        c.caps.output = length.checked_add(1).unwrap();
        c.caps.output_numbers = numbers.to_vec();
        c
    }

    fn paths(found: &[HidCollection]) -> Vec<&str> {
        found.iter().map(|c| c.path.as_str()).collect()
    }

    #[test]
    fn only_the_listed_collection_with_the_listed_report_is_found() {
        let found = listed(&[
            collection(1, 1, (1, 6)),
            collection(0, 2, (0x0C, 1)),
            mouse(),
        ]);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].0.model.name, "Basilisk V3 Pro");
        assert_eq!(found[0].0.node, "path-0-1");
        assert_eq!(paths(&found[0].1), ["path-0-1"]);

        let wrong: [fn(&mut HidCollection); 6] = [
            |c| c.ids.interface = 1,
            |c| c.ids.product = 0xFFFF,
            |c| c.caps.usage = 6,
            |c| c.caps.page = 0xFF00,
            |c| c.caps.feature = 33,
            |c| c.caps.feature_numbers = vec![0, 4],
        ];
        for (at, change) in wrong.iter().enumerate() {
            let mut c = mouse();
            change(&mut c);
            assert!(listed(&[c]).is_empty(), "{at}");
        }
    }

    // Two collections of FF02 (`atkctl`, the A9 Plus NK): the one with usage 2 and report 8 has the settings. Windows
    // gives its keys to another device, which is never opened.
    #[test]
    fn an_atk_mouse_is_opened_by_the_collection_of_its_settings_alone() {
        let on = |product, interface, col, usage| {
            let mut c = collection(interface, col, usage);
            (c.ids.vendor, c.ids.product) = (0x373B, product);
            c
        };
        let first = [
            on(0x1115, 1, 1, (0x0C, 1)),
            taking(on(0x1115, 1, 2, (0xFF02, 1)), &[0x13], 19),
            taking(on(0x1115, 1, 3, (0xFF02, 2)), &[8], 16),
            on(0x1115, 1, 4, (0xFF04, 1)),
        ];
        let second = [
            on(0x1216, 0, 1, (1, 2)),
            on(0x1216, 2, 1, (1, 6)),
            taking(on(0x1216, 2, 4, (0xFF05, 1)), &[8], 63),
        ];
        for (all, path, beside) in [(&first[..], "path-1-3", 4), (&second[..], "path-2-4", 2)] {
            let found = listed(all);
            assert_eq!(found.len(), 1);
            assert_eq!(paths(&found[0].1), [path]);
            let layout = found[0].0.layout.as_ref().unwrap();
            assert_eq!(layout.collections.len(), beside);
        }
        // Another maker's device with the same id.
        assert_eq!(listed(&[on(0x1115, 1, 3, (0xFF02, 2))]).len(), 0);
        let mut elsewhere = first[2].clone();
        elsewhere.ids.interface = 0;
        assert_eq!(listed(&[elsewhere]).len(), 0);
    }

    #[test]
    fn two_of_a_model_are_told_apart_and_one_is_not_listed_twice() {
        let mut second = mouse();
        second.path = "path-other".to_owned();
        second.usb = r"USB\VID_1532&PID_00AB\MADE-UP-2".to_owned();
        let mut twin = mouse();
        twin.path = "path-0-3".to_owned();
        let all = [twin, second, mouse()];
        let found = listed(&all);
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].0.node, "path-0-1");
        assert_ne!(found[0].0.identity, found[1].0.identity);
        // The order Windows lists them in does not matter.
        let mut turned = all.to_vec();
        turned.reverse();
        assert_eq!(listed(&turned), found);
    }

    #[test]
    fn the_identity_is_not_in_debug_output() {
        let found = listed(&[mouse()]);
        assert!(!format!("{found:?}").contains("MADE-UP"));
    }

    // derived-doc: sorrynofocus/MxErgoProbe `docs/start-chat-with-chat-gippity.md` (a real MX Ergo on Windows: FF43:0202
    // in collection 2; read 2026-12-24).
    #[test]
    fn a_device_on_bluetooth_is_opened_by_the_makers_collection_only() {
        let on = |product: u16, col: u8, usage| {
            let mut c = taking(collection(0, col, usage), &[0x11], 19);
            c.ids = HidIds {
                vendor: 0x046D,
                product,
                interface: 0,
                bluetooth: true,
            };
            c.usb = "MADE-UP-ADDRESS".to_owned();
            c
        };
        let keys = on(0xB378, 1, (1, 6));
        let own = on(0xB378, 3, (0xFF43, 0x0202));
        let found = listed(&[keys.clone(), own.clone()]);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].0.model.name, "MX Keys S");
        // Of the keyboard nothing is opened but the maker's own collection.
        assert_eq!(paths(&found[0].1), ["path-0-3"]);
        assert_eq!(listed(&[keys]), Vec::new());
        // The same number on USB is another device.
        let mut usb = own;
        usb.ids.bluetooth = false;
        assert_eq!(listed(&[usb]), Vec::new());
    }

    /// A made-up model that answers with input reports.
    fn answering(usage: (u16, u16), reports: &'static [(u8, usize)]) -> Model {
        Model {
            vendor: 0x1532,
            product: 0x00AB,
            maker: "Made up",
            name: "Made up",
            kind: Kind::Mouse,
            plug: Plug::Receiver,
            family: Family::Razer,
            interface: 2,
            usage,
            channel: Channel::Interrupt {
                reports,
                limit: Duration::from_millis(1),
            },
            variant: 0,
            charging: false,
            wait: Duration::ZERO,
        }
    }

    // The collections of a VT7 MAX: `matheusgomes062/rvt` `e0454e07`, `docs/PROTOCOL.md` 29-41.
    #[test]
    fn a_mouse_whose_answers_are_fetched_is_one_collection_with_the_same_report_in_and_out() {
        let model = find(0x24AE, 0x1416).unwrap();
        let mut main = taking(collection(1, 4, (0xFF00, 0x0E)), &[6], 32);
        main.caps.input = 33;
        let keys = collection(1, 1, (1, 6));
        let status = taking(collection(1, 8, (0xFF00, 2)), &[7], 15);
        let all = [keys.clone(), main.clone(), status.clone()];
        assert_eq!(to_open(model, &main, &all), Some(vec![main.clone()]));
        assert_eq!(to_open(model, &keys, &all), None);
        assert_eq!(to_open(model, &status, &all), None);
        let wrong: [fn(&mut HidCollection); 4] = [
            |c| c.ids.interface = 2,
            |c| c.caps.input = 32,
            |c| c.caps.output = 65,
            |c| c.caps.output_numbers = vec![7],
        ];
        for (at, change) in wrong.iter().enumerate() {
            let mut other = main.clone();
            change(&mut other);
            assert_eq!(to_open(model, &other, &[]), None, "{at}");
        }
    }

    #[test]
    fn input_reports_need_the_makers_own_collection() {
        let model = answering((1, 2), &[(0, 64)]);
        let main = taking(collection(2, 1, (1, 2)), &[0], 64);
        assert_eq!(to_open(&model, &main, std::slice::from_ref(&main)), None);
        let model = answering((0xFF60, 0x61), &[(0, 32)]);
        let main = taking(collection(2, 1, (0xFF60, 0x61)), &[0], 32);
        let open = to_open(&model, &main, std::slice::from_ref(&main));
        assert_eq!(open, Some(vec![main.clone()]));
        let longer = taking(main, &[0], 64);
        assert_eq!(to_open(&model, &longer, &[]), None);
    }

    // docs/research/input/logitech.md, "Finding the HID interface": on Windows the short report (10, 6 bytes) and
    // the long one (11, 19 bytes) are in two collections, FF00:0001 and FF00:0002.
    #[test]
    fn reports_in_two_collections_open_both() {
        let model = answering((0xFF00, 1), &[(0x10, 6), (0x11, 19)]);
        let short = taking(collection(2, 1, (0xFF00, 1)), &[0x10], 6);
        let long = taking(collection(2, 2, (0xFF00, 2)), &[0x11], 19);
        let keys = taking(collection(2, 3, (1, 6)), &[0x11], 19);
        let all = [keys.clone(), long.clone(), short.clone()];
        let open = to_open(&model, &short, &all).unwrap();
        assert_eq!(paths(&open), ["path-2-1", "path-2-2"]);
        // Without the long one, or with only that of a keyboard, another device or another interface, it is left out.
        let mut other = long.clone();
        other.usb = "another".to_owned();
        let mut elsewhere = long;
        elsewhere.ids.interface = 1;
        for all in [vec![keys], vec![other], vec![elsewhere], vec![]] {
            assert_eq!(to_open(&model, &short, &all), None);
        }
        // Both in one collection.
        let both = taking(collection(2, 1, (0xFF00, 1)), &[0x10, 0x11], 19);
        assert_eq!(to_open(&model, &both, &[]).map(|o| o.len()), Some(1));
    }

    #[test]
    fn a_device_with_two_kinds_is_one_collection_of_the_maker_with_both() {
        let mut model = answering((0xFFC0, 1), &[]);
        model.channel = Channel::Both {
            feature: 256,
            output: 64,
        };
        let mut main = taking(collection(2, 1, (0xFFC0, 1)), &[0], 64);
        main.caps.feature = 257;
        let open = to_open(&model, &main, std::slice::from_ref(&main));
        assert_eq!(open, Some(vec![main.clone()]));
        let wrong: [fn(&mut HidCollection); 5] = [
            |c| c.caps.feature = 65,
            |c| c.caps.output = 33,
            |c| c.caps.output_numbers = vec![4],
            |c| c.ids.interface = 1,
            |c| c.caps.usage = 2,
        ];
        for (at, change) in wrong.iter().enumerate() {
            let mut other = main.clone();
            change(&mut other);
            assert_eq!(to_open(&model, &other, &[]), None, "{at}");
        }
        // A keyboard's collection is not opened, whatever reports it takes.
        model.usage = (1, 6);
        (main.caps.page, main.caps.usage) = (1, 6);
        assert_eq!(to_open(&model, &main, &[]), None);
    }

    // Synthetic collection, lengths including report ID from Ven0m0/steelseriesgg-rs 15572915,
    // src/devices/hid_reports.rs L1615-L1742.
    #[test]
    fn screen_checks_the_pair_again_on_the_listed_keyboard() {
        for (id, length) in [(0x1628, 645), (0x1640, 643)] {
            let mut main = taking(collection(1, 1, (0xFFC0, 1)), &[0], 64);
            main.ids.vendor = 0x1038;
            main.ids.product = id;
            main.caps.feature = length;
            let mut interface = listed(&[main.clone()]).pop().unwrap().0;
            let screen = crate::input::for_screen(&interface).unwrap();
            assert!(to_open(screen, &main, &[]).is_some());
            interface.ids.1 = 0x1642;
            assert!(crate::input::for_screen(&interface).is_err());
            if id == 0x1628 {
                main.caps.output = 64;
            } else {
                main.caps.feature = 642;
            }
            assert!(to_open(screen, &main, &[]).is_none());
            assert!(to_open(interface.model, &main, &[]).is_some());
        }
    }

    // derived-doc: eng1n88r/wooting 7d4c6ad0, docs/protocol.md, "Interfaces": a 60HE+ declares output reports 1 to 6 and a feature report 1 of 7 bytes.
    #[test]
    fn a_wooting_keyboard_is_one_collection_with_its_questions_and_reports() {
        let mut main = taking(collection(2, 1, (0xFF55, 1)), &[1, 2, 3, 4, 5, 6], 2046);
        (main.ids.vendor, main.ids.product) = (0x31E3, 0x1320);
        (main.caps.feature, main.caps.feature_numbers) = (8, vec![1]);
        let mut keys = collection(0, 1, (1, 6));
        keys.ids = main.ids;
        let found = listed(&[keys, main.clone()]);
        assert_eq!(paths(&found[0].1), ["path-2-1"]);
        assert_eq!(found[0].0.model.name, "60HE+");
        let wrong: [fn(&mut HidCollection); 5] = [
            |c| c.caps.feature = 9,
            |c| c.caps.feature_numbers = vec![2],
            |c| c.caps.output = 63,
            |c| c.caps.output_numbers = vec![1, 2],
            |c| c.caps.page = 0x1337,
        ];
        for (at, change) in wrong.iter().enumerate() {
            let mut other = main.clone();
            change(&mut other);
            assert_eq!(listed(&[other]), Vec::new(), "{at}");
        }
    }

    // One change for each thing that must close it (`docs/input-id-audit.md`, "Magnetic keys of MCHOSE").
    #[test]
    fn an_mchose_keyboard_is_opened_only_when_nothing_else_is_there() {
        let mut main = taking(collection(1, 1, (0x01, 0x00)), &[0], 64);
        (main.ids.vendor, main.ids.product) = (0x41E4, 0x2132);
        main.caps.input = 65;
        main.caps.usages = vec![(0x01, 0, 0), (0xFF00, 1, 1)];
        let found = listed(std::slice::from_ref(&main));
        assert_eq!(paths(&found[0].1), ["path-1-1"]);
        let mut beside = collection(1, 2, (0xFF00, 1));
        beside.ids = main.ids;
        assert_eq!(listed(&[main.clone(), beside]), Vec::new());
        let wrong: [fn(&mut HidCollection); 12] = [
            |c| c.ids.interface = 0,
            |c| c.ids.product = 0x2133,
            |c| c.caps.usage = 6,
            |c| c.caps.page = 0x0C,
            |c| c.caps.input = 33,
            |c| c.caps.output = 33,
            |c| c.caps.feature = 65,
            |c| c.caps.output_numbers = vec![1],
            |c| c.caps.usages.push((0x07, 0, 0xFF)),
            |c| c.caps.usages.push((0x0C, 0xE2, 0xE2)),
            |c| c.caps.usages.push((0x01, 0x30, 0x31)),
            |c| c.caps.usages.push((0x01, 0x07, 0x07)),
        ];
        for (at, change) in wrong.iter().enumerate() {
            let mut other = main.clone();
            change(&mut other);
            assert_eq!(listed(&[other]), Vec::new(), "{at}");
        }
        // Another maker's device in the same form stays closed.
        let mut other = main;
        (other.ids.vendor, other.ids.product) = (0x31E3, 0x1320);
        assert_eq!(listed(&[other]), Vec::new());
    }

    #[test]
    fn denied_unplugged_and_another_device_stay_apart() {
        assert_eq!(error(HidFailure::AccessDenied), HidError::PermissionDenied);
        assert_eq!(error(HidFailure::Unplugged), HidError::Unplugged);
        assert_eq!(error(HidFailure::Changed), HidError::NotTheListedInterface);
        let other = HidError::Os("Windows error 31".to_owned());
        assert_eq!(error(HidFailure::Win32(31)), other);
    }
}
