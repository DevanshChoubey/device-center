//! Which mice this program is for. One entry for each maker; nothing here comes from who asks.

use dc_protocol::input::{Channel, Family, Kind, Model, Plug, atk, find, sends_keys_too};

/// What this program must know of the mice of one maker. Their ids, interfaces, collections and the reports they take are in the
/// list of the family in `dc-protocol`, and what may be sent to them is for the guard of the family.
struct Maker {
    family: Family,
    /// Whether nothing but a mouse is behind a model: no receiver that a keyboard can use.
    only_for_mice: fn(&Model) -> bool,
    /// Whether a report (the second) answers what was asked (the first).
    is_answer: fn(&[u8], &[u8]) -> bool,
    /// The reports it answers with: number, and length without it.
    answers: &'static [(u8, usize)],
}

static MAKERS: [Maker; 1] = [
    // ATK, VXE and VGN: `docs/input-id-audit.md`, "Linux: the helper program".
    Maker {
        family: Family::Atk,
        only_for_mice: atk::is_only_for_mice,
        is_answer: atk::is_answer,
        answers: &[(8, 16), (8, 63)],
    },
];

/// A mouse of the lists that this program may open.
#[derive(Clone, Copy)]
pub(crate) struct Mouse {
    pub(crate) model: &'static Model,
    maker: &'static Maker,
    /// The reports it takes.
    takes: &'static [(u8, usize)],
}

/// The mouse with these USB ids. `None` for any other device, and for a mouse that the app opens itself.
pub(crate) fn mouse(ids: (u16, u16)) -> Option<Mouse> {
    let model = find(ids.0, ids.1)?;
    let maker = MAKERS.iter().find(|m| m.family == model.family)?;
    let Channel::Interrupt { reports, .. } = model.channel else {
        return None;
    };
    let wired = matches!(model.plug, Plug::Cable | Plug::Receiver);
    let mouse = model.kind == Kind::Mouse && (maker.only_for_mice)(model);
    (wired && mouse && sends_keys_too(model)).then_some(Mouse {
        model,
        maker,
        takes: reports,
    })
}

impl Mouse {
    /// The reports it takes: number, and length without it.
    pub(crate) fn takes(self) -> &'static [(u8, usize)] {
        self.takes
    }

    /// Whether `report` is of a number and length that this mouse takes. Whether it may be sent is for the guard.
    pub(crate) fn fits(self, report: &[u8]) -> bool {
        is_one_of(self.takes, report)
    }

    /// The number of each report that has settings, out or in.
    pub(crate) fn numbers(self) -> impl Iterator<Item = u8> {
        self.takes.iter().chain(self.maker.answers).map(|r| r.0)
    }

    /// Whether a report with this number can be an answer. Any other is not looked at.
    pub(crate) fn answers_with(self, number: u8) -> bool {
        self.maker.answers.iter().any(|a| a.0 == number)
    }

    /// Whether `report` answers `asked`.
    pub(crate) fn is_answer(self, asked: &[u8], report: &[u8]) -> bool {
        is_one_of(self.maker.answers, report) && (self.maker.is_answer)(asked, report)
    }
}

/// Whether `report` has the number and the length of one of `all`.
fn is_one_of(all: &[(u8, usize)], report: &[u8]) -> bool {
    let split = report.split_first();
    split.is_some_and(|(number, rest)| all.contains(&(*number, rest.len())))
}

#[cfg(test)]
mod tests {
    use super::*;

    // What an entry must have: an answer always has a number, a place in the buffer, and the family is there once.
    #[test]
    fn each_maker_has_numbered_answers_that_fit_and_mice_of_its_own() {
        for maker in &MAKERS {
            assert_ne!(maker.answers.first(), None);
            for (number, length) in maker.answers {
                assert!(*number > 0 && *length < crate::wire::REPORT);
            }
            let same = |m: &&Maker| m.family == maker.family;
            assert_eq!(MAKERS.iter().filter(same).count(), 1);
            let mut all = dc_protocol::input::models().filter(|m| m.family == maker.family);
            assert!(all.any(|m| mouse((m.vendor, m.product)).is_some()));
        }
    }

    #[test]
    fn a_report_of_another_protocol_does_not_fit() {
        let (first, second) = (mouse((0x373B, 0x101B)), mouse((0x373B, 0x1216)));
        let (first, second) = (first.unwrap(), second.unwrap());
        let (short, long) = ([8; 17], [8; 64]);
        assert!(first.fits(&short) && !first.fits(&long));
        assert!(second.fits(&long) && !second.fits(&short));
        assert!(!first.fits(&[]) && !first.fits(&[1; 17]));
        assert!(first.answers_with(8) && !first.answers_with(1) && !first.answers_with(3));
    }
}
