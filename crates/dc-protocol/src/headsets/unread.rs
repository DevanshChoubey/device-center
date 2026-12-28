//! Changes that nothing can confirm: the headsets of the Arctis family that never say what they are set to. Approved by the owner on
//! 2026-12-26 ("Build all three"), as rule H2 in `docs/engineering-rules.md` describes it ("Send").
//!
//! What was sent is never shown as what the headset has. There is no old value, so nothing can be put back. The commands are on a list of
//! their own ([`SENT`]); [`super::guard::encode`] knows none of them on these models.
//!
//! | Models | Sidetone | Power-off timer, in minutes | Keep |
//! |---|---|---|---|
//! | Nova 7 (first firmware) | `39 l`, 0 to 3 | `A3 m` | the sources differ on its report, so not sent |
//! | 7+ | the same | the same | `09` |
//! | Arctis 1 Wireless | `35 1 0 l`, 1 to 18; off: `35` | `53 m` | `09` |
//! | Arctis 7 | the same | `51 m` | `09` |
//! | Arctis Pro Wireless | `39 AA l`, 0 to 9 | `3C AA t`, in steps of ten | one source, so not sent |
//!
//! A headset for the `PlayStation` (Nova 7P, 7P+) has no sidetone.

use super::guard::{Frame, Proof, Refusal, denied};
use super::models::{Family, Model};

/// What can be sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Unread {
    /// How loud you hear your own voice: one of the values of [`Offers::sidetone`].
    Sidetone(u8),
    /// Minutes until it switches itself off: one of [`Offers::power_off`]; 0 is never.
    PowerOff(u8),
    /// Keep what it has now, also what another program set.
    Keep,
}

/// What can be sent to a model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Offers {
    /// The levels as the headset numbers them, the lowest first; empty where it has none.
    pub sidetone: &'static [u8],
    /// Minutes, the shortest first; 0 is never.
    pub power_off: &'static [u8],
    /// Whether it can be told to keep them.
    pub keep: bool,
}

/// One command, on some models, with its sources.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sent {
    /// The USB product ids.
    pub products: &'static [u16],
    /// Its number, as in [`super::guard::Sent::command`].
    pub command: u32,
    /// What it does.
    pub name: &'static str,
    /// Two separate sources. One of them is official ([`crate::sources`]), or at least one is from a real headset.
    pub proofs: [Proof; 2],
}

macro_rules! hc {
    ($at:literal) => {
        Proof {
            url: concat!(
                "https://github.com/Sapd/HeadsetControl/blob/580e62d43a1f6bb9be0c2f90a589fc68a2ae6c25/lib/devices/",
                $at
            ),
            // Its settings were tried by the owners of the headsets who added them.
            real: true,
        }
    };
}
macro_rules! lam {
    ($at:literal) => {
        Proof {
            url: concat!(
                "https://github.com/elegos/Linux-Arctis-Manager/blob/1ccd4e47c2f4daf714c0dde88287c2b8b352070b/daemon/device-configs/",
                $at
            ),
            real: false,
        }
    };
}
const NOVA_SEVEN: &[u16] = &[0x2202, 0x2206, 0x223A, 0x227A];
const NOVA_SEVEN_P: &[u16] = &[0x220A];
const SEVEN_PLUS: &[u16] = &[0x220E, 0x2236];
const SEVEN_X_PLUS: &[u16] = &[0x2216];
const SEVEN_PLUS_ALL: &[u16] = &[0x220E, 0x2236, 0x2212, 0x2216];
const ONE: &[u16] = &[0x12B3, 0x12B6];
const SEVEN: &[u16] = &[0x1260, 0x12AD];
const PRO: &[u16] = &[0x1290];

const fn sent(
    products: &'static [u16],
    command: u32,
    name: &'static str,
    proofs: [Proof; 2],
) -> Sent {
    Sent {
        products,
        command,
        name,
        proofs,
    }
}

/// Everything that is sent this way.
pub static SENT: &[Sent] = &[
    sent(
        NOVA_SEVEN,
        0x39,
        "sidetone",
        [
            hc!("steelseries_arctis_nova_7.hpp#L184"),
            lam!("nova_7.yaml#L12-L18"),
        ],
    ),
    sent(
        NOVA_SEVEN,
        0xA3,
        "power-off timer",
        [
            hc!("steelseries_arctis_nova_7.hpp#L242"),
            lam!("base_arctis_nova_7.yaml#L61-L64"),
        ],
    ),
    sent(
        NOVA_SEVEN_P,
        0xA3,
        "power-off timer",
        [
            hc!("steelseries_arctis_nova_7p.hpp#L17-L43"),
            lam!("base_arctis_nova_7.yaml#L61-L64"),
        ],
    ),
    sent(
        SEVEN_PLUS,
        0x39,
        "sidetone",
        [
            hc!("steelseries_arctis_7_plus.hpp#L132-L153"),
            lam!("arctis_7_plus.yaml#L8-L16"),
        ],
    ),
    sent(
        SEVEN_X_PLUS,
        0x39,
        "sidetone",
        [
            hc!("steelseries_arctis_7_plus.hpp#L132-L153"),
            lam!("arctis_7x_plus.yaml#L9-L17"),
        ],
    ),
    sent(
        SEVEN_PLUS_ALL,
        0xA3,
        "power-off timer",
        [
            hc!("steelseries_arctis_7_plus.hpp#L163-L178"),
            lam!("base_arctis_7_plus.yaml#L57-L60"),
        ],
    ),
    sent(
        SEVEN_PLUS_ALL,
        0x09,
        "keep",
        [
            hc!("steelseries_arctis_7_plus.hpp#L92-L96"),
            lam!("base_arctis_7_plus.yaml#L62-L64"),
        ],
    ),
    sent(
        ONE,
        0x35,
        "sidetone",
        [
            hc!("steelseries_arctis_1.hpp#L76-L99"),
            lam!("base_arctis_1_wireless.yaml#L50-L55"),
        ],
    ),
    sent(
        ONE,
        0x53,
        "power-off timer",
        [
            hc!("steelseries_arctis_1.hpp#L101-L120"),
            lam!("base_arctis_1_wireless.yaml#L57-L61"),
        ],
    ),
    sent(
        ONE,
        0x09,
        "keep",
        [
            hc!("protocols/steelseries_protocol.hpp#L42"),
            lam!("base_arctis_1_wireless.yaml#L75-L77"),
        ],
    ),
    sent(
        SEVEN,
        0x35,
        "sidetone",
        [
            hc!("steelseries_arctis_7.hpp#L82-L105"),
            lam!("base_arctis_7.yaml#L31-L36"),
        ],
    ),
    sent(
        SEVEN,
        0x51,
        "power-off timer",
        [
            hc!("steelseries_arctis_7.hpp#L107-L125"),
            lam!("base_arctis_7.yaml#L38-L41"),
        ],
    ),
    sent(
        SEVEN,
        0x09,
        "keep",
        [
            hc!("protocols/steelseries_protocol.hpp#L42"),
            lam!("base_arctis_7.yaml#L113-L115"),
        ],
    ),
    sent(
        PRO,
        0x39,
        "sidetone",
        [
            hc!("steelseries_arctis_pro_wireless.hpp#L101-L120"),
            lam!("base_arctis_pro_wireless.yaml#L17-L21"),
        ],
    ),
    sent(
        PRO,
        0x3C,
        "power-off timer",
        [
            hc!("steelseries_arctis_pro_wireless.hpp#L122-L138"),
            lam!("base_arctis_pro_wireless.yaml#L35-L39"),
        ],
    ),
];

/// The timers that are offered; every one is a full number of ten minutes, as an Arctis Pro Wireless counts.
const MINUTES: &[u8] = &[0, 10, 30, 60, 90];

const fn offer(sidetone: &'static [u8], keep: bool) -> Offers {
    Offers {
        sidetone,
        power_off: MINUTES,
        keep,
    }
}

/// Not kept: `HeadsetControl` saves an equalizer of these with report 6 (`06 09`, `steelseries_arctis_nova_7.hpp` L409) and only a 227E
/// with `00 09`, which is what Linux-Arctis-Manager has for all of them.
static NOVA_OFFERS: Offers = offer(&[0, 1, 2, 3], false);
static NOVA_P_OFFERS: Offers = offer(&[], false);
static PLUS_OFFERS: Offers = offer(&[0, 1, 2, 3], true);
static WITHOUT_SIDETONE: Offers = offer(&[], true);
/// Of 18 levels. One source has a scale up to 100; nobody was seen to go above 18.
static OLDER_OFFERS: Offers = offer(&[0, 6, 12, 18], true);
static PRO_OFFERS: Offers = offer(&[0, 3, 6, 9], false);

/// What can be sent to `model`, which has this USB product id. `None` for one that can say what it is set to.
#[must_use]
pub fn offers(product: u16) -> Option<&'static Offers> {
    let has = |all: &[&[u16]]| all.iter().any(|p| p.contains(&product));
    if has(&[NOVA_SEVEN]) {
        Some(&NOVA_OFFERS)
    } else if has(&[NOVA_SEVEN_P]) {
        Some(&NOVA_P_OFFERS)
    } else if has(&[SEVEN_PLUS, SEVEN_X_PLUS]) {
        Some(&PLUS_OFFERS)
    } else if has(&[SEVEN_PLUS_ALL]) {
        Some(&WITHOUT_SIDETONE)
    } else if has(&[ONE, SEVEN]) {
        Some(&OLDER_OFFERS)
    } else if has(&[PRO]) {
        Some(&PRO_OFFERS)
    } else {
        None
    }
}

/// The report for `what`, when this very product may be sent it.
///
/// # Errors
/// [`Refusal`] for another product, a value that is not offered, and every command that is never sent.
pub fn encode(model: &Model, product: u16, what: Unread) -> Result<Frame, Refusal> {
    let (command, bytes) = report(model.family, what).ok_or(Refusal::NotOnModel(NOT_HERE))?;
    let offers = offers(product)
        .filter(|_| model.products.contains(&product))
        .ok_or(Refusal::NotOnModel(NOT_HERE))?;
    let fits = match what {
        Unread::Sidetone(level) => offers.sidetone.contains(&level),
        Unread::PowerOff(minutes) => offers.power_off.contains(&minutes),
        Unread::Keep => offers.keep,
    };
    if let Some(never) = denied(model.family, command) {
        return Err(Refusal::NeverSent(never));
    }
    let listed = |s: &&Sent| s.command == command && s.products.contains(&product);
    if !SENT.iter().any(|s| listed(&s)) {
        return Err(Refusal::NotListed(command));
    }
    if fits {
        Ok(Frame::unread(bytes))
    } else {
        Err(Refusal::Value(command))
    }
}

const NOT_HERE: &str = "this cannot be sent to this headset";

/// The number of the command, and its report with the report id first.
fn report(family: Family, what: Unread) -> Option<(u32, Vec<u8>)> {
    let (id, command, rest) = match (family, what) {
        (Family::NovaSteps, Unread::Sidetone(level)) => (0, 0x39, vec![level]),
        (Family::NovaSteps, Unread::PowerOff(minutes)) => (0, 0xA3, vec![minutes]),
        (Family::NovaSteps, Unread::Keep) => (0, 0x09, vec![]),
        (Family::ArctisOne | Family::ArctisSeven, Unread::Sidetone(0)) => (6, 0x35, vec![]),
        (Family::ArctisOne | Family::ArctisSeven, Unread::Sidetone(level)) => {
            (6, 0x35, vec![1, 0, level])
        }
        (Family::ArctisOne, Unread::PowerOff(minutes)) => (6, 0x53, vec![minutes]),
        (Family::ArctisSeven, Unread::PowerOff(minutes)) => (6, 0x51, vec![minutes]),
        (Family::ArctisOne | Family::ArctisSeven, Unread::Keep) => (6, 0x09, vec![]),
        (Family::ArctisPro, Unread::Sidetone(level)) => (0, 0x39, vec![0xAA, level]),
        (Family::ArctisPro, Unread::PowerOff(minutes)) => {
            (0, 0x3C, vec![0xAA, minutes.checked_div(10)?])
        }
        (Family::ArctisPro, Unread::Keep)
        | (
            Family::NovaPercent
            | Family::NovaFive
            | Family::NovaPro
            | Family::ArctisNine
            | Family::HidPp
            | Family::Centurion
            | Family::CenturionLater
            | Family::CorsairVoid
            | Family::CloudTwo
            | Family::CloudThreeS
            | Family::CloudThree
            | Family::CloudAlpha
            | Family::AudezeMaxwell
            | Family::Inzone
            | Family::InzoneBuds
            | Family::Razer
            | Family::RazerListening
            | Family::RazerFeature
            | Family::RazerRemote
            | Family::RazerTells
            | Family::AstroThree
            | Family::AstroFour
            | Family::AstroFive,
            _,
        ) => return None,
    };
    let mut bytes = vec![id, command];
    bytes.extend(rest);
    Some((u32::from(command), bytes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::headsets::guard::{self, Request};
    use crate::headsets::models::MODELS;
    use crate::sources::basis;

    fn of(product: u16) -> &'static Model {
        MODELS
            .iter()
            .find(|m| m.products.contains(&product))
            .unwrap()
    }

    fn bytes(product: u16, what: Unread) -> Result<Vec<u8>, Refusal> {
        encode(of(product), product, what).map(|f| f.bytes().to_vec())
    }

    // derived-doc: HeadsetControl 580e62d and Linux-Arctis-Manager 1ccd4e4, the lines at each entry of `SENT`.
    #[test]
    fn each_headset_gets_the_bytes_of_its_sources() {
        for (product, what, expected) in [
            (0x2202, Unread::Sidetone(3), &[0, 0x39, 3][..]),
            (0x227A, Unread::PowerOff(30), &[0, 0xA3, 30]),
            (0x220A, Unread::PowerOff(0), &[0, 0xA3, 0]),
            (0x220E, Unread::Keep, &[0, 0x09]),
            (0x2216, Unread::Sidetone(1), &[0, 0x39, 1]),
            (0x2212, Unread::PowerOff(90), &[0, 0xA3, 90]),
            (0x12B3, Unread::Sidetone(0), &[6, 0x35]),
            (0x12B6, Unread::Sidetone(18), &[6, 0x35, 1, 0, 18]),
            (0x12B3, Unread::PowerOff(10), &[6, 0x53, 10]),
            (0x12AD, Unread::Sidetone(6), &[6, 0x35, 1, 0, 6]),
            (0x1260, Unread::PowerOff(60), &[6, 0x51, 60]),
            (0x1260, Unread::Keep, &[6, 0x09]),
            (0x1290, Unread::Sidetone(9), &[0, 0x39, 0xAA, 9]),
            (0x1290, Unread::PowerOff(90), &[0, 0x3C, 0xAA, 9]),
        ] {
            assert_eq!(
                bytes(product, what).as_deref(),
                Ok(expected),
                "{product:#x}"
            );
        }
    }

    #[test]
    fn what_is_not_known_of_a_headset_is_not_sent_to_it() {
        for (product, what) in [
            // The PlayStation ones have no sidetone, and one source alone says how a Pro Wireless keeps something.
            (0x220A, Unread::Sidetone(1)),
            (0x2212, Unread::Sidetone(1)),
            (0x1290, Unread::Keep),
            (0x2202, Unread::Sidetone(4)),
            (0x12B3, Unread::Sidetone(19)),
            (0x1290, Unread::PowerOff(100)),
            (0x2202, Unread::PowerOff(91)),
        ] {
            assert!(bytes(product, what).is_err(), "{product:#x} {what:?}");
        }
        // Another product than the model has.
        assert!(encode(of(0x2202), 0x1290, Unread::Keep).is_err());
        for model in MODELS {
            for product in model.products {
                let reads = model.sidetone.is_change() || model.power_off.is_change();
                assert!(!reads || offers(*product).is_none(), "{product:#x}");
                let any = [Unread::Sidetone(0), Unread::PowerOff(0), Unread::Keep];
                let sends = any.iter().any(|w| encode(model, *product, *w).is_ok());
                assert_eq!(sends, offers(*product).is_some(), "{product:#x}");
                if sends {
                    // The ordinary way still takes none of them.
                    for request in [
                        Request::SetSidetone(0),
                        Request::SetPowerOff(0),
                        Request::Save,
                    ] {
                        assert!(guard::encode(model, request, None).is_err());
                    }
                }
            }
        }
    }

    #[test]
    fn every_command_has_its_sources_and_is_on_no_list_of_never() {
        for s in SENT {
            let id = u16::try_from(s.command).unwrap();
            assert_eq!(
                basis(id, s.name, s.proofs.map(|p| p.url)).lacks(id),
                None,
                "{}",
                s.name
            );
            let official = s
                .proofs
                .iter()
                .any(|p| crate::sources::official(p.url).is_some());
            assert!(official || s.proofs.iter().any(|p| p.real), "{}", s.name);
            for product in s.products {
                assert_eq!(denied(of(*product).family, s.command), None);
            }
        }
    }
}
