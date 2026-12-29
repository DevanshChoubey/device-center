// Facts (which functions a model offers for which tap, and their numbers) from the maker's own app, Sennheiser Smart Control 4.9.4,
// as Omega-Destroyer/PairFree (GPL-3.0) read them: `docs/sennheiser/PROTOCOL.md` section 4.3, `data/sennheiser/devices.json` and
// `touch.json`, commit 67877f47, read 2026-12-29. No code or file taken.

//! What a tap on an earbud does: `1601 [button, tap]` asks, `1600 [button, tap, function]` changes.
//!
//! Two functions of the same list power the device off (8) and disconnect it (19). They have no name here, so a device that
//! reports one has a value this app does not know, and nothing can send them.

use super::messages::Raw;
use crate::wire::{Basis, Source};

/// A kind of tap.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub enum Tap {
    /// One tap.
    Single,
    /// Two taps.
    Double,
    /// Three taps.
    Triple,
    /// Touch and hold.
    Hold,
}

impl Tap {
    /// Every one.
    pub const ALL: [Self; 4] = [Self::Single, Self::Double, Self::Triple, Self::Hold];

    pub(super) const fn raw(self) -> u8 {
        match self {
            Self::Single => 1,
            Self::Double => 2,
            Self::Triple => 3,
            Self::Hold => 4,
        }
    }
}

/// A kind of tap on one of the earbuds.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub enum Press {
    /// One tap on the left one.
    LeftSingle,
    /// Two taps on the left one.
    LeftDouble,
    /// Three taps on the left one.
    LeftTriple,
    /// Touch and hold on the left one.
    LeftHold,
    /// One tap on the right one.
    RightSingle,
    /// Two taps on the right one.
    RightDouble,
    /// Three taps on the right one.
    RightTriple,
    /// Touch and hold on the right one.
    RightHold,
}

impl Press {
    /// Every one, the left earbud first.
    pub const ALL: [Self; 8] = [
        Self::LeftSingle,
        Self::LeftDouble,
        Self::LeftTriple,
        Self::LeftHold,
        Self::RightSingle,
        Self::RightDouble,
        Self::RightTriple,
        Self::RightHold,
    ];

    /// The kind of tap.
    #[must_use]
    pub const fn tap(self) -> Tap {
        match self {
            Self::LeftSingle | Self::RightSingle => Tap::Single,
            Self::LeftDouble | Self::RightDouble => Tap::Double,
            Self::LeftTriple | Self::RightTriple => Tap::Triple,
            Self::LeftHold | Self::RightHold => Tap::Hold,
        }
    }

    /// Whether it is on the left earbud.
    #[must_use]
    pub const fn is_left(self) -> bool {
        match self {
            Self::LeftSingle | Self::LeftDouble | Self::LeftTriple | Self::LeftHold => true,
            Self::RightSingle | Self::RightDouble | Self::RightTriple | Self::RightHold => false,
        }
    }

    /// The button (0 is the right earbud) and the tap, as they go over the air.
    pub(super) const fn raw(self) -> [u8; 2] {
        [if self.is_left() { 1 } else { 0 }, self.tap().raw()]
    }

    pub(super) fn read(raw: [u8; 2]) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.raw() == raw)
    }
}

/// What a tap does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum TapAction {
    /// Nothing.
    None,
    /// Play or pause.
    PlayPause,
    /// The next track.
    Next,
    /// The previous track.
    Previous,
    /// Louder.
    VolumeUp,
    /// Quieter.
    VolumeDown,
    /// Transparency on or off.
    Transparency,
    /// The voice assistant.
    Assistant,
    /// Noise cancelling on or off.
    NoiseCancelling,
    /// Lock or unlock the touch controls.
    Lock,
    /// The sound mode. Only read: the maker's app has it on newer firmware alone.
    SoundMode,
    /// From noise cancelling to transparency and back.
    NoiseMode,
    /// Bass boost on or off. Only read, as [`Self::SoundMode`].
    BassBoost,
}

impl TapAction {
    /// Every one.
    pub const ALL: [Self; 13] = [
        Self::PlayPause,
        Self::Next,
        Self::Previous,
        Self::VolumeUp,
        Self::VolumeDown,
        Self::NoiseMode,
        Self::NoiseCancelling,
        Self::Transparency,
        Self::Assistant,
        Self::Lock,
        Self::SoundMode,
        Self::BassBoost,
        Self::None,
    ];

    pub(super) const fn raw(self) -> u8 {
        match self {
            Self::None => 0,
            Self::PlayPause => 1,
            Self::Next => 2,
            Self::Previous => 3,
            Self::VolumeUp => 4,
            Self::VolumeDown => 5,
            Self::Transparency => 6,
            Self::Assistant => 7,
            Self::NoiseCancelling => 9,
            Self::Lock => 13,
            Self::SoundMode => 15,
            Self::NoiseMode => 18,
            Self::BassBoost => 21,
        }
    }

    pub(super) fn read(raw: u8) -> Raw<Self> {
        Self::ALL.into_iter().find(|a| a.raw() == raw).ok_or(raw)
    }

    /// Whether this app ever chooses it.
    pub(super) const fn is_sent(self) -> bool {
        !matches!(self, Self::SoundMode | Self::BassBoost)
    }
}

/// What the maker's app offers on one model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Taps {
    /// The model id.
    pub model: &'static str,
    /// Each function, and the taps it can be on.
    pub offers: &'static [(TapAction, &'static [Tap])],
    /// The source.
    pub on: Basis,
}

const ANY: &[Tap] = &Tap::ALL;
const TAPS: &[Tap] = &[Tap::Single, Tap::Double, Tap::Triple];
const TWO: &[Tap] = &[Tap::Double, Tap::Triple];
const HOLD: &[Tap] = &[Tap::Hold];

macro_rules! file {
    ($file:literal, $line:literal) => {
        Basis::Official {
            app: "Sennheiser Smart Control 4.9.4",
            place: concat!($file, ", availableActions of the product's class"),
            read_in: Source::Command {
                name: "SetMMIConfig, touch",
                id: 0x1600,
                url: concat!(
                    "https://github.com/Omega-Destroyer/PairFree/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/data/sennheiser/devices.json#L",
                    $line
                ),
                date: "2026-12-29",
            },
        }
    };
}

/// The two Momentum True Wireless and the Accentum True Wireless, without the lock.
const TRUE_WIRELESS: &[(TapAction, &[Tap])] = &[
    (TapAction::PlayPause, TAPS),
    (TapAction::Next, TAPS),
    (TapAction::Previous, TAPS),
    (TapAction::VolumeUp, HOLD),
    (TapAction::VolumeDown, HOLD),
    (TapAction::NoiseCancelling, ANY),
    (TapAction::Transparency, ANY),
    (TapAction::Assistant, ANY),
    (TapAction::None, ANY),
];
const WITH_LOCK: &[(TapAction, &[Tap])] = &[
    (TapAction::PlayPause, TAPS),
    (TapAction::Next, TAPS),
    (TapAction::Previous, TAPS),
    (TapAction::VolumeUp, HOLD),
    (TapAction::VolumeDown, HOLD),
    (TapAction::NoiseCancelling, ANY),
    (TapAction::Transparency, ANY),
    (TapAction::Assistant, ANY),
    (TapAction::Lock, &[Tap::Triple, Tap::Hold]),
    (TapAction::None, ANY),
];
/// Bass boost and the sound mode need firmware 3.17.3, and this app does not read the firmware, so they are left out.
const SPORT: &[(TapAction, &[Tap])] = &[
    (TapAction::PlayPause, TWO),
    (TapAction::Next, TWO),
    (TapAction::Previous, TWO),
    (TapAction::VolumeUp, HOLD),
    (TapAction::VolumeDown, HOLD),
    (TapAction::NoiseMode, TWO),
    (TapAction::Assistant, TWO),
    (TapAction::Lock, TWO),
    (TapAction::None, TWO),
];

/// Every model whose taps the maker's app changes. It offers none on the headphones.
pub static MODELS: &[Taps] = &[
    Taps {
        model: "ATW1",
        offers: WITH_LOCK,
        on: file!("atw1.json", "205-L265"),
    },
    Taps {
        model: "MTW3",
        offers: TRUE_WIRELESS,
        on: file!("tw3.json", "982-L1035"),
    },
    Taps {
        model: "MTW4",
        offers: WITH_LOCK,
        on: file!("tw4.json", "1110-L1170"),
    },
    Taps {
        model: "MSPORT1",
        offers: SPORT,
        on: file!("msport1.json", "846-L924"),
    },
];

impl Taps {
    /// What `tap` can do, in the order this app shows it. Empty for a tap the model does not have.
    pub fn choices(&self, tap: Tap) -> impl Iterator<Item = TapAction> {
        self.offers
            .iter()
            .filter(move |(_, taps)| taps.contains(&tap))
            .map(|(action, _)| *action)
    }
}

#[cfg(test)]
mod tests {
    use super::super::models::SENNHEISER_MODELS;
    use super::*;

    // Rule H2, and nothing on a model without a source.
    #[test]
    fn every_model_has_its_source() {
        for taps in MODELS {
            assert_eq!(taps.on.lacks(0x1600), None, "{}", taps.model);
            let model = SENNHEISER_MODELS.iter().find(|m| m.id == taps.model);
            assert!(model.unwrap().not_tried().contains(&"taps"));
            assert!(taps.offers.iter().all(|(action, _)| action.is_sent()));
        }
    }

    // derived-doc: PairFree 67877f4, docs/sennheiser/PROTOCOL.md section 4.3 and data/sennheiser/devices.json: volume is on a long press
    // alone, the Sport has no single tap, and the lock is on three taps or a long press. Typed out here.
    #[test]
    fn each_tap_offers_what_the_makers_app_has_for_it() {
        let count = |id: &str| {
            let taps = MODELS.iter().find(|m| m.model == id).unwrap();
            Tap::ALL.map(|tap| taps.choices(tap).count())
        };
        assert_eq!(count("MTW3"), [7, 7, 7, 6]);
        assert_eq!(count("MTW4"), [7, 7, 8, 7]);
        assert_eq!(count("ATW1"), [7, 7, 8, 7]);
        assert_eq!(count("MSPORT1"), [0, 7, 7, 2]);
    }

    // The same, `touch.json`: the numbers; 8 powers the device off and 19 disconnects it (earshot 2da98aa `sennheiser.md` L618).
    #[test]
    fn the_numbers_are_those_of_the_makers_app() {
        let known: Vec<_> = (0..=u8::MAX)
            .filter(|raw| TapAction::read(*raw).is_ok())
            .collect();
        assert_eq!(known, [0, 1, 2, 3, 4, 5, 6, 7, 9, 13, 15, 18, 21]);
        assert_eq!(Press::LeftHold.raw(), [1, 4]);
        assert_eq!(Press::RightSingle.raw(), [0, 1]);
        for press in Press::ALL {
            assert_eq!(Press::read(press.raw()), Some(press));
        }
        assert_eq!(Press::read([0, 9]), None);
    }
}
