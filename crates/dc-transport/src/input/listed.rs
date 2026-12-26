//! What a device must look like, and what may go to it, on every system that shows its report descriptor.

use dc_protocol::headsets::descriptor::Descriptor;
use dc_protocol::input::{Channel, Model, sends_keys_too};

use super::Layout;

/// From here on a usage page is the maker's own.
const OWN_PAGES: u16 = 0xFF00;

/// Whether the descriptor has the listed collection, and the listed reports.
fn has_the_report(model: &Model, d: &Descriptor) -> bool {
    d.collections
        .iter()
        .any(|c| (c.page, c.usage) == model.usage)
        && match model.channel {
            Channel::Feature(len) => has_feature(d, len),
            Channel::Both { feature, output } => {
                only_the_makers(d) && has_feature(d, feature) && has_output(d, 0, output)
            }
            // An interface that also carries what is typed or moved is not opened for its input reports.
            Channel::Interrupt { reports, .. } => {
                only_the_makers(d) && reports.iter().all(|r| has_output(d, r.0, r.1))
            }
        }
}

/// What the interface `number` with this descriptor says of itself.
pub(super) fn layout(number: u8, d: &Descriptor) -> Layout {
    Layout {
        number,
        collections: d.collections.iter().map(|c| (c.page, c.usage)).collect(),
    }
}

/// Whether the descriptor of an interface is that of `model`: with the listed reports, and nothing that is typed beside
/// them. One that sends keys, too, is found and not opened here ([`sends_keys_too`]): then it is enough that the maker's
/// collection is there.
pub(super) fn is_the_listed_one(model: &Model, d: &Descriptor) -> bool {
    if sends_keys_too(model) {
        has_the_makers_collection(model, d)
    } else {
        has_the_report(model, d)
    }
}

/// Whether the descriptor has the maker's collection of `model` with its reports, whatever else is beside it. For a
/// device that is not opened by it.
pub(super) fn has_the_makers_collection(model: &Model, d: &Descriptor) -> bool {
    let there = d
        .collections
        .iter()
        .any(|c| (c.page, c.usage) == model.usage && c.page >= OWN_PAGES);
    let Channel::Interrupt { reports, .. } = model.channel else {
        return false;
    };
    there && reports.iter().all(|r| has_output(d, r.0, r.1))
}

fn only_the_makers(d: &Descriptor) -> bool {
    d.collections.iter().all(|c| c.page >= OWN_PAGES)
}

fn has_feature(d: &Descriptor, length: usize) -> bool {
    d.features.iter().any(|f| f.id == 0 && f.len() == length)
}

fn has_output(d: &Descriptor, number: u8, length: usize) -> bool {
    d.outputs
        .iter()
        .any(|o| (o.id, o.len()) == (number, length))
}

/// An input report as [`Channel::Interrupt`] has it. The systems leave the number out when there is none, and an
/// answer that did not come is empty.
pub(super) fn answer_with_number(reports: &[(u8, usize)], report: Option<Vec<u8>>) -> Vec<u8> {
    let Some(mut report) = report else {
        return Vec::new();
    };
    if reports.iter().all(|r| r.0 == 0) {
        report.insert(0, 0);
    }
    report
}

#[cfg(test)]
mod tests {
    use dc_protocol::headsets::descriptor;

    use super::*;

    /// The configuration interface of an Apex 3 TKL. derived-upstream: gorkemgun/apex-3-tkl `2246f1c3`,
    /// `apex3_tkl/device.py` 20-23.
    const APEX: [u8; 37] = [
        0x06, 0xC0, 0xFF, 0x09, 0x01, 0xA1, 0x01, 0x06, 0xC1, 0xFF, 0x15, 0x00, 0x26, 0xFF, 0x00,
        0x75, 0x08, 0x09, 0xF0, 0x95, 0x40, 0x81, 0x02, 0x09, 0xF1, 0x95, 0x40, 0x91, 0x02, 0x09,
        0xF2, 0x96, 0x00, 0x01, 0xB1, 0x02, 0xC0,
    ];

    #[test]
    fn a_device_with_two_kinds_needs_both_and_nothing_that_is_typed() {
        let model = dc_protocol::input::find(0x1038, 0x1622).unwrap();
        let fits = |bytes: &[u8]| has_the_report(model, &descriptor::parse(bytes).unwrap());
        assert!(fits(&APEX));
        let mut other = APEX;
        // Another length of the feature report, then of the output report.
        other[32] = 2;
        assert!(!fits(&other));
        other = APEX;
        other[26] = 0x20;
        assert!(!fits(&other));
        // A keyboard collection on the same interface.
        let keys = [0x05, 0x01, 0x09, 0x06, 0xA1, 0x01, 0xC0];
        assert!(!fits(&[&APEX[..], &keys].concat()));
    }

    #[test]
    fn an_answer_starts_with_its_number_and_silence_is_empty() {
        assert_eq!(answer_with_number(&[(0, 2)], Some(vec![8, 9])), [0, 8, 9]);
        assert_eq!(answer_with_number(&[(5, 1)], Some(vec![5, 9])), [5, 9]);
        assert_eq!(answer_with_number(&[(0, 2)], None), Vec::<u8>::new());
    }
}
