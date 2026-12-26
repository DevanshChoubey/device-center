//! The page kit: a brand's settings on its device page, as plain data. No egui.
//!
//! A brand module turns a [`DeviceSnapshot`](dc_api::DeviceSnapshot) into a [`Page`] with a [`Kit`]; `screens::kit` draws
//! any page. Every state is worked out here, once, with the approved copy of the OPPO, Sony touch
//! and Galaxy pages: a read in flight, no answer, a busy channel, not connected, a value from
//! earlier, a value this app does not know, a write that waits or was not confirmed (with "Try
//! again"), and a request dc-api refused. A control is on only when the device confirmed that
//! value (rule A5), and while any write waits every control is off.
//!
//! # Using it
//!
//! Fill `view/brands/<brand>.rs`; it is registered already, and nothing else needs a change:
//!
//! ```text
//! pub fn page(s: &DeviceSnapshot, writes: &Writes, now: &Now) -> Option<Page> {
//!     let r = s.acme.as_ref()?;                    // not this brand: None
//!     let mut k = Kit::new(s, writes, now);
//!
//!     k.group("Noise control");
//!     k.modes(
//!         "Noise control",
//!         &r.noise,                                 // &Reading<WriteState<Mode>>
//!         &[
//!             Segment::new(Face::Off, "Off", Mode::Off),
//!             Segment::new(Face::NoiseCancelling, "Noise Cancelling", Mode::Nc),
//!         ],
//!         |m| mode_words(*m).to_owned(),
//!         |m| Setting::Acme(AcmeSetting::Noise(m)),
//!     );
//!
//!     k.group("Sound");
//!     k.choice("EQ preset", &r.eq, &[("Flat", Eq::Flat), ("Bass", Eq::Bass)], eq_words, |p| {
//!         Setting::Acme(AcmeSetting::Eq(p))
//!     });
//!     k.slider("Bass level", &r.bass, Range::new(-5, 5), signed, |v| {
//!         Setting::Acme(AcmeSetting::Bass(v))
//!     })
//!     .locked(bass_lock(r));                        // Option<String>: why it cannot move now
//!
//!     k.group("Controls");
//!     if has(&r.wear) {                             // a reading the model lacks has no row
//!         k.switch("In-ear detection", &r.wear, |on| Setting::Acme(AcmeSetting::Wear(on)))
//!             .sub("The earbuds pause music when one comes out")
//!             .read_only(dc_api::acme::refuses_wear(s)); // Option<String>: why it never changes
//!     }
//!     k.value("LDAC", Field::reported(&r.ldac), |on| on_off(*on));
//!     Some(k.finish())
//! }
//! ```
//!
//! - `page` returns `Some` or `None` by what the model is, never by the link, a reading or the
//!   time: `view::brands::has_page` asks it with an empty [`Writes`](crate::writes::Writes) and any [`Now`](crate::view::time::Now).
//! - `words` name a value inside a sentence and as a read-only value. For a code this app does not
//!   know they are [`unrecognised`]`(code)`; no option is selected then.
//! - A label too long for a strip of four or five: [`Segment::short`].
//! - A reason (from dc-api, or yours) may be a fragment: the kit shows it as a [`sentence`].
//! - One reading behind several rows (a mode and its level, equalizer bands): [`Field::map`].
//! - A model with nothing to change: [`Kit::values_only`] with the honest reason.

mod build;
mod field;
#[cfg(test)]
mod tests;

pub use build::{Draft, Kit};
pub(crate) use field::read_error_words;
pub use field::{Field, has};

use dc_api::{ListeningMode, Setting};

use super::galaxy::WriteLine;
use super::labels::{Face as StripFace, ModeBlock};

/// The one group of a page without any value.
pub const SETTINGS_GROUP: &str = "Settings";
/// The footnote of a page whose values are current.
pub const CONFIRMED_NOTE: &str = "Every setting shows what the earbuds last confirmed.";
/// [`CONFIRMED_NOTE`] of headphones.
pub const CONFIRMED_NOTE_HEADPHONES: &str =
    "Every setting shows what the headphones last confirmed.";
/// The width of a switch row's value skeleton.
pub const SWITCH_SKELETON: f32 = 40.0;
/// The width of any other row's value skeleton.
pub const VALUE_SKELETON: f32 = 120.0;

/// The settings part of a device page, under the hero and the link banner. `S` is what a control
/// sets: a [`Setting`] of a Bluetooth device, or another kind of device's own.
#[derive(Debug, Clone, PartialEq)]
pub enum Page<S = Setting> {
    /// The first read is in flight.
    Loading {
        /// Each group's title and its placeholders.
        groups: Vec<(String, Vec<Skeleton>)>,
        /// The footnote.
        note: String,
    },
    /// One plain banner in place of the settings.
    Notice(String),
    /// The groups.
    Groups {
        /// In the page's order; none is empty.
        groups: Vec<Group<S>>,
        /// The footnote under the last group.
        footnote: Option<String>,
    },
}

/// A placeholder while a value is read.
#[derive(Debug, Clone, PartialEq)]
pub enum Skeleton {
    /// A mode strip with this many segments.
    Strip(usize),
    /// A row whose value is this wide.
    Row(String, f32),
}

/// One titled card of rows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group<S = Setting> {
    /// The title over the card.
    pub title: String,
    /// The rows.
    pub rows: Vec<Row<S>>,
    /// The footnote under this card, if it has its own.
    pub note: Option<String>,
}

/// One row, or one control with its lines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Row<S = Setting> {
    /// A strip of 2 to 5 modes with its status line.
    ModeStrip(ModeStrip<S>),
    /// A title and its options as chips.
    Choice(Choice<S>),
    /// A switch.
    Switch(Switch<S>),
    /// A slider.
    Slider(Slider<S>),
    /// A title and a value, or a dash.
    Value(Value),
    /// A line of text in the card.
    Reason(String),
}

/// How a segment of a strip looks: its icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Face {
    /// The "off" circle.
    Off,
    /// Transparency, ambient or awareness.
    Transparency,
    /// Noise cancelling.
    NoiseCancelling,
    /// Adaptive.
    Adaptive,
    /// Wind noise reduction.
    Wind,
}

impl Face {
    pub(in crate::view) fn drawn(self) -> (ListeningMode, StripFace) {
        match self {
            Face::Off => (ListeningMode::Off, StripFace::Kept),
            Face::Transparency => (ListeningMode::Ambient, StripFace::Kept),
            Face::NoiseCancelling => (ListeningMode::NoiseCancelling, StripFace::Kept),
            Face::Adaptive => (ListeningMode::Wind, StripFace::Adaptive),
            Face::Wind => (ListeningMode::Wind, StripFace::Kept),
        }
    }
}

/// One mode offered by [`Kit::modes`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Segment<T> {
    /// Its icon.
    pub face: Face,
    /// Its label.
    pub label: &'static str,
    /// The label drawn from four segments on, if `label` is too long for one.
    pub short: Option<&'static str>,
    /// The value it stands for and sets.
    pub value: T,
}

impl<T> Segment<T> {
    /// A segment.
    pub const fn new(face: Face, label: &'static str, value: T) -> Self {
        Self {
            face,
            label,
            short: None,
            value,
        }
    }

    /// The same segment with a shorter label for a strip of four or more. The tooltip, the
    /// accessible name and the status line keep the full name.
    #[must_use]
    pub const fn short(mut self, short: &'static str) -> Self {
        self.short = Some(short);
        self
    }
}

/// `reason` as a sentence: the first letter upper-case, unless the first word is a name with its
/// own spelling ("dcx", "aptX"), and a full stop. dc-api's reasons are fragments, as `dcx` prints
/// them after a dash, and write the app's name as the command line does.
pub fn sentence(reason: &str) -> String {
    let reason = reason.trim().replace("device-center", "Device Center");
    let first = reason.split_whitespace().next().unwrap_or_default();
    let own_spelling = first == "dcx"
        || first
            .chars()
            .skip(1)
            .any(|c| c.is_uppercase() || c.is_ascii_digit());
    let mut letters = reason.chars();
    let mut text: String = match letters.next() {
        Some(letter) if !own_spelling => letter.to_uppercase().chain(letters).collect(),
        Some(_) | None => reason.clone(),
    };
    if !text.is_empty() && !text.ends_with(['.', '!', '?', '\u{2026}']) {
        text.push('.');
    }
    text
}

/// A slider's lowest and highest value and its step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Range {
    /// The lowest value.
    pub min: i32,
    /// The highest value.
    pub max: i32,
    /// The distance between two values; at least 1.
    pub step: i32,
}

impl Range {
    /// Every whole number from `min` to `max`.
    pub const fn new(min: i32, max: i32) -> Self {
        Self { min, max, step: 1 }
    }

    /// The same range in steps of `step`.
    #[must_use]
    pub const fn step(mut self, step: i32) -> Self {
        self.step = if step < 1 { 1 } else { step };
        self
    }
}

/// The mode strip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModeStrip<S = Setting> {
    /// What the strip widget draws. The segment clicked is known by its place, not its mode.
    pub block: ModeBlock,
    /// Lines under the status line: a lock.
    pub notes: Vec<String>,
    /// What each segment sets, in the strip's order.
    pub targets: Vec<S>,
    /// What "Try again" sends.
    pub retry: Option<S>,
}

impl<S: Clone> ModeStrip<S> {
    /// The write a click on segment `index` makes. `None` for one that is on or off limits.
    pub fn write(&self, index: usize) -> Option<S> {
        let button = self.block.buttons.get(index)?;
        (button.enabled && !button.on)
            .then(|| self.targets.get(index).cloned())
            .flatten()
    }
}

/// One option of a [`Choice`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Opt<S = Setting> {
    /// Its label.
    pub label: String,
    /// The device confirmed it.
    pub on: bool,
    /// A write of it waits for the device.
    pub pending: bool,
    /// What a click sets.
    pub target: S,
}

/// A title with options.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice<S = Setting> {
    /// The row's title.
    pub title: String,
    /// The line under the title.
    pub sub: Option<String>,
    /// The options.
    pub options: Vec<Opt<S>>,
    /// Whether a click is accepted.
    pub enabled: bool,
    /// Lines under the options: a value that is none of them, a lock, an old value.
    pub notes: Vec<String>,
    /// The line about a write.
    pub line: WriteLine,
    /// What "Try again" sends, when the line offers it.
    pub retry: Option<S>,
}

impl<S: Clone> Choice<S> {
    /// The write a click on option `index` makes. `None` while off, and for the one that is on.
    pub fn write(&self, index: usize) -> Option<S> {
        let option = self.options.get(index).filter(|o| self.enabled && !o.on)?;
        Some(option.target.clone())
    }
}

/// A switch row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Switch<S = Setting> {
    /// The row's title.
    pub title: String,
    /// The line under the title.
    pub sub: Option<String>,
    /// What the device confirmed.
    pub on: bool,
    /// A write waits for the device.
    pub pending: bool,
    /// Whether a click is accepted.
    pub enabled: bool,
    /// Lines under the row: a lock, an old value.
    pub notes: Vec<String>,
    /// What a click sets: the other value.
    pub target: S,
    /// The line about a write.
    pub line: WriteLine,
    /// What "Try again" sends, when the line offers it.
    pub retry: Option<S>,
}

impl<S: Clone> Switch<S> {
    /// The write a click makes. `None` while it cannot be used.
    pub fn write(&self) -> Option<S> {
        (self.enabled && !self.pending).then(|| self.target.clone())
    }
}

/// A slider row. It sends once, when it is let go.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Slider<S = Setting> {
    /// The row's title.
    pub title: String,
    /// The line under the title.
    pub sub: Option<String>,
    /// What the device confirmed.
    pub value: i32,
    /// The confirmed value in words.
    pub words: String,
    /// Its range.
    pub range: Range,
    /// Whether it can be moved.
    pub enabled: bool,
    /// Lines under the row: a lock, an old value.
    pub notes: Vec<String>,
    /// What each step sets, from the lowest.
    pub targets: Vec<S>,
    /// The line about a write.
    pub line: WriteLine,
    /// What "Try again" sends, when the line offers it.
    pub retry: Option<S>,
}

impl<S: Clone> Slider<S> {
    /// The step nearest the confirmed value, from the lowest.
    pub fn position(&self) -> usize {
        let from_min = self.value.clamp(self.range.min, self.range.max);
        let from_min = i64::from(from_min).saturating_sub(i64::from(self.range.min));
        let step = i64::from(self.range.step.max(1));
        let half = step.checked_div(2).unwrap_or(0);
        let at = from_min.saturating_add(half).checked_div(step).unwrap_or(0);
        usize::try_from(at).unwrap_or(0)
    }

    /// The write a slider let go at step `position` makes. `None` while it is off, and where it
    /// already was.
    pub fn write(&self, position: usize) -> Option<S> {
        (self.enabled && position != self.position())
            .then(|| self.targets.get(position).cloned())
            .flatten()
    }
}

/// A value that is only shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Value {
    /// The row's title.
    pub title: String,
    /// Why there is no value, why it cannot be changed, or what it is.
    pub sub: Option<String>,
    /// The value; `None` draws a dash.
    pub value: Option<String>,
}

/// "On" or "Off", as a row's value.
pub fn on_off(on: bool) -> String {
    if on { "On" } else { "Off" }.to_owned()
}

/// "+2", "0", "-3".
pub fn signed(value: &i32) -> String {
    if *value > 0 {
        format!("+{value}")
    } else {
        value.to_string()
    }
}

/// The words of a code this app does not know: "unrecognised value (0x47)".
pub fn unrecognised(code: u32) -> String {
    format!("unrecognised value (0x{code:02X})")
}
