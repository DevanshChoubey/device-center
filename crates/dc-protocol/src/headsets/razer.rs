//! Razer's newer headsets, over their USB receiver: which there are, and their answers. What may be sent is in
//! [`super::guard::razer`]. Sources: `docs/headset-id-audit.md`, "Razer".

use super::guard::razer::{Ask, LENGTH, MINUTES, REPORT, SIDETONE_MAX, xor};
use super::guard::razer_x;
use super::models::{
    Extra, ExtraOffer, Family, LinuxRule, Model, NO_READ_BACK, NOT_KNOWN, Offer, Tried, Values,
};

const PRESETS: ExtraOffer = ExtraOffer {
    what: Extra::Preset,
    values: Values::Named(&[(7, "Game"), (8, "Music"), (9, "Movie"), (0xFF, "Custom")]),
};
const CALLS: ExtraOffer = ExtraOffer {
    what: Extra::BlockCalls,
    values: Values::Switch,
};

/// `bbesli/Synapse-for-Linux` 89fac49, `docs/PROTOCOL.md` L15-L30: interface 3; also media keys, telephone buttons and the chip
/// maker's service channel, and no keyboard.
pub(super) const HYPERSPEED: Model = Model {
    vendor: 0x1532,
    products: &[0x0565],
    maker: "Razer",
    name: "BlackShark V2 HyperSpeed",
    family: Family::Razer,
    interface: Some(3),
    usage: (0xFF14, 0),
    report: REPORT,
    sidetone: Offer::Change,
    sidetone_max: SIDETONE_MAX,
    power_off: Offer::Change,
    power_off_choices: MINUTES,
    balance: false,
    curves: None,
    tried: Tried::ByOthers,
    linux_rule: LinuxRule::Interface(3),
    limiter: false,
    extras: &[
        ExtraOffer {
            what: Extra::Preset,
            values: Values::Named(&[
                (0, "Flat"),
                (7, "Game"),
                (8, "Music"),
                (9, "Movie"),
                (0xFF, "Custom"),
            ]),
        },
        CALLS,
        ExtraOffer {
            what: Extra::DongleLight,
            values: Values::Named(&[
                (0, "Nothing"),
                (1, "Connection"),
                (2, "Battery"),
                (3, "Warnings"),
            ]),
        },
    ],
};
/// Interface 3: `HeyOkay/HaloBattery` ee15d11, `docs/protocols.md`, "Razer Barracuda X Chroma" (two owners). What is on it:
/// `tochtlani/synapseless` 47c5b5b, `PROTOCOL.md` L5-L12; both list no keyboard.
pub(super) const CHROMA: Model = Model {
    products: &[0x0574],
    name: "Barracuda X Chroma",
    extras: &[PRESETS, CALLS],
    ..HYPERSPEED
};
/// `Sebax95/Razer-Kraken-V4-Pro-Battery-Detector-Linux` 02a9c8c, `README.md` L56-L59: interface 4 of the base. What else is on it
/// is not listed. Its sidetone cannot be read (`kraken` L463-L490).
pub(super) const KRAKEN: Model = Model {
    products: &[0x0568],
    name: "Kraken V4 Pro",
    interface: Some(4),
    sidetone: Offer::No(NO_READ_BACK),
    sidetone_max: 0,
    power_off: Offer::No(NOT_KNOWN),
    power_off_choices: &[],
    linux_rule: LinuxRule::Without,
    extras: &[PRESETS],
    ..HYPERSPEED
};

/// `HeyOkay/HaloBattery` ee15d11, `docs/protocols.md` L3029-L3045: interface 5; also media keys, telephone buttons and the chip
/// maker's service channel, and no keyboard.
pub(super) const V3_PRO: Model = Model {
    products: &[0x0577],
    name: "BlackShark V3 Pro",
    family: Family::RazerListening,
    interface: Some(5),
    linux_rule: LinuxRule::Interface(5),
    extras: &[
        ExtraOffer {
            what: Extra::NoiseControl,
            values: Values::Named(&[(0, "Off"), (1, "Noise cancelling"), (0x50, "Ambient sound")]),
        },
        ExtraOffer {
            what: Extra::NoiseLevel,
            values: Values::Level { min: 1, max: 4 },
        },
        ExtraOffer {
            what: Extra::Balance,
            values: Values::Balance { max: 20, step: 1 },
        },
        CALL_SOUND,
        FUNCTION_KEY,
    ],
    ..HYPERSPEED
};
pub(super) const V3: Model = Model {
    products: &[0x057A],
    name: "BlackShark V3",
    extras: &[CALL_SOUND, FUNCTION_KEY],
    ..V3_PRO
};
const CALL_SOUND: ExtraOffer = ExtraOffer {
    what: Extra::CallSound,
    values: Values::Named(&[(0, "Mixed"), (1, "Lower"), (2, "Muted")]),
};
const FUNCTION_KEY: ExtraOffer = ExtraOffer {
    what: Extra::FunctionKey,
    values: Values::Named(&[
        (0, "Game and chat"),
        (1, "Sidetone"),
        (2, "Footsteps"),
        (3, "Bluetooth volume"),
    ]),
};

/// The `BlackShark` V3 X, 1532:057D, and for Xbox, 1532:0A5B: a frame of its own in feature report 7. On its interface 0 are also
/// media keys, telephone buttons and a second page of the maker's, and no keyboard (`evyrx/blackshark-linux` a5bb564,
/// `PROTOCOL.md` L6-L18).
pub(super) const V3_X: Model = Model {
    products: &[0x057D, 0x0A5B],
    name: "BlackShark V3 X",
    family: Family::RazerFeature,
    interface: Some(0),
    usage: (0xFF82, 1),
    report: razer_x::REPORT,
    sidetone_max: razer_x::SIDETONE_MAX,
    power_off_choices: razer_x::MINUTES,
    linux_rule: LinuxRule::Interface(0),
    extras: &[
        ExtraOffer {
            what: Extra::NoiseFilter,
            values: Values::Switch,
        },
        ExtraOffer {
            what: Extra::PowerSaving,
            values: Values::Switch,
        },
    ],
    ..HYPERSPEED
};

/// What a fetched report of a `BlackShark` V3 X says to a question.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum XReply<'a> {
    /// Its answer: what follows the command.
    Answer(&'a [u8]),
    /// The question never ran.
    NeverRan,
    /// It is busy, or the report is another one.
    Other,
}

/// What `report` says to `ask`, sent with `counter`.
#[must_use]
pub fn x_reply(ask: razer_x::Ask, counter: u8, report: &[u8]) -> XReply<'_> {
    let [
        razer_x::REPORT,
        state,
        count,
        _,
        _,
        _,
        _,
        class,
        number,
        values @ ..,
    ] = report
    else {
        return XReply::Other;
    };
    let same = *count == counter && (*class, *number) == ask.command();
    let whole = report.get(LENGTH.saturating_sub(2)) == Some(&razer_x::total(report));
    match state {
        0 if same => XReply::NeverRan,
        2 if same && whole => XReply::Answer(values),
        _ => XReply::Other,
    }
}

/// What a report says to a question.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reply<'a> {
    /// Its answer: the values.
    Answer(&'a [u8]),
    /// It was refused.
    Refused,
    /// Another report: an answer to another program, or one nobody asked for.
    Other,
}

/// Whether the sum of `report` is right. The number of the report is left out of an answer's sum; one reader also takes the form
/// of a question (`bbesli/Synapse-for-Linux` 89fac49, `docs/PROTOCOL.md` L56-L59).
fn is_whole(report: &[u8]) -> bool {
    let end = LENGTH.saturating_sub(2);
    let sum = report.get(end).copied();
    let summed = |from: usize| report.get(from..end).map(xor);
    sum.is_some() && (summed(1) == sum || summed(0) == sum)
}

/// What a report says that nobody asked for: the number and its first value.
#[must_use]
pub fn news(report: &[u8]) -> Option<(u8, u8)> {
    let [
        REPORT,
        0x02,
        _,
        _,
        _,
        _,
        _,
        _,
        0x80,
        _,
        number,
        0x02,
        1..=0xFF,
        value,
        ..,
    ] = report
    else {
        return None;
    };
    is_whole(report).then_some((*number, *value))
}

/// What `report` says to `ask`, sent with `counter`.
#[must_use]
pub fn reply(ask: Ask, counter: u8, report: &[u8]) -> Reply<'_> {
    let [
        REPORT,
        state,
        count,
        _,
        _,
        _,
        _,
        _,
        0x80,
        _,
        number,
        kind,
        length,
        values @ ..,
    ] = report
    else {
        return Reply::Other;
    };
    if !is_whole(report) || *number != ask.number() || count & 0x1F != counter & 0x1F {
        return Reply::Other;
    }
    match (*state, *kind) {
        (0x05, _) => Reply::Refused,
        (0x02, 0x01) => values
            .get(..usize::from(*length))
            .map_or(Reply::Other, Reply::Answer),
        _ => Reply::Other,
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::super::guard::razer::BATTERY;
    use super::*;

    /// An answer as `bbesli/Synapse-for-Linux` 89fac49 `docs/PROTOCOL.md` L41-L59 has it (derived-upstream).
    fn report(state: u8, counter: u8, number: u8, kind: u8, values: &[u8]) -> Vec<u8> {
        let n = u8::try_from(values.len()).unwrap();
        let mut out = vec![
            2,
            state,
            0x60 | counter,
            0,
            0,
            0,
            0,
            0,
            0x80,
            0,
            number,
            kind,
            n,
        ];
        out.extend_from_slice(values);
        out.resize(62, 0);
        out.push(xor(&out[1..]));
        out.push(0);
        out
    }

    #[test]
    fn only_the_answer_to_this_question_is_taken() {
        let ask = Ask::read(BATTERY);
        assert_eq!(
            reply(ask, 5, &report(2, 5, 0x21, 1, &[68])),
            Reply::Answer(&[68])
        );
        assert_eq!(reply(ask, 5, &report(5, 5, 0x21, 1, &[])), Reply::Refused);
        // Another program's, one nobody asked for, another number, a wrong sum.
        assert_eq!(reply(ask, 5, &report(2, 6, 0x21, 1, &[68])), Reply::Other);
        assert_eq!(reply(ask, 5, &report(2, 5, 0x21, 2, &[68])), Reply::Other);
        assert_eq!(news(&report(2, 5, 0x21, 2, &[68])), Some((0x21, 68)));
        assert_eq!(news(&report(2, 5, 0x21, 1, &[68])), None);
        assert_eq!(reply(ask, 5, &report(2, 5, 0x2A, 1, &[1])), Reply::Other);
        let mut bad = report(2, 5, 0x21, 1, &[68]);
        bad[13] = 86;
        assert_eq!(reply(ask, 5, &bad), Reply::Other);
    }

    // Its answer to Razer Synapse (derived-upstream: `evyrx/blackshark-linux` a5bb564, `captures/synapse_restart.pcap`).
    #[test]
    fn a_v3_x_says_92_percent() {
        let mut answer = vec![7, 2, 3, 0, 0, 0, 2, 7, 0x80, 0, 0x5C];
        answer.resize(64, 0);
        answer[62] = 0xD9;
        let battery = razer_x::Ask::Battery;
        assert!(matches!(
            x_reply(battery, 3, &answer),
            XReply::Answer([0, 0x5C, ..])
        ));
        assert_eq!(x_reply(battery, 4, &answer), XReply::Other);
        assert_eq!(x_reply(razer_x::Ask::Charging, 3, &answer), XReply::Other);
        answer[62] = 0;
        assert_eq!(x_reply(battery, 3, &answer), XReply::Other);
        answer[1] = 0;
        assert_eq!(x_reply(battery, 3, &answer), XReply::NeverRan);
    }

    proptest! {
        // Rule B2: no report from a device may panic a parser.
        #[test]
        fn no_report_panics(bytes in proptest::collection::vec(any::<u8>(), 0..80), n in any::<u8>()) {
            let _ = (reply(Ask::read(BATTERY), n, &bytes), news(&bytes));
            let _ = x_reply(razer_x::Ask::Battery, n, &bytes);
            let _ = reply(Ask::read(BATTERY), n, &report(2, n & 0x1F, 0x21, 1, &bytes[..bytes.len().min(40)]));
        }
    }
}
