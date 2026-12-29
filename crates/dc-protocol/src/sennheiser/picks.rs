// Facts (the values and their order) from the maker's own app, Sennheiser Smart Control 4.9.4, as Omega-Destroyer/PairFree (GPL-3.0)
// read it: `docs/sennheiser/PROTOCOL.md` section 4.10 and `data/sennheiser/nautilus.json`, commit 67877f47, read 2026-12-29. No code or
// file taken.

//! The settings with a few fixed values that only the headphones of [`super::nautilus`] have. A value is its place in the list.

/// Such a setting.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub enum Pick {
    /// What noise cancelling is made for on the Momentum 3: off, airplane, outdoors, home.
    NoisePlace,
    /// Noise cancelling of the PXC 550s: off, on, adaptive.
    NoiseMode,
    /// Whether voices on calls are made clearer.
    CallEnhancement,
    /// The sound: neutral, club, movie, speech, director.
    Sound,
    /// What the director's sound lifts: nothing, rumble, thump, voice.
    Boost,
    /// How far away the director's sound seems: off, near, medium, far.
    Distance,
    /// The echo of the director's sound: off, low, medium, high.
    Reverb,
    /// Whether the director's sound evens out loud and quiet parts.
    Loudness,
    /// The language of the voice: English, German, French, Spanish, Chinese, Japanese, Russian, Korean.
    Language,
}

impl Pick {
    /// Every one.
    pub const ALL: [Self; 9] = [
        Self::NoisePlace,
        Self::NoiseMode,
        Self::CallEnhancement,
        Self::Sound,
        Self::Boost,
        Self::Distance,
        Self::Reverb,
        Self::Loudness,
        Self::Language,
    ];

    /// The place of the director among the sounds. The four settings of its own are read and changed under its number.
    pub const DIRECTOR: u8 = 4;

    /// What it is called in a message.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::NoisePlace | Self::NoiseMode => "noise cancelling",
            Self::CallEnhancement => "call enhancement",
            Self::Sound => "sound preset",
            Self::Boost => "boost",
            Self::Distance => "virtual speakers",
            Self::Reverb => "reverb",
            Self::Loudness => "dynamic loudness",
            Self::Language => "language of the voice",
        }
    }

    /// Whether it belongs to the director's sound alone.
    #[must_use]
    pub const fn of_the_director(self) -> bool {
        matches!(
            self,
            Self::Boost | Self::Distance | Self::Reverb | Self::Loudness
        )
    }

    /// The numbers of its values, in the order of their places.
    pub(super) const fn values(self) -> &'static [u16] {
        match self {
            // 2 is no value that the maker's app names.
            Self::NoisePlace => &[0, 1, 3, 4],
            Self::NoiseMode => &[0, 1, 2],
            Self::CallEnhancement | Self::Loudness => &[0, 1],
            Self::Sound => &[0, 1, 2, 3, 4],
            Self::Boost | Self::Distance | Self::Reverb => &[0, 1, 2, 3],
            Self::Language => &[0, 1, 2, 3, 4, 5, 6, 7],
        }
    }

    /// How many values it has.
    #[must_use]
    pub fn places(self) -> u8 {
        u8::try_from(self.values().len()).unwrap_or(u8::MAX)
    }

    /// The place of a number the headphones sent; the number when it is none we know.
    pub(super) fn place(self, raw: u16) -> Result<u8, u16> {
        (0..)
            .zip(self.values())
            .find_map(|(place, value)| (*value == raw).then_some(place))
            .ok_or(raw)
    }

    /// Where the question for it stands in [`super::messages::Request::command`]: no number of the other headphones, so their list
    /// of commands never lets it out. The change has the next one.
    pub(super) const fn question(self) -> u16 {
        match self {
            Self::NoisePlace => 0xF000,
            Self::NoiseMode => 0xF002,
            Self::CallEnhancement => 0xF004,
            Self::Sound => 0xF006,
            Self::Boost => 0xF008,
            Self::Distance => 0xF00A,
            Self::Reverb => 0xF00C,
            Self::Loudness => 0xF00E,
            Self::Language => 0xF010,
        }
    }
}
