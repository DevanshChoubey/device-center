// Facts (numbers and layouts) from public readings of the makers' apps, no code copied: OP22007/Sony-Sound-Studio c089ec8,
// docs/research/bass-controls.md (MIT; HeyMelody 117.6.6: one level), and Omega-Destroyer/PairFree 629c134,
// docs/oneplus/PROTOCOL.md L255 (GPL-3.0; realme Link 5.8.811: one level and three).

//! The bass: one level, or three (low, middle and high tones), each `[lowest, highest, level]` in signed steps and, of
//! the three, its tone behind them. The range is the earbuds' own: a change sends the one they reported.
//!
//! The earbuds keep the bass with the equalizer in use (`docs/oppo-id-audit.md`, "The bass belongs to the equalizer in use").

/// The lowest and highest step anybody has seen earbuds report: an owner's `OnePlus` Nord Buds 3 Pro
/// (GazzasaurusRex/oneplus-buds-omarchy b85229d, `docs/devices/oneplus-nord-buds-3-pro.md` L187). Every other source has -5 to 5.
const SEEN: (i8, i8) = (-10, 10);

/// The range a pair reports for its bass.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct BassRange {
    min: i8,
    max: i8,
}

impl BassRange {
    /// The range from `min` to `max`; `None` where it makes no sense: no step below or above the other, 0 outside it, or wider
    /// than anybody has seen.
    #[must_use]
    pub const fn new(min: i8, max: i8) -> Option<Self> {
        let sense = min < max && min <= 0 && max >= 0 && min >= SEEN.0 && max <= SEEN.1;
        if sense { Some(Self { min, max }) } else { None }
    }

    /// The lowest step.
    #[must_use]
    pub const fn min(self) -> i8 {
        self.min
    }

    /// The highest step.
    #[must_use]
    pub const fn max(self) -> i8 {
        self.max
    }

    /// Whether `level` is in it.
    #[must_use]
    pub const fn contains(self, level: i8) -> bool {
        level >= self.min && level <= self.max
    }
}

/// One of the three levels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Tone {
    /// Low tones (`1`).
    Low,
    /// Middle tones (`2`).
    Middle,
    /// High tones (`3`).
    High,
}

impl Tone {
    /// The three, from low to high.
    pub const ALL: [Tone; 3] = [Tone::Low, Tone::Middle, Tone::High];

    /// The byte on the wire.
    #[must_use]
    pub const fn wire(self) -> u8 {
        match self {
            Tone::Low => 1,
            Tone::Middle => 2,
            Tone::High => 3,
        }
    }

    /// The tone of a wire byte.
    #[must_use]
    pub fn from_wire(raw: u8) -> Option<Tone> {
        Tone::ALL.into_iter().find(|t| t.wire() == raw)
    }
}

/// The three levels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Tones {
    /// Of the low tones.
    pub low: i8,
    /// Of the middle tones.
    pub middle: i8,
    /// Of the high tones.
    pub high: i8,
}

impl Tones {
    /// The level of `tone`.
    #[must_use]
    pub const fn of(self, tone: Tone) -> i8 {
        match tone {
            Tone::Low => self.low,
            Tone::Middle => self.middle,
            Tone::High => self.high,
        }
    }

    /// The same levels with `level` for `tone`.
    #[must_use]
    pub const fn with(self, tone: Tone, level: i8) -> Self {
        match tone {
            Tone::Low => Self { low: level, ..self },
            Tone::Middle => Self {
                middle: level,
                ..self
            },
            Tone::High => Self {
                high: level,
                ..self
            },
        }
    }
}
