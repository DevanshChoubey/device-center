//! The Galaxy Controls & Gestures page's view model (Galaxy Task 8): the touch panel switches, the
//! touch and hold options of each earbud and the noise control cycle, as pure functions of a
//! [`DeviceSnapshot`] and the app's [`Writes`]. No egui.
//!
//! Every text is the approved mock's (`design/mock/index.html`, commit ad7aa27): `pageGSub`'s
//! `g-controls` case (:1088-1090), `tRow` (:1075), `cycle` (:1073) and `gnote` (:1005-1011).
//!
//! A control is built from what the device last confirmed ([`WriteState::shown`]); a write is
//! built from that value with the one change the click makes, and is applied only when the
//! device confirms it (rule A5).

use dc_api::{
    ApiError, CycleSet, DeviceSnapshot, GalaxyReadings, GalaxyRefusal, GalaxySetting, NoiseCycle,
    Setting, TouchAction, TouchHold, galaxy_can_set,
};
use dc_core::{LinkState, ReadError, Reading, Timestamp, WriteState};

use super::noise::stale_of;
use super::{
    CYCLE_REFUSED, Cell, CycleMode, Field, Side, WriteLine, can_change_field, cell, cycle_toggle,
    field_of, out_of_range, unrecognised, value_label, write_line,
};
use crate::writes::Writes;

/// The title of the first group (mock :1088).
pub const TOUCH_PANEL: &str = "Touch panel";
/// The title of the second group (mock :1089).
pub const TOUCH_AND_HOLD: &str = "Touch and hold";
/// The title of the third group (mock :1090).
pub const NOISE_CYCLE: &str = "Noise control cycle";
/// The footnote of the touch and hold group (mock :1089).
pub const TOUCH_NOTE: &str = "Other is an action the Samsung app defines for that earbud. Device Center cannot show what it does.";
/// The footnote of the noise control cycle group (mock :1090).
pub const CYCLE_NOTE: &str =
    "Touch and hold steps through the modes you tick. Each earbud needs at least one.";
/// The footnote of that group on a model whose cycle can hold Adaptive: its cycles have at least two
/// modes (the protocol refuses a shorter one).
pub const CYCLE_NOTE_TWO: &str =
    "Touch and hold steps through the modes you tick. Each earbud needs at least two.";
/// Under an earbud whose cycle has only as many modes as it must keep, on such a model.
pub const TWO_MODES: &str = "At least two modes must stay on.";
/// The title of the row that stands for both earbuds' cycles when the cycle has no value
/// (mock :1090).
pub const CYCLE_ROW: &str = "Modes in the cycle";
/// The title of the touchpad lock switch (mock :1088).
pub const LOCK_TITLE: &str = "Lock the touchpad";
/// The title of the double tap switch (mock :1088).
pub const DTAP_TITLE: &str = "Double tap the outside edge for volume";
/// The "no value" mark of a row (mock :1008).
pub const DASH: &str = "\u{2014}";

/// The row title of an earbud (mock `side`, :1070, :1075).
pub fn side_title(side: Side) -> &'static str {
    match side {
        Side::Left => "Left earbud",
        Side::Right => "Right earbud",
    }
}

/// What a reading with no value says, in the mock's words where it has them: the line under the
/// row's title (rule A1). `None` for a value.
pub fn why<T>(cell: &Cell<T>) -> Option<String> {
    match cell {
        Cell::Value(_) => None,
        Cell::Unrecognised(n) => Some(unrecognised(*n)),
        Cell::OutOfRange(n) => Some(out_of_range(*n)),
        Cell::Missing(text) => Some((*text).to_owned()),
        Cell::Unsupported(text) | Cell::Error(text) => Some(text.clone()),
    }
}

/// A reading's value, or the words that say why it has none: [`why`] for the arms without a value,
/// as a total match.
fn split<T>(cell: Cell<T>) -> Result<T, String> {
    match cell {
        Cell::Value(v) => Ok(v),
        Cell::Unrecognised(n) => Err(unrecognised(n)),
        Cell::OutOfRange(n) => Err(out_of_range(n)),
        Cell::Missing(text) => Err(text.to_owned()),
        Cell::Unsupported(text) | Cell::Error(text) => Err(text),
    }
}

/// One switch row of the touch panel (mock `gSwitch`, :1029-1031).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwitchRow {
    /// The row's title, which is also the switch's accessible name.
    pub title: &'static str,
    /// What the earbuds confirmed, or why there is no value.
    pub cell: Cell<bool>,
    /// A write of it waits for the earbuds (`.switch.pending`).
    pub pending: bool,
    /// Whether a click is accepted: false while any write waits and while the link is not live.
    pub enabled: bool,
    /// The write a click makes: the confirmed value flipped. `None` while the switch cannot be
    /// used, and when there is no value to flip.
    pub write: Option<GalaxySetting>,
    /// When the value went stale (the link dropped), if it did: the row says "as of" it.
    pub stale: Option<Timestamp>,
}

/// One option of a touch and hold control (mock `tOpts`, :1074).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TouchOption {
    /// What the option sets.
    pub action: TouchAction,
    /// The segment's text (mock `TL`, :933).
    pub label: &'static str,
    /// The earbud's confirmed action is this one.
    pub on: bool,
    /// A write of this option waits for the earbuds (`.seg button.pending`). One write sets both
    /// earbuds (0x92), so the earbud that keeps its action rings that action too (mock `gTarget`,
    /// :1014-1017, which compares the value asked for and not whether it differs).
    pub pending: bool,
}

/// What one earbud's touch and hold row draws.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TouchBody {
    /// The five options.
    Options {
        /// The options, in the mock's order.
        options: Vec<TouchOption>,
        /// A line under the row's title: the confirmed action is the other earbud's "Other".
        value_line: Option<String>,
        /// The status line under the row: the earbud reported a value outside the table (mock
        /// :1075).
        note: Option<String>,
    },
    /// The model takes none of the options: the confirmed action, as a value.
    Shown(String),
    /// The earbuds sent nothing for it: "— · why" at the right, and no segment (mock :1075).
    Missing(String),
}

/// One earbud's touch and hold row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TouchSide {
    /// Which earbud.
    pub side: Side,
    /// "Left earbud" or "Right earbud".
    pub title: &'static str,
    /// What the row draws.
    pub body: TouchBody,
    /// When the value went stale (the link dropped), if it did.
    pub stale: Option<Timestamp>,
}

/// The touch and hold group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TouchGroup {
    /// Left, then right.
    pub sides: [TouchSide; 2],
    /// Whether a click is accepted.
    pub enabled: bool,
    /// The line under the group about the write.
    pub line: WriteLine,
    /// What "Try again" sends, when the line offers it.
    pub retry: Option<GalaxySetting>,
}

impl TouchGroup {
    /// What "Other" is, where the group says "Other".
    pub fn note(&self) -> Option<&'static str> {
        let says_other = |side: &TouchSide| match &side.body {
            TouchBody::Options {
                options,
                value_line,
                ..
            } => {
                value_line.is_some()
                    || options.iter().any(|o| {
                        matches!(o.action, TouchAction::OtherLeft | TouchAction::OtherRight)
                    })
            }
            TouchBody::Missing(_) => true,
            TouchBody::Shown(value) => value.starts_with("Other"),
        };
        self.sides.iter().any(says_other).then_some(TOUCH_NOTE)
    }

    /// The write a click on option `index` of `side` makes: that earbud only, the other left
    /// `None` (the session keeps what that one last reported). `None` for a control that cannot
    /// be used and for the option that is already on.
    pub fn write(&self, side: Side, index: usize) -> Option<GalaxySetting> {
        if !self.enabled {
            return None;
        }
        let row = self.sides.iter().find(|s| s.side == side)?;
        let TouchBody::Options { options, .. } = &row.body else {
            return None;
        };
        let action = options.get(index).filter(|o| !o.on)?.action;
        Some(match side {
            Side::Left => GalaxySetting::TouchAndHold {
                left: Some(action),
                right: None,
            },
            Side::Right => GalaxySetting::TouchAndHold {
                left: None,
                right: Some(action),
            },
        })
    }
}

/// One chip of the noise control cycle (mock `cycBtn`, :1072).
#[expect(
    clippy::struct_excessive_bools,
    reason = "four independent facts of one chip"
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chip {
    /// Which earbud.
    pub side: Side,
    /// Which mode.
    pub mode: CycleMode,
    /// The chip's text.
    pub label: &'static str,
    /// The chip's accessible name, which tells the earbuds apart: "Left earbud: Off".
    pub name: String,
    /// The mode is in the confirmed cycle (`aria-pressed`).
    pub on: bool,
    /// A write of the cycle that flips this chip waits for the earbuds (`.chip.pending`).
    pub pending: bool,
    /// Whether a click is accepted.
    pub enabled: bool,
    /// The model takes no cycle with this chip flipped, for having too few modes: the chip is not
    /// offered, and the earbud's row says why ([`CycleGroup::kept`]).
    pub kept: bool,
}

/// What the noise control cycle group draws.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CycleBody {
    /// Chips for each earbud (mock :1090).
    Chips {
        /// The left earbud's chips: Off, Ambient Sound, Noise Cancelling, and Adaptive where the
        /// model's cycle can hold it.
        left: Vec<Chip>,
        /// The right earbud's chips.
        right: Vec<Chip>,
    },
    /// One row "Modes in the cycle" with the reason and "—" (mock :1090).
    Missing(String),
}

/// The noise control cycle group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CycleGroup {
    /// What the group draws.
    pub body: CycleBody,
    /// The line under the group about the write.
    pub line: WriteLine,
    /// What "Try again" sends, when the line offers it.
    pub retry: Option<GalaxySetting>,
    /// When the cycle went stale (the link dropped), if it did: each earbud's row says "as of" it.
    pub stale: Option<Timestamp>,
    /// The footnote: how many modes each earbud needs.
    pub note: &'static str,
    /// The cycle the chips show (what the earbuds confirmed), if there is one and it can be
    /// changed.
    changeable: Option<NoiseCycle>,
}

impl CycleGroup {
    /// The write a click on a chip makes: the shown cycle with that chip flipped, both earbuds
    /// in it. `Ok(None)` for a chip that cannot be used, one that has to stay on among them.
    ///
    /// # Errors
    /// [`CYCLE_REFUSED`] when the flip leaves the earbud with no mode: nothing is sent.
    pub fn toggle(
        &self,
        side: Side,
        mode: CycleMode,
    ) -> Result<Option<GalaxySetting>, &'static str> {
        let Some(shown) = self.changeable else {
            return Ok(None);
        };
        let of = |c: &&Chip| c.mode == mode;
        if !self.chips(side).iter().find(of).is_some_and(|c| c.enabled) {
            return Ok(None);
        }
        cycle_toggle(shown, side, mode).map(|next| Some(GalaxySetting::NoiseCycle(next)))
    }

    /// The chips of an earbud; none for a cycle without a value.
    fn chips(&self, side: Side) -> &[Chip] {
        match (&self.body, side) {
            (CycleBody::Chips { left, .. }, Side::Left) => left,
            (CycleBody::Chips { right, .. }, Side::Right) => right,
            (CycleBody::Missing(_), _) => &[],
        }
    }

    /// The line under an earbud's title while modes of it have to stay on.
    pub fn kept(&self, side: Side) -> Option<&'static str> {
        self.chips(side)
            .iter()
            .any(|chip| chip.kept)
            .then_some(TWO_MODES)
    }
}

/// The Controls & Gestures page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ControlsPage {
    /// The two switches of "Touch panel".
    pub panel: Vec<SwitchRow>,
    /// The line under the touch panel group.
    pub panel_line: WriteLine,
    /// What "Try again" sends under the touch panel group.
    pub panel_retry: Option<GalaxySetting>,
    /// The touch and hold group.
    pub touch: TouchGroup,
    /// The noise control cycle group.
    pub cycle: CycleGroup,
    /// Whether the link is connected. The page's tone follows the hero's rule instead
    /// (`screens::galaxy_sub::page_tone`, mock :911): a link that is up over old values is grey.
    pub live: bool,
}

impl ControlsPage {
    /// The page with the refusal of a noise control cycle that would leave an earbud with no
    /// mode (mock :1266) drawn under the cycle group, unless that group already has a write line.
    #[must_use]
    pub fn with_cycle_refused(mut self, refused: bool) -> Self {
        if refused && self.cycle.line == WriteLine::None {
            self.cycle.line = WriteLine::Refused(CYCLE_REFUSED.to_owned());
        }
        self
    }
}

/// Every reading "not read yet", for a snapshot that has no Galaxy readings: the page is then all
/// rows with a reason and none with a value.
pub(super) fn unread() -> GalaxyReadings {
    fn no<T>() -> Reading<T> {
        Reading::Error(ReadError::NotReadYet)
    }
    GalaxyReadings {
        wear: Vec::new(),
        noise_control: no(),
        ambient_level: no(),
        anc_level: no(),
        noise_cycle: no(),
        detect_conversations: no(),
        conversation_timeout: no(),
        eq: no(),
        stereo_balance: no(),
        touch_lock: no(),
        touch_and_hold: no(),
        sidetone: no(),
        one_earbud: no(),
        outside_double_tap: no(),
        ambient_custom: no(),
        low_latency: no(),
        more: dc_api::GalaxyMore::default(),
        find: dc_api::FindSound::Quiet,
    }
}

/// The value the write that waits asks for, when one waits.
fn pending_request<T>(r: &Reading<WriteState<T>>) -> Option<&T> {
    match r.value()? {
        WriteState::Pending { requested, .. } => Some(requested),
        WriteState::Confirmed(_) | WriteState::NotConfirmed { .. } => None,
    }
}

/// The value of the write that was given up on, when one was.
fn given_up<T: Clone>(r: &Reading<WriteState<T>>) -> Option<T> {
    match r.value()? {
        WriteState::NotConfirmed { requested, .. } => Some(requested.clone()),
        WriteState::Confirmed(_) | WriteState::Pending { .. } => None,
    }
}

/// The manager's refusal of a request for one of `fields` of this device, if that is the last
/// request it refused.
fn refusal_of<'a>(
    s: &DeviceSnapshot,
    writes: &'a Writes,
    fields: &[Field],
) -> Option<&'a ApiError> {
    let (setting, error) = writes.refusal_of(s.id)?;
    let Setting::Galaxy(galaxy) = setting else {
        return None;
    };
    fields.contains(&field_of(galaxy)).then_some(error)
}

fn switch_row(
    s: &DeviceSnapshot,
    writes: &Writes,
    (field, r): (Field, &Reading<WriteState<bool>>),
    title: &'static str,
    set: fn(bool) -> GalaxySetting,
) -> SwitchRow {
    let enabled = can_change_field(s, field, r, writes);
    let cell = cell(r);
    let write = match (&cell, enabled) {
        (Cell::Value(on), true) => Some(set(!*on)),
        (
            Cell::Value(_)
            | Cell::Unrecognised(_)
            | Cell::OutOfRange(_)
            | Cell::Missing(_)
            | Cell::Unsupported(_)
            | Cell::Error(_),
            _,
        ) => None,
    };
    SwitchRow {
        title,
        cell,
        pending: pending_request(r).is_some(),
        enabled,
        write,
        stale: stale_of(r),
    }
}

fn touch_option(
    action: TouchAction,
    label: &'static str,
    shown: TouchAction,
    asked: Option<TouchAction>,
) -> TouchOption {
    TouchOption {
        action,
        label,
        on: action == shown,
        pending: asked == Some(action),
    }
}

/// The row of one earbud, from the action the earbuds confirmed for it and the one asked for.
/// `offered` says which options the model lists: the others have no segment.
fn touch_side(
    side: Side,
    shown: TouchAction,
    asked: Option<TouchAction>,
    stale: Option<Timestamp>,
    offered: &dyn Fn(TouchAction) -> bool,
) -> TouchSide {
    let (own, own_label, other_label, other) = match side {
        Side::Left => (
            TouchAction::OtherLeft,
            "Other (left action)",
            "Other (right action)",
            TouchAction::OtherRight,
        ),
        Side::Right => (
            TouchAction::OtherRight,
            "Other (right action)",
            "Other (left action)",
            TouchAction::OtherLeft,
        ),
    };
    let options: Vec<TouchOption> = [
        touch_option(TouchAction::VoiceAssistant, "Assistant", shown, asked),
        touch_option(TouchAction::NoiseControl, "Noise control", shown, asked),
        touch_option(TouchAction::Volume, "Volume", shown, asked),
        touch_option(TouchAction::SpotifySpotOn, "Spotify", shown, asked),
        touch_option(own, own_label, shown, asked),
    ]
    .into_iter()
    .filter(|option| offered(option.action))
    .collect();
    if options.is_empty() {
        let value = match shown {
            TouchAction::VoiceAssistant => "Assistant".to_owned(),
            TouchAction::NoiseControl => "Noise control".to_owned(),
            TouchAction::Volume => "Volume".to_owned(),
            TouchAction::SpotifySpotOn => "Spotify".to_owned(),
            TouchAction::OtherLeft => "Other (left action)".to_owned(),
            TouchAction::OtherRight => "Other (right action)".to_owned(),
            TouchAction::Unknown(n) => unrecognised(n),
        };
        return TouchSide {
            side,
            title: side_title(side),
            body: TouchBody::Shown(value),
            stale,
        };
    }
    // The earbud reports the other earbud's "Other" (spec section 4.1): drawn with that label
    // as its value line, and none of its own options is on.
    let value_line = (shown == other).then(|| other_label.to_owned());
    // The earbud reports a value the table does not name (mock :1075, `gOut` lower-cased).
    let note = match shown {
        TouchAction::Unknown(n) => Some(format!(
            "{} earbud: {}. No option is selected.",
            match side {
                Side::Left => "Left",
                Side::Right => "Right",
            },
            unrecognised(n).to_lowercase()
        )),
        TouchAction::VoiceAssistant
        | TouchAction::NoiseControl
        | TouchAction::Volume
        | TouchAction::SpotifySpotOn
        | TouchAction::OtherLeft
        | TouchAction::OtherRight => None,
    };
    TouchSide {
        side,
        title: side_title(side),
        body: TouchBody::Options {
            options,
            value_line,
            note,
        },
        stale,
    }
}

fn touch_group(s: &DeviceSnapshot, g: &GalaxyReadings, writes: &Writes) -> TouchGroup {
    let r = &g.touch_and_hold;
    let enabled = can_change_field(s, Field::Touch, r, writes);
    let asked = pending_request(r);
    let stale = stale_of(r);
    // An option the model's table has no number for is not drawn (dc-api: the protocol's gate).
    let offered = |action: TouchAction| {
        galaxy_can_set(
            s,
            &GalaxySetting::TouchAndHold {
                left: Some(action),
                right: None,
            },
        )
        .is_ok()
    };
    let sides = match split(cell(r)) {
        Ok(shown) => [
            touch_side(
                Side::Left,
                shown.left,
                asked.map(|a| a.left),
                stale,
                &offered,
            ),
            touch_side(
                Side::Right,
                shown.right,
                asked.map(|a| a.right),
                stale,
                &offered,
            ),
        ],
        Err(reason) => [Side::Left, Side::Right].map(|side| TouchSide {
            side,
            title: side_title(side),
            body: TouchBody::Missing(reason.clone()),
            stale: None,
        }),
    };
    let fields = [Field::Touch];
    TouchGroup {
        sides,
        enabled,
        line: write_line(s, g, refusal_of(s, writes, &fields), &fields),
        retry: given_up(r)
            .filter(|_| enabled)
            .map(|h: TouchHold| GalaxySetting::TouchAndHold {
                left: Some(h.left),
                right: Some(h.right),
            }),
    }
}

/// Whether the model takes a cycle with Adaptive in it (dc-api: the protocol's gate).
fn holds_adaptive(s: &DeviceSnapshot) -> bool {
    let every = CycleSet {
        off: true,
        ambient: true,
        anc: true,
        adaptive: true,
    };
    let cycle = NoiseCycle {
        left: every,
        right: every,
    };
    galaxy_can_set(s, &GalaxySetting::NoiseCycle(cycle)).is_ok()
}

/// The chips of one earbud's cycle. `adaptive`: the model's cycle can hold it ([`holds_adaptive`]).
fn chips_of(
    s: &DeviceSnapshot,
    side: Side,
    (shown, asked): (NoiseCycle, Option<&NoiseCycle>),
    adaptive: bool,
    enabled: bool,
) -> Vec<Chip> {
    let set = |c: &NoiseCycle| match side {
        Side::Left => c.left,
        Side::Right => c.right,
    };
    let (on, asked) = (set(&shown), asked.map(set));
    let chip = |mode, label: &'static str, of: fn(CycleSet) -> bool| {
        // The other models keep the approved line, which a click brings (`CYCLE_REFUSED`).
        let kept = adaptive
            && cycle_toggle(shown, side, mode).map_or(true, |next| {
                matches!(
                    galaxy_can_set(s, &GalaxySetting::NoiseCycle(next)),
                    Err(GalaxyRefusal::NoSuchValue { .. })
                )
            });
        Chip {
            side,
            mode,
            label,
            name: format!("{}: {label}", side_title(side)),
            on: of(on),
            pending: asked.is_some_and(|asked| of(asked) != of(on)),
            enabled: enabled && !kept,
            kept,
        }
    };
    let mut chips = vec![
        chip(CycleMode::Off, "Off", |c| c.off),
        chip(CycleMode::Ambient, "Ambient Sound", |c| c.ambient),
        chip(CycleMode::Anc, "Noise Cancelling", |c| c.anc),
    ];
    if adaptive {
        chips.push(chip(CycleMode::Adaptive, "Adaptive", |c| c.adaptive));
    }
    chips
}

/// The row of a cycle with Adaptive in it on a model that takes no change of such a cycle, whose
/// chips have no place for it: the modes by name.
fn adaptive_cycle(shown: NoiseCycle, stale: bool) -> CycleBody {
    let modes = value_label(&GalaxySetting::NoiseCycle(shown));
    let read = if stale {
        "Last read: "
    } else {
        "The cycle is "
    };
    CycleBody::Missing(format!(
        "{read}{modes}. Device Center shows it but does not offer it yet."
    ))
}

fn cycle_group(s: &DeviceSnapshot, g: &GalaxyReadings, writes: &Writes) -> CycleGroup {
    let r = &g.noise_cycle;
    let enabled = can_change_field(s, Field::Cycle, r, writes);
    let asked = pending_request(r);
    let holds_adaptive = holds_adaptive(s);
    let adaptive = |c: &NoiseCycle| !holds_adaptive && (c.left.adaptive || c.right.adaptive);
    let (body, changeable) = match split(cell(r)) {
        Ok(shown) if adaptive(&shown) || asked.is_some_and(adaptive) => {
            (adaptive_cycle(shown, stale_of(r).is_some()), None)
        }
        Ok(shown) => (
            CycleBody::Chips {
                left: chips_of(s, Side::Left, (shown, asked), holds_adaptive, enabled),
                right: chips_of(s, Side::Right, (shown, asked), holds_adaptive, enabled),
            },
            enabled.then_some(shown),
        ),
        Err(reason) => (CycleBody::Missing(reason), None),
    };
    let fields = [Field::Cycle];
    CycleGroup {
        body,
        line: write_line(s, g, refusal_of(s, writes, &fields), &fields),
        retry: given_up(r)
            .filter(|_| enabled)
            .map(GalaxySetting::NoiseCycle),
        stale: stale_of(r),
        note: if holds_adaptive {
            CYCLE_NOTE_TWO
        } else {
            CYCLE_NOTE
        },
        changeable,
    }
}

/// The Controls & Gestures page of a device. A snapshot with no Galaxy readings gives a page
/// whose every row says it has not been read.
pub fn page(s: &DeviceSnapshot, writes: &Writes) -> ControlsPage {
    let empty;
    let g = if let Some(g) = s.galaxy.as_ref() {
        g
    } else {
        empty = unread();
        &empty
    };
    let lock = switch_row(
        s,
        writes,
        (Field::Lock, &g.touch_lock),
        LOCK_TITLE,
        GalaxySetting::TouchLock,
    );
    let dtap = switch_row(
        s,
        writes,
        (Field::Dtap, &g.outside_double_tap),
        DTAP_TITLE,
        GalaxySetting::OutsideDoubleTap,
    );
    let fields = [Field::Lock, Field::Dtap];
    // The first one that was given up on, in the order `write_line` names it.
    let panel_retry = given_up(&g.touch_lock)
        .filter(|_| lock.enabled)
        .map(GalaxySetting::TouchLock)
        .or_else(|| {
            given_up(&g.outside_double_tap)
                .filter(|_| dtap.enabled)
                .map(GalaxySetting::OutsideDoubleTap)
        });
    ControlsPage {
        panel: vec![lock, dtap],
        panel_line: write_line(s, g, refusal_of(s, writes, &fields), &fields),
        panel_retry,
        touch: touch_group(s, g, writes),
        cycle: cycle_group(s, g, writes),
        live: matches!(s.link, LinkState::Connected { .. }),
    }
}
