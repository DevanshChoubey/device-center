//! Razer Barracuda and `BlackShark` V2 Pro (2023), over their USB receiver: which there are, and their answers. What may be sent
//! is in [`super::guard::razer_pa`]. Sources: `docs/headset-id-audit.md`, "Razer with remote mode".

use super::guard::razer_pa::{Ask, BARRACUDA_SIDETONE_MAX, PRO_MINUTES, SIDETONE_MAX, X_MINUTES};
use super::models::{
    Extra, ExtraOffer, Family, LinuxRule, Model, NO_READ_BACK, NOT_KNOWN, Offer, Tried, Values,
};

const PRESETS: ExtraOffer = ExtraOffer {
    what: Extra::Preset,
    values: Values::Named(&[
        (0, "Default"),
        (7, "Game"),
        (8, "Music"),
        (9, "Movie"),
        (0xFF, "Custom"),
    ]),
};
/// Those for esports can be set by another program, and are only shown.
const PRO_PRESETS: ExtraOffer = ExtraOffer {
    what: Extra::Preset,
    values: Values::Named(&[(7, "Game"), (8, "Music"), (9, "Movie"), (0xFF, "Custom")]),
};
/// The presets for esports.
pub const ESPORTS: std::ops::RangeInclusive<u8> = 0xFA..=0xFE;
const CALLS: ExtraOffer = ExtraOffer {
    what: Extra::BlockCalls,
    values: Values::Switch,
};
/// `leag/razer-barracuda` ba3c537 heard nothing when it was changed.
const NO_SIDETONE: &str = "on a real one, changing it had no effect that could be heard";

/// Barracuda X of 2022, receiver 0552. On its interface 3 are also volume and other media keys, and no keyboard
/// (`leag/razer-barracuda` ba3c537, `docs/FIRMWARE_ANALYSIS.md` L100-L116: the descriptor in the receiver's firmware).
pub(super) const X: Model = Model {
    vendor: 0x1532,
    products: &[0x0552],
    maker: "Razer",
    name: "Barracuda X (2022)",
    family: Family::RazerRemote,
    interface: Some(3),
    usage: (0xFF00, 0),
    report: 1,
    sidetone: Offer::No(NO_SIDETONE),
    sidetone_max: 0,
    power_off: Offer::Change,
    power_off_choices: X_MINUTES,
    balance: false,
    curves: None,
    tried: Tried::ByOthers,
    linux_rule: LinuxRule::Interface(3),
    limiter: false,
    extras: &[PRESETS, CALLS],
};
/// The same headset with the other receiver (`nightdevx/barracuda-x-battery` 0511a01, `barracuda.py` L131-L194: a real one).
/// What else is on its interface is not listed.
pub(super) const X_OTHER: Model = Model {
    products: &[0x0550],
    usage: (0xFF00, 1),
    report: 2,
    linux_rule: LinuxRule::Without,
    ..X
};
/// Barracuda, receiver of 2021 (`TarikTopalovic/razer-barracuda-2.4-linux` cc57a8c, `FINDINGS.txt` L11-L83: a real one).
pub(super) const BARRACUDA: Model = Model {
    products: &[0x053C],
    name: "Barracuda",
    sidetone: Offer::No(NO_READ_BACK),
    power_off: Offer::No(NO_READ_BACK),
    power_off_choices: &[],
    tried: Tried::Seen,
    linux_rule: LinuxRule::Without,
    extras: &[],
    ..X
};
/// Barracuda with the newer receiver (`nanomad/openbarracuda` f98781e, `docs/protocol.md` L9-L115: a real one). Its sidetone has
/// a level that can be read back; whether it is on cannot, so that is not changed.
pub(super) const BARRACUDA_NEWER: Model = Model {
    products: &[0x0584],
    name: "Barracuda",
    report: 2,
    sidetone: Offer::Change,
    sidetone_max: BARRACUDA_SIDETONE_MAX,
    power_off: Offer::Change,
    power_off_choices: PRO_MINUTES,
    tried: Tried::ByOthers,
    ..BARRACUDA
};
/// Barracuda Pro (`HeyOkay/HaloBattery` ee15d11, `docs/protocols.md` L314-L318: a real one). The number of its interface is not
/// written down, so it is found by its page and report.
pub(super) const PRO: Model = Model {
    products: &[0x053A],
    name: "Barracuda Pro",
    interface: None,
    sidetone: Offer::No(NOT_KNOWN),
    power_off: Offer::No(NOT_KNOWN),
    ..BARRACUDA
};
/// `BlackShark` V2 Pro of 2023 (openrazer pull request 2862, 846cc49, `driver/razerblackshark_driver.h` L21-L325: every setting
/// written and read on a real one). What else is on its interface is not listed.
pub(super) const V2_PRO: Model = Model {
    products: &[0x0555],
    name: "BlackShark V2 Pro (2023)",
    usage: (0xFF00, 1),
    report: 2,
    sidetone: Offer::Change,
    sidetone_max: SIDETONE_MAX,
    power_off_choices: PRO_MINUTES,
    linux_rule: LinuxRule::Without,
    extras: &[PRO_PRESETS, CALLS],
    ..X
};
/// Two more receivers with the same frames, the second for Xbox (`HeyOkay/HaloBattery` ee15d11, `docs/protocols.md`
/// L4792-L4795). Nobody was seen to change anything over them.
pub(super) const V2_PRO_OTHERS: Model = Model {
    products: &[0x0583, 0x0A49],
    tried: Tried::ByNobody,
    ..V2_PRO
};

/// `BlackShark` V2 Pro for `PlayStation` (`Sapd/HeadsetControl` 580e62d, `lib/devices/razer_blackshark_v2_pro_ps.hpp` L31-L203,
/// L694-L806). It tells its battery by itself, when it is switched on and when the level changes. Media keys are on the
/// same interface; whether anything else is, is not said.
pub(super) const V2_PRO_PS: Model = Model {
    products: &[0x1014],
    name: "BlackShark V2 Pro for PlayStation",
    family: Family::RazerTells,
    interface: Some(3),
    usage: (0xFF00, 1),
    report: 2,
    ..PRO
};

/// Whether the receiver says that a headset is linked, in its answer to the question sent with `number`.
#[must_use]
pub fn linked(number: u8, report: &[u8]) -> Option<bool> {
    let (head, _) = report.split_at_checked(27)?;
    let [
        2,
        length,
        0x50,
        0x49,
        1,
        ..,
        0x50,
        0x49,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        0xE6,
        state,
    ] = head
    else {
        return None;
    };
    let named = head.get(12..15) == Some(&[0x0E, 0x80 | number, 0][..]);
    (named && *length >= 25).then_some(state & 8 != 0)
}

/// What a headset tells by itself, or says to another program: the number and its value.
#[must_use]
pub fn told(report: &[u8]) -> Option<(u8, u8)> {
    match report {
        [
            2,
            0x0E,
            0x50,
            0x49,
            8,
            _,
            _,
            _,
            _,
            _,
            4,
            0,
            id,
            1 | 2,
            1,
            value,
            ..,
        ] => Some((*id, *value)),
        _ => None,
    }
}

/// Whether a report has an answer, not news: some program asked the headset, and it answered.
#[must_use]
pub fn is_an_answer(report: &[u8]) -> bool {
    report
        .windows(12)
        .any(|w| w.starts_with(&[0x50, 0x49, 8]) && w.ends_with(&[1]))
}

/// What `report` says to `ask`: the values after the count. News that nobody asked for, and the answers to other questions,
/// which other programs get, too, are `None`.
///
/// An answer is `50 49 group number`, four bytes, the length in two, and then the data. Where the frame begins in a report
/// is not the same on every receiver, so its first bytes are looked for.
#[must_use]
pub fn reply(ask: Ask, report: &[u8]) -> Option<&[u8]> {
    /// The first bytes of an answer, and the length of its head.
    const MARK: [u8; 2] = [0x50, 0x49];
    const HEAD: usize = 10;
    let wanted = match ask {
        Ask::Link | Ask::Remote(_) => 0x0E,
        Ask::Read(_) | Ask::Write(..) => 0x08,
    };
    // One report can hold two.
    (1..report.len()).find_map(|at| {
        let frame = report.get(at..)?;
        let (head, rest) = frame.split_at_checked(HEAD)?;
        let [_, _, group, _, _, _, _, _, low, high] = head else {
            return None;
        };
        if !head.starts_with(&MARK) || *group != wanted {
            return None;
        }
        let data = rest.get(..usize::from(u16::from_le_bytes([*low, *high])))?;
        match (ask, data) {
            (Ask::Link, [2, 0, 0xE3, state]) => Some(std::slice::from_ref(state)),
            (Ask::Read(id), [said, 1, count, values @ ..]) if *said == id => {
                values.get(..usize::from(*count))
            }
            _ => None,
        }
    })
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::super::guard::razer_pa::{BATTERY, CHARGING};
    use super::*;

    /// An answer as `docs/research/headsets/sources.md`, "Razer Barracuda X (2022)", has it (derived-upstream:
    /// `nightdevx/barracuda-x-battery` 0511a01, `barracuda.py` L86-L118), after `head` bytes of a report.
    fn said(head: usize, group: u8, data: &[u8]) -> Vec<u8> {
        let mut out = vec![1; head];
        out.extend([0x50, 0x49, group, 8, 0, 0, 0, 0]);
        out.extend([u8::try_from(data.len()).unwrap(), 0]);
        out.extend(data);
        out.resize(64, 0);
        out
    }

    #[test]
    fn an_answer_is_known_by_its_group_and_its_number() {
        let battery = Ask::Read(BATTERY);
        let answer = said(3, 8, &[0x21, 1, 1, 73]);
        // The number is at byte 13, and the value at 16 (`TarikTopalovic/razer-barracuda-2.4-linux` cc57a8c).
        assert_eq!((answer[13], answer[16]), (0x21, 73));
        assert_eq!(reply(battery, &answer), Some(&[73][..]));
        assert_eq!(reply(Ask::Read(CHARGING), &answer), None);
        assert_eq!(reply(battery, &said(3, 8, &[0x21, 2, 1, 73])), None);
        assert_eq!(reply(battery, &said(3, 0x0E, &[0x21, 1, 1, 73])), None);
        // On a V2 Pro the number is at byte 12 (openrazer pull request 2862).
        let answer = said(2, 8, &[0x21, 1, 1, 73]);
        assert_eq!((answer[12], answer[15]), (0x21, 73));
        assert_eq!(reply(battery, &answer), Some(&[73][..]));
        for state in [0, 1] {
            let answer = said(3, 0x0E, &[2, 0, 0xE3, state]);
            assert_eq!(reply(Ask::Link, &answer), Some(&[state][..]));
        }
    }

    // One report can hold the news of something else, and then the answer.
    #[test]
    fn the_second_answer_of_a_report_is_found() {
        let mut two = said(3, 8, &[0x20, 2, 1, 1]);
        two.truncate(17);
        two.extend(&said(0, 8, &[0x21, 1, 1, 50])[..14]);
        assert_eq!(reply(Ask::Read(BATTERY), &two), Some(&[50][..]));
        // Cut off, it is no answer.
        two.truncate(two.len() - 1);
        assert_eq!(reply(Ask::Read(BATTERY), &two), None);
    }

    // Typed from `docs/research/headsets/sources.md`, "Razer BlackShark V2 Pro PlayStation".
    #[test]
    fn a_v2_pro_for_playstation_says_its_link_and_tells_its_battery() {
        let mut answer = vec![0; 64];
        answer[..5].copy_from_slice(&[2, 25, 0x50, 0x49, 1]);
        answer[12..17].copy_from_slice(&[0x0E, 0x85, 0, 0x50, 0x49]);
        answer[25..27].copy_from_slice(&[0xE6, 0x08]);
        assert_eq!(linked(5, &answer), Some(true));
        assert_eq!(linked(6, &answer), None);
        answer[26] = 0xF7;
        assert_eq!(linked(5, &answer), Some(false));
        // What follows the length is old.
        answer[1] = 24;
        assert_eq!(linked(5, &answer), None);
        let news = [2, 0x0E, 0x50, 0x49, 8, 0, 0, 0, 0, 0, 4, 0, 0x21, 2, 1, 64];
        assert_eq!(told(&news), Some((0x21, 64)));
        assert_eq!(told(&news[..15]), None);
        assert!(!is_an_answer(&news));
        assert!(is_an_answer(&said(3, 8, &[0x21, 1, 1, 73])));
    }

    proptest! {
        #[test]
        fn nothing_a_receiver_says_panics(bytes in proptest::collection::vec(any::<u8>(), 0..70)) {
            for ask in [Ask::Link, Ask::Read(BATTERY), Ask::Remote(true)] {
                let _ = (reply(ask, &bytes), linked(1, &bytes), told(&bytes), is_an_answer(&bytes));
            }
        }
    }
}
