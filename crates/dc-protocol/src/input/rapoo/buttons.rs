//! What the buttons of Rapoo mice do.
//!
//! Each button is four bytes in the memory of the mouse, at its own place: a kind and three bytes about it. A change writes those
//! four bytes, of one button, and then every button is read again; only what the mouse says counts. As everywhere with these mice
//! an answer does not say which question it belongs to, so the buttons are read twice, the second time backwards.
//!
//! The left and the right button are read and never written; the guard refuses them. Which buttons a mouse has comes from the
//! list of Rapoo's own app: `RapooDevice.dll` of A HUB 1.0.19 and its layout files, as `nico2525nn/rapoo-control` `cc597229`
//! generated `uno/RapooControl/Device/Catalog.g.cs` from them. What the bytes mean: the same app (`Protocol.cs`), Rapoo's web
//! driver as `matheus-wallace/rapoo-vt7max-linux` `ab911c24` and `matheusgomes062/rvt` `e0454e07` read it, and two VT7 MAX that
//! they tried. Media keys and the wheel are left out: those readings do not write them alike.
//!
//! derived-upstream, facts only.

use std::collections::{BTreeMap, VecDeque};
use std::time::Duration;

use dc_core::ReadError;
use dc_core::input_keys::{
    KeyAction, KeyBinding, KeyChange, KeyMap, KeyOffer, KeyPosition, KeyStroke, MouseButton,
    MouseFunction, OtherAction,
};

use super::super::clicks::takes_the_right_click;
use super::super::keys::{
    KeyBackup, KeyDialog, KeyOutcome, KeyReading, Layout, NotChanged, PLAYS_MACRO, RawKey,
    RestorePlan,
};
use super::super::razer::buttons::{Block, add, differing, put};
use super::super::{Exchange, Model, Plug};
use super::battery::{first_question, who};
use super::models::{Line, Mouse, ahub, line_of, mouse};
use super::report::{MOST_PROFILES, button_place};
use super::talk::{Heard, Pending, change as sends, resting};
use super::{INFO, READ, READ_PROFILE, WRITE};
use crate::sources;
use crate::wire::Basis;

/// These mice have one layer.
const LAYER: u8 = 0;
/// How often everything is read when the two times differ, or the mouse still says the old value.
const ROUNDS: u8 = 4;
/// The rest before each further time.
const REST: Duration = Duration::from_millis(300);

/// The places of the buttons in the memory, by their number: four bytes each, from the start of a profile.
const LEFT: u8 = 0;
const MIDDLE: u8 = 1;
const RIGHT: u8 = 2;
const DPI_UP: u8 = 3;
const DPI_DOWN: u8 = 4;
const FORWARD: u8 = 5;
const BACK: u8 = 6;
const BOTTOM: u8 = 13;

/// The buttons of the mice, as the maker's list has them; wheel places are left out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Layouts {
    B0,
    B1,
    B3,
    B6,
}

impl Layouts {
    /// The places beside the left and the right button, in the order they are shown.
    const fn others(self) -> &'static [u8] {
        match self {
            Self::B0 => &[MIDDLE, BACK, FORWARD, BOTTOM],
            Self::B1 => &[MIDDLE, BACK, FORWARD, DPI_UP, DPI_DOWN, BOTTOM],
            Self::B3 => &[MIDDLE, BACK, FORWARD, DPI_UP, DPI_DOWN],
            Self::B6 => &[MIDDLE, BACK, FORWARD, DPI_UP, BOTTOM],
        }
    }
}

/// Which buttons each mouse has, by its cable, and where the maker's list says so.
#[rustfmt::skip]
const LAYOUTS: &[(u16, Layouts, &str)] = &[
    (0x4610, Layouts::B0, ahub!("L20")), // VT0
    (0x46A1, Layouts::B0, ahub!("L36")), // VT0 Air MAX
    (0x4620, Layouts::B0, ahub!("L28")), // VT0 MAX
    (0x464A, Layouts::B0, ahub!("L73")), // VT0 MAX MASTER
    (0x4615, Layouts::B1, ahub!("L21")), // VT1
    (0x4644, Layouts::B1, ahub!("L29")), // VT1 MAX
    (0x4B0A, Layouts::B0, ahub!("L65")), // VT1S MAX V2
    (0x466A, Layouts::B0, ahub!("L48")), // VT1S V2
    (0x4622, Layouts::B1, ahub!("L22")), // VT2
    (0x4623, Layouts::B1, ahub!("L30")), // VT2 MAX
    (0x4B09, Layouts::B1, ahub!("L64")), // VT2 MAX V2
    (0x4668, Layouts::B1, ahub!("L47")), // VT2 V2
    (0x46A4, Layouts::B1, ahub!("L38")), // VT2K MAX
    (0x4B04, Layouts::B0, ahub!("L59")), // VT2S MAX V2
    (0x465D, Layouts::B0, ahub!("L42")), // VT2S V2
    (0x4612, Layouts::B1, ahub!("L23")), // VT3
    (0x4B0C, Layouts::B1, ahub!("L67")), // VT3 Air MAX V2
    (0x4617, Layouts::B1, ahub!("L31")), // VT3 MAX
    (0x466D, Layouts::B1, ahub!("L78")), // VT3 MAX MASTER V2
    (0x4B06, Layouts::B1, ahub!("L61")), // VT3 MAX V2
    (0x46A5, Layouts::B1, ahub!("L50")), // VT3 Pro V2
    (0x4662, Layouts::B1, ahub!("L44")), // VT3 V2
    (0x4611, Layouts::B0, ahub!("L24")), // VT3S
    (0x4B0D, Layouts::B0, ahub!("L68")), // VT3S Air MAX V2
    (0x46A2, Layouts::B0, ahub!("L37")), // VT3S Air MAX
    (0x4621, Layouts::B0, ahub!("L32")), // VT3S MAX
    (0x464B, Layouts::B0, ahub!("L74")), // VT3S MAX MASTER
    (0x466E, Layouts::B0, ahub!("L79")), // VT3S MAX MASTER V2
    (0x4B07, Layouts::B0, ahub!("L62")), // VT3S MAX V2
    (0x46A6, Layouts::B0, ahub!("L51")), // VT3S Pro V2
    (0x4664, Layouts::B0, ahub!("L45")), // VT3S V2
    (0x4B03, Layouts::B0, ahub!("L58")), // VT4 MAX V2
    (0x465B, Layouts::B0, ahub!("L41")), // VT4 V2
    (0x4651, Layouts::B1, ahub!("L25")), // VT6
    (0x4652, Layouts::B1, ahub!("L33")), // VT6 MAX
    (0x4613, Layouts::B1, ahub!("L26")), // VT7
    (0x4B0E, Layouts::B1, ahub!("L69")), // VT7 Air MAX V2
    (0x4616, Layouts::B1, ahub!("L34")), // VT7 MAX
    (0x4670, Layouts::B1, ahub!("L80")), // VT7 MAX MASTER V2
    (0x4B05, Layouts::B1, ahub!("L60")), // VT7 MAX V2
    (0x46A7, Layouts::B1, ahub!("L52")), // VT7 Pro V2
    (0x4660, Layouts::B1, ahub!("L43")), // VT7 V2
    (0x4B0F, Layouts::B0, ahub!("L70")), // VT7S Air MAX V2
    (0x4671, Layouts::B0, ahub!("L81")), // VT7S MAX MASTER V2
    (0x4B02, Layouts::B0, ahub!("L57")), // VT7S MAX V2
    (0x46A8, Layouts::B0, ahub!("L53")), // VT7S Pro V2
    (0x4659, Layouts::B0, ahub!("L40")), // VT7S V2
    (0x4B0B, Layouts::B0, ahub!("L66")), // VT8 MAX V2
    (0x466C, Layouts::B0, ahub!("L49")), // VT8 V2
    (0x4614, Layouts::B1, ahub!("L27")), // VT9
    (0x4B10, Layouts::B1, ahub!("L71")), // VT9 Air MAX V2
    (0x4618, Layouts::B1, ahub!("L35")), // VT9 MAX
    (0x4673, Layouts::B1, ahub!("L82")), // VT9 MAX MASTER V2
    (0x4B08, Layouts::B1, ahub!("L63")), // VT9 MAX V2
    (0x46A9, Layouts::B1, ahub!("L54")), // VT9 Pro V2
    (0x4666, Layouts::B1, ahub!("L46")), // VT9 V2
    (0x4B11, Layouts::B0, ahub!("L72")), // VT9S Air MAX V2
    (0x4674, Layouts::B0, ahub!("L83")), // VT9S MAX MASTER V2
    (0x4B01, Layouts::B0, ahub!("L56")), // VT9S MAX V2
    (0x46AA, Layouts::B0, ahub!("L55")), // VT9S Pro V2
    (0x4653, Layouts::B0, ahub!("L39")), // VT9S V2
    (0x4400, Layouts::B1, ahub!("L103")), // VT9 Air HSDM
    (0x4405, Layouts::B1, ahub!("L105")), // VT9 Pro HSDM
    (0x4414, Layouts::B1, ahub!("L107")), // VT1 Pro HSDM
    (0x4415, Layouts::B6, ahub!("L109")), // VT3 Pro HSDM
    (0x4431, Layouts::B6, ahub!("L110")), // VT3 Pro HSDM
    (0x4433, Layouts::B1, ahub!("L111")), // VT1 Pro MAX HSDM
    (0x4434, Layouts::B1, ahub!("L113")), // VT1 Air MAX HSDM
    (0x4444, Layouts::B6, ahub!("L115")), // VT3 Pro MAX HSDM
    (0x4402, Layouts::B3, ahub!("L116")), // VT0 Pro 4K
    (0x4403, Layouts::B3, ahub!("L118")), // VT0 Mini 4K
    (0x4407, Layouts::B1, ahub!("L120")), // V20 Pro 4K
    (0x4410, Layouts::B1, ahub!("L122")), // V200 Pro 4K
    (0x4411, Layouts::B1, ahub!("L124")), // VT9 Pro 4K
    (0x4412, Layouts::B1, ahub!("L126")), // VT2 Pro 4K
    (0x4413, Layouts::B1, ahub!("L128")), // V30 Pro 4K
];

/// The buttons that somebody changed on a real mouse of this model: a VT7 MAX.
const TRIED: &[u16] = &[0x4616];

fn layout_of(mouse: &Mouse) -> Option<(u16, Layouts)> {
    let mut all = LAYOUTS.iter();
    let known = all.find(|l| l.0 == mouse.cable && basis(l).lacks(l.0).is_none());
    // Of the older and the office mice only the battery is read.
    let kept = matches!(mouse.line, Line::Nordic | Line::Lossy);
    known.filter(|_| kept).map(|l| (l.0, l.1))
}

fn basis(entry: &(u16, Layouts, &'static str)) -> Basis {
    sources::basis(entry.0, "the buttons of the model", [entry.2, OTHER_SOURCE])
}

/// Where the bytes of a button are said.
const OTHER_SOURCE: &str = concat!(
    "https://github.com/matheus-wallace/rapoo-vt7max-linux/blob/ab911c2423addb912f9880f14b36a495147e02e1/docs/PROTOCOL.md#",
    "L84"
);

/// The places of the buttons of a mouse, in the order they are shown.
fn places(layout: Layouts) -> impl Iterator<Item = u8> {
    [LEFT, RIGHT]
        .into_iter()
        .chain(layout.others().iter().copied())
}

fn name(place: u8) -> &'static str {
    match place {
        LEFT => "Left button",
        RIGHT => "Right button",
        MIDDLE => "Wheel click",
        DPI_UP => "DPI up button",
        DPI_DOWN => "DPI down button",
        FORWARD => "Forward button",
        BACK => "Back button",
        _ => "Bottom button",
    }
}

const MAIN: &str = "the left and right buttons stay as they are";
const NO_WAY_BACK: &str = "what it does now could not be put back from here";

/// The places that are written.
pub(super) fn writable(place: u8) -> bool {
    matches!(place, MIDDLE | DPI_UP | DPI_DOWN | FORWARD | BACK | BOTTOM)
}

/// The places that are read.
pub(super) fn readable(place: u8) -> bool {
    matches!(place, LEFT | RIGHT) || writable(place)
}

/// Whether these four bytes are something that is written to a button: by this app, or back as they were read.
pub(super) fn may_write(bytes: [u8; 4]) -> bool {
    match bytes {
        [0, 0, key, 0] => key != 0,
        [2 | 0x0D, ..] | [4, 0, ..] | [7 | 9 | 0x0A, 0, _, 0] => true,
        [3, 0, mask, more] => mask != 0 && mask <= 0x1F && more <= 1,
        [8, 0, code, 0] => matches!(code, 3..=6),
        _ => false,
    }
}

/// Whether the kind of a button is one that Rapoo's app knows: otherwise the place is not that of a button.
fn known_kind(kind: u8) -> bool {
    matches!(kind, 0 | 2..=5 | 7..=0x0D | 0xFF)
}

/// What a button does.
pub(in crate::input) fn decode(block: Block) -> KeyAction {
    let [kind, a, b, c, ..] = block;
    let mouse = |button| Some(KeyAction::Mouse(button));
    let function = |f| Some(KeyAction::Function(f));
    let other = |o| Some(KeyAction::Other(o));
    let key = |held, usage| KeyStroke::new(held, usage).map(KeyAction::Key);
    let known = match (kind, a, b, c) {
        (0, 0, usage, 0) if usage != 0 => key(0, usage),
        // The web driver and the app of the maker put the modifiers and the key in other places; one of them is then 0.
        (2, 0, held, usage) | (2, usage, held, 0) => key(held, usage),
        (0x0D, usage, 0, 0) => key(0, usage),
        (3, 0, 0x01, 0) => mouse(MouseButton::Left),
        (3, 0, 0x02, 0) => mouse(MouseButton::Right),
        (3, 0, 0x04, 0) => mouse(MouseButton::Middle),
        (3, 0, 0x08, 0) => mouse(MouseButton::Back),
        (3, 0, 0x10, 0) => mouse(MouseButton::Forward),
        (3, 0, _, 1) => other(OtherAction::Repeat),
        (5, ..) => other(OtherAction::Macro),
        (7, ..) => Some(KeyAction::Off),
        (8, 0, 3, 0) => function(MouseFunction::DpiNext),
        (8, 0, 5, 0) => function(MouseFunction::DpiUp),
        (8, 0, 6, 0) => function(MouseFunction::DpiDown),
        (8, ..) => other(OtherAction::Dpi),
        (9, 0, 3, 0) => other(OtherAction::Profile),
        _ => None,
    };
    known.unwrap_or(KeyAction::Other(OtherAction::Unknown))
}

/// The four bytes that make a button of a mouse of `line` do `change`.
fn encode(line: Line, change: KeyChange) -> Option<[u8; 4]> {
    Some(match change {
        KeyChange::Off => [7, 0, 0, 0],
        KeyChange::Mouse(button) => {
            let mask = match button {
                MouseButton::Left => 0x01,
                MouseButton::Right => 0x02,
                MouseButton::Middle => 0x04,
                MouseButton::Back => 0x08,
                MouseButton::Forward => 0x10,
                // The readings write the wheel in two ways.
                MouseButton::WheelUp | MouseButton::WheelDown => return None,
            };
            [3, 0, mask, 0]
        }
        // Modifiers alone nobody was seen to put on a button.
        KeyChange::Key(key) if key.usage() != 0 => match (line, key.modifiers()) {
            (Line::Nordic, 0) => [0, 0, key.usage(), 0],
            (Line::Nordic, held) => [2, key.usage(), held, 0],
            (Line::Lossy | Line::Older | Line::Office, held) => [2, 0, held, key.usage()],
        },
        KeyChange::Function(MouseFunction::DpiNext) => [8, 0, 3, 0],
        KeyChange::Function(MouseFunction::DpiUp) => [8, 0, 5, 0],
        KeyChange::Function(MouseFunction::DpiDown) => [8, 0, 6, 0],
        // Media keys are written high byte first by one reading of the maker's app and low byte first by another.
        KeyChange::Function(
            MouseFunction::DpiShift
            | MouseFunction::DpiHeld(_)
            | MouseFunction::ProfileNext
            | MouseFunction::ProfilePrevious
            | MouseFunction::Computer(_)
            | MouseFunction::ScrollLeft
            | MouseFunction::ScrollRight
            | MouseFunction::Layers(_)
            | MouseFunction::LayerHeld,
        )
        | KeyChange::Media(_)
        | KeyChange::Key(_)
        | KeyChange::Original => return None,
    })
}

fn block(bytes: [u8; 4]) -> Block {
    let [a, b, c, d] = bytes;
    [a, b, c, d, 0, 0, 0]
}

fn record(block: Block) -> [u8; 4] {
    let [a, b, c, d, ..] = block;
    [a, b, c, d]
}

fn can_go_back(block: Block) -> bool {
    may_write(record(block)) && block[4..] == [0; 3]
}

fn read_only(key: &RawKey) -> Option<&'static str> {
    if !writable(key.position) {
        Some(MAIN)
    } else if key.block[0] == 5 {
        Some(PLAYS_MACRO)
    } else {
        (!can_go_back(key.block)).then_some(NO_WAY_BACK)
    }
}

fn has_left(keys: &[RawKey]) -> bool {
    let left = KeyAction::Mouse(MouseButton::Left);
    keys.iter().any(|k| decode(k.block) == left)
}

/// Whether these are all the buttons of such a mouse, with a left click.
pub(in crate::input) fn is_whole(layout: Layout, profile: u8, keys: &[RawKey]) -> bool {
    let Layout::Rapoo(cable) = layout else {
        return false;
    };
    let Some((_, buttons)) = super::models::that_is(cable).and_then(layout_of) else {
        return false;
    };
    profile < MOST_PROFILES
        && keys
            .iter()
            .map(|k| (k.layer, k.position))
            .eq(places(buttons).map(|p| (LAYER, p)))
        && keys.iter().all(|k| k.block[4..] == [0; 3])
        && has_left(keys)
}

/// What puts the buttons back: a new left click first.
pub(in crate::input) fn plan(backup: &[RawKey], current: &[RawKey]) -> RestorePlan {
    let (mut writes, mut left_out) = (Vec::new(), Vec::new());
    for key in differing(backup, current) {
        let now = current.iter().find(|k| k.position == key.position);
        let changeable = read_only(&key).is_none() && now.is_some_and(|k| read_only(k).is_none());
        if changeable {
            writes.push(key);
        } else {
            add(&mut left_out, key.position);
        }
    }
    writes.sort_by_key(|k| decode(k.block) != KeyAction::Mouse(MouseButton::Left));
    RestorePlan {
        writes,
        depths: Vec::new(),
        rapid: Vec::new(),
        steps: Vec::new(),
        ends: Vec::new(),
        tops: Vec::new(),
        left_out,
    }
}

/// What the dialog is for.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Job {
    Read,
    Change(KeyPosition, KeyChange),
    Restore,
}

/// Reads the buttons, and changes them when that is its job.
pub(in crate::input) struct Buttons {
    model: &'static Model,
    job: Job,
    /// The copy that the change or the way back is made with.
    backup: Option<(Layout, u8, Vec<RawKey>)>,
    mouse: Option<&'static Mouse>,
    /// What is asked next.
    questions: VecDeque<u16>,
    profile: Option<u8>,
    /// What each place holds, by the command that asked.
    parts: BTreeMap<u16, [u8; 4]>,
    /// What the whole map should be in the end.
    asked: Vec<RawKey>,
    writes: VecDeque<RawKey>,
    /// How often the buttons were read since they were written; 0 before it.
    rounds: u8,
    /// How often this reading started again.
    tries: u8,
    rest: Option<Duration>,
    pending: Option<Pending>,
    outcome: Option<KeyOutcome>,
}

impl Buttons {
    fn new(model: &'static Model, job: Job, backup: Option<&KeyBackup>) -> Self {
        let mut dialog = Self {
            model,
            job,
            backup: backup.map(|b| (b.layout(), b.profile(), b.keys().to_vec())),
            mouse: mouse(model.product),
            questions: VecDeque::new(),
            profile: None,
            parts: BTreeMap::new(),
            asked: Vec::new(),
            writes: VecDeque::new(),
            rounds: 0,
            tries: 1,
            rest: None,
            pending: None,
            outcome: None,
        };
        let first = first_question(model);
        if first.command == INFO {
            dialog.pending = Some(first);
        } else {
            dialog.begin();
        }
        dialog
    }

    /// `None` for a mouse whose buttons are not read.
    pub(in crate::input) fn read(model: &'static Model) -> Option<Self> {
        let known = mouse(model.product).and_then(layout_of);
        let behind = line_of(model) == Line::Nordic && model.plug == Plug::Receiver;
        known.map(|_| ()).or_else(|| behind.then_some(()))?;
        Some(Self::new(model, Job::Read, None))
    }

    pub(in crate::input) fn change(
        model: &'static Model,
        backup: &KeyBackup,
        position: KeyPosition,
        change: KeyChange,
    ) -> Result<Self, NotChanged> {
        let mut keys = backup.keys().iter();
        let original = keys.find(|k| KeyPosition::from(k.position) == position);
        let original = original.ok_or(NotChanged::NoSuchKey)?;
        if !writable(original.position) {
            return Err(NotChanged::ReadOnly(MAIN));
        }
        match change {
            KeyChange::Original if read_only(original).is_none() => {}
            KeyChange::Original => return Err(NotChanged::NoWayBack),
            KeyChange::Key(_)
            | KeyChange::Mouse(_)
            | KeyChange::Media(_)
            | KeyChange::Function(_)
            | KeyChange::Off => {
                // How the bytes are is checked again with the line of the mouse that is there.
                encode(line_of(model), change)
                    .or_else(|| encode(Line::Nordic, change))
                    .ok_or(NotChanged::NotPossible)?;
            }
        }
        Ok(Self::new(
            model,
            Job::Change(position, change),
            Some(backup),
        ))
    }

    pub(in crate::input) fn restore(model: &'static Model, backup: &KeyBackup) -> Self {
        Self::new(model, Job::Restore, Some(backup))
    }

    fn known(&self) -> Option<(u16, Layouts)> {
        self.mouse.and_then(layout_of)
    }

    /// Reads everything, forwards and backwards.
    fn begin(&mut self) {
        self.parts.clear();
        self.profile = None;
        let Some((_, buttons)) = self.known() else {
            return self.end(self.broken_off(ReadError::NotReported));
        };
        let nordic = self.mouse.is_some_and(|m| m.line == Line::Nordic);
        let first = nordic.then_some(READ_PROFILE);
        let slots = places(buttons).map(|p| READ | button_place(p));
        let there: Vec<u16> = first.into_iter().chain(slots).collect();
        let back = there.iter().rev().copied();
        self.questions = there.iter().copied().chain(back).collect();
        self.ask();
    }

    fn ask(&mut self) {
        let profile = self.profile.unwrap_or(0);
        let next = self.questions.pop_front();
        self.pending = next.map(|command| Pending::question(self.model, command, profile));
        if self.pending.is_none() {
            self.finish_round();
        }
    }

    fn end(&mut self, outcome: KeyOutcome) {
        self.pending = None;
        self.questions.clear();
        // Nothing that waits to be written goes out after the end: a change that was refused is one.
        self.writes.clear();
        self.outcome = Some(outcome);
    }

    fn broken_off(&self, error: ReadError) -> KeyOutcome {
        if self.rounds > 0 {
            KeyOutcome::NotConfirmed(error)
        } else {
            KeyOutcome::NotRead(error)
        }
    }

    /// The two readings differ, or one makes no sense: once more, after a rest.
    fn again(&mut self) {
        if self.tries >= ROUNDS {
            return self.end(self.broken_off(ReadError::NotReported));
        }
        self.tries = self.tries.saturating_add(1);
        self.rest = Some(REST);
        self.begin();
    }

    fn reading(&self) -> Option<KeyReading> {
        let (cable, buttons) = self.known()?;
        let profile = self.profile.unwrap_or(0);
        let raw: Vec<RawKey> = places(buttons)
            .map(|position| {
                let bytes = *self.parts.get(&(READ | button_place(position)))?;
                known_kind(bytes[0]).then_some(RawKey {
                    layer: LAYER,
                    position,
                    block: block(bytes),
                })
            })
            .collect::<Option<_>>()?;
        let layout = Layout::Rapoo(cable);
        let whole = is_whole(layout, profile, &raw);
        let offers = raw.iter().map(|key| {
            let why = read_only(key).or((!whole).then_some(NO_WAY_BACK));
            KeyOffer {
                position: key.position.into(),
                name: name(key.position).to_owned(),
                read_only: why.map(str::to_owned),
            }
        });
        let offers = offers.collect();
        Some(KeyReading {
            // Without a whole copy nothing is changed.
            layout: whole.then_some(layout),
            map: KeyMap {
                profile,
                keys: raw
                    .iter()
                    .map(|k| KeyBinding {
                        position: k.position.into(),
                        action: decode(k.block),
                    })
                    .collect(),
            },
            offers,
            depths: Vec::new(),
            limits: None,
            not_tried: !TRIED.contains(&cable),
            layer_not_tried: false,
            layer_unsure: false,
            media_not_tried: false,
            functions: vec![
                MouseFunction::DpiNext,
                MouseFunction::DpiUp,
                MouseFunction::DpiDown,
            ],
            depths_not_tried: false,
            rapid_not_tried: false,
            letter_jobs: Vec::new(),
            jobs: dc_core::input_keys::KeyJobs::default(),
            kept: true,
            firmware: None,
            raw,
            raw_depths: Vec::new(),
            fixed: None,
            rapid_needs_one: false,
            let_go: false,
            top: false,
            farthest_move: None,
            one_move: false,
            more: dc_core::input_keys::MoreKeys::default(),
            stored: Vec::new(),
            name: String::new(),
        })
    }

    fn finish_round(&mut self) {
        let Some(reading) = self.reading() else {
            return self.again();
        };
        if self.job == Job::Read {
            return self.end(KeyOutcome::Read(reading));
        }
        if self.rounds == 0 {
            return match self.decide(&reading) {
                Err(why) => self.end(KeyOutcome::Refused(why)),
                Ok(()) if self.writes.is_empty() => self.compare(reading),
                Ok(()) => {
                    self.rounds = 1;
                }
            };
        }
        let there = differing(&self.asked, &reading.raw).is_empty();
        if there || self.rounds >= ROUNDS {
            return self.compare(reading);
        }
        self.rounds = self.rounds.saturating_add(1);
        self.rest = Some(REST);
        self.begin();
    }

    /// The buttons are read: what is to be written?
    fn decide(&mut self, reading: &KeyReading) -> Result<(), NotChanged> {
        let (layout, profile, keys) = self.backup.clone().ok_or(NotChanged::BadBackup)?;
        match reading.layout {
            None => return Err(NotChanged::NoWayBack),
            Some(l) if l != layout => return Err(NotChanged::OtherDevice),
            Some(_) => {}
        }
        if reading.map.profile != profile {
            return Err(NotChanged::OtherProfile);
        }
        self.asked.clone_from(&reading.raw);
        let line = self.mouse.map_or(Line::Office, |m| m.line);
        match &self.job {
            Job::Read => {}
            Job::Change(position, change) => {
                let mut now = reading.raw.iter();
                let now = now.find(|k| KeyPosition::from(k.position) == *position);
                let now = now.ok_or(NotChanged::NoSuchKey)?;
                if let Some(why) = read_only(now) {
                    return Err(NotChanged::ReadOnly(why));
                }
                let new = match change {
                    KeyChange::Original => keys
                        .iter()
                        .find(|k| k.position == now.position)
                        .map(|k| k.block),
                    KeyChange::Key(_)
                    | KeyChange::Mouse(_)
                    | KeyChange::Media(_)
                    | KeyChange::Function(_)
                    | KeyChange::Off => encode(line, *change).map(block),
                };
                let new = new.ok_or(NotChanged::NotPossible)?;
                if now.block != new {
                    self.writes.push_back(RawKey { block: new, ..*now });
                }
            }
            Job::Restore => self.writes = plan(&keys, &reading.raw).writes.into(),
        }
        for key in &self.writes {
            put(&mut self.asked, *key);
            if !has_left(&self.asked) {
                return Err(NotChanged::LeftClick);
            }
        }
        if takes_the_right_click(&reading.raw, &self.asked, |k| decode(k.block)) {
            return Err(NotChanged::RightClick);
        }
        if self.job == Job::Restore {
            self.asked = keys;
        }
        Ok(())
    }

    fn compare(&mut self, reading: KeyReading) {
        let mut wrong = Vec::new();
        for key in differing(&self.asked, &reading.raw) {
            add(&mut wrong, key.position);
        }
        self.end(if !wrong.is_empty() {
            KeyOutcome::Differs(reading, wrong)
        } else if self.rounds > 0 {
            KeyOutcome::Confirmed(reading)
        } else {
            KeyOutcome::Read(reading)
        });
    }

    fn take(&mut self, command: u16, said: &[u8]) {
        if command == INFO {
            self.mouse = who(said);
            return self.begin();
        }
        // Three zeros behind the state: an answer for the battery or the version has something there.
        let whole = said.get(..4) == Some(&[1, 0, 0, 0]);
        let Some(&[a, b, c, d]) = said.get(4..8).filter(|_| whole) else {
            return self.again();
        };
        if command == READ_PROFILE {
            let same = self.profile.is_none_or(|p| p == a);
            if !same || a >= MOST_PROFILES {
                return self.again();
            }
            self.profile = Some(a);
            return self.ask();
        }
        let bytes = [a, b, c, d];
        let before = self.parts.insert(command, bytes);
        if before.is_some_and(|old| old != bytes) {
            return self.again();
        }
        self.ask();
    }
}

impl KeyDialog for Buttons {
    fn next(&mut self) -> Option<Exchange> {
        if let Some(wait) = self.rest.take() {
            return Some(resting(wait));
        }
        if let Some(key) = self.writes.pop_front() {
            let command = WRITE | button_place(key.position);
            let profile = self.profile.unwrap_or(0);
            let write = sends(self.model, command, profile, &record(key.block));
            if write.is_none() {
                self.writes.clear();
                self.end(self.broken_off(ReadError::NotReported));
                return None;
            }
            // The buttons are read again once the last one is sent.
            if self.writes.is_empty() {
                self.begin();
            }
            return write;
        }
        let wait = self.model.wait;
        let next = self.pending.as_mut()?.next(wait);
        if next.is_none() {
            // The guard did not let it through.
            self.end(self.broken_off(ReadError::NotReported));
        }
        next
    }

    fn answer(&mut self, report: &[u8]) {
        let Some(mut pending) = self.pending.take() else {
            return;
        };
        match pending.answer(report) {
            Heard::NotYet => self.pending = Some(pending),
            Heard::Value(said) => self.take(pending.command, &said),
            Heard::Refused => self.end(self.broken_off(ReadError::NotConnected)),
            Heard::Silence => self.end(self.broken_off(ReadError::NoReply)),
        }
    }

    fn outcome(&self) -> KeyOutcome {
        self.outcome
            .clone()
            .unwrap_or_else(|| self.broken_off(ReadError::NoReply))
    }
}

/// The mice with buttons, for the tests: the cable, and whether its source holds.
#[cfg(test)]
pub(super) fn listed() -> Vec<(u16, bool)> {
    let all = LAYOUTS.iter();
    all.map(|l| (l.0, basis(l).lacks(l.0).is_none())).collect()
}
