//! Astro A50, over the USB cable of its base: which there are, and their answers. What may be sent is in
//! [`super::guard::astro`]. Sources: `docs/headset-id-audit.md`, "Astro".

use super::guard::astro::{Ask, GATES, LEVEL_MAX, PRESETS, REPORT};
use super::models::{
    DISAGREE, Extra, ExtraOffer, Family, LinuxRule, Model, NO_READ_BACK, NOT_KNOWN, ONE_SOURCE,
    Offer, Tried, Values,
};
use super::{Balance, BatteryReport, Charge, Invalid, percent};

const LEVEL: Values = Values::Level {
    min: 0,
    max: LEVEL_MAX,
};
const fn level(what: Extra) -> ExtraOffer {
    ExtraOffer {
        what,
        values: LEVEL,
    }
}

/// Generation 4, with the switch of the base on "PC" (`tdryer/eh-fifty` 57066cc, `eh_fifty.py`;
/// `demoriaan/astro-a50-control` 97312e5, `docs/PROTOCOL.md` L9-L24: real ones). On the other place it is 002B and has no
/// control channel.
pub(super) const FOUR: Model = Model {
    vendor: 0x9886,
    products: &[0x002C],
    maker: "Astro",
    name: "A50 (generation 4)",
    family: Family::AstroFour,
    interface: Some(6),
    usage: (0xFF32, 0x74),
    report: REPORT,
    sidetone: Offer::Change,
    sidetone_max: LEVEL_MAX,
    power_off: Offer::No(DISAGREE),
    power_off_choices: &[],
    balance: true,
    curves: None,
    tried: Tried::ByOthers,
    // Nothing else is on the interface (`docs/PROTOCOL.md` L9-L11).
    linux_rule: LinuxRule::Interface(6),
    limiter: false,
    extras: &[
        level(Extra::MicrophoneLevel),
        ExtraOffer {
            what: Extra::NoiseGate,
            values: Values::Named(&[
                (0, "Streaming"),
                (1, "Night"),
                (2, "Home"),
                (3, "Tournament"),
            ]),
        },
        ExtraOffer {
            what: Extra::Preset,
            values: Values::Named(&[(1, "Preset 1"), (2, "Preset 2"), (3, "Preset 3")]),
        },
        level(Extra::StreamMicrophone),
        level(Extra::StreamChat),
        level(Extra::StreamGame),
        level(Extra::StreamAux),
    ],
};
/// Generation 3 (`BenStein1/OpenAstroCC` 0d5857f, `docs/FINDINGS.md` L87-L116, `evidence/hid-report-descriptor.hex`: a real
/// one).
pub(super) const THREE: Model = Model {
    products: &[0x0015],
    name: "A50 (generation 3)",
    family: Family::AstroThree,
    power_off: Offer::No(NOT_KNOWN),
    extras: &[
        level(Extra::MicrophoneLevel),
        level(Extra::StreamMicrophone),
        level(Extra::StreamChat),
        level(Extra::StreamGame),
        level(Extra::StreamAux),
    ],
    ..FOUR
};
/// Generation 5 (`Sapd/HeadsetControl` 580e62d, `lib/devices/logitech_astro_a50.hpp` L15-L55). Nobody quotes the descriptor
/// of its interface, so Linux does not open it.
pub(super) const FIVE: Model = Model {
    vendor: 0x046D,
    products: &[0x0B1C],
    name: "A50 (generation 5)",
    family: Family::AstroFive,
    interface: Some(8),
    sidetone: Offer::No(NO_READ_BACK),
    sidetone_max: 0,
    power_off: Offer::No(NO_READ_BACK),
    tried: Tried::Seen,
    linux_rule: LinuxRule::Without,
    extras: &[],
    ..FOUR
};
/// The A50 X. One project reads its settings back (`nichtlegacy/AstroBar` 2791fd6, `A50XDevice.swift` L123-L174).
pub(super) const X: Model = Model {
    products: &[0x0B0B],
    name: "A50 X",
    sidetone: Offer::No(ONE_SOURCE),
    power_off: Offer::No(ONE_SOURCE),
    ..FIVE
};

/// What a report of the base says to a question.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reply<'a> {
    /// What follows the head of the answer. After a change it can be empty.
    Data(&'a [u8]),
    /// The base says that its headset does not answer.
    HeadsetOff,
    /// It refused.
    Refused,
    /// The answer to something else, or no answer.
    Other,
}

/// What `report` says to `ask`, which was sent with `counter`, on a base of `family`.
///
/// Every open program sees every answer, and an answer names its question only by two bits and, for some, by its first
/// bytes. Its length is sometimes wrong, so it is not used.
#[must_use]
pub fn reply(family: Family, ask: Ask, counter: u8, report: &[u8]) -> Reply<'_> {
    if family == Family::AstroFive {
        return five(ask, report);
    }
    let [REPORT, status, head, data @ ..] = report else {
        return Reply::Other;
    };
    if head >> 6 != counter {
        return Reply::Other;
    }
    match status {
        2 => {
            let named: &[u8] = match ask {
                Ask::Slider(s) => &[0x68, s.number()],
                Ask::SetSlider(s, _) => &[0x62, s.number()],
                Ask::Gate => &[0x6A],
                Ask::SetPreset(_) => &[0x67],
                Ask::Linked | Ask::Battery | Ask::Balance | Ask::Preset | Ask::SetGate(_) => &[],
            };
            data.strip_prefix(named).map_or(Reply::Other, Reply::Data)
        }
        // Accepted, without data: no answer to a question.
        0 if ask.changes() => Reply::Data(&[]),
        1 if data.windows(NO_HEADSET.len()).any(|w| w == NO_HEADSET) => Reply::HeadsetOff,
        0 | 1 => Reply::Refused,
        _ => Reply::Other,
    }
}

/// The start of the two error texts that mean that the headset did not answer (`Sapd/HeadsetControl` 580e62d,
/// `logitech_astro_a50_gen4.hpp` L46-L47).
const NO_HEADSET: &[u8] = b"HID_ERROR_SLAVE_";

/// An answer of a generation 5. The number of the question does not come back in it, only the command; a receipt has
/// length 3 (`Sapd/HeadsetControl` 580e62d, `logitech_astro_a50.hpp` L53-L54).
fn five(ask: Ask, report: &[u8]) -> Reply<'_> {
    let wanted = if ask == Ask::Battery { 0x06 } else { 0x0A };
    match report {
        [REPORT, 0x0C, length, 0, id, _, data @ ..] if *length > 3 && *id == wanted => {
            Reply::Data(data)
        }
        _ => Reply::Other,
    }
}

/// Whether the headset is on and linked (bit 1; bit 0 is that it stands in the base).
#[must_use]
pub fn linked(data: &[u8]) -> Option<bool> {
    data.first().map(|bits| bits & 2 != 0)
}

/// The battery of a generation 4: seven bits of percent, and one that says that it charges.
#[must_use]
pub fn battery(data: &[u8]) -> Option<Result<BatteryReport, Invalid>> {
    let raw = data.first()?;
    Some(level_of(raw & 0x7F, raw & 0x80 != 0))
}

/// The battery and the balance of a generation 3: groups of `02 field value 00`. A group with another number is not
/// reported.
#[must_use]
pub fn three(data: &[u8]) -> (Option<Result<BatteryReport, Invalid>>, Option<Balance>) {
    let field = |number: u8, at: usize| match data.get(at..at.saturating_add(4)) {
        Some([2, field, value, _]) if *field == number => Some(*value),
        _ => None,
    };
    (
        field(4, 12).and_then(|raw| battery(&[raw])),
        field(3, 8).map(|raw| balance(raw, u8::MAX)),
    )
}

/// The battery of a generation 5: percent, another level, and whether it stands in the base.
#[must_use]
pub fn five_battery(data: &[u8]) -> Option<Result<BatteryReport, Invalid>> {
    let [level, _, dock, ..] = data else {
        return None;
    };
    Some(level_of(*level, *dock != 0))
}

fn level_of(level: u8, charging: bool) -> Result<BatteryReport, Invalid> {
    percent(level).map(|charge: Charge| BatteryReport::Level {
        charge,
        charging: Some(charging),
    })
}

/// The balance: 0 is all chat, and `most` all game.
#[must_use]
pub fn balance(value: u8, most: u8) -> Balance {
    let (value, most) = (u16::from(value.min(most)), u16::from(most.max(1)));
    let half = most.checked_div(2).unwrap_or(0);
    let game = value
        .saturating_mul(100)
        .saturating_add(half)
        .checked_div(most)
        .and_then(|game| u8::try_from(game).ok())
        .unwrap_or(0);
    Balance {
        game,
        chat: 100u8.saturating_sub(game),
    }
}

/// The value of a setting that is in use now, which comes before the saved one.
///
/// # Errors
/// [`Invalid`] outside what the setting has.
pub fn setting(ask: Ask, data: &[u8]) -> Option<Result<u8, Invalid>> {
    let value = *data.first()?;
    let (what, known) = match ask {
        Ask::Gate => ("noise gate", value < GATES),
        Ask::Preset => ("equalizer preset", (1..=PRESETS).contains(&value)),
        Ask::Slider(_) => ("level", value <= LEVEL_MAX),
        Ask::Linked
        | Ask::Battery
        | Ask::Balance
        | Ask::SetSlider(..)
        | Ask::SetGate(_)
        | Ask::SetPreset(_) => return None,
    };
    Some(if known {
        Ok(value)
    } else {
        Err(Invalid {
            what,
            raw: u16::from(value),
        })
    })
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::super::guard::astro::Slider;
    use super::*;

    const FOUR: Family = Family::AstroFour;

    // derived-upstream: `docs/research/headsets/sources.md`, "Astro A50", with the place of each byte.
    #[test]
    fn an_answer_is_known_by_its_counter_and_its_first_bytes() {
        let side = Ask::Slider(Slider::Sidetone);
        assert_eq!(
            reply(FOUR, side, 1, &[2, 2, 0x44, 0x68, 5, 40, 30]),
            Reply::Data(&[40, 30])
        );
        for other in [
            &[2, 2, 0x84, 0x68, 5, 40, 30][..],
            &[2, 2, 0x44, 0x68, 4, 40, 30],
            &[3, 2, 0x44, 0x68, 5, 40, 30],
            &[2],
        ] {
            assert_eq!(reply(FOUR, side, 1, other), Reply::Other, "{other:?}");
        }
        let mut error = vec![2, 1, 0x40, 0, 0, 0, 9];
        error.extend(b"HID_ERROR_SLAVE_NO_SLAVE");
        assert_eq!(reply(FOUR, side, 1, &error), Reply::HeadsetOff);
        assert_eq!(reply(FOUR, side, 1, &error[..9]), Reply::Refused);
        // Accepted without data says nothing to a question.
        assert_eq!(reply(FOUR, side, 1, &[2, 0, 0x40]), Reply::Refused);
        let change = Ask::SetGate(1);
        assert_eq!(reply(FOUR, change, 1, &[2, 0, 0x40]), Reply::Data(&[]));
    }

    #[test]
    fn a_generation_3_has_its_battery_in_the_fourth_group() {
        let mut data = vec![2, 1, 0, 0, 2, 2, 3, 0, 2, 3, 255, 0, 2, 4, 0xB7, 0];
        let level = BatteryReport::Level {
            charge: Charge::Percent(55),
            charging: Some(true),
        };
        let all_game = Balance { game: 100, chat: 0 };
        assert_eq!(three(&data), (Some(Ok(level)), Some(all_game)));
        data[13] = 5;
        assert_eq!(three(&data), (None, Some(all_game)));
        assert_eq!(three(&[]), (None, None));
    }

    #[test]
    fn a_generation_5_answers_without_our_number_and_a_receipt_is_no_answer() {
        let answer = [2, 0x0C, 6, 0, 6, 0, 81, 80, 1, 0];
        let Reply::Data(data) = reply(Family::AstroFive, Ask::Battery, 1, &answer) else {
            panic!("no answer")
        };
        let level = BatteryReport::Level {
            charge: Charge::Percent(81),
            charging: Some(true),
        };
        assert_eq!(five_battery(data), Some(Ok(level)));
        for other in [[2, 0x0C, 3, 0, 6, 0x0C, 81], [2, 0x0C, 4, 0, 0x0A, 0x0C, 6]] {
            assert_eq!(
                reply(Family::AstroFive, Ask::Battery, 1, &other),
                Reply::Other
            );
        }
        assert_eq!(balance(0, 12), Balance { game: 0, chat: 100 });
        assert_eq!(balance(6, 12), Balance { game: 50, chat: 50 });
        assert_eq!(balance(255, 255), Balance { game: 100, chat: 0 });
    }

    #[test]
    fn a_level_above_100_is_no_level() {
        assert!(battery(&[101]).unwrap().is_err());
        assert!(
            setting(Ask::Slider(Slider::Sidetone), &[101])
                .unwrap()
                .is_err()
        );
        assert!(setting(Ask::Preset, &[0]).unwrap().is_err());
        assert_eq!(setting(Ask::Battery, &[1]), None);
    }

    proptest! {
        #[test]
        fn nothing_a_base_says_panics(bytes in proptest::collection::vec(any::<u8>(), 0..70), n in 0u8..4) {
            for family in [FOUR, Family::AstroThree, Family::AstroFive] {
                for ask in [Ask::Battery, Ask::Gate, Ask::SetPreset(1)] {
                    if let Reply::Data(data) = reply(family, ask, n, &bytes) {
                        let _ = (battery(data), three(data), five_battery(data), setting(ask, data), linked(data));
                    }
                }
            }
        }
    }
}
