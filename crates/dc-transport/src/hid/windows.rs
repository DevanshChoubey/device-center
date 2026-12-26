//! Windows: dongles through the HID calls of `dc-transport-windows`, as the mice and keyboards
//! (`crate::input::windows`).
//!
//! A dongle's listed collection is opened for its output and input reports, so only one of the maker's own usage
//! pages is taken. Windows has no list of what its drivers know about a headset's battery that we read.

use dc_protocol::headsets::models::find;
use dc_transport_windows::hid::HidCollection;

use super::Dongle;
use crate::input::windows::identity;

/// The listed dongles among `all`, in a stable order, each with the collection to open.
fn listed(all: &[HidCollection]) -> Vec<(Dongle, HidCollection)> {
    let mut found: Vec<(Dongle, HidCollection)> = all
        .iter()
        .filter_map(|c| {
            let model = find(c.ids.vendor, c.ids.product)?;
            let fits = model.interface.is_none_or(|i| i == c.ids.interface)
                && model.is_on(c.caps.page, c.caps.usage)
                && c.caps.is_the_makers_own()
                && if model.asks_in_a_feature() {
                    c.caps.feature > 1 && c.caps.feature_numbers.contains(&model.report)
                } else {
                    c.caps.takes_output(model.report)
                };
            let dongle = Dongle {
                model,
                product: c.ids.product,
                identity: identity(c),
                node: c.path.clone(),
                interface: c.ids.interface,
                // Windows tells the longest report's length, and takes every report in that length.
                report_len: if model.asks_in_a_feature() {
                    c.caps.feature.checked_sub(1)?
                } else {
                    c.caps.output.checked_sub(1)?
                },
            };
            fits.then(|| (dongle, c.clone()))
        })
        .collect();
    found.sort_by(|(a, _), (b, _)| (&a.identity, &a.node).cmp(&(&b.identity, &b.node)));
    // Two collections of one interface with the same usage are one dongle.
    found.dedup_by(|(a, _), (b, _)| a.identity == b.identity);
    found
}

/// A report as the headset's code reads it: without the 0 Windows puts before one that has no number.
fn without_zero(mut report: Vec<u8>) -> Vec<u8> {
    if report.first() == Some(&0) {
        report.remove(0);
    }
    report
}

#[cfg(windows)]
pub use bus::WindowsHid;

#[cfg(windows)]
mod bus {
    use std::collections::VecDeque;
    use std::time::Duration;

    use dc_protocol::headsets::BatteryReport;
    use dc_protocol::headsets::guard::Frame;
    use dc_protocol::headsets::models::find;
    use dc_transport_windows::hid::{HidCollection, HidFailure, settle};
    use dc_transport_windows::{FeatureLink, ReportLink, hid_collections, next_reports};

    use super::{listed, without_zero};
    use crate::hid::{Dongle, HidBus, HidError, HidLink, SystemEntry};
    use crate::input::windows::error;

    /// The dongles of a Windows system.
    #[derive(Debug, Clone, Copy, Default)]
    pub struct WindowsHid;

    /// The collections of the listed interfaces that are plugged in.
    fn plugged() -> Result<Vec<HidCollection>, HidError> {
        hid_collections(&|ids| {
            find(ids.vendor, ids.product)
                .is_some_and(|m| m.interface.is_none_or(|i| i == ids.interface) && !ids.bluetooth)
        })
        .map_err(error)
    }

    /// What to open for `dongle`, if it is still the one that was found.
    fn same(dongle: &Dongle) -> Result<HidCollection, HidError> {
        let all = plugged()?;
        let there = all.iter().any(|c| c.path == dongle.node);
        match listed(&all).into_iter().find(|(d, _)| d == dongle) {
            Some((_, collection)) => Ok(collection),
            None if there => Err(HidError::NotTheListedInterface),
            None => Err(HidError::Unplugged),
        }
    }

    impl HidBus for WindowsHid {
        fn dongles(&self) -> Result<Vec<Dongle>, HidError> {
            Ok(listed(&plugged()?).into_iter().map(|(d, _)| d).collect())
        }

        fn system_battery(&self, _dongle: &Dongle) -> Option<BatteryReport> {
            None
        }

        fn system_entries(&self, _dongle: &Dongle) -> Vec<SystemEntry> {
            Vec::new()
        }

        fn open(&self, dongle: &Dongle) -> Result<Box<dyn HidLink>, HidError> {
            let collection = same(dongle)?;
            if dongle.model.asks_in_a_feature() {
                let link = FeatureLink::open(&collection).map_err(error)?;
                if same(dongle)? != collection {
                    return Err(HidError::NotTheListedInterface);
                }
                return Ok(Box::new(Fetched { link, collection }));
            }
            let link = ReportLink::open(&collection).map_err(error)?;
            // As for the mice and keyboards: looked up again before anything is sent.
            if same(dongle)? != collection {
                return Err(HidError::NotTheListedInterface);
            }
            Ok(Box::new(Link {
                open: [link],
                collection,
                report_len: dongle.report_len,
                waiting: VecDeque::new(),
            }))
        }
    }

    /// An open dongle.
    struct Link {
        open: [ReportLink; 1],
        collection: HidCollection,
        report_len: usize,
        waiting: VecDeque<Vec<u8>>,
    }

    /// Our word for the failure of a transfer.
    fn failed(collection: &HidCollection, failure: HidFailure) -> HidError {
        let still_listed =
            plugged().map_or(true, |all| all.iter().any(|c| c.path == collection.path));
        error(settle(failure, still_listed))
    }

    impl Link {
        fn failed(&self, failure: HidFailure) -> HidError {
            failed(&self.collection, failure)
        }
    }

    /// An open dongle that is asked in feature reports. It is opened for nothing else.
    struct Fetched {
        link: FeatureLink,
        collection: HidCollection,
    }

    impl HidLink for Fetched {
        fn write(&mut self, _frame: &Frame) -> Result<(), HidError> {
            Err(HidError::NotTheListedInterface)
        }

        fn read(&mut self, limit: Duration) -> Result<Option<Vec<u8>>, HidError> {
            std::thread::sleep(limit);
            Ok(None)
        }

        fn set_feature(&mut self, frame: &Frame) -> Result<(), HidError> {
            self.link
                .set(frame.bytes())
                .map_err(|e| failed(&self.collection, e))
        }

        fn feature_report(
            &mut self,
            report: u8,
            after: Duration,
        ) -> Result<Option<Vec<u8>>, HidError> {
            std::thread::sleep(after);
            self.link
                .get_numbered(report)
                .map(Some)
                .map_err(|e| failed(&self.collection, e))
        }

        fn input_report(
            &mut self,
            _report: u8,
            _after: Duration,
        ) -> Result<Option<Vec<u8>>, HidError> {
            Err(HidError::NotTheListedInterface)
        }
    }

    impl HidLink for Link {
        fn write(&mut self, frame: &Frame) -> Result<(), HidError> {
            let bytes = frame
                .padded(self.report_len)
                .ok_or(HidError::NotTheListedInterface)?;
            let [link] = &self.open;
            link.write(&bytes).map_err(|e| self.failed(e))
        }

        fn read(&mut self, limit: Duration) -> Result<Option<Vec<u8>>, HidError> {
            if self.waiting.is_empty() {
                let reports = next_reports(&self.open, limit).map_err(|e| self.failed(e))?;
                self.waiting.extend(reports.into_iter().map(without_zero));
            }
            Ok(self.waiting.pop_front())
        }

        fn set_feature(&mut self, _frame: &Frame) -> Result<(), HidError> {
            Err(HidError::NotTheListedInterface)
        }

        fn feature_report(
            &mut self,
            _report: u8,
            _after: Duration,
        ) -> Result<Option<Vec<u8>>, HidError> {
            Err(HidError::NotTheListedInterface)
        }

        fn input_report(
            &mut self,
            report: u8,
            after: Duration,
        ) -> Result<Option<Vec<u8>>, HidError> {
            std::thread::sleep(after);
            let [link] = &self.open;
            link.input(report).map(Some).map_err(|e| self.failed(e))
        }
    }
}

#[cfg(test)]
mod tests {
    use dc_transport_windows::hid::{HidCaps, HidIds};

    use super::*;

    /// A made-up Arctis Nova 7 Gen 2 dongle (1038:227E, interface 3, FFC0:0001, report 0 of 64 bytes:
    /// docs/headset-id-audit.md).
    fn nova() -> HidCollection {
        HidCollection {
            path: "path-1".to_owned(),
            ids: HidIds {
                vendor: 0x1038,
                product: 0x227E,
                interface: 3,
                bluetooth: false,
            },
            usb: "MADE-UP-1".to_owned(),
            caps: HidCaps {
                page: 0xFFC0,
                usage: 1,
                input: 65,
                output: 65,
                output_numbers: vec![0],
                ..HidCaps::default()
            },
        }
    }

    #[test]
    fn only_the_listed_collection_is_a_dongle() {
        let found = listed(&[nova()]);
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].0.product, found[0].0.report_len), (0x227E, 64));
        let wrong: [fn(&mut HidCollection); 5] = [
            |c| c.ids.interface = 4,
            |c| c.ids.product = 0xFFFF,
            |c| c.caps.page = 0x0C,
            |c| c.caps.output_numbers = vec![6],
            |c| c.caps.output = 0,
        ];
        for (at, change) in wrong.iter().enumerate() {
            let mut c = nova();
            change(&mut c);
            assert!(listed(&[c]).is_empty(), "{at}");
        }
    }

    // docs/headset-id-audit.md: the Cloud III S (03F0:02CC) is on usage page 01C0, which is not a maker's own.
    #[test]
    fn a_dongle_outside_the_makers_own_pages_is_left_out() {
        let model = dc_protocol::headsets::models::MODELS
            .iter()
            .find(|m| m.usage.0 < 0xFF00)
            .unwrap();
        let mut c = nova();
        c.ids = HidIds {
            vendor: model.vendor,
            product: model.products[0],
            interface: model.interface.unwrap(),
            bluetooth: false,
        };
        (c.caps.page, c.caps.usage) = model.usage;
        c.caps.output_numbers = vec![model.report];
        assert_eq!(listed(&[c]).len(), 0);
    }

    #[test]
    fn the_zero_before_a_report_without_number_is_taken_off() {
        assert_eq!(without_zero(vec![0, 0xB0, 1]), [0xB0, 1]);
        assert_eq!(without_zero(vec![0x11, 0, 1]), [0x11, 0, 1]);
        assert_eq!(without_zero(Vec::new()), [0u8; 0]);
    }

    #[test]
    fn the_identity_is_not_in_debug_output() {
        assert!(!format!("{:?}", listed(&[nova()])).contains("MADE-UP"));
    }
}
