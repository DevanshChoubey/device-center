//! Which mice this program is for. One entry for each maker; nothing here comes from who asks.

use dc_protocol::headsets::descriptor::Collection;
use dc_protocol::input::{Channel, Family, Kind, Model, Plug, atk, find, mchose, through_helper};

/// Usage pages from here on are the makers' own.
pub(crate) const OWN_PAGES: u16 = 0xFF00;

/// What this program must know of the mice of one maker. Its family has the rest in `dc-protocol`: the ids, interfaces,
/// collections and the reports that each mouse takes ([`Model`]), and the guard that says what may be sent
/// ([`dc_protocol::input::Frame`]).
struct Maker {
    family: Family,
    /// What shows that each id of the family that is no receiver is a mouse by its cable.
    cables: &'static str,
    /// Each receiver, and what shows that no keyboard can use it. One that is not here is not opened.
    receivers: &'static [(u16, u16, &'static str)],
    /// What may be on the interface beside pages of the maker's own.
    beside: &'static [(u16, u16)],
    /// The reports it answers with: number, and length without it.
    answers: &'static [(u8, usize)],
    /// Whether a report (the second) answers what was asked (the first).
    is_answer: fn(&[u8], &[u8]) -> bool,
}

static MAKERS: [Maker; 2] = [
    // ATK, VXE and VGN: `docs/input-id-audit.md`, "Linux: the helper program".
    Maker {
        family: Family::Atk,
        cables: "ATK HUB lists each as a mouse by its cable: the readings of its lists at the top of `atk/products.rs`",
        receivers: atk::RECEIVERS,
        // The mouse, a keyboard, the system keys and the media keys.
        beside: &[(1, 2), (1, 6), (1, 0x80), (0x0C, 1)],
        answers: &[(8, 16), (8, 63)],
        is_answer: atk::is_answer,
    },
    // MCHOSE, of its four protocols only the one of the V3 mice: `docs/input-id-audit.md`, "MCHOSE".
    Maker {
        family: Family::Mchose,
        cables: "M HUB lists each as a mouse by its cable: the readings of its lists at the top of `mchose/models.rs`",
        receivers: mchose::RECEIVERS,
        // No source shows what is there; the same as on other mice, and nothing else.
        beside: &[(1, 2), (1, 6), (1, 0x80), (0x0C, 1)],
        answers: &[(0x4D, 63)],
        is_answer: mchose::is_answer,
    },
];

impl Maker {
    /// What shows that nothing but a mouse is behind `model`. `None` when nothing does.
    fn why_a_mouse(&self, model: &Model) -> Option<&'static str> {
        let ids = (model.vendor, model.product);
        match model.plug {
            Plug::Cable => Some(self.cables),
            Plug::Receiver => {
                let mut all = self.receivers.iter();
                all.find(|r| (r.0, r.1) == ids).map(|r| r.2)
            }
            Plug::Bluetooth => None,
        }
    }
}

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
    let mouse = model.kind == Kind::Mouse && maker.why_a_mouse(model).is_some();
    (mouse && through_helper(model)).then_some(Mouse {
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

    /// Whether a collection may be on its interface: one of the maker's own, or a named one.
    pub(crate) fn may_have(self, c: Collection) -> bool {
        c.page >= OWN_PAGES || self.maker.beside.contains(&(c.page, c.usage))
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
            assert!(maker.beside.iter().all(|c| c.0 < OWN_PAGES));
            let all = || dc_protocol::input::models().filter(|m| m.family == maker.family);
            assert!(all().any(|m| mouse((m.vendor, m.product)).is_some()));
            for m in all().filter(|m| mouse((m.vendor, m.product)).is_some()) {
                let why = maker.why_a_mouse(m).unwrap();
                assert!(why.contains('`') && why.len() > 30, "{:04X}", m.product);
            }
        }
    }

    #[test]
    fn a_receiver_of_which_nothing_is_said_is_no_mouse_and_neither_is_bluetooth() {
        let known = find(0x373B, 0x101B).unwrap();
        let why = |m: &Model| MAKERS[0].why_a_mouse(m);
        assert!(why(known).is_some());
        let unknown = Model {
            product: 0x1159,
            ..*known
        };
        assert_eq!(why(&unknown), None);
        // Of MCHOSE's the two of which there is only a number.
        for (product, known) in [(0x1018, true), (0x101C, false), (0x101D, false)] {
            let model = find(0x3837, product).unwrap();
            assert_eq!(MAKERS[1].why_a_mouse(model).is_some(), known);
            assert_eq!(mouse((0x3837, product)).is_some(), known);
        }
        let bluetooth = Model {
            plug: Plug::Bluetooth,
            ..*known
        };
        assert_eq!(why(&bluetooth), None);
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
