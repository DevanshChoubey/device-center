//! What each key or button of a mouse or keyboard does, as every layer names it.
//!
//! What a device reports is a [`KeyMap`]. What a person may ask for is a [`KeyChange`], and only for a place whose
//! [`KeyOffer`] has no reason against it.

use serde::{Deserialize, Serialize};

use crate::by_depth::{ByDepth, DepthJobs};
use crate::layers::{KeyLayers, LayerKey};

/// The place of a key or button: the number its device gives it. A keyboard whose layers can all be changed counts
/// through all of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct KeyPosition(pub u16);

impl KeyPosition {
    /// How far apart the places of two layers of a mouse are.
    const LAYER: u16 = 0x100;

    /// The place `position` of a mouse in `layer`, where 0 is the normal one.
    #[must_use]
    pub fn in_layer(layer: u8, position: u8) -> Self {
        let base = u16::from(layer).saturating_mul(Self::LAYER);
        Self(base.saturating_add(position.into()))
    }

    /// The layer and the place in it, of a mouse.
    #[must_use]
    pub fn of_layer(self) -> (u8, u8) {
        let [layer, position] = self.0.to_be_bytes();
        (layer, position)
    }
}

impl From<u8> for KeyPosition {
    fn from(position: u8) -> Self {
        Self(position.into())
    }
}

/// Some keys of one keyboard, for a change of all of them at once. In the order of their places, whatever order they were added in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct KeySet([u64; 4]);

impl KeySet {
    /// These keys. `None` for a place no keyboard with such a change has: they count to 255.
    #[must_use]
    pub fn of(keys: impl IntoIterator<Item = KeyPosition>) -> Option<Self> {
        let mut set = Self::default();
        for key in keys {
            let (at, bit) = Self::place(key)?;
            *set.0.get_mut(at)? |= bit;
        }
        Some(set)
    }

    fn place(KeyPosition(key): KeyPosition) -> Option<(usize, u64)> {
        let bit = 1_u64.checked_shl(u32::from(key % 64))?;
        let at = usize::from(key / 64);
        (at < 4).then_some((at, bit))
    }

    /// Whether `key` is one of them.
    #[must_use]
    pub fn contains(&self, key: KeyPosition) -> bool {
        Self::place(key).is_some_and(|(at, bit)| self.0.get(at).is_some_and(|w| w & bit != 0))
    }

    /// The same with `key`, or without it when it is one of them.
    #[must_use]
    pub fn toggled(mut self, key: KeyPosition) -> Self {
        if let Some((at, bit)) = Self::place(key)
            && let Some(word) = self.0.get_mut(at)
        {
            *word ^= bit;
        }
        self
    }

    /// Each of them.
    pub fn iter(&self) -> impl Iterator<Item = KeyPosition> + use<> {
        let set = *self;
        (0..=255).map(KeyPosition).filter(move |k| set.contains(*k))
    }

    /// How many they are.
    #[must_use]
    pub fn len(&self) -> usize {
        self.iter().count()
    }

    /// Whether there is none.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0 == [0; 4]
    }
}

/// What a key of a keyboard can do besides typing one key, playing media and what [`MouseFunction`] has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct MoreKeys {
    /// It can click and scroll as a mouse.
    pub mouse: bool,
    /// How many of Ctrl, Shift, Alt and Win one key can hold together with another one. 0 where that is not offered on the page.
    pub held: u8,
    /// The layers that a key can lead to, on a keyboard where that is known.
    pub layers: Option<KeyLayers>,
    /// Nobody is known to have tried these on the model.
    pub not_tried: bool,
    /// The profiles of a keyboard whose keys are kept by profile, where another one can be put in use from here.
    pub profiles: Option<KeyProfiles>,
    /// Keys with half of a second job, as a change leaves them that was cut off. Taking the job off gives them back what they had. A
    /// change leaves two such keys at most; where there are more, the others show once these are mended.
    pub half: [Option<KeyPosition>; 2],
    /// Which computer the keymap in use is for.
    pub keys_for: KeysFor,
    /// The saved copy does not say which keys it is of, so no key is changed against it until a new one is made.
    pub no_keys_in_copy: bool,
    /// The keys of changes that the keyboard did not confirm and that are not known to be whole since.
    pub unfinished: KeySet,
}

/// The computer a keymap is for, on a keyboard that has one for each.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum KeysFor {
    /// Windows and Linux, and every keyboard that does not say.
    #[default]
    Windows,
    /// A Mac. Nothing says what its keys did when the keyboard was new.
    Mac,
}

/// The profiles that a keyboard goes through, and which one is in use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyProfiles {
    /// The one in use, counted from 0 in the order the keyboard has them.
    pub in_use: u8,
    /// How many there are.
    pub count: u8,
    /// Nobody is known to have changed the one in use on the model.
    pub not_tried: bool,
}

/// A button of a mouse, or a step of its wheel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum MouseButton {
    /// The main button.
    Left,
    /// The second button.
    Right,
    /// The wheel, pressed.
    Middle,
    /// One page back.
    Back,
    /// One page forward.
    Forward,
    /// The wheel, one step up.
    WheelUp,
    /// The wheel, one step down.
    WheelDown,
}

/// A media key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum MediaKey {
    /// Louder.
    VolumeUp,
    /// Quieter.
    VolumeDown,
    /// Sound off and on.
    Mute,
    /// Play and pause.
    PlayPause,
    /// The next track.
    Next,
    /// The track before.
    Previous,
    /// Stop.
    Stop,
}

impl MediaKey {
    /// Every one of them.
    pub const ALL: [Self; 7] = [
        Self::VolumeUp,
        Self::VolumeDown,
        Self::Mute,
        Self::PlayPause,
        Self::Next,
        Self::Previous,
        Self::Stop,
    ];

    /// Its number on the consumer page (0C) of the USB HID usage tables.
    #[must_use]
    pub fn usage(self) -> u16 {
        match self {
            Self::VolumeUp => 0xE9,
            Self::VolumeDown => 0xEA,
            Self::Mute => 0xE2,
            Self::PlayPause => 0xCD,
            Self::Next => 0xB5,
            Self::Previous => 0xB6,
            Self::Stop => 0xB7,
        }
    }

    /// The one with this number.
    #[must_use]
    pub fn from_usage(usage: u16) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.usage() == usage)
    }
}

/// A key of a keyboard, with the modifiers held with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "(u8, u8)", into = "(u8, u8)")]
pub struct KeyStroke {
    modifiers: u8,
    usage: u8,
}

impl KeyStroke {
    /// `modifiers` has one bit each for the left Ctrl, Shift, Alt and Win, then the right ones. `usage` is the
    /// number on the keyboard page (07) of the USB HID usage tables, or 0 for modifiers alone.
    ///
    /// `None` for nothing at all, and for a number that is not an ordinary key: the power key, and those a
    /// keyboard reports errors with. A modifier is a bit, not a number.
    #[must_use]
    pub fn new(modifiers: u8, usage: u8) -> Option<Self> {
        let key = matches!(usage, 0x04..=0x65 | 0x68..=0x73) || (usage == 0 && modifiers != 0);
        key.then_some(Self { modifiers, usage })
    }

    /// The modifiers.
    #[must_use]
    pub fn modifiers(self) -> u8 {
        self.modifiers
    }

    /// The key; 0 for modifiers alone.
    #[must_use]
    pub fn usage(self) -> u8 {
        self.usage
    }
}

impl TryFrom<(u8, u8)> for KeyStroke {
    type Error = &'static str;

    fn try_from((modifiers, usage): (u8, u8)) -> Result<Self, Self::Error> {
        Self::new(modifiers, usage).ok_or("not a key")
    }
}

impl From<KeyStroke> for (u8, u8) {
    fn from(key: KeyStroke) -> Self {
        (key.modifiers, key.usage)
    }
}

/// Something the computer does, asked for with a key of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ComputerKey {
    /// The screen gets brighter.
    ScreenBrighter,
    /// The screen gets darker.
    ScreenDarker,
    /// The browser, with its start page.
    Browser,
    /// The program for mail.
    Mail,
    /// The calculator.
    Calculator,
    /// It goes to sleep.
    Sleep,
    /// It wakes up.
    Wake,
}

impl ComputerKey {
    /// Those with a number on the consumer page (0C) of the USB HID usage tables, as media keys have. The other two are of another
    /// page.
    pub const OF_MEDIA: [Self; 5] = [
        Self::ScreenBrighter,
        Self::ScreenDarker,
        Self::Browser,
        Self::Mail,
        Self::Calculator,
    ];

    /// Its number on the consumer page; `None` for one that has none there.
    #[must_use]
    pub fn usage(self) -> Option<u16> {
        match self {
            Self::ScreenBrighter => Some(0x6F),
            Self::ScreenDarker => Some(0x70),
            Self::Browser => Some(0x0223),
            Self::Mail => Some(0x018A),
            Self::Calculator => Some(0x0192),
            Self::Sleep | Self::Wake => None,
        }
    }

    /// The one with this number.
    #[must_use]
    pub fn from_usage(usage: u16) -> Option<Self> {
        let mut all = Self::OF_MEDIA.into_iter();
        all.find(|k| k.usage() == Some(usage))
    }
}

/// Something a button does to the mouse itself, or to the computer without being a key for text or sound, and that can be chosen where
/// the device has it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum MouseFunction {
    /// The next higher DPI stage.
    DpiUp,
    /// The next lower one.
    DpiDown,
    /// The next stage, and after the last one the first.
    DpiNext,
    /// The stage that the mouse keeps for this ([`InputField::DpiShift`](crate::input::InputField::DpiShift)), while
    /// the button is held.
    DpiShift,
    /// This DPI while the button is held.
    DpiHeld(u16),
    /// The next profile, and after the last one the first.
    ProfileNext,
    /// The profile before, and before the first one the last.
    ProfilePrevious,
    /// Something the computer does.
    Computer(ComputerKey),
    /// The wheel's tilt to the left.
    ScrollLeft,
    /// The wheel's tilt to the right.
    ScrollRight,
    /// The other buttons do what they have in the second layer, while the button is held.
    LayerHeld,
    /// What a key of a keyboard does with its layers, or by how long it is pressed.
    Layers(LayerKey),
}

/// Something a key does that can be shown and not chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum OtherAction {
    /// It changes the resolution.
    Dpi,
    /// It changes the profile.
    Profile,
    /// It changes how the wheel turns.
    WheelMode,
    /// It scrolls sideways.
    Tilt,
    /// The other keys do something else, while it is held or from then on.
    Layer,
    /// It repeats a button or key while held.
    Repeat,
    /// It plays a macro.
    Macro,
    /// It does more than one thing, by how it is pressed.
    ByPress,
    /// Something this program does not know.
    Unknown,
}

/// What a key or button does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum KeyAction {
    /// It types a key.
    Key(KeyStroke),
    /// It is a mouse button.
    Mouse(MouseButton),
    /// It is a media key.
    Media(MediaKey),
    /// It changes something in the mouse itself.
    Function(MouseFunction),
    /// Nothing.
    Off,
    /// Something that cannot be chosen here.
    Other(OtherAction),
}

/// What a person asks a key or button to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum KeyChange {
    /// It types a key.
    Key(KeyStroke),
    /// It is a mouse button.
    Mouse(MouseButton),
    /// It is a media key.
    Media(MediaKey),
    /// It changes something in the mouse itself.
    Function(MouseFunction),
    /// Nothing.
    Off,
    /// What it did when the backup was made.
    Original,
}

/// The special keys that a page offers, as (modifiers, usage), in its order: Esc, Tab, Caps Lock, Enter, Backspace, Delete, Space,
/// the modifiers alone, Home, End, Page up, Page down and the arrows.
pub const SPECIAL_KEYS: [(u8, u8); 22] = [
    (0, 0x29),
    (0, 0x2B),
    (0, 0x39),
    (0, 0x28),
    (0, 0x2A),
    (0, 0x4C),
    (0, 0x2C),
    (0x01, 0),
    (0x02, 0),
    (0x04, 0),
    (0x08, 0),
    (0x10, 0),
    (0x20, 0),
    (0x40, 0),
    (0, 0x4A),
    (0, 0x4D),
    (0, 0x4B),
    (0, 0x4E),
    (0, 0x52),
    (0, 0x51),
    (0, 0x50),
    (0, 0x4F),
];

/// Every change that a page offers for a button of a mouse, beside what it can do to the mouse itself and several keys that a
/// person puts together.
#[must_use]
pub fn button_changes() -> Vec<KeyChange> {
    let buttons = [
        MouseButton::Left,
        MouseButton::Right,
        MouseButton::Middle,
        MouseButton::Back,
        MouseButton::Forward,
        MouseButton::WheelUp,
        MouseButton::WheelDown,
    ];
    let letters = (0x04..=0x27).chain(0x3A..=0x45).chain(0x68..=0x73);
    let keys = SPECIAL_KEYS
        .into_iter()
        .chain(letters.map(|usage| (0, usage)));
    let keys = keys.filter_map(|(modifiers, usage)| KeyStroke::new(modifiers, usage));
    buttons
        .map(KeyChange::Mouse)
        .into_iter()
        .chain(MediaKey::ALL.map(KeyChange::Media))
        .chain(keys.map(KeyChange::Key))
        .chain([KeyChange::Off])
        .collect()
}

/// What one place does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyBinding {
    /// Which one.
    pub position: KeyPosition,
    /// What it does.
    pub action: KeyAction,
}

/// What every place does, as the device reported it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyMap {
    /// The profile it belongs to, as the device counts them.
    pub profile: u8,
    /// The places, in the order they are shown.
    pub keys: Vec<KeyBinding>,
}

impl KeyMap {
    /// What the place does; `None` when the device has no such place.
    #[must_use]
    pub fn action(&self, position: KeyPosition) -> Option<KeyAction> {
        let key = self.keys.iter().find(|k| k.position == position);
        key.map(|k| k.action)
    }
}

/// A key or button a device has.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyOffer {
    /// Which one.
    pub position: KeyPosition,
    /// What it is called.
    pub name: String,
    /// Why it cannot be changed here; `None` when it can.
    pub read_only: Option<String>,
}

/// How far a magnetic key is pressed, in hundredths of a millimetre.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct PressDepth(pub u16);

/// The depths a device has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DepthLimits {
    /// The least.
    pub min: PressDepth,
    /// The most.
    pub max: PressDepth,
}

impl DepthLimits {
    /// Whether `depth` is one of them.
    #[must_use]
    pub fn contains(self, depth: PressDepth) -> bool {
        (self.min..=self.max).contains(&depth)
    }
}

/// How one magnetic key reacts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyDepth {
    /// Which one.
    pub position: KeyPosition,
    /// How far it is pressed when it counts as pressed.
    pub press: PressDepth,
    /// Whether it also reacts to a change of direction further down.
    pub rapid: bool,
    /// How far it has to move for that; `None` when that was not read.
    pub moves: Option<RapidMoves>,
    /// What it does besides, by how it is pressed; `None` on a model of which that is not known.
    pub job: Option<KeyJob>,
    /// What counts at the bottom of its way; `None` when that was not read.
    pub ends: Option<KeyEnds>,
}

/// What counts at the ends of the way of one magnetic key, as the device counts it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyEnds {
    /// The number for letting go. The sources do not agree from where it counts, so it is only shown as it is. `None` on a keyboard that
    /// has none.
    pub release: Option<RapidMove>,
    /// The dead zone at the bottom: this close to it, movement counts for nothing. 0 is none.
    pub bottom: RapidMove,
    /// The dead zone at the top: the first bit of the way, in which nothing counts. `None` where it is not asked for.
    pub top: Option<RapidMove>,
    /// The most a dead zone at either end can be on this keyboard.
    pub farthest: PressDepth,
}

impl KeyEnds {
    /// The whole way of a key, as the makers' programs have it for each of these keyboards.
    const WAY: u32 = 3300;
    /// What a number for letting go can be at all.
    pub const LET_GO: DepthLimits = DepthLimits {
        min: PressDepth(10),
        max: PressDepth(330),
    };

    /// The most the dead zone can be on this key: with the number for letting go it is never more than the whole way, which is what
    /// the maker's program keeps to. `None` when these two numbers are already none that it would set.
    #[must_use]
    pub fn most(self) -> Option<PressDepth> {
        let PressDepth(farthest) = self.farthest;
        let mut most = u32::from(farthest).saturating_mul(10);
        if let Some(release) = self.release {
            let release = release.thousandths();
            most = most.min(Self::WAY.checked_sub(release).filter(|_| release > 0)?);
        }
        let fits = self.bottom.per_mm > 0 && self.bottom.thousandths() <= most;
        let most = u16::try_from(most / 10).ok()?;
        fits.then_some(PressDepth(most))
    }

    /// What the number for letting go can be on this key, so that it never meets the dead zone. `None` as for [`Self::most`].
    #[must_use]
    pub fn let_go(self) -> Option<DepthLimits> {
        self.most()?;
        let max = Self::WAY.checked_sub(self.bottom.thousandths())? / 10;
        let max = PressDepth(u16::try_from(max).ok()?);
        (self.release?.thousandths() >= 100).then_some(DepthLimits {
            max,
            ..Self::LET_GO
        })
    }
}

/// What a magnetic key does besides its usual job, by how it is pressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum KeyJob {
    /// Nothing.
    None,
    /// While it and `with` are both held, only the one pressed last counts. Also called Snap Tap or SOCD.
    LastWins {
        /// The other key, which has the same job with this one.
        with: KeyPosition,
    },
    /// While it and `with` are both held, not both of them count, in another way than [`Self::LastWins`].
    OneOf {
        /// The other key, which has the same job with this one.
        with: KeyPosition,
        /// Which of them counts.
        counts: Counts,
    },
    /// Held, it is the key it always was; only tapped, it is `tap`. Also called mod-tap.
    TapHold {
        /// What a tap types.
        tap: KeyStroke,
        /// How long a tap is at most, in milliseconds; 0 where the keyboard has its own time ([`KeyJobs::own_tap_time`]).
        within: u16,
    },
    /// One press turns it on and the next one off. Also called toggle.
    Stays {
        /// It is pressed again and again while it is on, and not held.
        repeats: bool,
    },
    /// Up to four things by how deep it is. Also called DKS.
    ByDepth(ByDepth),
    /// Something that can be shown and not chosen here.
    Other,
}

impl KeyJob {
    /// How long a tap can be, in milliseconds: in steps of 10.
    pub const TAP_MS: std::ops::RangeInclusive<u16> = 10..=1000;

    /// The other key, when it is a pair of which not both count.
    #[must_use]
    pub fn partner(self) -> Option<KeyPosition> {
        match self {
            Self::LastWins { with } | Self::OneOf { with, .. } => Some(with),
            Self::None
            | Self::TapHold { .. }
            | Self::Stays { .. }
            | Self::ByDepth(_)
            | Self::Other => None,
        }
    }
}

/// Which of two held keys counts, seen from the key that has the job. That the last one can is [`KeyJob::LastWins`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Counts {
    /// This key.
    This,
    /// The other key.
    Other,
    /// The one that is further down.
    Deeper,
    /// None of them.
    Neither,
}

impl Counts {
    /// The same, seen from the other key.
    #[must_use]
    pub fn turned(self) -> Self {
        match self {
            Self::This => Self::Other,
            Self::Other => Self::This,
            Self::Deeper => Self::Deeper,
            Self::Neither => Self::Neither,
        }
    }
}

/// What is known of the ways of [`KeyJob::OneOf`] on a keyboard that has all of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PairWays {
    /// When one of two held keys is let go the other one counts; and of two that are all the way down never both do.
    Known,
    /// The source tells only which one counts while both are held, and nothing of two that are all the way down.
    WhileHeld,
}

/// How many pairs a keyboard has room for that keeps them by letter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairRoom {
    /// At all.
    pub all: u8,
    /// Without those that are in use.
    pub free: u8,
}

/// Which second jobs a keyboard is known to have, or the person found that it has.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent facts of one keyboard"
)]
pub struct KeyJobs {
    /// Of two keys the last one that is pressed wins.
    pub last_wins: bool,
    /// Another of two keys can win, too; `None` where that is not known.
    pub one_of: Option<PairWays>,
    /// Every key that types one of the two letters belongs to a pair, on every layer, and none can be asked for that needs the depth of a
    /// key. `None` where a pair is two keys, whatever they type.
    #[serde(default)]
    pub by_letter: Option<PairRoom>,
    /// A tap types another key than holding.
    pub tap_hold: bool,
    /// How long a tap is at most is the keyboard's own and cannot be chosen: [`KeyJob::TapHold::within`] is then 0.
    #[serde(default)]
    pub own_tap_time: bool,
    /// A key can do several things by how deep it is; `None` where it cannot, or that is not known.
    #[serde(default)]
    pub by_depth: Option<DepthJobs>,
    /// A press stays until the next one.
    pub stays: bool,
    /// A key that stays is let go, too, when it was held longer. The others keep it down however long it was held.
    pub lets_go: bool,
    /// A press can also come again and again until the next one. Only keyboards without this let a key with a second job be changed otherwise.
    pub repeats: bool,
    /// Nobody is known to have said how they work on this model.
    pub not_tried: bool,
}

impl KeyJobs {
    /// Whether there is one at all.
    #[must_use]
    pub fn any(self) -> bool {
        self.last_wins || self.tap_hold || self.stays || self.by_depth.is_some()
    }
}

/// What a person asks for the second job of a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum JobChange {
    /// It gets this one. It must have none now, or be a pair with the same other key.
    Use(KeyJob),
    /// It has none any more; of two keys of [`KeyJob::LastWins`] or [`KeyJob::OneOf`] both.
    Off,
}

/// A distance as the device counts it. It is shown as it is, also when it is none this app would set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RapidMove {
    /// How many counts.
    pub count: u16,
    /// How many of them are a millimetre.
    pub per_mm: u16,
}

impl RapidMove {
    /// The same in thousandths of a millimetre.
    #[must_use]
    pub fn thousandths(self) -> u32 {
        let all = u32::from(self.count).saturating_mul(1000);
        all.checked_div(self.per_mm.into()).unwrap_or(0)
    }

    /// Whether it is a distance the makers' programs know: more than nothing, and at most 2 mm.
    #[must_use]
    pub fn is_known(self) -> bool {
        self.count > 0 && self.count <= self.per_mm.saturating_mul(2)
    }
}

/// How far a key moves for rapid trigger.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RapidMoves {
    /// Down, until it counts as pressed again.
    pub press: RapidMove,
    /// Up, until it counts as let go.
    pub release: RapidMove,
}

impl RapidMoves {
    /// Whether rapid trigger can be on with both.
    #[must_use]
    pub fn are_known(self) -> bool {
        self.press.is_known() && self.release.is_known()
    }

    /// Whether others can be set, and these put back: a device can hold 0 for a key that never had rapid trigger.
    #[must_use]
    pub fn can_change(self) -> bool {
        [self.press, self.release]
            .iter()
            .all(|m| m.count == 0 || m.is_known())
    }
}

/// The distances of a [`RapidMoves`] that are asked for. One that is `None` stays as it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RapidDistances {
    /// Down, until it counts as pressed again.
    pub press: Option<PressDepth>,
    /// Up, until it counts as let go.
    pub release: Option<PressDepth>,
}

impl RapidDistances {
    /// What each can be set to.
    pub const LIMITS: DepthLimits = DepthLimits {
        min: PressDepth(10),
        max: PressDepth(200),
    };

    /// The same for both.
    #[must_use]
    pub const fn both(distance: PressDepth) -> Self {
        Self {
            press: Some(distance),
            release: Some(distance),
        }
    }

    /// Whether there is one, and it can be set.
    #[must_use]
    pub fn fit(self) -> bool {
        let asked = || [self.press, self.release].into_iter().flatten();
        asked().count() > 0 && asked().all(|d| Self::LIMITS.contains(d))
    }
}

/// A change of how one magnetic key reacts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DepthChange {
    /// It counts as pressed at this depth.
    To(PressDepth),
    /// Whether it also reacts to a change of direction further down.
    Rapid(bool),
    /// How far it has to move for that. Whether it is on stays as it is.
    Distances(RapidDistances),
    /// The dead zone at the bottom, at most [`KeyEnds::most`].
    Bottom(PressDepth),
    /// The number for letting go, inside [`KeyEnds::let_go`]. Only for one key at a time, and only once the person opened it with a trial.
    LetGo(PressDepth),
    /// The dead zone at the top, at most [`KeyEnds::farthest`]. As [`Self::LetGo`], for one key and only once it was opened.
    Top(PressDepth),
    /// Back to what it was in the backup.
    Original,
}

/// Where a second press of a magnetic key starts, further down than the first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SecondPress {
    /// At the very bottom, as the keyboard comes.
    Bottom,
    /// At this depth.
    At(PressDepth),
    /// At a depth that this program does not know in millimetres.
    Other,
}

/// What a magnetic key has besides, on a keyboard with a second press and a guard against slips.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyDeeper {
    /// Which one.
    pub position: KeyPosition,
    /// Where its second press starts.
    pub second: SecondPress,
    /// The least depth at which it can start now, below the first press; `None` when only the bottom is left.
    pub least: Option<PressDepth>,
    /// Whether it must go deeper for a moment after a key next to it was pressed.
    pub guarded: bool,
    /// How much deeper; `None` for something that is none of the values a person can choose.
    pub by: Option<PressDepth>,
}

/// The same of all keys, and what they have in common.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeeperKeys {
    /// Each key that has it.
    pub keys: Vec<KeyDeeper>,
    /// How long a guard lasts, in milliseconds: one time for the whole keyboard.
    pub lasts: u32,
    /// Nobody is known to have changed any of it on this model.
    pub not_tried: bool,
}

impl DeeperKeys {
    /// How much deeper a guarded key can be told to go.
    pub const BY: DepthLimits = DepthLimits {
        min: PressDepth(10),
        max: PressDepth(400),
    };
    /// How long a guard can be told to last, in milliseconds.
    pub const LASTS: std::ops::RangeInclusive<u32> = 1..=1000;

    /// What the key at `position` has.
    #[must_use]
    pub fn of(&self, position: KeyPosition) -> Option<&KeyDeeper> {
        self.keys.iter().find(|k| k.position == position)
    }
}

/// A change of that.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeeperChange {
    /// The second press of the key starts here; `None` is the very bottom.
    Second(Option<PressDepth>),
    /// Whether the key has a guard.
    Guard(bool),
    /// How much deeper it must go then.
    By(PressDepth),
    /// How long a guard lasts, in milliseconds. That is for every key, not only for the one that is named with it.
    Lasts(u32),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stroke_is_an_ordinary_key_or_modifiers() {
        for (modifiers, usage) in [(0, 0x04), (0x01, 0x06), (0x04, 0), (0, 0x65), (0, 0x73)] {
            let key = KeyStroke::new(modifiers, usage).unwrap();
            assert_eq!((key.modifiers(), key.usage()), (modifiers, usage));
            assert_eq!(KeyStroke::try_from(<(u8, u8)>::from(key)), Ok(key));
        }
        // Nothing, the error codes, the power key, and a modifier as a key.
        for (modifiers, usage) in [(0, 0), (0, 1), (1, 3), (0, 0x66), (0, 0x74), (0, 0xE0)] {
            assert_eq!(KeyStroke::new(modifiers, usage), None);
            assert!(KeyStroke::try_from((modifiers, usage)).is_err());
        }
    }

    #[test]
    fn a_set_of_keys_has_each_once_and_in_order() {
        let keys = [255, 14, 0, 64, 14, 63].map(KeyPosition);
        let set = KeySet::of(keys).unwrap();
        let all: Vec<u16> = set.iter().map(|k| k.0).collect();
        assert_eq!((all, set.len()), (vec![0, 14, 63, 64, 255], 5));
        assert!(set.contains(KeyPosition(64)) && !set.contains(KeyPosition(65)));
        assert!(!set.contains(KeyPosition(256)));
        assert_eq!(KeySet::of([KeyPosition(256)]), None);
        let other = set.toggled(KeyPosition(14)).toggled(KeyPosition(15));
        assert!(!other.contains(KeyPosition(14)) && other.contains(KeyPosition(15)));
        assert_eq!(set.toggled(KeyPosition(256)), set);
        assert!(KeySet::default().is_empty() && !set.is_empty());
    }

    #[test]
    fn a_place_of_the_second_layer_is_its_own() {
        for (layer, position, place) in [(0, 4, 4), (1, 4, 0x104), (1, 0x60, 0x160)] {
            let at = KeyPosition::in_layer(layer, position);
            assert_eq!(at, KeyPosition(place));
            assert_eq!(at.of_layer(), (layer, position));
        }
    }

    #[test]
    fn media_keys_have_numbers_of_their_own() {
        for key in MediaKey::ALL {
            assert_eq!(MediaKey::from_usage(key.usage()), Some(key));
        }
        assert_eq!(MediaKey::from_usage(0x30), None);
        // derived-doc: USB HID usage tables 1.5, consumer page: Display Brightness Increment and Decrement, AC Home, AL Email Reader, AL
        // Calculator.
        let numbers = ComputerKey::OF_MEDIA.map(|k| k.usage().unwrap());
        assert_eq!(numbers, [0x6F, 0x70, 0x0223, 0x018A, 0x0192]);
        for key in ComputerKey::OF_MEDIA {
            assert_eq!(ComputerKey::from_usage(key.usage().unwrap()), Some(key));
        }
        assert_eq!(ComputerKey::from_usage(0xE9), None);
    }

    #[test]
    fn a_dead_zone_at_the_bottom_ends_where_letting_go_counts() {
        // derived-upstream: GKihlstadius/hallboard e44694eb, hallboard/magnet.py L70-L73 and L174-L175: 0 to 1.0 mm, and the number for
        // letting go at most 3.3 mm less the dead zone.
        let most = |per_mm, release, bottom| {
            let of = |count| RapidMove { count, per_mm };
            let ends = KeyEnds {
                release: Some(of(release)),
                bottom: of(bottom),
                top: None,
                farthest: PressDepth(100),
            };
            ends.most().map(|PressDepth(most)| most)
        };
        for (release, bottom, expected) in [
            (280, 30, Some(50)),
            (280, 50, Some(50)),
            (280, 51, None),
            (230, 100, Some(100)),
            (50, 0, Some(100)),
            (50, 101, None),
            (330, 0, Some(0)),
            (331, 0, None),
            (0, 30, None),
        ] {
            assert_eq!(most(100, release, bottom), expected, "{release} {bottom}");
        }
        let let_go = |release, bottom| {
            let of = |count| RapidMove { count, per_mm: 100 };
            let ends = KeyEnds {
                release: Some(of(release)),
                bottom: of(bottom),
                top: None,
                farthest: PressDepth(100),
            };
            ends.let_go().map(|l| (l.min.0, l.max.0))
        };
        assert_eq!(let_go(280, 30), Some((10, 300)));
        assert_eq!(let_go(100, 0), Some((10, 330)));
        assert_eq!((let_go(9, 30), let_go(280, 60)), (None, None));
        // derived-upstream: OpenMouse-Project/keyboard-protocol 518e27c7, docs/mchose-support.md L140-L142: 0.5 mm, and no number for letting go.
        let alone = |bottom| {
            let ends = KeyEnds {
                release: None,
                bottom: RapidMove {
                    count: bottom,
                    per_mm: 100,
                },
                top: None,
                farthest: PressDepth(50),
            };
            (ends.most(), ends.let_go())
        };
        assert_eq!(alone(15), (Some(PressDepth(50)), None));
        assert_eq!(alone(51), (None, None));
        // Halves of a hundredth are not rounded up.
        assert_eq!(most(200, 561, 60), Some(49));
        assert_eq!(most(0, 280, 30), None);
    }

    #[test]
    fn a_depth_has_limits_and_a_place_that_is_not_there_does_nothing_known() {
        let limits = DepthLimits {
            min: PressDepth(10),
            max: PressDepth(340),
        };
        assert!(limits.contains(PressDepth(10)) && limits.contains(PressDepth(340)));
        assert!(!limits.contains(PressDepth(9)) && !limits.contains(PressDepth(341)));
        let map = KeyMap {
            profile: 1,
            keys: vec![KeyBinding {
                position: KeyPosition(4),
                action: KeyAction::Off,
            }],
        };
        assert_eq!(map.action(KeyPosition(4)), Some(KeyAction::Off));
        assert_eq!(map.action(KeyPosition(5)), None);
    }
}
