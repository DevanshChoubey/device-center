// Facts from Kindleshard/unofficial-jabra-elite-8-active (commit cb19218), `jabra-protocol-notes.md`, read 2026-12-28: the
// vendor's app changed each of these on a real Elite 8 Active, one at a time, and the value was read back. The code is ours.

//! Settings of the Elite 8 Active with a few fixed values each.
//!
//! A front end sees a value as its place in the list of [`Extra::places`]; what goes over the air is [`Extra::change`].

use super::messages::CONFIG;
use crate::wire::{Basis, Source};

/// A setting with a few fixed values.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub enum Extra {
    /// What the music does while `HearThrough` is on: 0 plays on, 1 is muted.
    HearThroughMusic,
    /// `HearThrough` turns on when only one earbud is worn.
    OneEarbudHearThrough,
    /// What the button goes through: 0 all three modes, 1 `HearThrough` and off, 2 `HearThrough` and noise cancelling.
    ButtonModes,
    /// The own voice in calls: 0 off, then six levels.
    Sidetone,
    /// The sound of calls: 0 neutral, 1 bass, 2 treble.
    CallSound,
    /// The volume of calls follows the noise around.
    CallVolume,
    /// Putting an earbud in answers a call.
    AnswerByWearing,
    /// Taking an earbud out mutes the microphone.
    MuteByTakingOut,
    /// A reminder while the microphone is muted.
    MuteReminder,
    /// The earbuds turn off when they are not used: 0 never, 1 after 15 minutes, 2 after 30, 3 after an hour, 4 after two.
    SleepTimer,
    /// What the earbuds say: 0 words, 1 tones, 2 nothing.
    Announcements,
}

/// The sidetone levels, as the vendor's app sends them: -9, -6, -3, 0, 3 and 6.
const SIDETONE: [u8; 6] = [0xF7, 0xFA, 0xFD, 0x00, 0x03, 0x06];
const SLEEP: [u8; 5] = [0x00, 0x03, 0x06, 0x0C, 0x18];
/// What a mute reminder that is on has as its value.
const REMINDER: u8 = 0x14;
const BUTTON: [&[u8]; 3] = [&[3, 0, 1, 2], &[2, 0, 1], &[2, 1, 2]];

macro_rules! notes {
    ($line:literal) => {
        concat!(
            "https://github.com/Kindleshard/unofficial-jabra-elite-8-active/blob/cb19218d1bf535a738b22f8545177d3b2dba8793/jabra-protocol-notes.md#L",
            $line
        )
    };
}

const SIDETONE_ON: u8 = 0;
const SIDETONE_OFF: u8 = 1;

impl Extra {
    /// Every one, in the order this app shows them.
    pub const ALL: [Self; 11] = [
        Self::HearThroughMusic,
        Self::OneEarbudHearThrough,
        Self::ButtonModes,
        Self::Sidetone,
        Self::CallSound,
        Self::CallVolume,
        Self::AnswerByWearing,
        Self::MuteByTakingOut,
        Self::MuteReminder,
        Self::SleepTimer,
        Self::Announcements,
    ];

    /// The setting byte, which is also the whole question.
    #[must_use]
    pub const fn byte(self) -> u8 {
        match self {
            Self::HearThroughMusic => 0x76,
            Self::OneEarbudHearThrough => 0xF0,
            Self::ButtonModes => 0xBF,
            Self::Sidetone => 0x7C,
            Self::CallSound => 0x15,
            Self::CallVolume => 0xF1,
            Self::AnswerByWearing => 0x91,
            Self::MuteByTakingOut => 0x8F,
            Self::MuteReminder => 0x1E,
            Self::SleepTimer => 0x90,
            Self::Announcements => 0x3A,
        }
    }

    /// The setting of this byte.
    #[must_use]
    pub fn of(byte: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|e| e.byte() == byte)
    }

    /// What it is, in a few words, for the report of a check.
    #[must_use]
    pub const fn what(self) -> &'static str {
        match self {
            Self::HearThroughMusic => "music during HearThrough",
            Self::OneEarbudHearThrough => "HearThrough with one earbud",
            Self::ButtonModes => "modes of the button",
            Self::Sidetone => "own voice in calls",
            Self::CallSound => "sound of calls",
            Self::CallVolume => "volume of calls",
            Self::AnswerByWearing => "answer by wearing",
            Self::MuteByTakingOut => "mute by taking out",
            Self::MuteReminder => "reminder while muted",
            Self::SleepTimer => "sleep timer",
            Self::Announcements => "announcements",
        }
    }

    /// How many values it has.
    #[must_use]
    pub const fn places(self) -> u8 {
        match self {
            Self::HearThroughMusic
            | Self::OneEarbudHearThrough
            | Self::CallVolume
            | Self::AnswerByWearing
            | Self::MuteByTakingOut
            | Self::MuteReminder => 2,
            Self::ButtonModes | Self::CallSound | Self::Announcements => 3,
            Self::Sidetone => 7,
            Self::SleepTimer => 5,
        }
    }

    /// The payload that sets the value at `place`; `None` for a place it does not have. `kept` is what the earbuds last
    /// said about the setting, without the setting byte: turning the own voice off must send its level as it is.
    #[must_use]
    pub fn change(self, place: u8, kept: &[u8]) -> Option<Vec<u8>> {
        if place >= self.places() {
            return None;
        }
        let at = usize::from(place);
        let value = match self {
            Self::HearThroughMusic => vec![place.checked_add(1)?],
            Self::OneEarbudHearThrough | Self::CallVolume | Self::CallSound => vec![place],
            Self::ButtonModes => BUTTON.get(at)?.to_vec(),
            Self::Sidetone => match place.checked_sub(1) {
                Some(level) => vec![SIDETONE_ON, *SIDETONE.get(usize::from(level))?],
                None => match kept {
                    [_, level] if SIDETONE.contains(level) => vec![SIDETONE_OFF, *level],
                    _ => return None,
                },
            },
            Self::AnswerByWearing => vec![1, place],
            Self::MuteByTakingOut => vec![0, place],
            Self::MuteReminder => vec![if place == 0 { 0 } else { REMINDER }],
            Self::SleepTimer => vec![*SLEEP.get(at)?],
            Self::Announcements => vec![[1, 0, 2].get(at).copied()?],
        };
        Some([&[self.byte()][..], &value].concat())
    }

    /// The place of the value the earbuds report; `Err` has the byte that no source names, or the length of an answer of
    /// another form.
    ///
    /// # Errors
    /// See above.
    pub fn place(self, value: &[u8]) -> Result<u8, Unknown> {
        if let (Self::Sidetone, [SIDETONE_OFF, _]) = (self, value) {
            return Ok(0);
        }
        // The level is not looked at while it is off, so any kept level will do for the comparison.
        let kept = [SIDETONE_ON, 0];
        let head = self.change(1, &kept);
        (0..self.places())
            .find(|place| {
                self.change(*place, &kept)
                    .is_some_and(|c| c.get(1..) == Some(value))
            })
            .ok_or(match (self, value) {
                (Self::ButtonModes, _) => Unknown::Value(value.first().copied().unwrap_or(0)),
                _ if head.is_some_and(|h| h.len() == value.len().saturating_add(1)) => {
                    Unknown::Value(value.last().copied().unwrap_or(0))
                }
                _ => Unknown::Length(value.len()),
            })
    }

    /// What it rests on: the vendor's app wrote it to a real pair, and it was read back.
    #[must_use]
    pub fn rests_on(self) -> (u16, Basis) {
        let id = u16::from_be_bytes([CONFIG, self.byte()]);
        let (name, url) = match self {
            Self::Sidetone => ("Sidetone 13 7c AA BB", notes!("274")),
            Self::OneEarbudHearThrough => ("Automatic HearThrough 13 f0 VV", notes!("273")),
            Self::HearThroughMusic => ("When HearThrough is turned on 76", notes!("347")),
            Self::ButtonModes => ("Sound-mode cycle for the button bf", notes!("353")),
            Self::CallSound => ("In-call audio EQ 15", notes!("352")),
            Self::CallVolume => ("Automatic volume adjustment f1", notes!("351")),
            Self::AnswerByWearing => ("Auto-answer calls 91", notes!("348")),
            Self::MuteByTakingOut => ("Auto-mute microphones 8f", notes!("349")),
            Self::MuteReminder => ("Mute reminder 1e", notes!("350")),
            Self::SleepTimer => ("Sleep mode 90", notes!("354")),
            Self::Announcements => ("Headset guidance 3a", notes!("355")),
        };
        let seen = Source::Command {
            name,
            id,
            url,
            date: "2026-12-28",
        };
        (id, Basis::Seen(seen))
    }
}

/// A value no source names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unknown {
    /// The byte that tells it.
    Value(u8),
    /// An answer of another length.
    Length(usize),
}

#[cfg(test)]
mod tests {
    use super::*;

    // provenance: observed, what the vendor's app wrote to a real Elite 8 Active (firmware 4.6.0) and what was read back:
    // Kindleshard jabra-protocol-notes.md L273-L274 and L347-L355, cb19218, read 2026-12-28.
    #[test]
    fn each_value_is_what_the_app_wrote() {
        let kept = [1, 0x00];
        for (extra, values) in [
            (Extra::HearThroughMusic, &[&[0x76, 1][..], &[0x76, 2]][..]),
            (Extra::OneEarbudHearThrough, &[&[0xF0, 0], &[0xF0, 1]]),
            (
                Extra::ButtonModes,
                &[&[0xBF, 3, 0, 1, 2], &[0xBF, 2, 0, 1], &[0xBF, 2, 1, 2]],
            ),
            (
                Extra::Sidetone,
                &[
                    &[0x7C, 1, 0x00],
                    &[0x7C, 0, 0xF7],
                    &[0x7C, 0, 0xFA],
                    &[0x7C, 0, 0xFD],
                    &[0x7C, 0, 0x00],
                    &[0x7C, 0, 0x03],
                    &[0x7C, 0, 0x06],
                ],
            ),
            (Extra::CallSound, &[&[0x15, 0], &[0x15, 1], &[0x15, 2]]),
            (Extra::CallVolume, &[&[0xF1, 0], &[0xF1, 1]]),
            (Extra::AnswerByWearing, &[&[0x91, 1, 0], &[0x91, 1, 1]]),
            (Extra::MuteByTakingOut, &[&[0x8F, 0, 0], &[0x8F, 0, 1]]),
            (Extra::MuteReminder, &[&[0x1E, 0], &[0x1E, 0x14]]),
            (
                Extra::SleepTimer,
                &[
                    &[0x90, 0],
                    &[0x90, 3],
                    &[0x90, 6],
                    &[0x90, 0x0C],
                    &[0x90, 0x18],
                ],
            ),
            (Extra::Announcements, &[&[0x3A, 1], &[0x3A, 0], &[0x3A, 2]]),
        ] {
            assert_eq!(usize::from(extra.places()), values.len(), "{extra:?}");
            for (place, bytes) in (0_u8..).zip(values) {
                assert_eq!(
                    extra.change(place, &kept).as_deref(),
                    Some(*bytes),
                    "{extra:?}"
                );
                assert_eq!(extra.place(&bytes[1..]), Ok(place), "{extra:?}");
            }
            assert_eq!(extra.change(extra.places(), &kept), None);
            assert_eq!(Extra::of(extra.byte()), Some(extra));
        }
    }

    #[test]
    fn the_level_of_the_own_voice_is_kept_when_it_goes_off() {
        assert_eq!(
            Extra::Sidetone.change(0, &[0, 0xFD]),
            Some(vec![0x7C, 1, 0xFD])
        );
        assert_eq!(Extra::Sidetone.change(0, &[]), None, "nothing is made up");
        assert_eq!(Extra::Sidetone.change(0, &[0, 0x50]), None);
        assert_eq!(Extra::Sidetone.place(&[1, 0xFD]), Ok(0));
    }

    #[test]
    fn a_value_nobody_named_is_none_of_them() {
        assert_eq!(Extra::CallSound.place(&[3]), Err(Unknown::Value(3)));
        assert_eq!(Extra::CallSound.place(&[]), Err(Unknown::Length(0)));
        assert_eq!(Extra::Sidetone.place(&[0, 0x50]), Err(Unknown::Value(0x50)));
        assert_eq!(Extra::SleepTimer.place(&[1, 1]), Err(Unknown::Length(2)));
        assert_eq!(Extra::ButtonModes.place(&[1, 2]), Err(Unknown::Value(1)));
    }

    #[test]
    fn every_setting_has_its_source() {
        for extra in Extra::ALL {
            let (id, basis) = extra.rests_on();
            assert_eq!(basis.lacks(id), None, "{extra:?}");
        }
    }
}
