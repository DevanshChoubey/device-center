//! The Audeze Maxwell and Maxwell 2: their dongles and their answers. What may be sent is in
//! [`super::guard::maxwell`].
//!
//! A reply comes as input report 7, asked for (`GET_REPORT`): `07 len route` and `len` bytes of a stream
//! of messages `05 kind length body`. Sources: `docs/headset-id-audit.md`, "Audeze Maxwell".

use super::guard::maxwell::{Ask, MINUTES, PROMPTS_MAX, SIDETONE_MAX};
use super::models::{
    Extra, ExtraOffer, Family, LinuxRule, Model, ONE_SOURCE, Offer, Tried, Values,
};
use super::{Charge, Invalid};

/// The input report that carries the replies.
pub const REPLY_REPORT: u8 = 0x07;
/// The longest message we keep.
const MAX_MESSAGE: usize = 1024;
/// A response to a request.
const RESPONSE: u8 = 0x5B;
/// A result that comes after the response.
const RESULT: u8 = 0x5D;

/// The noise filter of the microphone (audezeforlinux e158a4e, `docs/PROTOCOL.md` L136; audezectl f6dc2c5 L203).
const FILTER: ExtraOffer = ExtraOffer {
    what: Extra::NoiseFilter,
    values: Values::Named(&[(0, "Off"), (1, "Low"), (2, "High")]),
};

/// The loudness of the spoken messages. Its author changed it and read it back on a real one with the `PlayStation` dongle (audezectl f6dc2c5,
/// `docs/PROTOCOL.md` L28). `audezeforlinux` has another name for the setting, from reading the firmware alone.
const PROMPTS: ExtraOffer = ExtraOffer {
    what: Extra::VoicePrompts,
    values: Values::Level {
        min: 0,
        max: PROMPTS_MAX,
    },
};

const fn maxwell(products: &'static [u16], name: &'static str) -> Model {
    Model {
        vendor: 0x3329,
        products,
        maker: "Audeze",
        name,
        family: Family::AudezeMaxwell,
        // Its number changes: 0 on a first Maxwell (audezectl f6dc2c5, `docs/PROTOCOL.md` L59-L62); on a Maxwell 2 it is
        // 5 while the headset is on and 0 while it is off (audezeforlinux e158a4e, `docs/PROTOCOL.md` L13).
        interface: None,
        usage: (0xFF13, 1),
        report: 0x06,
        sidetone: Offer::Change,
        sidetone_max: SIDETONE_MAX,
        power_off: Offer::Change,
        power_off_choices: MINUTES,
        balance: false,
        curves: None,
        tried: Tried::ByOthers,
        linux_rule: LinuxRule::Without,
        limiter: true,
        extras: &[FILTER, PROMPTS],
    }
}

/// A Maxwell 2. Its limiter always says 0x80 (audezeforlinux e158a4e, `docs/PROTOCOL.md` L137-L152), and no source shows its
/// timer changed on a real one (`maxwell2/protocol.py` L235-L257 there refuses to).
const fn second(products: &'static [u16]) -> Model {
    Model {
        power_off: Offer::No(ONE_SOURCE),
        power_off_choices: &[],
        limiter: false,
        // Nobody was seen to change the spoken messages on one.
        extras: &[FILTER],
        // Its collections while the headset is on: no keyboard (audezeforlinux e158a4e, `docs/DEVICE.md` L26-L51). Nobody
        // lists those of the interface 0 it has while the headset is off.
        linux_rule: LinuxRule::Interface(5),
        ..maxwell(products, "Maxwell 2")
    }
}

/// The `PlayStation` dongle, on which each change was tried (audezectl f6dc2c5, `docs/PROTOCOL.md` L15-L31). Its
/// interface also has the media keys and the telephone buttons, and no keyboard (L59-L62), so Linux may open it.
pub(super) const PS_DONGLE: Model = Model {
    linux_rule: LinuxRule::Whole,
    ..maxwell(&[0x4B19], "Maxwell")
};
/// The Xbox dongle: its id is in the maker's app; its battery was read, no change was tried.
pub(super) const XBOX_DONGLE: Model = Model {
    tried: Tried::ByNobody,
    ..maxwell(&[0x4B18], "Maxwell")
};
/// The Xbox dongle of a Maxwell 2: a real one (audezeforlinux e158a4e, `docs/DEVICE.md` L3-L10; the changes: `docs/PROTOCOL.md`
/// L69-L92, L136).
pub(super) const SECOND_XBOX_DONGLE: Model = second(&[0x4B28]);
/// Its `PlayStation` dongle (`HeadsetControl` 580e62d, `audeze_maxwell2.hpp` L27-L31): no change was tried.
pub(super) const SECOND_PS_DONGLE: Model = Model {
    tried: Tried::ByNobody,
    ..second(&[0x4B29])
};

/// One message of the headset or the dongle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    kind: u8,
    body: Vec<u8>,
}

/// The fresh bytes of the replies, until they make whole messages.
#[derive(Debug, Default)]
pub struct Stream(Vec<u8>);

impl Stream {
    /// Adds what a reply report has that is new for a question asked on `route`: a reply has the route of its request.
    /// A report with another number or route, or a length of 0, has nothing.
    pub fn push(&mut self, route: u8, report: &[u8]) {
        let [REPLY_REPORT, length, from, rest @ ..] = report else {
            return;
        };
        if *from != route {
            return;
        }
        if let Some(fresh) = rest.get(..usize::from(*length)) {
            self.0.extend_from_slice(fresh);
        }
    }

    /// The next whole message.
    pub fn take(&mut self) -> Option<Message> {
        loop {
            let start = self.0.iter().position(|b| *b == 0x05);
            self.0.drain(..start.unwrap_or(self.0.len()));
            let [_, kind, low, high, ..] = self.0[..] else {
                return None;
            };
            let size = usize::from(u16::from_le_bytes([low, high])).saturating_add(4);
            if size > MAX_MESSAGE {
                self.0.remove(0);
                continue;
            }
            let body = self.0.get(4..size)?.to_vec();
            self.0.drain(..size);
            return Some(Message { kind, body });
        }
    }
}

/// What a reply says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    /// The battery level; `None` for the 0 a Maxwell says for a moment after it is switched on.
    Battery(Option<Charge>),
    /// The dongle answered for itself.
    Dongle,
    /// The value of a setting.
    Value(u8),
    /// The power-off timer in minutes; 0 is never.
    Minutes(u8),
    /// A change was taken.
    Done,
    /// The request was refused.
    Refused,
}

/// Whether the volume limiter is on, by what key 0x28 reads (audezectl f6dc2c5, `docs/PROTOCOL.md` L205).
///
/// # Errors
/// [`Invalid`] for any other value.
pub fn limiter(raw: u8) -> Result<bool, Invalid> {
    match raw {
        0x87 | 0x88 => Ok(true),
        0x8D | 0x8E => Ok(false),
        other => Err(Invalid {
            what: "volume limiter",
            raw: u16::from(other),
        }),
    }
}

/// The value of the timer: whether it is on, and the seconds, twice. The halves must agree.
fn minutes(value: &[u8]) -> Result<u8, Invalid> {
    let bad = |raw| Invalid {
        what: "power-off timer",
        raw,
    };
    let [on, 0, low, high, again @ ..] = value else {
        return Err(bad(u16::MAX));
    };
    let seconds = u16::from_le_bytes([*low, *high]);
    if again.len() >= 4 && value.get(..4) != again.get(..4) {
        return Err(bad(seconds));
    }
    match on {
        0 => Ok(0),
        1 if seconds.checked_rem(60) == Some(0) && seconds > 0 => seconds
            .checked_div(60)
            .and_then(|m| u8::try_from(m).ok())
            .ok_or(bad(seconds)),
        _ => Err(bad(seconds)),
    }
}

/// What `message` answers to `ask`; `None` when it is no answer to it.
#[must_use]
pub fn answer(ask: Ask, message: &Message) -> Option<Result<Answer, Invalid>> {
    let status =
        |status: u8, answer: Answer| Some(Ok(if status == 0 { answer } else { Answer::Refused }));
    let (kind, body) = (message.kind, message.body.as_slice());
    match ask {
        Ask::Battery => match (kind, body) {
            (RESULT, [0xD6, 0x0C, 0, _, level, ..]) => Some(match level {
                0 => Ok(Answer::Battery(None)),
                raw => super::percent(*raw).map(|c| Answer::Battery(Some(c))),
            }),
            (RESPONSE, [0xD6, 0x0C, state, ..]) if *state != 0 => Some(Ok(Answer::Refused)),
            _ => None,
        },
        // The dongle has no battery, and says so with an error.
        Ask::Dongle => match (kind, body) {
            (RESPONSE, [0xD6, 0x0C, state, ..]) if *state != 0 => Some(Ok(Answer::Dongle)),
            _ => None,
        },
        Ask::SidetoneLevel | Ask::Preset | Ask::Limiter | Ask::NoiseFilter | Ask::Prompts => {
            match (kind, body) {
                (RESPONSE, [0x01, 0x09, key, 0, state, value, ..]) if *key == key_of(ask) => {
                    status(*state, Answer::Value(*value))
                }
                _ => None,
            }
        }
        Ask::SidetoneOn => match (kind, body) {
            (RESPONSE, [0x83, 0x2C, state, key, 0, value, ..]) if *key == key_of(ask) => {
                status(*state, Answer::Value(*value))
            }
            _ => None,
        },
        Ask::PowerOff => match (kind, body) {
            (RESPONSE, [0x83, 0x2C, state, key, 0, value @ ..]) if *key == key_of(ask) => {
                if *state == 0 {
                    Some(minutes(value).map(Answer::Minutes))
                } else {
                    Some(Ok(Answer::Refused))
                }
            }
            _ => None,
        },
        Ask::SetSidetoneLevel(_)
        | Ask::SetPreset(_)
        | Ask::SetNoiseFilter(_)
        | Ask::SetPrompts(_) => match (kind, body) {
            (RESPONSE, [0x00, 0x09, key, 0, state, ..]) if *key == key_of(ask) => {
                status(*state, Answer::Done)
            }
            _ => None,
        },
        Ask::SetSidetoneOn(_) | Ask::SetPowerOff(_) => match (kind, body) {
            (RESPONSE, [0x82, 0x2C, state, key, 0, ..]) if *key == key_of(ask) => {
                status(*state, Answer::Done)
            }
            _ => None,
        },
    }
}

/// The setting key or parameter `ask` is about.
fn key_of(ask: Ask) -> u8 {
    use super::guard::maxwell::{
        KEY_LIMITER, KEY_NOISE_FILTER, KEY_PRESET, KEY_PROMPTS, KEY_SIDETONE_LEVEL,
        PARAM_POWER_OFF, PARAM_SIDETONE_ON,
    };
    match ask {
        Ask::Battery | Ask::Dongle => 0,
        Ask::Preset | Ask::SetPreset(_) => KEY_PRESET,
        Ask::Limiter => KEY_LIMITER,
        Ask::NoiseFilter | Ask::SetNoiseFilter(_) => KEY_NOISE_FILTER,
        Ask::Prompts | Ask::SetPrompts(_) => KEY_PROMPTS,
        Ask::SidetoneLevel | Ask::SetSidetoneLevel(_) => KEY_SIDETONE_LEVEL,
        Ask::SidetoneOn | Ask::SetSidetoneOn(_) => PARAM_SIDETONE_ON,
        Ask::PowerOff | Ask::SetPowerOff(_) => PARAM_POWER_OFF,
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    /// A reply report with these fresh bytes, as `07 len 80`.
    fn report(fresh: &[u8]) -> Vec<u8> {
        let mut out = vec![7, u8::try_from(fresh.len()).unwrap(), 0x80];
        out.extend_from_slice(fresh);
        out.resize(62, 0);
        out
    }

    fn all(reports: &[Vec<u8>]) -> Vec<Message> {
        let mut stream = Stream::default();
        for r in reports {
            stream.push(0x80, r);
        }
        std::iter::from_fn(|| stream.take()).collect()
    }

    // The battery reply of audezectl f6dc2c5 `docs/PROTOCOL.md` L186 and audezeforlinux e158a4e
    // `docs/PROTOCOL.md` L96-L101 (derived-upstream).
    #[test]
    fn the_battery_comes_after_an_acknowledgement() {
        let replies = all(&[report(&[
            5, 0x5B, 3, 0, 0xD6, 0x0C, 0, 5, 0x5D, 5, 0, 0xD6, 0x0C, 0, 0, 83,
        ])]);
        assert_eq!(replies.len(), 2);
        assert_eq!(answer(Ask::Battery, &replies[0]), None);
        assert_eq!(
            answer(Ask::Battery, &replies[1]),
            Some(Ok(Answer::Battery(Some(Charge::Percent(83)))))
        );
    }

    // A message can be split over two reports, and bytes after the fresh length are old.
    #[test]
    fn messages_are_put_together_and_old_bytes_dropped() {
        let mut old = report(&[5, 0x5D, 5, 0]);
        old[7..11].copy_from_slice(&[0xD6, 0x0C, 0, 99]);
        let replies = all(&[old, report(&[0xD6, 0x0C, 0, 0, 40]), report(&[])]);
        assert_eq!(
            answer(Ask::Battery, &replies[0]),
            Some(Ok(Answer::Battery(Some(Charge::Percent(40)))))
        );
        assert_eq!(replies.len(), 1);
    }

    // audezectl f6dc2c5 `docs/PROTOCOL.md` L80-L82 (derived-upstream).
    #[test]
    fn a_reply_on_another_route_is_not_taken() {
        let mut stream = Stream::default();
        stream.push(0, &report(&[5, 0x5B, 3, 0, 0xD6, 0x0C, 2]));
        assert_eq!(stream.take(), None);
    }

    #[test]
    fn a_level_of_zero_is_no_level_and_over_a_hundred_is_invalid() {
        let level = |n| all(&[report(&[5, 0x5D, 5, 0, 0xD6, 0x0C, 0, 0, n])]).remove(0);
        assert_eq!(
            answer(Ask::Battery, &level(0)),
            Some(Ok(Answer::Battery(None)))
        );
        assert!(matches!(answer(Ask::Battery, &level(101)), Some(Err(_))));
    }

    #[test]
    fn the_settings_are_read_by_their_own_key() {
        let msg = |bytes: &[u8]| all(&[report(bytes)]).remove(0);
        let level = msg(&[5, 0x5B, 6, 0, 1, 9, 0x2C, 0, 0, 7]);
        assert_eq!(
            answer(Ask::SidetoneLevel, &level),
            Some(Ok(Answer::Value(7)))
        );
        assert_eq!(answer(Ask::Preset, &level), None);
        let on = msg(&[5, 0x5B, 6, 0, 0x83, 0x2C, 0, 7, 0, 1]);
        assert_eq!(answer(Ask::SidetoneOn, &on), Some(Ok(Answer::Value(1))));
        assert_eq!(answer(Ask::PowerOff, &on), None);
        let refused = msg(&[5, 0x5B, 5, 0, 0, 9, 0x2C, 0, 1]);
        assert_eq!(
            answer(Ask::SetSidetoneLevel(1), &refused),
            Some(Ok(Answer::Refused))
        );
    }

    // 900 seconds as audezectl read them on a real one (`docs/PROTOCOL.md` L209).
    #[test]
    fn the_timer_is_minutes_and_its_halves_must_agree() {
        assert_eq!(minutes(&[1, 0, 0x84, 3, 1, 0, 0x84, 3]), Ok(15));
        assert_eq!(minutes(&[1, 0, 0x84, 3]), Ok(15));
        assert_eq!(minutes(&[0, 0, 0, 0]), Ok(0));
        for bad in [
            &[1, 0, 0x84, 3, 1, 0, 0x3C, 0][..],
            &[1, 0, 0x85, 3],
            &[1, 0, 0, 0],
            &[2, 0, 0x3C, 0],
            &[1, 0, 0x60, 0x54],
            &[1],
        ] {
            assert!(minutes(bad).is_err(), "{bad:02x?}");
        }
    }

    #[test]
    fn the_limiter_is_on_off_or_unknown() {
        assert_eq!(limiter(0x88), Ok(true));
        assert_eq!(limiter(0x8E), Ok(false));
        assert!(limiter(0x80).is_err());
    }

    proptest! {
        // Rule B2: no report from a device may panic a parser.
        #[test]
        fn no_report_panics_the_maxwells(reports in proptest::collection::vec(
            proptest::collection::vec(any::<u8>(), 0..70), 0..4,
        )) {
            for ask in [Ask::Battery, Ask::Dongle, Ask::SidetoneLevel, Ask::SidetoneOn, Ask::PowerOff,
                Ask::SetPreset(1), Ask::SetPowerOff(0)] {
                for m in all(&reports) {
                    let _ = answer(ask, &m);
                }
            }
        }
    }
}
