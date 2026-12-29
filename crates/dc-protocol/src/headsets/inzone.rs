//! Sony INZONE headsets, over their USB receiver: which there are, and their answers. What may be sent is in
//! [`super::guard::inzone`].
//!
//! Report 2 carries `n` bytes of packets. An answer is `04 FF L 00 96 C3 address id kind tid tid values sum`, where `L` counts
//! what follows it. Sources: `docs/headset-id-audit.md`, "Sony INZONE".

use super::guard::inzone::{Ask, BUDS_MINUTES, MINUTES, Noise, REPORT, SIDETONE_MAX, sum};
use super::models::{
    Extra, ExtraOffer, Family, LinuxRule, Model, NOT_KNOWN, ONE_SOURCE, Offer, Tried, Values,
};
use super::{BatteryReport, Charge, Invalid};

/// The kinds of answer: to a question, and to a change (which only repeats what was sent).
const ANSWER: u8 = 0x10;
const ECHO: u8 = 0x20;
/// Who answers: the headset and the receiver.
const HEADSET: u8 = 0x14;
const RECEIVER: u8 = 0x12;
/// What stands for "nothing there" in place of a percentage.
const NONE: u8 = 0xFF;
/// The longest answer we read.
const LONGEST: u8 = 64;

const NOISE_CONTROL: ExtraOffer = ExtraOffer {
    what: Extra::NoiseControl,
    values: Values::Named(&[(0, "Off"), (1, "Noise cancelling"), (2, "Ambient sound")]),
};
const AMBIENT: ExtraOffer = ExtraOffer {
    what: Extra::AmbientLevel,
    values: Values::Level { min: 1, max: 20 },
};
const VOICES: ExtraOffer = ExtraOffer {
    what: Extra::VoiceFocus,
    values: Values::Switch,
};
const BALANCE: ExtraOffer = ExtraOffer {
    what: Extra::Balance,
    values: Values::Balance { max: 100, step: 10 },
};
const PROMPTS: ExtraOffer = ExtraOffer {
    what: Extra::VoicePrompts,
    values: Values::Switch,
};

/// `penguinwokrs/openinzone` 4dccfde, `docs/PROTOCOL.md` L374-L386: heard on real Buds; on a real H9 II `slauzinho/inzone-settings` 3806a2a, `PROTOCOL.md` L173.
const LANGUAGE: ExtraOffer = ExtraOffer {
    what: Extra::VoiceLanguage,
    values: Values::Named(&[(0, "English"), (1, "Japanese"), (2, "Chinese")]),
};

/// The H9 II (`slauzinho/inzone-settings` 3806a2a, `PROTOCOL.md` L11-L47: a real one; each change L164-L175).
pub(super) const H9_II: Model = Model {
    vendor: 0x054C,
    // With the receiver's switch on "PC". On the other place it is 0FA9 and has no control channel.
    products: &[0x0FA8],
    maker: "Sony",
    name: "INZONE H9 II",
    family: Family::Inzone,
    interface: Some(5),
    usage: (0xFF04, 1),
    report: REPORT,
    sidetone: Offer::Change,
    sidetone_max: SIDETONE_MAX,
    power_off: Offer::Change,
    power_off_choices: MINUTES,
    balance: false,
    curves: None,
    tried: Tried::ByOthers,
    // On the same interface: media keys, telephone buttons and the chip maker's service channel; no keyboard (L38-L47).
    linux_rule: LinuxRule::Interface(5),
    limiter: false,
    extras: &[
        NOISE_CONTROL,
        AMBIENT,
        VOICES,
        BALANCE,
        ExtraOffer {
            what: Extra::StartNoise,
            values: Values::Named(&[
                (0, "Off"),
                (1, "Noise cancelling"),
                (2, "Ambient sound"),
                (3, "As it was"),
            ]),
        },
        ExtraOffer {
            what: Extra::StartBluetooth,
            values: Values::Named(&[(0, "Off"), (1, "On"), (2, "As it was")]),
        },
        PROMPTS,
        LANGUAGE,
    ],
};
/// The Buds (`penguinwokrs/openinzone` 4dccfde, `docs/PROTOCOL.md` L26-L42, L202-L215, L314-L486: real ones).
pub(super) const BUDS: Model = Model {
    products: &[0x0EC2],
    name: "INZONE Buds",
    family: Family::InzoneBuds,
    power_off_choices: BUDS_MINUTES,
    extras: &[NOISE_CONTROL, AMBIENT, VOICES, BALANCE, PROMPTS, LANGUAGE],
    ..H9_II
};
/// The H5: only its battery (`penguinwokrs/openinzone` 4dccfde, L40-L42; a real one: `HeyOkay/HaloBattery` ee15d11,
/// `docs/protocols.md` L387-L393). Two sources differ on its usage, so any of the page is taken; its other collections are
/// not listed, so Linux does not open it.
pub(super) const H5: Model = Model {
    products: &[0x0EBF],
    name: "INZONE H5",
    usage: (0xFF04, 0),
    sidetone: Offer::No(ONE_SOURCE),
    sidetone_max: 0,
    power_off: Offer::No(NOT_KNOWN),
    power_off_choices: &[],
    tried: Tried::Seen,
    linux_rule: LinuxRule::Without,
    extras: &[],
    ..H9_II
};

/// One answer of the headset or the receiver.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Packet {
    address: u8,
    id: u8,
    kind: u8,
    tid: u16,
    values: Vec<u8>,
}

/// The bytes of the reports, until they make whole packets.
#[derive(Debug, Default)]
pub struct Stream(Vec<u8>);

impl Stream {
    /// Adds what a report carries. One with another number, or that claims more than it has, carries nothing.
    pub fn push(&mut self, report: &[u8]) {
        let [REPORT, length, rest @ ..] = report else {
            return;
        };
        if let Some(bytes) = rest.get(..usize::from(*length)) {
            self.0.extend_from_slice(bytes);
        }
    }

    /// The next whole packet whose sum is right.
    pub fn take(&mut self) -> Option<Packet> {
        loop {
            let start = self.0.iter().position(|b| *b == 0x04);
            self.0.drain(..start.unwrap_or(self.0.len()));
            let [_, 0xFF, length, ..] = self.0[..] else {
                if self.0.len() < 3 {
                    return None;
                }
                self.0.remove(0);
                continue;
            };
            // No answer here has more than a few values; a false start must not wait for bytes that never come.
            if length > LONGEST {
                self.0.remove(0);
                continue;
            }
            let end = usize::from(length).saturating_add(3);
            let packet = read(self.0.get(3..end)?);
            // What is no packet may hide the start of one.
            self.0.drain(..if packet.is_some() { end } else { 1 });
            if packet.is_some() {
                return packet;
            }
        }
    }
}

/// The packet in these bytes, if it has the right shape and sum.
fn read(bytes: &[u8]) -> Option<Packet> {
    let (end, summed) = bytes.split_last()?;
    let [0, 0x96, 0xC3, address, id, kind, low, high, values @ ..] = summed else {
        return None;
    };
    (sum(summed) == *end).then(|| Packet {
        address: *address,
        id: *id,
        kind: *kind,
        tid: u16::from_le_bytes([*low, *high]),
        values: values.to_vec(),
    })
}

/// The values of the answer to `ask`, sent with the number `tid`; `None` when `packet` is another one. For a change it is only
/// the echo of what was sent, which confirms nothing.
#[must_use]
pub fn answer(ask: Ask, tid: u16, packet: &Packet) -> Option<&[u8]> {
    let (id, change) = ask.id();
    let address = if ask == Ask::Link { RECEIVER } else { HEADSET };
    let kind = if change { ECHO } else { ANSWER };
    (packet.address == address && packet.id == id && packet.kind == kind && packet.tid == tid)
        .then_some(packet.values.as_slice())
}

/// Whether the receiver has its headset; `None` when it says something else.
#[must_use]
pub fn linked(values: &[u8]) -> Option<bool> {
    match values {
        [1, ..] => Some(true),
        // 2 is while it looks for a headset (`ugai/inzone-h9-gen1-headset-status` a7fa9dd, `protocol.rs` L32-L34).
        [0 | 2, ..] => Some(false),
        _ => None,
    }
}

/// The battery of a headset: how it stands, and the percentage. `FF` is a headset that is off.
///
/// # Errors
/// [`Invalid`] for a percentage above 100.
pub fn battery(values: &[u8]) -> Result<BatteryReport, Invalid> {
    match values {
        [_, NONE, ..] => Ok(BatteryReport::HeadsetOff),
        [0, level, ..] => super::percent(*level).map(|charge| BatteryReport::Level {
            charge,
            charging: Some(false),
        }),
        [1, level, ..] => super::percent(*level).map(|charge| BatteryReport::Level {
            charge,
            charging: Some(true),
        }),
        _ => Ok(BatteryReport::NotReported),
    }
}

/// The batteries of the Buds: left, right and case. A part that says `FF` reports nothing. Whether one charges is not said by
/// them at all, so neither do we (`penguinwokrs/openinzone` 4dccfde, `docs/PROTOCOL.md` L430-L486).
///
/// # Errors
/// [`Invalid`], for each part on its own.
pub fn buds_batteries(values: &[u8]) -> [Result<BatteryReport, Invalid>; 3] {
    [1usize, 3, 5].map(|at| match values.get(at) {
        None | Some(&NONE) => Ok(BatteryReport::NotReported),
        Some(level) => super::percent(*level).map(|charge: Charge| BatteryReport::Level {
            charge,
            charging: None,
        }),
    })
}

/// The four bytes of noise control. All must be as expected, because a change sends all of them again.
///
/// # Errors
/// [`Invalid`].
pub fn noise(values: &[u8]) -> Result<Noise, Invalid> {
    match values {
        [mode @ 0..=2, level @ 1..=20, 0xFF, voices @ 0..=1, ..] => Ok(Noise {
            mode: *mode,
            level: *level,
            voices: *voices == 1,
        }),
        other => Err(Invalid {
            what: "noise control",
            raw: u16::from(other.first().copied().unwrap_or(NONE)),
        }),
    }
}

/// The first byte of an answer, if it is at most `most`.
///
/// # Errors
/// [`Invalid`].
pub fn up_to(what: &'static str, most: u8, values: &[u8]) -> Result<u8, Invalid> {
    match values.first() {
        Some(v) if *v <= most => Ok(*v),
        other => Err(Invalid {
            what,
            raw: other.map_or(u16::MAX, |v| u16::from(*v)),
        }),
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    /// An answer packet, its sum worked out as `slauzinho/inzone-settings` 3806a2a `PROTOCOL.md` L66-L109 has it.
    fn packet(address: u8, id: u8, kind: u8, tid: u16, values: &[u8]) -> Vec<u8> {
        let [low, high] = tid.to_le_bytes();
        let body = [&[0, 0x96, 0xC3, address, id, kind, low, high][..], values].concat();
        let end = body.iter().fold(0u8, |s, b| s.wrapping_add(*b));
        let length = u8::try_from(body.len().saturating_add(1)).unwrap();
        [&[0x04, 0xFF, length][..], &body, &[end]].concat()
    }

    fn report(bytes: &[u8]) -> Vec<u8> {
        let mut out = vec![2, u8::try_from(bytes.len()).unwrap()];
        out.extend_from_slice(bytes);
        out.resize(64, 0);
        out
    }

    // 9 and the number of values (derived-upstream: the same lines).
    #[test]
    fn an_answer_counts_nine_and_its_values() {
        assert_eq!(packet(0x14, 4, 0x10, 1, &[0, 74])[2], 11);
        let mut stream = Stream::default();
        stream.push(&report(&packet(0x14, 4, 0x10, 0x1234, &[0, 74])));
        let p = stream.take().unwrap();
        assert_eq!(answer(Ask::Battery, 0x1234, &p), Some(&[0, 74][..]));
        assert_eq!(answer(Ask::Battery, 0x1235, &p), None);
        assert_eq!(answer(Ask::Balance, 0x1234, &p), None);
        assert_eq!(stream.take(), None);
    }

    #[test]
    fn a_notice_an_echo_and_the_receivers_own_answer_are_told_apart() {
        for (address, kind) in [(0x14, 0xA0), (0x14, 0x20), (0x12, 0x10)] {
            let mut stream = Stream::default();
            stream.push(&report(&packet(address, 0x23, kind, 7, &[5, 0xFF])));
            let p = stream.take().unwrap();
            assert_eq!(answer(Ask::Sidetone, 7, &p), None);
        }
    }

    #[test]
    fn packets_are_found_over_reports_and_behind_rubbish_and_a_wrong_sum_is_none() {
        let good = packet(0x14, 0x22, 0x10, 9, &[50]);
        let mut bad = good.clone();
        *bad.last_mut().unwrap() ^= 1;
        let mut stream = Stream::default();
        stream.push(&report(&[&[4, 1][..], &bad, &good[..5]].concat()));
        assert_eq!(stream.take(), None);
        stream.push(&report(&good[5..]));
        let p = stream.take().unwrap();
        assert_eq!(answer(Ask::Balance, 9, &p), Some(&[50][..]));
    }

    #[test]
    fn a_headset_that_is_off_has_no_level_and_an_unknown_state_is_not_guessed() {
        assert_eq!(battery(&[0, 0xFF]), Ok(BatteryReport::HeadsetOff));
        assert_eq!(battery(&[2, 40]), Ok(BatteryReport::NotReported));
        assert!(battery(&[0, 101]).is_err());
        assert_eq!(battery(&[]), Ok(BatteryReport::NotReported));
        let level = |p| {
            Ok(BatteryReport::Level {
                charge: Charge::Percent(p),
                charging: None,
            })
        };
        assert_eq!(
            buds_batteries(&[0, 82, 0, 0xFF, 1, 55]),
            [level(82), Ok(BatteryReport::NotReported), level(55)]
        );
    }

    #[test]
    fn noise_control_that_looks_different_is_never_written_back() {
        assert_eq!(
            noise(&[2, 10, 0xFF, 1]),
            Ok(Noise {
                mode: 2,
                level: 10,
                voices: true
            })
        );
        for odd in [
            &[3, 10, 0xFF, 0][..],
            &[1, 0, 0xFF, 0],
            &[1, 10, 0, 0],
            &[1, 10, 0xFF],
        ] {
            assert!(noise(odd).is_err(), "{odd:02x?}");
        }
    }

    proptest! {
        // Rule B2: no report from a device may panic a parser, and it ends.
        #[test]
        fn no_report_panics(reports in proptest::collection::vec(
            proptest::collection::vec(prop_oneof![Just(4u8), Just(0xFF), any::<u8>()], 0..70), 0..4,
        )) {
            let mut stream = Stream::default();
            for r in &reports {
                stream.push(r);
                stream.push(&report(&r[..r.len().min(62)]));
            }
            while let Some(p) = stream.take() {
                let _ = (battery(&p.values), noise(&p.values), linked(&p.values));
            }
        }
    }
}
