// Facts from the published reading of Bose's app 13.3.4 (HellzYeahh/earshot, commit 2da98aa) and from the notes of owners of real
// devices (aaronsb/bosectl, commit 67386bf); no code taken.

//! Settings that a Bose device has when it answers the question for them, and that need no table of models: small switches and
//! what a shortcut button does.
//!
//! Bose's app does the same: it asks for each setting and shows the row of what is answered. Every model it supports is asked;
//! one that answers with an error does not have the setting.

use super::guard::nothing_sent;
use super::messages::{MessageError, function as f};
use super::models::{BoseModel, BoseModelId};
use crate::wire::{Basis, Source};

/// A switch.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub enum Own {
    /// The volume follows the noise around.
    AutoVolume,
    /// The noise cancelling level stays as it was when the headphones are switched on again.
    KeepLevel,
    /// The touch surface.
    TouchControls,
    /// Calls ring.
    Ringtone,
    /// Calls vibrate.
    Vibration,
    /// The device notices whether it is worn. The next three need it.
    Wearing,
    /// Taking it off pauses the music.
    WearPause,
    /// Putting it on answers a call.
    WearAnswer,
    /// Taking one earbud out lets the sound around in.
    WearTransparency,
    /// Turning the headphones upside down switches them off.
    FlipToOff,
    /// They switch off when they lie still.
    OffWhenStill,
}

/// The functions of the switches, in the order they are asked for.
pub const FUNCTIONS: [u16; 7] = [
    f::ALERTS,
    f::KEEP_LEVEL,
    f::IN_EAR_SETTINGS,
    f::OFF_WHEN_STILL,
    f::FLIP_TO_OFF,
    f::AUTO_VOLUME,
    f::TOUCH_CONTROLS,
];

impl Own {
    /// Every switch, in the order front ends show them.
    pub const ALL: [Self; 11] = [
        Self::AutoVolume,
        Self::KeepLevel,
        Self::TouchControls,
        Self::Ringtone,
        Self::Vibration,
        Self::Wearing,
        Self::WearPause,
        Self::WearAnswer,
        Self::WearTransparency,
        Self::FlipToOff,
        Self::OffWhenStill,
    ];

    /// The function that reads and changes it.
    #[must_use]
    pub const fn function(self) -> u16 {
        match self {
            Self::AutoVolume => f::AUTO_VOLUME,
            Self::KeepLevel => f::KEEP_LEVEL,
            Self::TouchControls => f::TOUCH_CONTROLS,
            Self::Ringtone | Self::Vibration => f::ALERTS,
            Self::Wearing | Self::WearPause | Self::WearAnswer | Self::WearTransparency => {
                f::IN_EAR_SETTINGS
            }
            Self::FlipToOff => f::FLIP_TO_OFF,
            Self::OffWhenStill => f::OFF_WHEN_STILL,
        }
    }

    /// Its place in a set of switches that are on ([`super::messages::Request::SetOwn`]).
    #[must_use]
    pub const fn bit(self) -> u16 {
        1 << (self as u16)
    }
}

/// Whether `model` is asked for `function`, one of [`FUNCTIONS`] or the shortcut.
#[must_use]
pub fn asked(model: &BoseModel, function: u16) -> bool {
    if nothing_sent(model).is_some() {
        return false;
    }
    match model.id {
        // Bose's app does not know this family. The action button of the QC35 II was changed on a real one (`seen_on`).
        BoseModelId::Qc35Ii => function == f::BUTTONS,
        // What the app calls "off when still", an owner's notes call "auto play/pause" (bosectl `NOTES.md` L112): in doubt.
        BoseModelId::Nc700 => function != f::OFF_WHEN_STILL,
        // Not in the app; or only the battery and firmware are read, or nothing.
        BoseModelId::Qc35
        | BoseModelId::SportOpen
        | BoseModelId::UltraOpen2
        | BoseModelId::SportOpen2
        | BoseModelId::SoundSport
        | BoseModelId::SoundSportPulse
        | BoseModelId::QuietControl30
        | BoseModelId::SoundSportFree => false,
        BoseModelId::QcEarbudsIi
        | BoseModelId::QcUltraEarbuds2
        | BoseModelId::QcUltraHeadphones2
        | BoseModelId::QcUltraEarbuds
        | BoseModelId::QcUltraHeadphones
        | BoseModelId::Qc45
        | BoseModelId::QcHeadphones
        | BoseModelId::QcHeadphones2
        | BoseModelId::QcEarbuds
        | BoseModelId::SportEarbuds
        | BoseModelId::UltraOpen => true,
    }
}

/// The switches a report of `function` tells, each on or off.
pub(super) fn read(function: u16, p: &[u8]) -> Result<Vec<(Own, bool)>, MessageError> {
    let short = MessageError::TooShort {
        what: "setting",
        len: p.len(),
    };
    let first = *p.first().ok_or(short)?;
    let on = |bit: u8| first >> bit & 1 == 1;
    Ok(match function {
        f::ALERTS => vec![(Own::Ringtone, on(0)), (Own::Vibration, on(1))],
        // Byte 0: on, and which of the three the device has. Byte 1: which of them are on.
        f::IN_EAR_SETTINGS => {
            let which = *p.get(1).ok_or(short)?;
            let three = [Own::WearPause, Own::WearAnswer, Own::WearTransparency];
            let three = (0_u8..)
                .zip(three)
                .filter(|(i, _)| first >> 1 >> i & 1 == 1)
                .map(|(i, own)| (own, which >> i & 1 == 1));
            [(Own::Wearing, on(0))].into_iter().chain(three).collect()
        }
        _ => Own::ALL
            .into_iter()
            .filter(|own| own.function() == function)
            .map(|own| (own, on(0)))
            .collect(),
    })
}

/// The payload that turns `own` on or off. One message sets every switch of its function, so `kept` has those that are on
/// now, each by its [`Own::bit`].
pub(super) fn change(own: Own, on: bool, kept: u16) -> Vec<u8> {
    let is = |other: Own| {
        if other == own {
            on
        } else {
            kept & other.bit() != 0
        }
    };
    let byte = |all: &[Own]| {
        (0_u8..)
            .zip(all)
            .map(|(i, own)| u8::from(is(*own)).checked_shl(u32::from(i)).unwrap_or(0))
            .fold(0, |sum, bit| sum | bit)
    };
    match own.function() {
        f::ALERTS => vec![byte(&[Own::Ringtone, Own::Vibration])],
        f::IN_EAR_SETTINGS => vec![
            byte(&[Own::Wearing]),
            byte(&[Own::WearPause, Own::WearAnswer, Own::WearTransparency]),
        ],
        _ => vec![u8::from(on)],
    }
}

/// A button whose job can be chosen, as the device reports it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Shortcut {
    /// Which button.
    pub button: u8,
    /// How it is pressed.
    pub press: u8,
    /// What it does.
    pub action: u8,
    /// What can be chosen now, in the maker's numbers.
    pub offered: Vec<u8>,
}

/// The actions this app offers, by the maker's number. Left out: 8, which would switch to another device; 15, 21 and 25 to 27,
/// which need the maker's app; 20, and 22 to 24, which no source explains.
pub const ACTIONS: [u8; 17] = [1, 2, 3, 4, 5, 6, 7, 9, 10, 11, 12, 13, 14, 16, 17, 18, 19];

/// `[button, press, action, mask of what it has, mask of what it cannot do now, ..]`. A mask is four bytes, the highest first; an
/// old model sends one byte.
pub(super) fn read_shortcut(p: &[u8]) -> Result<Shortcut, MessageError> {
    let [button, press, action, masks @ ..] = p else {
        return Err(MessageError::TooShort {
            what: "shortcut",
            len: p.len(),
        });
    };
    let mask = |bytes: &[u8]| bytes.iter().fold(0_u32, |sum, b| sum << 8 | u32::from(*b));
    let (has, not_now) = masks.split_at_checked(4).unwrap_or((masks, &[]));
    let now = mask(has) & !mask(not_now.get(..4).unwrap_or(&[]));
    Ok(Shortcut {
        button: *button,
        press: *press,
        action: *action,
        offered: ACTIONS.into_iter().filter(|a| now >> a & 1 == 1).collect(),
    })
}

const EARSHOT: &str = "https://github.com/HellzYeahh/earshot/blob/2da98aa09abc8e7ec567e91097d1ee654168202e/docs/bmap-from-bose-app-13.3.4.md";

/// What `function` rests on.
#[must_use]
pub fn rests_on(function: u16) -> Basis {
    let place = match function {
        f::ALERTS => "settings block, function 8, Alerts",
        f::BUTTONS => "settings block, function 9, Buttons; ActionButtonMode",
        f::KEEP_LEVEL => "settings block, function 14, CncPersistence",
        f::IN_EAR_SETTINGS => "settings block, function 16, OnHeadDetection",
        f::OFF_WHEN_STILL => "settings block, function 20, MotionInactivityAutoOff",
        f::FLIP_TO_OFF => "settings block, function 22, FlipToOff",
        f::AUTO_VOLUME => "settings block, function 32, AutoVolumeLevel",
        f::TOUCH_CONTROLS => "settings block, function 34, DisableCaptouch (1 is on)",
        _ => "",
    };
    Basis::Official {
        app: "Bose 13.3.4 for Android",
        place,
        read_in: Source::Command {
            name: "the app's SET_GET packet",
            id: function,
            url: line(function),
            date: "2026-12-28",
        },
    }
}

const fn line(function: u16) -> &'static str {
    macro_rules! at {
        ($line:literal) => {
            concat!(
                "https://github.com/HellzYeahh/earshot/blob/2da98aa09abc8e7ec567e91097d1ee654168202e/docs/bmap-from-bose-app-13.3.4.md#L",
                $line
            )
        };
    }
    match function {
        f::ALERTS => at!("140"),
        f::BUTTONS => at!("141"),
        f::KEEP_LEVEL => at!("146"),
        f::IN_EAR_SETTINGS => at!("148"),
        f::OFF_WHEN_STILL => at!("149"),
        f::FLIP_TO_OFF => at!("150"),
        f::AUTO_VOLUME => at!("156"),
        f::TOUCH_CONTROLS => at!("158"),
        _ => EARSHOT,
    }
}

/// Whether somebody is on record who changed `function` on a real `model`.
// observed: bosectl `NOTES.md` 67386bf L87-L89 and L98-L105 (an NC 700), L780 (a QC35 II and a QC Ultra Headphones of the second
// generation); earshot 2da98aa `docs/bmap-from-bose-app-13.3.4.md` L158 (its own QC Ultra Headphones of the second generation).
#[must_use]
pub fn seen_on(function: u16, model: BoseModelId) -> bool {
    use BoseModelId as M;
    match function {
        f::BUTTONS => matches!(model, M::Nc700 | M::Qc35Ii | M::QcUltraHeadphones2),
        f::KEEP_LEVEL => model == M::Nc700,
        f::TOUCH_CONTROLS => model == M::QcUltraHeadphones2,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bose::messages::{Message, Request, decode, encode_request};
    use crate::bose::models::{BOSE_MODELS, model_by_id};

    fn status(function: u16, payload: &[u8]) -> crate::bose::frame::Frame {
        crate::bose::frame::Frame {
            function,
            operator: crate::bose::frame::Operator::Status,
            flags: 0,
            payload: payload.to_vec(),
        }
    }

    // provenance: observed, three real ones: an NC 700 (bosectl NOTES.md L98, 67386bf), a QC Ultra Headphones of the second
    // generation (earshot docs/bmap-from-bose-app-13.3.4.md L448, 2da98aa) and a QC35 (bosectl NOTES.md L367).
    #[test]
    fn a_shortcut_offers_what_the_device_lists() {
        let read = |p: &[u8]| read_shortcut(p).unwrap();
        let nc700 = read(&[0x80, 5, 3, 0, 1, 0x20, 0x88, 0, 0, 0, 0x80]);
        assert_eq!((nc700.button, nc700.press, nc700.action), (0x80, 5, 3));
        // Battery level, wind and Spotify; the wake word (7) is in the list and cannot be used now.
        assert_eq!(nc700.offered, [3, 13, 16]);
        let ultra = read(&[0x80, 9, 0x13, 0, 9, 0x40, 2, 0, 0, 0, 0]);
        assert_eq!((ultra.action, ultra.offered), (19, vec![1, 14, 16, 19]));
        let qc35 = read(&[0x10, 4, 1, 7]);
        assert_eq!(qc35.offered, [1, 2], "bit 0 is no action");
        assert!(read_shortcut(&[0x80, 9]).is_err());
    }

    // provenance: derived-doc, the layouts of Bose's app (earshot L140-L158, 2da98aa), read 2026-12-28.
    #[test]
    fn switches_are_read_and_changed_as_the_app_does() {
        let model = model_by_id(BoseModelId::QcUltraHeadphones2);
        for (function, on) in [
            (0x010E, Own::KeepLevel),
            (0x0114, Own::OffWhenStill),
            (0x0116, Own::FlipToOff),
            (0x0120, Own::AutoVolume),
            (0x0122, Own::TouchControls),
        ] {
            assert_eq!(
                decode(&status(function, &[1]), model),
                Ok(Message::Own(vec![(on, true)]))
            );
            let set = |on_off| Request::SetOwn {
                own: on,
                on: on_off,
                kept: 0,
            };
            let [high, low] = function.to_be_bytes();
            assert_eq!(
                encode_request(&set(true), model).unwrap(),
                [high, low, 2, 1, 1]
            );
            assert_eq!(
                encode_request(&set(false), model).unwrap(),
                [high, low, 2, 1, 0]
            );
        }
        // On, with pause and transparency on this device, and only transparency on.
        assert_eq!(
            read(0x0110, &[0b1011, 0b100]).unwrap(),
            [
                (Own::Wearing, true),
                (Own::WearPause, false),
                (Own::WearTransparency, true)
            ]
        );
        assert!(read(0x0110, &[1]).is_err());
        let kept = Own::Wearing.bit() | Own::WearTransparency.bit();
        assert_eq!(change(Own::WearPause, true, kept), [1, 0b101]);
        assert_eq!(change(Own::Wearing, false, kept), [0, 0b100]);
        assert_eq!(
            read(0x0108, &[2]).unwrap(),
            [(Own::Ringtone, false), (Own::Vibration, true)]
        );
        assert_eq!(change(Own::Ringtone, true, Own::Vibration.bit()), [3]);
    }

    #[test]
    fn a_shortcut_is_set_to_what_this_app_knows() {
        let model = model_by_id(BoseModelId::Nc700);
        let set = |action| Request::SetShortcut {
            button: 0x80,
            press: 5,
            action,
        };
        // observed: the change bosectl made on an NC 700 (NOTES.md L103, 67386bf).
        assert_eq!(
            encode_request(&set(7), model).unwrap(),
            [1, 9, 2, 3, 0x80, 5, 7]
        );
        for action in [0, 8, 15, 20, 21, 25, 40] {
            assert!(encode_request(&set(action), model).is_err(), "{action}");
        }
    }

    // The owner's rule of 2026-12-25 (H2).
    #[test]
    fn every_function_has_its_source_and_only_the_apps_models_are_asked() {
        for function in FUNCTIONS.into_iter().chain([f::BUTTONS]) {
            assert_eq!(rests_on(function).lacks(function), None, "{function:#06x}");
        }
        for own in Own::ALL {
            assert!(FUNCTIONS.contains(&own.function()), "{own:?}");
        }
        for m in &BOSE_MODELS {
            let which = FUNCTIONS.iter().filter(|x| asked(m, **x)).count();
            let want = match m.product_id {
                0x400C | 0x4020 | 0x4012 | 0x4013 | 0x4014 | 0x4018 | 0x403A | 0x4089 | 0x4097 => 0,
                0x4024 => 6,
                _ => 7,
            };
            assert_eq!(which, want, "{}", m.name);
            assert_eq!(
                asked(m, f::BUTTONS),
                want > 0 || m.product_id == 0x4020,
                "{}",
                m.name
            );
        }
    }
}
