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
//! | Nova 4 | `39 l`, 0 to 3 | `A3 m` | `09` |
//! | Nova Elite, Nova Pro Omni | `38 1 l`, 1 to 10; off: `38 0 1`; an Elite also `39` for its other microphone | can be read | with the last change of the others |
//! | `GameBuds` | `39 l`, 0 to 10 | can be read | the same |
//!
//! The 7+ and the Nova 4 also take the ten bands of their equalizer, `33` and a byte for each. **Not the first Nova 7:** its sources differ on how
//! many steps a decibel has.
//!
//! Beside these some take a microphone level, the light of the muted microphone, Bluetooth and more ([`Offers::extras`]).
//!
//! A headset for the `PlayStation` (Nova 7P, 7P+) has no sidetone.

use super::extras::{ExtraOffer, Values, offer_of};
use super::guard::{Frame, Proof, Refusal, denied};
use super::models::{Extra, Family, Model};

/// What can be sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Unread {
    /// How loud you hear your own voice: one of the values of [`Offers::sidetone`].
    Sidetone(u8),
    /// Minutes until it switches itself off: one of [`Offers::power_off`]; 0 is never.
    PowerOff(u8),
    /// One of [`Offers::extras`].
    Extra(Extra, u8),
    /// The gain of each of its ten bands, the lowest first, in half decibels: from -24 to 24. All of them go out in one report.
    Bands([i8; 10]),
    /// Keep what it has now, also what another program set.
    Keep,
}

/// The gain of a band goes this far up and down, in half decibels: 12 dB, as the maker's description of these headsets has it.
pub const BAND_LIMIT: i8 = 24;

/// What can be sent to a model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Offers {
    /// The levels as the headset numbers them, the lowest first; empty where it has none.
    pub sidetone: &'static [u8],
    /// Minutes, the shortest first; 0 is never. Empty where the headset says its timer.
    pub power_off: &'static [u8],
    /// Its further settings that it does not say.
    pub extras: &'static [ExtraOffer],
    /// The frequency of each band of its equalizer in hertz, the lowest first; empty where the bands cannot be sent.
    pub bands: &'static [u16],
    /// Whether it can be told to keep them.
    pub keep: bool,
    /// Whether it says its other settings.
    pub says_others: bool,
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
/// The same project later.
macro_rules! hc_new {
    ($at:literal) => {
        Proof {
            url: concat!(
                "https://github.com/Sapd/HeadsetControl/blob/17fc34ffe23904e6396646e036d8133670608d3e/lib/devices/",
                $at
            ),
            real: true,
        }
    };
}
macro_rules! asm {
    ($at:literal) => {
        Proof {
            url: concat!(
                "https://github.com/loteran/Arctis-Sound-Manager/blob/cf5ece805f6ddc3077c94ff961bba224980d6bff/src/arctis_sound_manager/devices/",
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
const ONE: &[u16] = &[0x12B3, 0x12B6, 0x12D0, 0x12D2];
const SEVEN: &[u16] = &[0x1260, 0x12AD];
const NOVA_SEVEN_ALL: &[u16] = &[0x2202, 0x2206, 0x223A, 0x227A, 0x220A];
const ELITE: &[u16] = &[0x2244, 0x2270];
const OMNI: &[u16] = &[0x2290];
const ELITE_AND_OMNI: &[u16] = &[0x2244, 0x2270, 0x2290];
const BUDS: &[u16] = &[0x230A, 0x2317];
const NOVA_FOUR: &[u16] = &[0x12F2, 0x12F6];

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
        NOVA_SEVEN_ALL,
        0x37,
        "microphone level",
        [
            hc!("steelseries_arctis_nova_7.hpp#L367-L384"),
            lam!("base_arctis_nova_7.yaml#L30-L33"),
        ],
    ),
    sent(
        NOVA_SEVEN_ALL,
        0xAE,
        "light of the muted microphone",
        [
            hc!("steelseries_arctis_nova_7.hpp#L346-L363"),
            lam!("base_arctis_nova_7.yaml#L56-L59"),
        ],
    ),
    sent(
        NOVA_SEVEN_ALL,
        0xB2,
        "Bluetooth when switched on",
        [
            hc!("steelseries_arctis_nova_7.hpp#L399-L407"),
            lam!("base_arctis_nova_7.yaml#L66-L69"),
        ],
    ),
    sent(
        NOVA_SEVEN_ALL,
        0xB3,
        "sound during a call",
        [
            hc!("steelseries_arctis_nova_7.hpp#L415-L434"),
            lam!("base_arctis_nova_7.yaml#L71-L78"),
        ],
    ),
    sent(
        ELITE_AND_OMNI,
        0x38,
        "sidetone",
        [
            lam!("base_arctis_nova_elite.yaml#L87-L91"),
            hc_new!("steelseries_arctis_nova_pro_omni.hpp#L142-L170"),
        ],
    ),
    // Not an Omni: it has no such microphone (the first source, `nova_pro_omni.yaml` L15).
    sent(
        ELITE,
        0x39,
        "sidetone of the microphone in the ear cup",
        [
            lam!("nova_elite.yaml#L11-L20"),
            asm!("nova_elite.yaml#L518-L528"),
        ],
    ),
    sent(
        ELITE_AND_OMNI,
        0x37,
        "microphone level",
        [
            lam!("base_arctis_nova_elite.yaml#L80-L83"),
            asm!("nova_pro_omni.yaml#L137"),
        ],
    ),
    sent(
        ELITE_AND_OMNI,
        0x43,
        "line-out",
        [
            lam!("base_arctis_nova_elite.yaml#L142-L145"),
            asm!("nova_elite.yaml#L74"),
        ],
    ),
    sent(
        OMNI,
        0x3C,
        "noise filter",
        [
            lam!("nova_pro_omni.yaml#L41-L47"),
            asm!("nova_pro_omni.yaml#L470-L484"),
        ],
    ),
    sent(
        BUDS,
        0x39,
        "sidetone",
        [
            lam!("base_arctis_gamebuds_dongle.yaml#L114-L117"),
            asm!("gamebuds.yaml#L263-L278"),
        ],
    ),
    sent(
        BUDS,
        0x37,
        "microphone level",
        [
            lam!("base_arctis_gamebuds_dongle.yaml#L109-L112"),
            asm!("gamebuds.yaml#L253-L262"),
        ],
    ),
    sent(
        NOVA_FOUR,
        0x39,
        "sidetone",
        [
            lam!("base_arctis_nova_4.yaml#L67-L74"),
            asm!("nova_4.yaml#L133-L143"),
        ],
    ),
    sent(
        NOVA_FOUR,
        0xA3,
        "power-off timer",
        [
            lam!("base_arctis_nova_4.yaml#L93-L96"),
            asm!("nova_4.yaml#L154-L166"),
        ],
    ),
    sent(
        NOVA_FOUR,
        0x37,
        "microphone level",
        [
            lam!("base_arctis_nova_4.yaml#L62-L65"),
            asm!("nova_4.yaml#L124-L132"),
        ],
    ),
    sent(
        NOVA_FOUR,
        0xAE,
        "light of the muted microphone",
        [
            lam!("base_arctis_nova_4.yaml#L98-L108"),
            asm!("nova_4.yaml#L144-L153"),
        ],
    ),
    sent(
        NOVA_FOUR,
        0x09,
        "keep",
        [
            lam!("base_arctis_nova_4.yaml#L39-L41"),
            hc!("protocols/steelseries_protocol.hpp#L42"),
        ],
    ),
    sent(
        SEVEN_PLUS_ALL,
        0x33,
        "equalizer",
        [
            hc!("steelseries_arctis_7_plus.hpp#L252-L284"),
            lam!("base_arctis_7_plus.yaml#L36-L50"),
        ],
    ),
    // Both from the maker's own description of it, which they name: `base_arctis_nova_4_tx` (the second in L3-L7, the first in
    // `docs/v3-backlog.md` L421).
    sent(
        NOVA_FOUR,
        0x33,
        "equalizer",
        [
            lam!("base_arctis_nova_4.yaml#L76-L91"),
            asm!("nova_4.yaml#L92-L97"),
        ],
    ),
];

/// The timers that are offered; every one is a full number of ten minutes, as an Arctis Pro Wireless counts.
const MINUTES: &[u8] = &[0, 10, 30, 60, 90];

const fn offer(sidetone: &'static [u8], keep: bool) -> Offers {
    Offers {
        sidetone,
        power_off: MINUTES,
        extras: &[],
        bands: &[],
        keep,
        says_others: false,
    }
}

const fn microphone(max: u8) -> ExtraOffer {
    // 0 is silence, which is the headset's own button to choose.
    offer_of(Extra::MicrophoneLevel, Values::Level { min: 1, max })
}
const LIGHT: ExtraOffer = offer_of(
    Extra::MuteLight,
    Values::Named(&[(0, "Off"), (1, "Low"), (2, "Medium"), (3, "High")]),
);
const LINE_OUT: ExtraOffer = offer_of(
    Extra::LineOut,
    Values::Named(&[(1, "Speakers"), (2, "Stream")]),
);
static NOVA_EXTRAS: [ExtraOffer; 4] = [
    microphone(7),
    LIGHT,
    offer_of(Extra::StartBluetooth, Values::Switch),
    offer_of(
        Extra::CallSound,
        Values::Named(&[(0, "Mixed"), (1, "Lower"), (2, "Muted")]),
    ),
];

/// Not kept: `HeadsetControl` saves an equalizer of these with report 6 (`06 09`, `steelseries_arctis_nova_7.hpp` L409) and only a 227E
/// with `00 09`, which is what Linux-Arctis-Manager has for all of them.
static NOVA_OFFERS: Offers = Offers {
    extras: &NOVA_EXTRAS,
    ..offer(&[0, 1, 2, 3], false)
};
static NOVA_P_OFFERS: Offers = Offers {
    extras: &NOVA_EXTRAS,
    ..offer(&[], false)
};
/// Arctis-Sound-Manager `cf5ece80`, `hardware_eq.py` L41.
const BANDS: &[u16] = &[31, 62, 125, 250, 500, 1000, 2000, 4000, 8000, 16000];
static PLUS_OFFERS: Offers = Offers {
    bands: BANDS,
    ..offer(&[0, 1, 2, 3], true)
};
static WITHOUT_SIDETONE: Offers = Offers {
    bands: BANDS,
    ..offer(&[], true)
};
/// Of 18 levels. One source has a scale up to 100; nobody was seen to go above 18.
static OLDER_OFFERS: Offers = offer(&[0, 6, 12, 18], true);
static FOUR_OFFERS: Offers = Offers {
    extras: &[microphone(7), LIGHT],
    bands: BANDS,
    ..offer(&[0, 1, 2, 3], true)
};
/// Four of its ten levels.
const TEN_LEVELS: Offers = Offers {
    sidetone: &[0, 3, 6, 10],
    power_off: &[],
    extras: &[],
    bands: &[],
    keep: true,
    says_others: true,
};
static ELITE_OFFERS: Offers = Offers {
    extras: &[
        offer_of(
            Extra::EarSidetone,
            Values::Named(&[(0, "Off"), (3, "Low"), (6, "Medium"), (10, "High")]),
        ),
        microphone(10),
        LINE_OUT,
    ],
    ..TEN_LEVELS
};
static OMNI_OFFERS: Offers = Offers {
    extras: &[
        microphone(10),
        offer_of(
            Extra::NoiseFilter,
            Values::Named(&[(0, "Off"), (1, "Low"), (2, "Medium"), (3, "High")]),
        ),
        LINE_OUT,
    ],
    ..TEN_LEVELS
};
/// The maker's app sends these four.
static BUDS_OFFERS: Offers = Offers {
    extras: &[microphone(10)],
    ..TEN_LEVELS
};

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
    } else if has(&[ELITE]) {
        Some(&ELITE_OFFERS)
    } else if has(&[OMNI]) {
        Some(&OMNI_OFFERS)
    } else if has(&[BUDS]) {
        Some(&BUDS_OFFERS)
    } else if has(&[NOVA_FOUR]) {
        Some(&FOUR_OFFERS)
    } else {
        None
    }
}

/// The report for `what`, when this very product may be sent it.
///
/// # Errors
/// [`Refusal`] for another product, a value that is not offered, and every command that is never sent.
pub fn encode(model: &Model, product: u16, what: Unread) -> Result<Frame, Refusal> {
    let (command, bytes) = report(model, what).ok_or(Refusal::NotOnModel(NOT_HERE))?;
    let offers = offers(product)
        .filter(|_| model.products.contains(&product))
        .ok_or(Refusal::NotOnModel(NOT_HERE))?;
    let fits = match what {
        Unread::Sidetone(level) => offers.sidetone.contains(&level),
        Unread::PowerOff(minutes) => offers.power_off.contains(&minutes),
        Unread::Extra(what, value) => {
            let offer = offers.extras.iter().find(|o| o.what == what);
            offer.is_some_and(|o| o.takes(value))
        }
        Unread::Bands(gains) => {
            !offers.bands.is_empty()
                && gains
                    .iter()
                    .all(|g| g.unsigned_abs() <= BAND_LIMIT.unsigned_abs())
        }
        Unread::Keep => offers.keep,
    };
    if let Some(never) = denied(model.family, command) {
        return Err(Refusal::NeverSent(never));
    }
    let listed = |s: &&Sent| s.command == command && s.products.contains(&product);
    // The save of the ones that say the rest is on the list of the others.
    let kept = offers.says_others && what == Unread::Keep;
    if !kept && !SENT.iter().any(|s| listed(&s)) {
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
fn report(model: &Model, what: Unread) -> Option<(u32, Vec<u8>)> {
    let family = model.family;
    if let Unread::Extra(what, value) = what {
        return extra(model, what, value);
    }
    let (id, command, rest) = match (family, what) {
        (Family::NovaSteps | Family::GameBuds, Unread::Sidetone(level)) => (0, 0x39, vec![level]),
        (Family::NovaSteps, Unread::PowerOff(minutes)) => (0, 0xA3, vec![minutes]),
        (Family::NovaSteps | Family::GameBuds, Unread::Keep) => (0, 0x09, vec![]),
        // Two for each decibel, and 24 is none.
        (Family::NovaSteps, Unread::Bands(gains)) => {
            let raw = gains.map(|g| g.saturating_add(BAND_LIMIT).unsigned_abs());
            (0, 0x33, raw.to_vec())
        }
        (Family::ArctisOne | Family::ArctisSeven, Unread::Sidetone(0)) => (6, 0x35, vec![]),
        (Family::ArctisOne | Family::ArctisSeven, Unread::Sidetone(level)) => {
            (6, 0x35, vec![1, 0, level])
        }
        (Family::ArctisOne, Unread::PowerOff(minutes)) => (6, 0x53, vec![minutes]),
        (Family::ArctisSeven, Unread::PowerOff(minutes)) => (6, 0x51, vec![minutes]),
        (Family::ArctisOne | Family::ArctisSeven, Unread::Keep) => (6, 0x09, vec![]),
        // The microphone at the arm; a level goes with "off", too.
        (Family::NovaElite, Unread::Sidetone(level)) => {
            (1, 0x38, vec![u8::from(level > 0), level.max(1)])
        }
        (Family::NovaElite, Unread::Keep) => (1, 0x09, vec![]),
        // It says its timer.
        (Family::NovaElite | Family::GameBuds, Unread::PowerOff(_) | Unread::Extra(..))
        | (_, Unread::Extra(..) | Unread::Bands(_))
        | (
            Family::NovaPercent
            | Family::ArctisPro
            | Family::NovaFive
            | Family::NovaPro
            | Family::ArctisNine
            | Family::HidPp
            | Family::Centurion
            | Family::CenturionLater
            | Family::CorsairVoid
            | Family::CorsairNew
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

/// The same for a further setting.
fn extra(model: &Model, what: Extra, value: u8) -> Option<(u32, Vec<u8>)> {
    // Its report has two more bytes, for the light of the dongle: L98-L108 of the first source.
    let four = NOVA_FOUR.iter().any(|p| model.products.contains(p));
    let command = [
        (Extra::MicrophoneLevel, 0x37),
        (Extra::MuteLight, 0xAE),
        (Extra::StartBluetooth, 0xB2),
        (Extra::CallSound, 0xB3),
        (Extra::LineOut, 0x43),
        (Extra::NoiseFilter, 0x3C),
        (Extra::EarSidetone, 0x39),
    ];
    let command = command.iter().find(|c| c.0 == what)?.1;
    let id = u8::from(model.family == Family::NovaElite);
    let mut bytes = vec![id, command];
    if matches!(what, Extra::NoiseFilter | Extra::EarSidetone) {
        // Whether it is on, and a level, which is never 0.
        bytes.extend([u8::from(value > 0), value.max(1)]);
    } else {
        bytes.push(value);
    }
    if what == Extra::MuteLight && four {
        bytes.extend([0x01, 0x14]);
    }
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
            (
                0x2202,
                Unread::Extra(Extra::MicrophoneLevel, 7),
                &[0, 0x37, 7],
            ),
            (0x220A, Unread::Extra(Extra::MuteLight, 3), &[0, 0xAE, 3]),
            (
                0x2206,
                Unread::Extra(Extra::StartBluetooth, 1),
                &[0, 0xB2, 1],
            ),
            (0x2202, Unread::Extra(Extra::CallSound, 2), &[0, 0xB3, 2]),
            (
                0x12F2,
                Unread::Extra(Extra::MuteLight, 2),
                &[0, 0xAE, 2, 1, 0x14],
            ),
            (0x12F6, Unread::Sidetone(3), &[0, 0x39, 3]),
            (0x12F6, Unread::Keep, &[0, 0x09]),
            (0x2244, Unread::Sidetone(10), &[1, 0x38, 1, 10]),
            (0x2290, Unread::Sidetone(0), &[1, 0x38, 0, 1]),
            (
                0x2290,
                Unread::Extra(Extra::NoiseFilter, 0),
                &[1, 0x3C, 0, 1],
            ),
            (
                0x2290,
                Unread::Extra(Extra::NoiseFilter, 3),
                &[1, 0x3C, 1, 3],
            ),
            (
                0x2244,
                Unread::Extra(Extra::EarSidetone, 0),
                &[1, 0x39, 0, 1],
            ),
            (
                0x2270,
                Unread::Extra(Extra::EarSidetone, 10),
                &[1, 0x39, 1, 10],
            ),
            (0x2270, Unread::Extra(Extra::LineOut, 2), &[1, 0x43, 2]),
            (0x2270, Unread::Keep, &[1, 0x09]),
            // The first one is the preset "flat" of the 7+ in HeadsetControl, the second one its limits.
            (
                0x220E,
                Unread::Bands([0; 10]),
                &[0, 0x33, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24],
            ),
            (
                0x12F2,
                Unread::Bands([-24, 24, 1, -1, 0, 0, 0, 0, 6, 7]),
                &[0, 0x33, 0, 48, 25, 23, 24, 24, 24, 24, 30, 31],
            ),
            (0x230A, Unread::Sidetone(6), &[0, 0x39, 6]),
            (
                0x2317,
                Unread::Extra(Extra::MicrophoneLevel, 10),
                &[0, 0x37, 10],
            ),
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
            // The PlayStation ones have no sidetone, and a Pro Wireless says what it has.
            (0x220A, Unread::Sidetone(1)),
            (0x2212, Unread::Sidetone(1)),
            (0x1290, Unread::Sidetone(3)),
            (0x2244, Unread::Extra(Extra::NoiseFilter, 1)),
            (0x2290, Unread::Extra(Extra::EarSidetone, 3)),
            (0x2244, Unread::Extra(Extra::EarSidetone, 5)),
            (0x2244, Unread::PowerOff(10)),
            (0x2202, Unread::Extra(Extra::MicrophoneLevel, 0)),
            (0x2202, Unread::Extra(Extra::MicrophoneLevel, 8)),
            (0x2202, Unread::Extra(Extra::NoiseControl, 1)),
            (0x230A, Unread::Sidetone(5)),
            (0x2202, Unread::Sidetone(4)),
            (0x12B3, Unread::Sidetone(19)),
            (0x2202, Unread::PowerOff(91)),
            // The sources differ on the first Nova 7, and an Arctis 7 has no known command.
            (0x2202, Unread::Bands([0; 10])),
            (0x220A, Unread::Bands([0; 10])),
            (0x12AD, Unread::Bands([0; 10])),
            (0x2244, Unread::Bands([0; 10])),
            (0x12F2, Unread::Bands([0, 0, 25, 0, 0, 0, 0, 0, 0, 0])),
            (0x220E, Unread::Bands([0, 0, 0, 0, 0, 0, 0, 0, 0, -25])),
            (0x220E, Unread::Bands([i8::MIN; 10])),
        ] {
            assert!(bytes(product, what).is_err(), "{product:#x} {what:?}");
        }
        // Another product than the model has.
        assert!(encode(of(0x2202), 0x1290, Unread::Keep).is_err());
        for model in MODELS {
            for product in model.products {
                let reads = model.sidetone.is_change() || model.power_off.is_change();
                let others = offers(*product).is_some_and(|o| o.says_others);
                assert_eq!(reads && offers(*product).is_some(), others, "{product:#x}");
                // Nothing is both read and sent.
                for offer in offers(*product).map_or(&[][..], |o| o.extras) {
                    assert_eq!(model.extra(offer.what), None, "{product:#x}");
                }
                let any = [Unread::Sidetone(0), Unread::PowerOff(0), Unread::Keep];
                let sends = any.iter().any(|w| encode(model, *product, *w).is_ok());
                assert_eq!(sends, offers(*product).is_some(), "{product:#x}");
                if sends && !others {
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
