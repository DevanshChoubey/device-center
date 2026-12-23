//! What a device must look like, and what may go to it, on every system that shows its report descriptor.

use dc_protocol::headsets::descriptor;
use dc_protocol::input::{Channel, Model};

/// From here on a usage page is the maker's own.
const OWN_PAGES: u16 = 0xFF00;

/// Whether the descriptor has the listed collection, and the listed reports.
pub(super) fn has_the_report(model: &Model, bytes: &[u8]) -> bool {
    descriptor::parse(bytes).is_some_and(|d| {
        d.collections
            .iter()
            .any(|c| (c.page, c.usage) == model.usage)
            && match model.channel {
                Channel::Feature(len) => d.features.iter().any(|f| f.id == 0 && f.len() == len),
                // An interface that also carries what is typed or moved is not opened for its input reports.
                Channel::Interrupt { reports, .. } => {
                    d.collections.iter().all(|c| c.page >= OWN_PAGES)
                        && reports.iter().all(|(number, len)| {
                            d.outputs.iter().any(|o| (o.id, o.len()) == (*number, *len))
                        })
                }
            }
    })
}

/// Whether `bytes` are a report of `channel`, exactly as long as the device wants it. Nothing is filled up here.
pub(super) fn takes(channel: Channel, bytes: &[u8]) -> bool {
    match channel {
        Channel::Feature(length) => bytes.len() == length,
        Channel::Interrupt { reports, .. } => reports.iter().any(|(number, length)| {
            bytes.first() == Some(number) && bytes.len() == length.saturating_add(1)
        }),
    }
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
    use std::time::Duration;

    use super::*;

    const fn numbered(reports: &'static [(u8, usize)]) -> Channel {
        Channel::Interrupt {
            reports,
            limit: Duration::ZERO,
        }
    }

    #[test]
    fn only_a_report_of_the_listed_length_and_number_is_sent() {
        assert!(takes(Channel::Feature(3), &[1, 2, 3]));
        assert!(!takes(Channel::Feature(3), &[1, 2]));
        assert!(!takes(Channel::Feature(3), &[0, 1, 2, 3]));
        let channel = numbered(&[(5, 2), (6, 3)]);
        assert!(takes(channel, &[5, 0, 0]) && takes(channel, &[6, 0, 0, 0]));
        assert!(!takes(channel, &[5, 0, 0, 0]) && !takes(channel, &[7, 0, 0]));
        assert!(!takes(channel, &[]));
    }

    #[test]
    fn an_answer_starts_with_its_number_and_silence_is_empty() {
        assert_eq!(answer_with_number(&[(0, 2)], Some(vec![8, 9])), [0, 8, 9]);
        assert_eq!(answer_with_number(&[(5, 1)], Some(vec![5, 9])), [5, 9]);
        assert_eq!(answer_with_number(&[(0, 2)], None), Vec::<u8>::new());
    }
}
