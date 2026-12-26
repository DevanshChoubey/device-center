//! What each press on the device does (`0xC018` read, `0xF003` write).
//!
//! The table is `count, (device, context, gesture, action)` with one entry of four bytes per
//! press. Written from facts in three independent projects, no code taken
//! (`docs/nothing-id-audit.md`, "Gestures"): a capture of the vendor app with a CMF Buds Pro 2
//! (B172), a real Headphone (1) (B170) and a real Ear (2) (B155).
//!
//! What may be written is per model: which action each press takes ([`accepted`]) and how much of
//! the table goes with a change ([`GestureWrite`]).

use serde::{Deserialize, Serialize};

/// What is pressed. On a headphone the second byte names the control, on the case dial it says
/// whether a call is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Control {
    /// The left earbud.
    Left,
    /// The right earbud.
    Right,
    /// The dial on the charging case.
    CaseDial,
    /// The dial on the charging case during a call.
    CaseDialInCall,
    /// The wheel of a headphone.
    Wheel,
    /// The button of a headphone that can be given an action.
    Button,
}

impl Control {
    const fn bytes(self) -> (u8, u8) {
        match self {
            Self::Left => (0x02, 0x01),
            Self::Right => (0x03, 0x01),
            Self::CaseDial => (0x04, 0x01),
            Self::CaseDialInCall => (0x04, 0x09),
            Self::Wheel => (0x06, 0x01),
            Self::Button => (0x06, 0x0A),
        }
    }

    const fn of(device: u8, context: u8) -> Option<Self> {
        match (device, context) {
            (0x02, 0x01) => Some(Self::Left),
            (0x03, 0x01) => Some(Self::Right),
            (0x04, 0x01) => Some(Self::CaseDial),
            (0x04, 0x09) => Some(Self::CaseDialInCall),
            (0x06, 0x01) => Some(Self::Wheel),
            (0x06, 0x0A) => Some(Self::Button),
            _ => None,
        }
    }
}

/// How it is pressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Press {
    /// Once.
    Single,
    /// Twice.
    Double,
    /// Three times.
    Triple,
    /// Pressed and held.
    Hold,
    /// Pressed, then pressed and held.
    DoubleHold,
    /// Turned (the case dial).
    Rotate,
}

impl Press {
    const fn byte(self) -> u8 {
        match self {
            Self::Single => 0x01,
            Self::Double => 0x02,
            Self::Triple => 0x03,
            Self::Hold => 0x07,
            Self::DoubleHold => 0x09,
            Self::Rotate => 0x0A,
        }
    }

    const fn of(byte: u8) -> Option<Self> {
        match byte {
            0x01 => Some(Self::Single),
            0x02 => Some(Self::Double),
            0x03 => Some(Self::Triple),
            0x07 => Some(Self::Hold),
            0x09 => Some(Self::DoubleHold),
            0x0A => Some(Self::Rotate),
            _ => None,
        }
    }
}

/// What a press does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Action {
    /// Nothing.
    None,
    /// Play or pause.
    PlayPause,
    /// Previous track.
    Previous,
    /// Next track.
    Next,
    /// Cycle noise cancelling, transparency and off.
    NoiseCycle,
    /// Switch between noise cancelling and off.
    NoiseAncOff,
    /// Switch between transparency and off.
    NoiseTransparencyOff,
    /// Switch between noise cancelling and transparency.
    NoiseAncTransparency,
    /// The voice assistant.
    Assistant,
    /// Low latency mode on or off.
    LowLatency,
    /// Volume up.
    VolumeUp,
    /// Volume down.
    VolumeDown,
    /// Volume, for a control that turns.
    Volume,
    /// Mute or unmute the microphone in a call (the case dial).
    MuteMic,
    /// Hang up, or decline a call.
    HangUp,
    /// Spatial audio.
    Spatial,
    /// Mute the microphone in a call (the headphone's button).
    MuteMicButton,
    /// News, on a Nothing phone.
    News,
    /// "Channel hop", on a Nothing phone.
    ChannelHop,
    /// "Essential Space", on a Nothing phone.
    EssentialSpace,
    /// The next equalizer preset.
    NextEqPreset,
    /// A number no source names. Shown as it is, never written.
    Unknown(u8),
}

impl Action {
    const fn byte(self) -> u8 {
        match self {
            Self::None => 0x01,
            Self::PlayPause => 0x02,
            Self::Previous => 0x08,
            Self::Next => 0x09,
            Self::NoiseCycle => 0x0A,
            Self::Assistant => 0x0B,
            Self::LowLatency => 0x11,
            Self::VolumeUp => 0x12,
            Self::VolumeDown => 0x13,
            Self::NoiseAncOff => 0x14,
            Self::NoiseTransparencyOff => 0x15,
            Self::NoiseAncTransparency => 0x16,
            Self::Volume => 0x17,
            Self::MuteMic => 0x19,
            Self::HangUp => 0x1A,
            Self::Spatial => 0x1B,
            Self::MuteMicButton => 0x1D,
            Self::News => 0x1F,
            Self::ChannelHop => 0x20,
            Self::EssentialSpace => 0x21,
            Self::NextEqPreset => 0x22,
            Self::Unknown(raw) => raw,
        }
    }

    const fn of(byte: u8) -> Self {
        match byte {
            0x01 => Self::None,
            0x02 => Self::PlayPause,
            0x08 => Self::Previous,
            0x09 => Self::Next,
            0x0A => Self::NoiseCycle,
            0x0B => Self::Assistant,
            0x11 => Self::LowLatency,
            0x12 => Self::VolumeUp,
            0x13 => Self::VolumeDown,
            0x14 => Self::NoiseAncOff,
            0x15 => Self::NoiseTransparencyOff,
            0x16 => Self::NoiseAncTransparency,
            0x17 => Self::Volume,
            0x19 => Self::MuteMic,
            0x1A => Self::HangUp,
            0x1B => Self::Spatial,
            0x1D => Self::MuteMicButton,
            0x1F => Self::News,
            0x20 => Self::ChannelHop,
            0x21 => Self::EssentialSpace,
            0x22 => Self::NextEqPreset,
            raw => Self::Unknown(raw),
        }
    }

    /// Whether it drives a feature of a Nothing phone, so it does nothing with a computer: carried
    /// back when it is already set, never offered.
    #[must_use]
    pub const fn needs_nothing_phone(self) -> bool {
        matches!(self, Self::News | Self::ChannelHop | Self::EssentialSpace)
    }
}

/// One entry of the table: a press and what it does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Gesture {
    /// What is pressed.
    pub control: Control,
    /// How.
    pub press: Press,
    /// What it does.
    pub action: Action,
}

impl Gesture {
    const fn bytes(self) -> [u8; 4] {
        let (device, context) = self.control.bytes();
        [device, context, self.press.byte(), self.action.byte()]
    }

    /// Whether `other` is the same press, whatever it does.
    #[must_use]
    pub fn same_press(&self, other: &Self) -> bool {
        self.control == other.control && self.press == other.press
    }

    /// Whether the vendor app writes this press of the model `id` for both earbuds at once: press and hold, on most.
    // derived-doc: arslanovngc/nada `gesture.rs` L30 and its captured write `02 02 01 07 15 03 01
    // 07 15` (B172), commit 415eb84, read 2026-12-21.
    #[must_use]
    pub fn for_both_earbuds(self, id: u16) -> bool {
        !ONE_EARBUD.contains(&id) && self.is_hold()
    }

    fn is_hold(self) -> bool {
        matches!(self.control, Control::Left | Control::Right) && matches!(self.press, Press::Hold)
    }
}

/// `table` after `change`, which is for `both` earbuds or for one ([`Gesture::for_both_earbuds`]): the same press gets the new action, on both earbuds where the write
/// covers both. A press the table does not have is not added.
#[must_use]
pub fn changed(both: bool, table: &[Gesture], change: Gesture) -> Vec<Gesture> {
    let hit = |g: &Gesture| g.same_press(&change) || (both && change.is_hold() && g.is_hold());
    let action = change.action;
    table
        .iter()
        .map(|g| if hit(g) { Gesture { action, ..*g } } else { *g })
        .collect()
}

/// The models that take one entry for each change, press and hold for one earbud alone too.
// derived-doc: Omega-Destroyer/PairFree `data/nothing/reports/B174_1.0.1.28.txt` L112-118 (commit 629c1344): the vendor app
// writes `01 02 01 07 12`, and the read after it has another action on the right. B193: kbmod/earlink
// `earlink/earlink/session.py` L248-250 (commit 2748530), one entry for every press. Read 2026-12-24. The others: the sources
// at `guard/lists.rs` `WRITES_BY_MODEL`, each of which wrote one entry, as the vendor app does (PairFree 629c1344
// `docs/nothing/PROTOCOL.md` L198). Read 2026-12-25.
const ONE_EARBUD: [u16; 19] = [
    0xB155, 0xB157, 0xB162, 0xB163, 0xB168, 0xB173, 0xB174, 0xB175, 0xB179, 0xB181, 0xB183, 0xB184,
    0xB185, 0xB186, 0xB187, 0xB189, 0xB192, 0xB193, 0xB198,
];

/// The noise control actions the vendor app writes, one for each choice of modes (lucaciuc/NothingX 95fddeca `PROTOCOL.md`
/// L130-L135), which it lists as one entry, `0A`.
const NOISE_ONLY: &[Action] = &[
    NoiseCycle,
    NoiseAncOff,
    NoiseTransparencyOff,
    NoiseAncTransparency,
];

/// The write that changes a press of the model `id`; `None` for a model that takes its whole table (B170).
#[must_use]
pub fn single_write(id: u16, change: Gesture) -> Option<GestureWrite> {
    if ONE_EARBUD.contains(&id) {
        Some(GestureWrite::One(change))
    } else if id == 0xB170 {
        None
    } else {
        Some(GestureWrite::Changed(change))
    }
}

/// A gesture write, in the form checked on the model it goes to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GestureWrite {
    /// Only the changed press, twice for a press both earbuds share: captured on a B172.
    Changed(Gesture),
    /// Only the changed press, on the one earbud: recorded with a B174, press and hold too.
    One(Gesture),
    /// The whole table read back with one change: what a B170 was tested with.
    WholeHeadphone([Gesture; 3]),
}

impl GestureWrite {
    /// The payload: the count, then the entries.
    #[must_use]
    pub fn payload(&self) -> Vec<u8> {
        match *self {
            Self::Changed(g) if g.is_hold() => table_bytes(&[
                Gesture {
                    control: Control::Left,
                    ..g
                },
                Gesture {
                    control: Control::Right,
                    ..g
                },
            ]),
            Self::Changed(g) | Self::One(g) => table_bytes(&[g]),
            Self::WholeHeadphone(table) => table_bytes(&table),
        }
    }

    /// Whether this is the form checked on the model `id`, with actions that model takes.
    pub(super) fn fits(&self, id: u16) -> bool {
        let taken = |g: &Gesture| accepted(id, g.control, g.press).contains(&g.action);
        match self {
            Self::Changed(g) => id == 0xB172 && taken(g),
            Self::One(g) => ONE_EARBUD.contains(&id) && taken(g),
            Self::WholeHeadphone(table) => id == 0xB170 && table.iter().all(taken),
        }
    }
}

fn table_bytes(entries: &[Gesture]) -> Vec<u8> {
    let count = u8::try_from(entries.len()).unwrap_or(u8::MAX);
    let mut out = vec![count];
    out.extend(entries.iter().flat_map(|g| g.bytes()));
    out
}

/// Reads the table; `None` when it does not have the layout. An entry for a press no source names
/// is left out: there is nothing true to call it.
pub(super) fn parse(payload: &[u8]) -> Option<Vec<Gesture>> {
    let (count, rest) = payload.split_first()?;
    let (entries, []) = rest.as_chunks::<4>() else {
        return None;
    };
    if entries.len() != usize::from(*count) {
        return None;
    }
    let named: Vec<Gesture> = entries
        .iter()
        .filter_map(|[device, context, press, action]| {
            Some(Gesture {
                control: Control::of(*device, *context)?,
                press: Press::of(*press)?,
                action: Action::of(*action),
            })
        })
        .collect();
    // Entries, and not one with a name: not a table we can read.
    (!named.is_empty() || entries.is_empty()).then_some(named)
}

use Action::{
    Assistant, ChannelHop, EssentialSpace, HangUp, LowLatency, MuteMic, MuteMicButton, News, Next,
    NextEqPreset, NoiseAncOff, NoiseAncTransparency, NoiseCycle, NoiseTransparencyOff, PlayPause,
    Previous, Spatial, Volume, VolumeDown, VolumeUp,
};

/// The taps of the B174.
const SKIP: &[Action] = &[Previous, Next, Assistant];

/// The actions the model `id` takes for a press: empty for a press or a model with no evidence.
///
/// The B172 lists are the vendor app's menus, every entry of which was changed in the capture; the
/// B170 lists were written to a real one and read back.
// derived-doc: arslanovngc/nada `crates/protocol/src/gesture.rs` L128-190 (B172), commit 415eb84;
// marc-alexis-com/nothing-toolbox `src/decode.rs` L437-447 and `docs/PROTOCOL.md` L145-162 (B170),
// commit eaa27f1; both read 2026-12-21.
#[must_use]
#[expect(
    clippy::too_many_lines,
    reason = "a table: one arm per model, control and press"
)]
pub const fn accepted(id: u16, control: Control, press: Press) -> &'static [Action] {
    match (id, control, press) {
        // B193: the vendor's list (PairFree `data/nothing/devices.json`, commit 629c1344), BudsLink `CMFBudsNeo.js` and
        // kbmod/earlink: of its noise actions the two that a real one had.
        // The other models: the vendor's list for each, without the actions of a Nothing phone. B162, B173: no "play or
        // pause"; the B173's button on the case is left out.
        (
            0xB168 | 0xB172 | 0xB179 | 0xB184 | 0xB185 | 0xB187 | 0xB193,
            Control::Left | Control::Right,
            Press::Double,
        ) => &[PlayPause, Previous, Next, Assistant, Action::None],
        (
            0xB168 | 0xB172 | 0xB173 | 0xB179 | 0xB181 | 0xB184 | 0xB185 | 0xB187 | 0xB189 | 0xB193,
            Control::Left | Control::Right,
            Press::Triple,
        )
        | (0xB189, Control::Left | Control::Right, Press::Double) => {
            &[Previous, Next, Assistant, Action::None]
        }
        (
            0xB168 | 0xB172 | 0xB179 | 0xB184 | 0xB185 | 0xB187,
            Control::Left | Control::Right,
            Press::Hold,
        ) => &[
            NoiseCycle,
            NoiseAncOff,
            NoiseTransparencyOff,
            NoiseAncTransparency,
            Assistant,
            Action::None,
        ],
        (
            0xB157 | 0xB163 | 0xB168 | 0xB172 | 0xB174 | 0xB179 | 0xB184 | 0xB185 | 0xB187 | 0xB189
            | 0xB193,
            Control::Left | Control::Right,
            Press::DoubleHold,
        )
        | (0xB189, Control::Left | Control::Right, Press::Hold) => {
            &[VolumeUp, VolumeDown, Assistant, Action::None]
        }
        (
            0xB172 | 0xB187 | 0xB189,
            Control::CaseDial,
            Press::Single | Press::Double | Press::Triple,
        ) => &[
            PlayPause,
            Next,
            Previous,
            Assistant,
            LowLatency,
            Action::None,
        ],
        (0xB172 | 0xB187, Control::CaseDial, Press::Hold) => &[
            NoiseCycle,
            NoiseAncOff,
            NoiseTransparencyOff,
            NoiseAncTransparency,
            Assistant,
            LowLatency,
            Action::None,
        ],
        (0xB189, Control::CaseDial, Press::Hold) => &[Assistant, LowLatency, Action::None],
        (0xB172 | 0xB187 | 0xB189, Control::CaseDial, Press::Rotate) => &[Volume, Action::None],
        (0xB172 | 0xB187 | 0xB189, Control::CaseDialInCall, Press::Double) => {
            &[MuteMic, Action::None]
        }
        (0xB172 | 0xB187 | 0xB189, Control::CaseDialInCall, Press::Triple) => {
            &[HangUp, Action::None]
        }
        (0xB193, Control::Left | Control::Right, Press::Hold) => {
            &[NoiseCycle, NoiseAncTransparency, Assistant, Action::None]
        }
        // B174: the same list and `NothingEarOpen.js`.
        (
            0xB155 | 0xB157 | 0xB162 | 0xB174 | 0xB183,
            Control::Left | Control::Right,
            Press::Double | Press::Triple,
        )
        | (0xB163, Control::Left | Control::Right, Press::Triple)
        | (0xB173, Control::Left | Control::Right, Press::Double) => SKIP,
        (0xB155 | 0xB162 | 0xB183, Control::Left | Control::Right, Press::Hold) => &[
            NoiseCycle,
            NoiseAncOff,
            NoiseTransparencyOff,
            NoiseAncTransparency,
            VolumeUp,
            VolumeDown,
            Assistant,
        ],
        (0xB155 | 0xB162 | 0xB173 | 0xB183, Control::Left | Control::Right, Press::DoubleHold) => {
            &[
                NoiseCycle,
                NoiseAncOff,
                NoiseTransparencyOff,
                NoiseAncTransparency,
                VolumeUp,
                VolumeDown,
                Assistant,
                Action::None,
            ]
        }
        (0xB173, Control::Left | Control::Right, Press::Hold) => &[
            NoiseCycle,
            NoiseAncOff,
            NoiseTransparencyOff,
            NoiseAncTransparency,
            Assistant,
            VolumeUp,
            VolumeDown,
            MuteMicButton,
            Action::None,
        ],
        // Its slider (button 05, bass or treble) has no name here, and is neither shown nor changed.
        (0xB175, Control::Wheel, Press::Hold) => NOISE_ONLY,
        (0xB175, Control::Button, Press::Single | Press::Hold) => &[
            Assistant,
            NoiseCycle,
            NoiseAncOff,
            NoiseTransparencyOff,
            NoiseAncTransparency,
            Spatial,
            MuteMicButton,
            Action::None,
        ],
        (0xB157 | 0xB174, Control::Left | Control::Right, Press::Hold) => {
            &[VolumeUp, VolumeDown, Assistant]
        }
        // Read 2026-12-25, the maker's list alone: at `guard/lists.rs` `RESTS_ON`. The ear (1) has one noise entry.
        (0xB181, Control::Left | Control::Right, Press::Hold) => &[NoiseCycle, Action::None],
        (0xB163, Control::Left | Control::Right, Press::Double) => {
            &[PlayPause, Previous, Next, Assistant]
        }
        (0xB163, Control::Left | Control::Right, Press::Hold) => &[
            NoiseCycle,
            NoiseAncOff,
            NoiseTransparencyOff,
            NoiseAncTransparency,
            Assistant,
        ],
        // Without the camera button (18), which no source of ours names for a computer.
        (0xB186 | 0xB198, Control::Button, Press::Single | Press::Hold) => &[
            Assistant,
            NoiseCycle,
            NoiseAncOff,
            NoiseTransparencyOff,
            NoiseAncTransparency,
            MuteMicButton,
            NextEqPreset,
            Action::None,
        ],
        (0xB192, Control::Button, Press::Single | Press::Hold) => &[
            Assistant,
            NoiseCycle,
            NoiseAncOff,
            NoiseTransparencyOff,
            NoiseAncTransparency,
            MuteMicButton,
            Action::None,
        ],
        (0xB170 | 0xB186 | 0xB192 | 0xB198, Control::Wheel, Press::Hold) => &[
            Action::None,
            NoiseCycle,
            NoiseAncOff,
            NoiseTransparencyOff,
            NoiseAncTransparency,
        ],
        (0xB170, Control::Button, Press::Single) => &[
            Action::None,
            NoiseCycle,
            NoiseAncOff,
            NoiseTransparencyOff,
            NoiseAncTransparency,
            Assistant,
            Spatial,
            MuteMicButton,
            News,
            ChannelHop,
            NextEqPreset,
        ],
        (0xB170, Control::Button, Press::Hold) => &[
            Action::None,
            NoiseCycle,
            NoiseAncOff,
            NoiseTransparencyOff,
            NoiseAncTransparency,
            Assistant,
            Spatial,
            MuteMicButton,
            News,
            ChannelHop,
            EssentialSpace,
            NextEqPreset,
        ],
        _ => &[],
    }
}

#[cfg(test)]
mod tests;
