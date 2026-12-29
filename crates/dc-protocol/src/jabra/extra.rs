// Facts from Kindleshard/unofficial-jabra-elite-8-active (commit cb19218), `jabra-protocol-notes.md`, read 2026-12-28: the
// vendor's app changed each of these on a real Elite 8 Active, one at a time, and the value was read back. The settings that model
// does not have are facts from the forms of the vendor's app, as Omega-Destroyer/PairFree (67877f4) read them in
// `docs/jabra/SETTINGS.md` and `docs/jabra/PROTOCOL.md`, read 2026-12-29. The code is ours.

//! Settings with a few fixed values each. Which model has which is in `super::models`.
//!
//! Some models have the same setting byte with other values: each such list is a setting of its own here, and no model has two of
//! them.
//!
//! A front end sees a value as its place in the list of [`Extra::places`]; what goes over the air is [`Extra::change`].

use super::messages::{CONFIG, NOISE, Request};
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
    /// The noise mode of a model from before the noise command: 0 off, 1 noise cancelling, 2 `HearThrough`, 3 `HearThrough` with
    /// the music.
    OlderNoiseControl,
    /// Noise cancelling, on a model without `HearThrough`.
    NoiseCancelling,
    /// How strong noise cancelling is: 0 the least, 4 the most.
    NoiseCancellingLevel,
    /// `HearThrough` on a model from before the noise command: 0 off, 1 with the music, 2 without it.
    OlderHearThrough,
    /// Its level, in the six steps of the smaller earbuds.
    SixHearThroughLevels,
    /// Its level, in the seven steps of the others.
    SevenHearThroughLevels,
    /// The music pauses while the two earbuds are far from each other.
    PauseWhenApart,
    /// The voice prompts of a model that can only turn them on or off.
    VoicePrompts,
    /// The own voice in calls, in the smaller steps of some models: 0 off, then six levels.
    SmallSidetone,
    /// The time of [`Self::SleepTimer`], and 5 four, 6 six and 7 eight hours.
    LongSleepTimer,
    /// The earbuds say who is calling.
    CallerName,
    /// The device vibrates.
    Vibration,
    /// A sound at each press of a button.
    ButtonSounds,
    /// The light that shows others that you are in a call.
    BusyLight,
    /// The headset itself rings.
    Ringtone,
    /// The noise mode of a model of `super::gaia`: 0 off, 1 noise cancelling, 2 `HearThrough`.
    NoiseModes,
    /// `HearThrough` on such a model that has no other noise mode.
    HearThroughAlone,
    /// The own voice in calls on such a model, without its level.
    OwnVoice,
}

/// The sidetone levels, as the vendor's app sends them: -9, -6, -3, 0, 3 and 6.
const SIDETONE: [u8; 6] = [0xF7, 0xFA, 0xFD, 0x00, 0x03, 0x06];
/// The smaller steps: -6 to 4.
const SMALL_SIDETONE: [u8; 6] = [0xFA, 0xFC, 0xFE, 0x00, 0x02, 0x04];
/// The seven steps of `HearThrough`, as the vendor's app numbers them.
const SEVEN_LEVELS: [u8; 7] = [0x00, 0xFE, 0xFC, 0xFA, 0xF8, 0xF6, 0xF4];
/// In steps of five minutes. The short list ends after two hours.
const SLEEP: [u8; 8] = [0x00, 0x03, 0x06, 0x0C, 0x18, 0x30, 0x48, 0x60];
/// `NOISE`: the strength of noise cancelling.
const NOISE_CANCELLING: u8 = 3;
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

macro_rules! form {
    ($name:literal, $file:literal, $line:literal) => {
        (
            $name,
            concat!(
                "https://github.com/Omega-Destroyer/PairFree/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/docs/jabra/",
                $file,
                ".md#L",
                $line
            ),
        )
    };
}

const SIDETONE_ON: u8 = 0;
const SIDETONE_OFF: u8 = 1;

impl Extra {
    /// Every one.
    pub const ALL: [Self; 29] = [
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
        Self::OlderNoiseControl,
        Self::NoiseCancelling,
        Self::NoiseCancellingLevel,
        Self::OlderHearThrough,
        Self::SixHearThroughLevels,
        Self::SevenHearThroughLevels,
        Self::PauseWhenApart,
        Self::VoicePrompts,
        Self::SmallSidetone,
        Self::LongSleepTimer,
        Self::CallerName,
        Self::Vibration,
        Self::ButtonSounds,
        Self::BusyLight,
        Self::Ringtone,
        Self::NoiseModes,
        Self::HearThroughAlone,
        Self::OwnVoice,
    ];

    /// The setting byte.
    #[must_use]
    pub const fn byte(self) -> u8 {
        match self.question() {
            [byte, ..] => *byte,
            [] => 0,
        }
    }

    /// The question, which is also how a change begins. Empty for a setting that only the models of `super::gaia` have: it is never sent
    /// this way.
    #[must_use]
    pub const fn question(self) -> &'static [u8] {
        match self {
            Self::HearThroughMusic | Self::OlderHearThrough => &[0x76],
            Self::OneEarbudHearThrough => &[0xF0],
            Self::ButtonModes => &[0xBF],
            Self::Sidetone | Self::SmallSidetone => &[0x7C],
            Self::CallSound => &[0x15],
            Self::CallVolume => &[0xF1],
            Self::AnswerByWearing => &[0x91],
            Self::MuteByTakingOut => &[0x8F],
            Self::MuteReminder => &[0x1E],
            Self::SleepTimer | Self::LongSleepTimer => &[0x90],
            Self::Announcements | Self::VoicePrompts => &[0x3A],
            Self::OlderNoiseControl | Self::NoiseCancelling => &[0x87],
            Self::NoiseCancellingLevel => &[NOISE, NOISE_CANCELLING],
            Self::SixHearThroughLevels | Self::SevenHearThroughLevels => &[0x81],
            Self::PauseWhenApart => &[0x83],
            Self::CallerName => &[0x77],
            Self::Vibration => &[0x58],
            Self::ButtonSounds => &[0x3F],
            Self::BusyLight => &[0x39],
            Self::Ringtone => &[0x13],
            Self::NoiseModes | Self::HearThroughAlone | Self::OwnVoice => &[],
        }
    }

    /// What it is, in a few words, for the report of a check.
    #[must_use]
    pub const fn what(self) -> &'static str {
        match self {
            Self::HearThroughMusic => "music during HearThrough",
            Self::OneEarbudHearThrough => "HearThrough with one earbud",
            Self::ButtonModes => "modes of the button",
            Self::Sidetone | Self::SmallSidetone | Self::OwnVoice => "own voice in calls",
            Self::CallSound => "sound of calls",
            Self::CallVolume => "volume of calls",
            Self::AnswerByWearing => "answer by wearing",
            Self::MuteByTakingOut => "mute by taking out",
            Self::MuteReminder => "reminder while muted",
            Self::SleepTimer | Self::LongSleepTimer => "sleep timer",
            Self::Announcements => "announcements",
            Self::OlderNoiseControl | Self::NoiseModes => "noise control",
            Self::NoiseCancelling => "noise cancelling",
            Self::NoiseCancellingLevel => "noise cancelling level",
            Self::OlderHearThrough | Self::HearThroughAlone => "HearThrough",
            Self::SixHearThroughLevels | Self::SevenHearThroughLevels => "HearThrough level",
            Self::PauseWhenApart => "pause when apart",
            Self::VoicePrompts => "voice prompts",
            Self::CallerName => "caller's name",
            Self::Vibration => "vibration",
            Self::ButtonSounds => "button sounds",
            Self::BusyLight => "busy light",
            Self::Ringtone => "ringtone",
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
            | Self::MuteReminder
            | Self::NoiseCancelling
            | Self::PauseWhenApart
            | Self::VoicePrompts
            | Self::CallerName
            | Self::Vibration
            | Self::ButtonSounds
            | Self::BusyLight
            | Self::HearThroughAlone
            | Self::OwnVoice
            | Self::Ringtone => 2,
            Self::ButtonModes
            | Self::CallSound
            | Self::Announcements
            | Self::NoiseModes
            | Self::OlderHearThrough => 3,
            Self::OlderNoiseControl => 4,
            Self::SleepTimer | Self::NoiseCancellingLevel => 5,
            Self::SixHearThroughLevels => 6,
            Self::Sidetone | Self::SmallSidetone | Self::SevenHearThroughLevels => 7,
            Self::LongSleepTimer => 8,
        }
    }

    /// The levels of an own voice setting, without its "off".
    const fn voice_levels(self) -> Option<&'static [u8; 6]> {
        match self {
            Self::Sidetone => Some(&SIDETONE),
            Self::SmallSidetone => Some(&SMALL_SIDETONE),
            Self::HearThroughMusic
            | Self::OneEarbudHearThrough
            | Self::ButtonModes
            | Self::CallSound
            | Self::CallVolume
            | Self::AnswerByWearing
            | Self::MuteByTakingOut
            | Self::MuteReminder
            | Self::SleepTimer
            | Self::Announcements
            | Self::OlderNoiseControl
            | Self::NoiseCancelling
            | Self::NoiseCancellingLevel
            | Self::OlderHearThrough
            | Self::SixHearThroughLevels
            | Self::SevenHearThroughLevels
            | Self::PauseWhenApart
            | Self::VoicePrompts
            | Self::LongSleepTimer
            | Self::CallerName
            | Self::Vibration
            | Self::ButtonSounds
            | Self::BusyLight
            | Self::Ringtone
            | Self::NoiseModes
            | Self::HearThroughAlone
            | Self::OwnVoice => None,
        }
    }

    /// Whether the second byte of its value is kept when it goes off, so that it has to be known.
    #[must_use]
    pub const fn keeps_a_byte(self) -> bool {
        matches!(
            self,
            Self::Sidetone | Self::SmallSidetone | Self::OlderHearThrough
        )
    }

    /// The payload that sets the value at `place`; `None` for a place it does not have. `kept` is what the earbuds last
    /// said about the setting, without the setting byte: turning the own voice off must send its level as it is, and turning
    /// `HearThrough` off what it does with the music.
    #[must_use]
    pub fn change(self, place: u8, kept: &[u8]) -> Option<Vec<u8>> {
        Some([self.question(), &self.value(place, kept)?].concat())
    }

    /// The value at `place`, as the earbuds report it.
    fn value(self, place: u8, kept: &[u8]) -> Option<Vec<u8>> {
        if place >= self.places() {
            return None;
        }
        let at = usize::from(place);
        Some(match self {
            Self::HearThroughMusic => vec![place.checked_add(1)?],
            Self::OneEarbudHearThrough
            | Self::CallVolume
            | Self::CallSound
            | Self::OlderNoiseControl
            | Self::NoiseCancelling
            | Self::VoicePrompts
            | Self::CallerName
            | Self::Vibration
            | Self::BusyLight => vec![place],
            Self::ButtonModes => BUTTON.get(at)?.to_vec(),
            Self::Sidetone | Self::SmallSidetone => {
                let levels = self.voice_levels()?;
                match (place.checked_sub(1), kept) {
                    (Some(level), _) => vec![SIDETONE_ON, *levels.get(usize::from(level))?],
                    (None, [_, level]) if levels.contains(level) => vec![SIDETONE_OFF, *level],
                    (None, _) => return None,
                }
            }
            Self::OlderHearThrough => match (place.checked_sub(1), kept) {
                (Some(music), _) => vec![1, music],
                (None, [_, music @ (0 | 1)]) => vec![0, *music],
                (None, _) => return None,
            },
            Self::AnswerByWearing => vec![1, place],
            Self::MuteByTakingOut | Self::Ringtone => vec![0, place],
            Self::MuteReminder => vec![if place == 0 { 0 } else { REMINDER }],
            Self::ButtonSounds => vec![if place == 0 { 0 } else { 0xFF }],
            Self::SleepTimer | Self::LongSleepTimer => vec![*SLEEP.get(at)?],
            Self::Announcements => vec![[1, 0, 2].get(at).copied()?],
            Self::NoiseCancellingLevel => vec![4_u8.checked_sub(place)?],
            Self::SixHearThroughLevels => vec![*SMALL_SIDETONE.get(at)?],
            Self::SevenHearThroughLevels => vec![*SEVEN_LEVELS.get(at)?],
            // 0 is on.
            Self::PauseWhenApart => vec![1_u8.checked_sub(place)?],
            Self::NoiseModes | Self::HearThroughAlone | Self::OwnVoice => return None,
        })
    }

    /// The place of the value the earbuds report; `Err` has the byte that no source names, or the length of an answer of
    /// another form.
    ///
    /// # Errors
    /// See above.
    pub fn place(self, value: &[u8]) -> Result<u8, Unknown> {
        // What is kept is not looked at while the setting is off, so any will do for the comparison.
        match (self, value) {
            (Self::Sidetone | Self::SmallSidetone, [SIDETONE_OFF, _])
            | (Self::OlderHearThrough, [0, _]) => return Ok(0),
            _ => {}
        }
        let kept = [0, 0];
        let known = self.value(1, &kept);
        (0..self.places())
            .find(|place| self.value(*place, &kept).as_deref() == Some(value))
            .ok_or(match (self, value) {
                (Self::ButtonModes, _) => Unknown::Value(value.first().copied().unwrap_or(0)),
                _ if known.is_some_and(|k| k.len() == value.len()) => {
                    Unknown::Value(value.last().copied().unwrap_or(0))
                }
                _ => Unknown::Length(value.len()),
            })
    }

    /// What the command and its values rest on, always the vendor's app: driven on a real pair, with what it wrote, or its forms. Which model has it is in `super::forms`.
    #[must_use]
    pub fn rests_on(self) -> (u16, Basis) {
        let change = Request::SetExtra {
            extra: self,
            place: 0,
            kept: None,
        };
        if let Some(own) = super::gaia::rests_on(change).filter(|_| self.question().is_empty()) {
            return own;
        }
        let id = u16::from_be_bytes([CONFIG, self.byte()]);
        let (name, url) = self.read_in();
        let source = Source::Command {
            name,
            id,
            url,
            date: "2026-12-29",
        };
        let (app, place) = if url.contains("PairFree") {
            (
                "Jabra Sound+ 5.22.0.0",
                "res/raw/device_info.zip, the settings forms, and the layouts of its commands",
            )
        } else {
            (
                "Jabra Sound+ 5.21.0",
                "its switch of this name, driven on a real Elite 8 Active, and what it wrote",
            )
        };
        let basis = Basis::Official {
            app,
            place,
            read_in: source,
        };
        (id, basis)
    }

    const fn read_in(self) -> (&'static str, &'static str) {
        match self {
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
            Self::OlderNoiseControl => form!("13/87, the older noise form", "PROTOCOL", "198-L199"),
            Self::NoiseCancelling => form!("ANC 13/87", "SETTINGS", "232"),
            Self::NoiseCancellingLevel => form!("ANC_Level 13/BE", "SETTINGS", "1125"),
            Self::OlderHearThrough => form!(
                "HearThrough, HearThrough_mode 13/76",
                "SETTINGS",
                "249-L250"
            ),
            Self::SixHearThroughLevels => form!("HearThrough_level 13/81", "SETTINGS", "251"),
            Self::SevenHearThroughLevels => form!("HearThrough_level 13/81", "SETTINGS", "303"),
            Self::PauseWhenApart => form!(
                "Control_for_pause_and_resume_music 13/83",
                "SETTINGS",
                "255"
            ),
            Self::VoicePrompts => form!("Voice_guidance 13/3A", "SETTINGS", "228"),
            Self::SmallSidetone => form!("SideTone_level 13/7C", "SETTINGS", "253"),
            Self::LongSleepTimer => form!("Sleep_delay 13/90", "SETTINGS", "312"),
            Self::CallerName => form!("Incoming_call_ID 13/77", "SETTINGS", "248"),
            Self::Vibration => form!("Device_vibration 13/58", "SETTINGS", "231"),
            Self::ButtonSounds => form!("Button_sounds_setting 13/3F", "SETTINGS", "326"),
            Self::BusyLight => form!("Headset_busylight 13/39", "SETTINGS", "329"),
            Self::Ringtone => form!("Ringtone_in_headset 13/13", "SETTINGS", "406"),
            Self::NoiseModes | Self::HearThroughAlone | Self::OwnVoice => ("", ""),
        }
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
            assert!(extra.question() == [extra.byte()]);
        }
    }

    // provenance: derived-doc, PairFree docs/jabra/SETTINGS.md (67877f4, read 2026-12-29): the option columns at the lines in
    // `read_in`, and docs/jabra/PROTOCOL.md L198-L199 for the codes the forms leave blank.
    #[test]
    fn each_value_of_the_other_models_is_what_the_form_has() {
        let kept = [1, 0x00];
        let single = |byte: u8, values: &[u8]| -> Vec<Vec<u8>> {
            values.iter().map(|v| vec![byte, *v]).collect()
        };
        for (extra, values) in [
            (Extra::OlderNoiseControl, single(0x87, &[0, 1, 2, 3])),
            (Extra::NoiseCancelling, single(0x87, &[0, 1])),
            (
                Extra::NoiseCancellingLevel,
                [4, 3, 2, 1, 0].map(|v| vec![0xBE, 3, v]).to_vec(),
            ),
            (
                Extra::OlderHearThrough,
                vec![vec![0x76, 0, 0], vec![0x76, 1, 0], vec![0x76, 1, 1]],
            ),
            (
                Extra::SixHearThroughLevels,
                single(0x81, &[0xFA, 0xFC, 0xFE, 0, 2, 4]),
            ),
            (
                Extra::SevenHearThroughLevels,
                single(0x81, &[0, 0xFE, 0xFC, 0xFA, 0xF8, 0xF6, 0xF4]),
            ),
            (Extra::PauseWhenApart, single(0x83, &[1, 0])),
            (Extra::VoicePrompts, single(0x3A, &[0, 1])),
            (
                Extra::SmallSidetone,
                vec![
                    vec![0x7C, 1, 0],
                    vec![0x7C, 0, 0xFA],
                    vec![0x7C, 0, 0xFC],
                    vec![0x7C, 0, 0xFE],
                    vec![0x7C, 0, 0],
                    vec![0x7C, 0, 2],
                    vec![0x7C, 0, 4],
                ],
            ),
            (
                Extra::LongSleepTimer,
                single(0x90, &[0, 3, 6, 0x0C, 0x18, 0x30, 0x48, 0x60]),
            ),
            (Extra::CallerName, single(0x77, &[0, 1])),
            (Extra::Vibration, single(0x58, &[0, 1])),
            (Extra::ButtonSounds, single(0x3F, &[0, 0xFF])),
            (Extra::BusyLight, single(0x39, &[0, 1])),
            (Extra::Ringtone, vec![vec![0x13, 0, 0], vec![0x13, 0, 1]]),
        ] {
            assert_eq!(usize::from(extra.places()), values.len(), "{extra:?}");
            for (place, bytes) in (0_u8..).zip(&values) {
                assert_eq!(extra.change(place, &kept).as_ref(), Some(bytes));
                let reported = &bytes[extra.question().len()..];
                assert_eq!(extra.place(reported), Ok(place), "{extra:?}");
            }
        }
        // What it does with the music is kept while it is off, and has to be known.
        let off = |kept: &[u8]| Extra::OlderHearThrough.change(0, kept);
        assert_eq!(off(&[1, 1]), Some(vec![0x76, 0, 1]));
        assert_eq!((off(&[]), off(&[1, 7])), (None, None));
        assert_eq!(Extra::OlderHearThrough.place(&[0, 1]), Ok(0));
        let two_bytes = Extra::ALL.into_iter().filter(|e| e.keeps_a_byte());
        assert_eq!(two_bytes.count(), 3);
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
            // H2: a change needs more than one real pair. Here it is the vendor's app, by its forms or driven on a pair.
            assert!(matches!(basis, Basis::Official { .. }), "{extra:?}");
        }
    }
}
