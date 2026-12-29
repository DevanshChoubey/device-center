//! Keyboards that speak VIA: their light, and what their keys do in every layer.
//!
//! Any USB id can speak it, so such a keyboard is recognised by its report descriptor ([`recognise`]) and then by
//! its answer to one question, the protocol version. Other firmware uses the same collection and may use any
//! number for something else: until that answer is right, nothing else is asked.
//!
//! A message is 32 bytes: the command, its arguments, zeros. The answer is the same message with the values filled
//! in, or with FF as its first byte when the firmware does not know the command. It carries no number of the
//! question, and every program that has the interface open gets it, so an answer to something else is skipped.
//!
//! An answer that only repeats a change does not show that the change was made: firmware that ignores one sends it back
//! all the same. So everything that is changed is read again.
//!
//! VIA has no battery reading. Layout and sources: `docs/input-id-audit.md`, `docs/research/input/via.md`.

use std::time::Duration;

use super::guard::Frame;
use super::{Channel, Conversation, Exchange, Family, Found, Kind, Model, Plug, Presence};
use crate::headsets::descriptor::{Collection, Descriptor};

mod boards;
pub(super) mod colours;
pub(in crate::input) mod extras;
pub(in crate::input) mod he;
pub(in crate::input) mod keychron;
pub(in crate::input) mod keycode;
pub(in crate::input) mod keymap;
pub(super) mod letters;
pub(in crate::input) mod light;
mod lookalikes;
mod never;
pub(in crate::input) mod read;
mod sent;
mod size;
mod vial;

pub use lookalikes::only_looks_like_it;
pub use never::NEVER_SENT;
pub use read::Read;
pub(super) use read::{colour as colour_of, nearest as nearest_colour};
pub use sent::SENT;

/// The length of a message.
const MESSAGE: usize = 32;
/// The collection.
const RAW: Collection = Collection {
    page: 0xFF60,
    usage: 0x61,
};

/// Stands for every keyboard that [`recognise`] accepts. It has no USB ids, interface number or name of its own:
/// those are the ones of the keyboard that was found.
pub static MODEL: Model = Model {
    vendor: 0,
    product: 0,
    maker: "VIA",
    name: "keyboard",
    kind: Kind::Keyboard,
    plug: Plug::Cable,
    family: Family::Via,
    interface: 0,
    usage: (RAW.page, RAW.usage),
    channel: Channel::Interrupt {
        reports: &[(0, MESSAGE)],
        limit: Duration::from_millis(250),
    },
    variant: 0,
    charging: false,
    wait: Duration::ZERO,
};

/// Whether an interface of the keyboard with these USB ids and with this descriptor may speak VIA: the one collection and
/// the one output report, nothing beside them, and it is not known to speak something else.
#[must_use]
pub fn recognise(ids: (u16, u16), descriptor: &Descriptor) -> bool {
    if only_looks_like_it(ids) {
        return false;
    }
    let reports: Vec<_> = descriptor.outputs.iter().map(|o| (o.id, o.len())).collect();
    descriptor.collections == [RAW] && reports == [(0, MESSAGE)] && descriptor.features.is_empty()
}

/// Whether the keyboard with these ids is known to have settings beside VIA that can be changed.
#[must_use]
pub fn has_more(ids: (u16, u16)) -> bool {
    keychron::is(ids)
}

/// Whether any program that may open the keyboard with these ids can ask it how deep each key is (`A9 30`), and so see what is typed: the magnetic ones
/// of Keychron and Lemokey, whether we know their keys or not. It is never asked from here.
#[must_use]
pub fn tells_how_deep(ids: (u16, u16)) -> bool {
    he::is(ids) || keychron::is_magnetic(ids)
}

/// Whether the rows and columns of the keyboard with these ids are known: without them its keys are not.
#[must_use]
pub fn is_listed(ids: (u16, u16)) -> bool {
    boards::find(ids).is_some()
}

/// A value of the light.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LightValue {
    Brightness,
    Effect,
    Speed,
    /// Hue and saturation.
    Colour,
}

impl LightValue {
    const ALL: [Self; 4] = [Self::Brightness, Self::Effect, Self::Speed, Self::Colour];

    /// Its place in [`Self::ALL`].
    fn place(self) -> u8 {
        match self {
            Self::Brightness => 0,
            Self::Effect => 1,
            Self::Speed => 2,
            Self::Colour => 3,
        }
    }
}

/// Which light, and how it is asked for, which changed with version 11.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LightForm {
    /// Up to version 10: whichever light the firmware has.
    One,
    /// From version 11: channel 3, the RGB matrix.
    Matrix,
    /// From version 11: channel 1, a light of one colour.
    Backlight,
    /// From version 11: channel 5, the LED matrix: a light for each key, all of one colour.
    Leds,
    /// From version 11: channel 2, the light below the keys.
    Below,
}

impl LightForm {
    /// Whether a change that was kept is said to be there after the keyboard was unplugged. For the one light up to version 10 nobody
    /// showed that (`docs/research/input/via.md`).
    fn survives_unplugging(self) -> bool {
        match self {
            Self::One => false,
            Self::Matrix | Self::Below | Self::Leds | Self::Backlight => true,
        }
    }

    const ALL: [Self; 5] = [
        Self::One,
        Self::Matrix,
        Self::Backlight,
        Self::Leds,
        Self::Below,
    ];

    /// The values it has.
    fn values(self) -> &'static [LightValue] {
        match self {
            Self::One | Self::Matrix | Self::Below => &LightValue::ALL,
            Self::Leds => &[
                LightValue::Brightness,
                LightValue::Effect,
                LightValue::Speed,
            ],
            Self::Backlight => &[LightValue::Brightness, LightValue::Effect],
        }
    }

    /// Its channel; `None` for the form without channels.
    fn channel(self) -> Option<u8> {
        match self {
            Self::One => None,
            Self::Matrix => Some(3),
            Self::Backlight => Some(1),
            Self::Leds => Some(5),
            Self::Below => Some(2),
        }
    }

    /// Whether a keyboard of this version is asked in this form. Another one may take the same bytes for something else.
    fn is_of(self, version: u8) -> bool {
        match self {
            Self::One => version < read::CHANNELS,
            Self::Matrix | Self::Backlight | Self::Below => version >= read::CHANNELS,
            // It came to QMK with commit 2264e6d2, after version 12.
            Self::Leds => version > read::CHANNELS,
        }
    }

    /// Whether nobody was seen to change such a light on a real keyboard and to keep the change.
    fn not_tried(self) -> bool {
        match self {
            // Changes were read back on two keyboards; that one was kept, nobody says.
            Self::One | Self::Leds => true,
            Self::Matrix | Self::Backlight | Self::Below => false,
        }
    }

    /// Whether what was read before is set again when a change became something else.
    fn is_put_back(self) -> bool {
        match self {
            Self::One | Self::Leds | Self::Below => true,
            Self::Matrix | Self::Backlight => false,
        }
    }

    /// The bytes that name one of its values.
    fn name(self, value: LightValue) -> Vec<u8> {
        match self.channel() {
            None => vec![0x80 | value.place()],
            Some(channel) => vec![channel, value.place().saturating_add(1)],
        }
    }
}

/// The place of a key: layer, row and column.
type At = [u8; 3];

/// What is sent: a question, or a change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ask {
    Version,
    Layers,
    LayoutOptions,
    Light(LightForm, LightValue),
    /// The bytes of the whole key map from this one on, and how many.
    Keys(u16, u8),
    Key(At),
    Vial(vial::Part),
    SetKey(At, u16),
    /// A value of the light until the power goes. Only a colour has a second byte.
    SetLight(LightForm, LightValue, [u8; 2]),
    /// Keeps the light as it is now.
    SaveLight(LightForm),
    /// What a knob of a Vial keyboard does: layer and knob.
    Knob(u8, u8),
    /// Which settings above this number a Vial keyboard has.
    Settings(u16),
    /// One of these settings.
    Setting(u16),
    /// Layer, knob, whether it is turned right, and what it then does.
    SetKnob(u8, u8, bool, u16),
    SetLayout(u32),
    SetSetting(u16, u16),
    /// How the magnetic keys of a Keychron or Lemokey keyboard react.
    Hall(he::Hall),
    /// What else a Keychron or Lemokey keyboard has.
    More(keychron::More),
    /// The colour of each of its keys.
    Colours(colours::Lights),
}

/// The most bytes of the key map in one answer.
const PIECE: u8 = 28;
/// The most layers, and the most rows and columns.
const MOST: u8 = 32;

fn vial_head(command: u8, id: u16) -> Vec<u8> {
    let [low, high] = id.to_le_bytes();
    vec![0xFE, command, low, high]
}

impl Ask {
    /// Whether the keyboard writes much to its memory before it answers.
    fn stores_much(self) -> bool {
        let lights = Self::Colours(colours::Lights::Store);
        matches!(self, Self::Hall(he::Hall::Store(_))) || self == lights
    }

    /// The bytes that name it. The answer starts with the same ones.
    fn head(self) -> Vec<u8> {
        let light = |command: u8, form: LightForm, value| {
            let mut head = vec![command];
            head.extend(form.name(value));
            head
        };
        match self {
            Self::Version => vec![0x01],
            Self::Layers => vec![0x11],
            Self::LayoutOptions => vec![0x02, 0x02],
            Self::Light(form, value) => light(0x08, form, value),
            Self::Keys(from, count) => {
                let [high, low] = from.to_be_bytes();
                vec![0x12, high, low, count]
            }
            Self::Key([layer, row, col]) => vec![0x04, layer, row, col],
            Self::Vial(vial::Part::Id) => vec![0xFE, 0x00],
            Self::Vial(vial::Part::Size) => vec![0xFE, 0x01],
            Self::Vial(vial::Part::Definition(part)) => {
                let [low, high] = part.to_le_bytes();
                vec![0xFE, 0x02, low, high]
            }
            Self::SetKey([layer, row, col], _) => vec![0x05, layer, row, col],
            Self::SetLight(form, value, _) => light(0x07, form, value),
            Self::SaveLight(form) => [0x09].into_iter().chain(form.channel()).collect(),
            Self::Knob(layer, knob) => vec![0xFE, 0x03, layer, knob],
            Self::SetKnob(layer, knob, right, _) => vec![0xFE, 0x04, layer, knob, right.into()],
            Self::SetLayout(_) => vec![0x03, 0x02],
            Self::Settings(id) => vial_head(0x09, id),
            Self::Setting(id) => vial_head(0x0A, id),
            Self::SetSetting(id, _) => vial_head(0x0B, id),
            Self::Hall(ask) => ask.head(),
            Self::More(ask) => ask.head(),
            Self::Colours(ask) => ask.head(),
        }
    }

    /// The report: its number, which is 0, and the message.
    fn report(self) -> Vec<u8> {
        let mut report = vec![0];
        report.extend(self.head());
        match self {
            Self::SetKey(_, code) | Self::SetKnob(_, _, _, code) => {
                report.extend(code.to_be_bytes());
            }
            Self::SetLayout(options) => report.extend(options.to_be_bytes()),
            Self::SetSetting(_, value) => report.extend(value.to_le_bytes()),
            Self::SetLight(_, _, value) => report.extend(value),
            Self::Hall(ask) => report.extend(ask.rest()),
            Self::More(ask) => report.extend(ask.rest()),
            Self::Colours(ask) => report.extend(ask.rest()),
            Self::Version
            | Self::Layers
            | Self::LayoutOptions
            | Self::Light(..)
            | Self::Keys(..)
            | Self::Key(_)
            | Self::Vial(_)
            | Self::Knob(..)
            | Self::Settings(_)
            | Self::Setting(_)
            | Self::SaveLight(_) => {}
        }
        report.resize(MESSAGE.saturating_add(1), 0);
        report
    }

    /// Whether it changes something. Such a one is sent once and never again.
    fn changes(self) -> bool {
        match self {
            Self::SetKey(..)
            | Self::SetLight(..)
            | Self::SaveLight(_)
            | Self::SetKnob(..)
            | Self::SetLayout(_)
            | Self::SetSetting(..) => true,
            Self::Hall(ask) => ask.changes(),
            Self::More(ask) => ask.changes(),
            Self::Colours(ask) => ask.changes(),
            Self::Version
            | Self::Layers
            | Self::LayoutOptions
            | Self::Light(..)
            | Self::Keys(..)
            | Self::Key(_)
            | Self::Vial(_)
            | Self::Knob(..)
            | Self::Settings(_)
            | Self::Setting(_) => false,
        }
    }

    /// What has this report, when it is one that we send.
    fn of(report: &[u8]) -> Option<Self> {
        let Some((&[0, command], rest)) = report.split_first_chunk() else {
            return None;
        };
        let args: [u8; 5] = *rest.first_chunk()?;
        let lights = || {
            let forms = LightForm::ALL.into_iter();
            forms.flat_map(|form| form.values().iter().map(move |value| (form, *value)))
        };
        let at = [args[0], args[1], args[2]];
        let inside = at.iter().all(|n| *n < MOST);
        let same = |ask: &Self| ask.report() == report;
        match command {
            0x01 => Some(Self::Version),
            0x02 => Some(Self::LayoutOptions),
            0x03 => rest
                .get(1..5)?
                .first_chunk()
                .map(|o| Self::SetLayout(u32::from_be_bytes(*o))),
            0x04 => inside.then_some(Self::Key(at)),
            0x05 => {
                let code = u16::from_be_bytes([args[3], args[4]]);
                (inside && keycode::can_write(code)).then_some(Self::SetKey(at, code))
            }
            0x07 => lights()
                .map(|(form, value)| {
                    // Behind the bytes that name it.
                    let [first, second] = if form.channel().is_some() {
                        [args[2], args[3]]
                    } else {
                        [args[1], args[2]]
                    };
                    let second = if value == LightValue::Colour {
                        second
                    } else {
                        0
                    };
                    Self::SetLight(form, value, [first, second])
                })
                .find(same),
            0x08 => lights().map(|(f, value)| Self::Light(f, value)).find(same),
            0x09 => LightForm::ALL.map(Self::SaveLight).into_iter().find(same),
            0x11 => Some(Self::Layers),
            0x12 => {
                let (from, count) = (u16::from_be_bytes([args[0], args[1]]), args[2]);
                let whole = from % 2 == 0 && count % 2 == 0 && (2..=PIECE).contains(&count);
                whole.then_some(Self::Keys(from, count))
            }
            0xA7 => keychron::More::of(rest).map(Self::More),
            0xA8 => colours::Lights::of(rest).map(Self::Colours),
            0xA9 => he::Hall::of(rest).map(Self::Hall),
            0xFE => match args[0] {
                0x00 => Some(vial::Part::Id),
                0x01 => Some(vial::Part::Size),
                0x02 => {
                    let part = u16::from_le_bytes([args[1], args[2]]);
                    let inside = part < vial::parts(vial::MOST_PACKED);
                    inside.then_some(vial::Part::Definition(part))
                }
                _ => return Self::of_vial(*rest.first_chunk()?).filter(same),
            }
            .map(Self::Vial),
            _ => None,
        }
        .filter(same)
    }
}

impl Ask {
    /// The knobs and settings of a Vial keyboard, from what follows `FE`.
    fn of_vial([command, layer, knob, args @ ..]: [u8; 6]) -> Option<Self> {
        let [way, high, low] = args;
        let id = u16::from_le_bytes([layer, knob]);
        let inside = layer < MOST && knob < MOST;
        match command {
            0x03 => inside.then_some(Self::Knob(layer, knob)),
            0x04 => {
                let code = u16::from_be_bytes([high, low]);
                let sound = inside && way <= 1 && keycode::can_write(code);
                sound.then_some(Self::SetKnob(layer, knob, way == 1, code))
            }
            0x09 => (id < 0x100).then_some(Self::Settings(id)),
            0x0A => extras::is_known(id).then_some(Self::Setting(id)),
            0x0B => {
                let value = u16::from_le_bytes([way, high]);
                extras::may_set(id, value).then_some(Self::SetSetting(id, value))
            }
            _ => None,
        }
    }

    /// Whether nothing in its answer says what it answers.
    fn has_no_echo(self) -> bool {
        match self {
            // That to the last one is a 0 in the place of `FE` when it was taken, and the rest as it was sent.
            Self::Vial(_)
            | Self::Knob(..)
            | Self::Settings(_)
            | Self::Setting(_)
            | Self::SetSetting(..) => true,
            Self::Version
            | Self::Layers
            | Self::LayoutOptions
            | Self::Light(..)
            | Self::Keys(..)
            | Self::Key(_)
            | Self::SetKey(..)
            | Self::SetLight(..)
            | Self::SaveLight(_)
            | Self::SetKnob(..)
            | Self::SetLayout(_)
            | Self::Hall(_)
            | Self::More(_)
            | Self::Colours(_) => false,
        }
    }
}

/// The command of `bytes`, when it is exactly a report we build.
#[must_use]
pub fn command_of(bytes: &[u8]) -> Option<u16> {
    let ask = Ask::of(bytes)?;
    let head = ask.head();
    let byte = |at: usize| head.get(at).copied().unwrap_or(0);
    // The arguments of these are a place, which does not make it another command.
    let argument = match ask {
        Ask::Keys(..) | Ask::Key(_) | Ask::SetKey(..) => 0,
        Ask::Version
        | Ask::Layers
        | Ask::LayoutOptions
        | Ask::Light(..)
        | Ask::Vial(_)
        | Ask::SetLight(..)
        | Ask::SaveLight(_)
        | Ask::Knob(..)
        | Ask::Settings(_)
        | Ask::Setting(_)
        | Ask::SetKnob(..)
        | Ask::SetLayout(_)
        | Ask::SetSetting(..)
        | Ask::Hall(_)
        | Ask::More(_)
        | Ask::Colours(_) => byte(1),
    };
    Some(u16::from_be_bytes([byte(0), argument]))
}

/// What came of a question.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Outcome {
    /// The bytes after those that name the question.
    Values(Vec<u8>),
    /// The firmware does not know it.
    Refused,
    /// No answer to it came.
    Silent,
}

/// Reads an answer; `None` when it is one to something else.
fn outcome(ask: Ask, report: &[u8]) -> Option<Outcome> {
    let [0, message @ ..] = report else {
        return None;
    };
    if message.len() != MESSAGE {
        return None;
    }
    let mut refused = ask.report();
    if let Some(command) = refused.get_mut(1) {
        *command = 0xFF;
    }
    if report == refused {
        return Some(Outcome::Refused);
    }
    if ask.has_no_echo() {
        // Nothing in it says what it answers. The question itself comes back from firmware that is not Vial.
        return Some(if report == ask.report() {
            Outcome::Refused
        } else {
            Outcome::Values(message.to_vec())
        });
    }
    let values = message.strip_prefix(ask.head().as_slice())?;
    Some(Outcome::Values(values.to_vec()))
}

/// How often a question is sent. A change is sent once.
const SENDS: u8 = 2;
/// How many reports are read for each time.
const READS: u8 = 4;

/// How long the light gets after its effect was changed: some firmware sets the colour and the brightness itself, up to
/// 300 ms later (Sora-bluesky/kbd-signal 09a3e26f, `kbd_signal/via.py` L274-L276 and L336).
const SETTLE: Duration = Duration::from_millis(400);

/// How long a keyboard with magnetic keys gets to store them before its answer is read. It keeps about a kilobyte in the flash of its
/// own processor, and no source says how long that takes. It is not asked twice, so its answer may also come later than others.
const STORES: Duration = Duration::from_millis(300);

/// A question on its way.
#[derive(Debug, Clone)]
struct Question {
    ask: Ask,
    sends: u8,
    reads: u8,
    /// How long the keyboard gets before its answer is read.
    wait: Duration,
}

impl Question {
    fn new(ask: Ask) -> Self {
        Self {
            ask,
            sends: if ask.changes() { 1 } else { SENDS },
            reads: 0,
            wait: if matches!(ask, Ask::SetLight(_, LightValue::Effect, _)) {
                SETTLE
            } else if ask.stores_much() {
                STORES
            } else {
                Duration::ZERO
            },
        }
    }

    /// What to do next; `None` when nothing more is tried.
    fn next(&mut self) -> Option<Exchange> {
        let frame = if self.reads == 0 {
            self.sends = self.sends.checked_sub(1)?;
            self.reads = READS;
            Some(Frame::new(Family::Via, self.ask.report()).ok()?)
        } else {
            None
        };
        self.reads = self.reads.saturating_sub(1);
        let wait = if frame.is_some() {
            self.wait
        } else {
            Duration::ZERO
        };
        Some(Exchange {
            frame,
            wait,
            read: true,
        })
    }

    /// Takes a report; the outcome, when it is the answer.
    fn answer(&mut self, report: &[u8]) -> Option<Outcome> {
        if report.is_empty() && !self.ask.stores_much() {
            // Nothing came in time, so nothing more is on its way.
            self.reads = 0;
        }
        outcome(self.ask, report)
    }
}

/// The versions whose questions are known. 9, 12 and 13 were seen on real keyboards.
const VERSIONS: std::ops::RangeInclusive<u8> = 9..=13;

/// The version, when the answer is right: a known one, and nothing after it.
fn version(outcome: &Outcome) -> Option<u8> {
    match outcome {
        Outcome::Values(values) => match values.as_slice() {
            [0, version, rest @ ..]
                if VERSIONS.contains(version) && rest.iter().all(|b| *b == 0) =>
            {
                Some(*version)
            }
            _ => None,
        },
        Outcome::Refused | Outcome::Silent => None,
    }
}

/// Asks whether the keyboard speaks VIA. There is no battery to ask for.
#[derive(Debug)]
pub struct Battery {
    question: Option<Question>,
    version: Option<u8>,
}

impl Battery {
    /// Starts asking.
    #[must_use]
    pub fn new() -> Self {
        Self {
            question: Some(Question::new(Ask::Version)),
            version: None,
        }
    }
}

impl Default for Battery {
    fn default() -> Self {
        Self::new()
    }
}

impl Conversation for Battery {
    fn next(&mut self) -> Option<Exchange> {
        self.question.as_mut()?.next()
    }

    fn answer(&mut self, report: &[u8]) {
        if let Some(outcome) = self.question.as_mut().and_then(|q| q.answer(report)) {
            self.version = version(&outcome);
            self.question = None;
        }
    }

    fn found(&self) -> Vec<Found> {
        vec![Found {
            slot: 0,
            kind: Kind::Keyboard,
            name: None,
            presence: match self.version {
                Some(_) => Presence::On,
                None => Presence::NoAnswer,
            },
            percent: None,
            charging: None,
        }]
    }
}

#[cfg(test)]
mod tests;
