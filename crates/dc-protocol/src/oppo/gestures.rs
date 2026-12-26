// Facts (the gesture table's layout, the function bytes, and each model's gesture menus) from a
// private source, cited by key as `derived-private: PN-OPPO-<n>`; no code copied.

//! OPPO-family gestures: what a tap or a hold on each bud does, and which functions each model's
//! gestures offer.
//!
//! The earbuds keep a table of entries `<bud> <button> <gesture> <function>` (PN-OPPO-248), read
//! with `0x0108` and changed with `0x0401` ([`super::messages`]). One gesture of one bud can have
//! more than one entry, on different buttons; the on-call group (button `06`) is not a gesture of
//! ours. Which of single, double, triple tap and hold a model has, and which functions each offers,
//! is data ([`GestureRow`], one per model, PN-OPPO-250): a bit mask per gesture, the bits of the
//! source's model list.
//!
//! The function a gesture does is device state: it is what the table read on the link says, never
//! a default. A gesture the table has no entry for is not reported, and two entries that disagree
//! are no value ([`TableValue`]).

use super::models::OppoModel;

mod table;

/// A bud.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Side {
    /// The left bud (`01`).
    Left,
    /// The right bud (`02`).
    Right,
}

impl Side {
    /// Both buds, left first.
    pub const ALL: [Side; 2] = [Side::Left, Side::Right];

    /// The bud's byte in a table entry (PN-OPPO-248).
    #[must_use]
    pub const fn dev(self) -> u8 {
        match self {
            Side::Left => 0x01,
            Side::Right => 0x02,
        }
    }
}

/// A gesture on one bud.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Gesture {
    /// One tap (`01`).
    SingleTap,
    /// Two taps (`02`).
    DoubleTap,
    /// Three taps (`03`).
    TripleTap,
    /// Touch and hold (`04`).
    LongPress,
}

impl Gesture {
    /// Every gesture, in this order.
    pub const ALL: [Gesture; 4] = [
        Gesture::SingleTap,
        Gesture::DoubleTap,
        Gesture::TripleTap,
        Gesture::LongPress,
    ];

    /// The gesture's byte in a table entry (PN-OPPO-248).
    #[must_use]
    pub const fn act(self) -> u8 {
        match self {
            Gesture::SingleTap => 0x01,
            Gesture::DoubleTap => 0x02,
            Gesture::TripleTap => 0x03,
            Gesture::LongPress => 0x04,
        }
    }

    /// The gesture's name, lower case, for sentences.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Gesture::SingleTap => "single tap",
            Gesture::DoubleTap => "double tap",
            Gesture::TripleTap => "triple tap",
            Gesture::LongPress => "long press",
        }
    }
}

/// What a gesture does: the function byte of a table entry (PN-OPPO-249).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum GestureAction {
    /// Nothing (`00`).
    None,
    /// Play or pause (`01`).
    PlayPause,
    /// The phone's voice assistant (`03`). Read only: the sources disagree on its byte (BudsLink
    /// writes `04`), so a write of it is refused.
    VoiceAssistant,
    /// The previous track (`05`; `04` on the `OnePlus` Buds and Buds Z).
    PreviousTrack,
    /// The next track (`06`; `05` on the `OnePlus` Buds and Buds Z).
    NextTrack,
    /// Cycle through the noise control modes (`08`). Which modes is kept elsewhere on the earbuds.
    NoiseControlCycle,
    /// Volume up (`0B`).
    VolumeUp,
    /// Volume down (`0C`).
    VolumeDown,
    /// Game mode on or off (`11`).
    GameMode,
    /// A byte this app has no name for.
    Unknown(u8),
}

/// The functions a byte can name, outside the two models with the older track bytes. Not `0D`:
/// BudsLink gives switch device as `0A`, and hakimifr/realme-buds marks `0D` a guess
/// (`docs/PROTOCOL.md:186`, b8122f9), so it shows as an unnamed byte ([`GestureAction::byte`]
/// is the same table, written out as a match).
const BYTES: [(GestureAction, u8); 9] = [
    (GestureAction::None, 0x00),
    (GestureAction::PlayPause, 0x01),
    (GestureAction::VoiceAssistant, 0x03),
    (GestureAction::PreviousTrack, 0x05),
    (GestureAction::NextTrack, 0x06),
    (GestureAction::NoiseControlCycle, 0x08),
    (GestureAction::VolumeUp, 0x0B),
    (GestureAction::VolumeDown, 0x0C),
    (GestureAction::GameMode, 0x11),
];

impl GestureAction {
    /// The function byte; `old_track` for the two models whose previous and next are `04` and `05`
    /// ([`OppoModel::old_track_bytes`]).
    #[must_use]
    pub fn byte(self, old_track: bool) -> u8 {
        match self {
            GestureAction::None => 0x00,
            GestureAction::PlayPause => 0x01,
            GestureAction::VoiceAssistant => 0x03,
            GestureAction::PreviousTrack if old_track => 0x04,
            GestureAction::PreviousTrack => 0x05,
            GestureAction::NextTrack if old_track => 0x05,
            GestureAction::NextTrack => 0x06,
            GestureAction::NoiseControlCycle => 0x08,
            GestureAction::VolumeUp => 0x0B,
            GestureAction::VolumeDown => 0x0C,
            GestureAction::GameMode => 0x11,
            GestureAction::Unknown(raw) => raw,
        }
    }

    /// The function a byte names; `old_track` as for [`Self::byte`]. On those two models `05` is
    /// next and `06` has no name; elsewhere `04` has none (PN-OPPO-249: it is not previous).
    #[must_use]
    pub fn from_byte(byte: u8, old_track: bool) -> GestureAction {
        let table: &[(GestureAction, u8)] = if old_track {
            &[
                (GestureAction::None, 0x00),
                (GestureAction::PlayPause, 0x01),
                (GestureAction::VoiceAssistant, 0x03),
                (GestureAction::PreviousTrack, 0x04),
                (GestureAction::NextTrack, 0x05),
            ]
        } else {
            &BYTES
        };
        table
            .iter()
            .find(|(_, b)| *b == byte)
            .map_or(GestureAction::Unknown(byte), |(action, _)| *action)
    }

    /// The function's name, lower case, for sentences.
    #[must_use]
    pub fn name(self) -> String {
        match self {
            GestureAction::None => "nothing".to_owned(),
            GestureAction::PlayPause => "play/pause".to_owned(),
            GestureAction::VoiceAssistant => "voice assistant".to_owned(),
            GestureAction::PreviousTrack => "previous track".to_owned(),
            GestureAction::NextTrack => "next track".to_owned(),
            GestureAction::NoiseControlCycle => "noise control cycle".to_owned(),
            GestureAction::VolumeUp => "volume up".to_owned(),
            GestureAction::VolumeDown => "volume down".to_owned(),
            GestureAction::GameMode => "game mode".to_owned(),
            GestureAction::Unknown(raw) => format!("function {raw:#04x}"),
        }
    }
}

/// What a model's hold (long press) is (PN-OPPO-250, PN-OPPO-251).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hold {
    /// The model lists no hold.
    None,
    /// A choice of functions, as a tap's: the options mask.
    Options(u32),
    /// The hold cycles noise control (its function is `08`); which modes it cycles is another
    /// command (`0x0404 02 …`), not sent. Read only.
    NoiseCycle,
    /// Each bud's hold is a choice of none, the noise cycle, voice assistant or game mode: the
    /// model's hold mask.
    PerBud(u32),
    /// One hold for both buds, an entry of its own (`04 01 04 <fn>`): not ported.
    BothBuds,
}

/// One model's gestures: the options mask of each tap (0: the model lists no such tap) and the
/// hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GestureRow {
    /// The model's product id.
    pub product_id: u32,
    /// The single tap's options mask.
    pub single: u32,
    /// The double tap's options mask.
    pub double: u32,
    /// The triple tap's options mask.
    pub triple: u32,
    /// The hold.
    pub hold: Hold,
}

/// A tap's (or an option hold's) mask bits and their functions, in the source's order
/// (PN-OPPO-250). The bits of the slide's volume and track functions (1024, 2048) are left out: no
/// tap offers them. So is switch device (4096): its byte is disputed (docs/oppo-id-audit.md "Disputed bytes").
const TAP_BITS: [(u32, GestureAction); 8] = [
    (512, GestureAction::None),
    (4, GestureAction::PlayPause),
    (32, GestureAction::PreviousTrack),
    (64, GestureAction::NextTrack),
    (1, GestureAction::VoiceAssistant),
    (8, GestureAction::VolumeUp),
    (16, GestureAction::VolumeDown),
    (8192, GestureAction::GameMode),
];

/// A per-bud hold's mask bits and their functions, in the source's order (PN-OPPO-251).
const HOLD_BITS: [(u32, GestureAction); 4] = [
    (512, GestureAction::None),
    (128, GestureAction::NoiseControlCycle),
    (1, GestureAction::VoiceAssistant),
    (8192, GestureAction::GameMode),
];

fn from_mask(mask: u32, bits: &[(u32, GestureAction)]) -> Vec<GestureAction> {
    bits.iter()
        .filter(|(bit, _)| mask & bit != 0)
        .map(|(_, action)| *action)
        .collect()
}

impl GestureRow {
    /// Whether the model has `gesture` (a hold for both buds at once is not one of ours).
    #[must_use]
    pub fn has(&self, gesture: Gesture) -> bool {
        match gesture {
            Gesture::SingleTap => self.single != 0,
            Gesture::DoubleTap => self.double != 0,
            Gesture::TripleTap => self.triple != 0,
            Gesture::LongPress => match self.hold {
                Hold::Options(_) | Hold::NoiseCycle | Hold::PerBud(_) => true,
                Hold::None | Hold::BothBuds => false,
            },
        }
    }

    /// The functions the model's `gesture` offers, in the source's order; none for a gesture it
    /// lacks or a hold that only cycles noise control.
    #[must_use]
    pub fn offered(&self, gesture: Gesture) -> Vec<GestureAction> {
        match gesture {
            Gesture::SingleTap => from_mask(self.single, &TAP_BITS),
            Gesture::DoubleTap => from_mask(self.double, &TAP_BITS),
            Gesture::TripleTap => from_mask(self.triple, &TAP_BITS),
            Gesture::LongPress => match self.hold {
                Hold::Options(mask) => from_mask(mask, &TAP_BITS),
                Hold::PerBud(mask) => from_mask(mask, &HOLD_BITS),
                Hold::None | Hold::NoiseCycle | Hold::BothBuds => Vec::new(),
            },
        }
    }
}

/// The `OnePlus` Buds and Buds Z: previous and next are `04` and `05` (PN-OPPO-249).
const OLD_TRACK_BYTES: [u32; 2] = [0x06_0414, 0x06_0814];

/// The rows whose gestures are not ported: the neckbands with one button (realme Buds Wireless 3
/// Neo, 5 ANC, 6 Neo, 6, 6 ANC; PN-OPPO-251, PN-OPPO-362 to PN-OPPO-366), and the realme Buds Air
/// Pro, whose table answers only a read with a payload of its own and leaves out a gesture set to
/// none (PN-OPPO-248, PN-OPPO-367); and the realme Buds Air 3 and Air 3 Neo, whose gestures only the
/// maker's data lists (`Omega-Destroyer/PairFree` 629c134, `data/oneplus/realme.json` L10892-L11136 and
/// L11176-L11416).
const NOT_PORTED: [u32; 8] = [
    0x05_0C12, 0x05_1412, 0x05_1812, 0x05_1C52, 0x05_2052, 0x20_0006, 0x06_0812, 0x06_1812,
];

impl OppoModel {
    /// The model's gestures; `None` where the source lists none of ours, or they are not ported
    /// ([`Self::gestures_not_ported`]).
    #[must_use]
    pub fn gestures(&self) -> Option<&'static GestureRow> {
        table::GESTURE_ROWS
            .iter()
            .find(|row| row.product_id == self.product_id)
    }

    /// The source lists gestures for the model and this app leaves them out on purpose: one button
    /// on a neckband, or a table that needs a read of its own (PN-OPPO-248, PN-OPPO-251).
    #[must_use]
    pub fn gestures_not_ported(&self) -> bool {
        NOT_PORTED.contains(&self.product_id)
    }

    /// Previous and next are `04` and `05` on this model ([`GestureAction::byte`]).
    #[must_use]
    pub fn old_track_bytes(&self) -> bool {
        OLD_TRACK_BYTES.contains(&self.product_id)
    }
}

/// One entry of the gesture table (PN-OPPO-248).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GestureEntry {
    /// The bud: `01` left, `02` right, `04` both.
    pub dev: u8,
    /// The button: `01` the main gestures, `06` the on-call group.
    pub button: u8,
    /// The gesture: `01` to `06`.
    pub act: u8,
    /// The function.
    pub function: u8,
}

/// The on-call group's button, which is never a gesture of ours.
const ON_CALL: u8 = 0x06;

/// What a table says about one gesture of one bud.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableValue {
    /// The table has no entry for it.
    Missing,
    /// Every entry of it has this function byte.
    One(u8),
    /// Its entries have different functions.
    Disagree,
}

fn entries_of(
    entries: &[GestureEntry],
    side: Side,
    gesture: Gesture,
) -> impl Iterator<Item = &GestureEntry> {
    entries
        .iter()
        .filter(move |e| e.dev == side.dev() && e.act == gesture.act() && e.button != ON_CALL)
}

/// The function byte `entries` give `side`'s `gesture`, outside the on-call group.
#[must_use]
pub fn value_in(entries: &[GestureEntry], side: Side, gesture: Gesture) -> TableValue {
    let mut functions = entries_of(entries, side, gesture).map(|e| e.function);
    match functions.next() {
        None => TableValue::Missing,
        Some(first) if functions.all(|f| f == first) => TableValue::One(first),
        Some(_) => TableValue::Disagree,
    }
}

/// The buttons that hold `side`'s `gesture` in `entries`, outside the on-call group, as a mask
/// (bit `n` for button `n`). `None` when there is none, or one is not a button `01` to `05`, which
/// no write of ours carries.
#[must_use]
pub fn buttons_of(entries: &[GestureEntry], side: Side, gesture: Gesture) -> Option<u8> {
    let mut mask = 0_u8;
    for entry in entries_of(entries, side, gesture) {
        if !(0x01..=0x05).contains(&entry.button) {
            return None;
        }
        mask |= 1 << entry.button;
    }
    (mask != 0).then_some(mask)
}

#[cfg(test)]
mod tests;
