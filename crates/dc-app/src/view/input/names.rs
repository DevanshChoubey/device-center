//! Keys and buttons in words, and the drawing of a keyboard.

use dc_api::input_devices::{
    KeyAction, KeyChange, KeyOffer, KeyPosition, KeyStroke, MediaKey, MouseButton, OtherAction,
};

/// A kind of action to choose from (design/mock/inputs.js `LIST`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    /// Clicks and steps of the wheel.
    Mouse,
    /// Sound and playback.
    Media,
    /// Keys that type nothing.
    Special,
    /// Letters and digits.
    Letters,
    /// F1 to F24.
    FKeys,
    /// Nothing.
    Nothing,
}

/// The kinds a mouse button takes, in the page's order.
pub(super) const OF_A_BUTTON: &[Kind] = &[
    Kind::Mouse,
    Kind::Media,
    Kind::Special,
    Kind::Letters,
    Kind::FKeys,
    Kind::Nothing,
];
/// The kinds a key takes: a keyboard here has no mouse buttons.
pub(super) const OF_A_KEY: &[Kind] = &[
    Kind::Special,
    Kind::Letters,
    Kind::FKeys,
    Kind::Media,
    Kind::Nothing,
];

const LEFT_CTRL: u8 = 0x01;
const LEFT_SHIFT: u8 = 0x02;
const LEFT_ALT: u8 = 0x04;
const LEFT_WIN: u8 = 0x08;
const RIGHT_CTRL: u8 = 0x10;
const RIGHT_SHIFT: u8 = 0x20;
const RIGHT_ALT: u8 = 0x40;
const RIGHT_WIN: u8 = 0x80;

/// The modifiers, as `KeyStroke` counts them.
const MODIFIERS: [(u8, &str); 8] = [
    (LEFT_CTRL, "Left Ctrl"),
    (LEFT_SHIFT, "Left Shift"),
    (LEFT_ALT, "Left Alt"),
    (LEFT_WIN, "Left Win"),
    (RIGHT_CTRL, "Right Ctrl"),
    (RIGHT_SHIFT, "Right Shift"),
    (RIGHT_ALT, "Right Alt"),
    (RIGHT_WIN, "Right Win"),
];

/// The special keys, as (modifiers, usage), in the page's order.
const SPECIAL: [(u8, u8); 22] = [
    (0, 0x29),
    (0, 0x2B),
    (0, 0x39),
    (0, 0x28),
    (0, 0x2A),
    (0, 0x4C),
    (0, 0x2C),
    (LEFT_CTRL, 0),
    (LEFT_SHIFT, 0),
    (LEFT_ALT, 0),
    (LEFT_WIN, 0),
    (RIGHT_CTRL, 0),
    (RIGHT_SHIFT, 0),
    (RIGHT_ALT, 0),
    (0, 0x4A),
    (0, 0x4D),
    (0, 0x4B),
    (0, 0x4E),
    (0, 0x52),
    (0, 0x51),
    (0, 0x50),
    (0, 0x4F),
];

impl Kind {
    /// Its label.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Mouse => "Mouse",
            Self::Media => "Media",
            Self::Special => "Special keys",
            Self::Letters => "Letters, digits",
            Self::FKeys => "F keys",
            Self::Nothing => "Nothing",
        }
    }

    /// What can be chosen of it.
    pub(super) fn changes(self) -> Vec<KeyChange> {
        let keys = |usages: &mut dyn Iterator<Item = (u8, u8)>| {
            let strokes = usages.filter_map(|(modifiers, usage)| KeyStroke::new(modifiers, usage));
            strokes.map(KeyChange::Key).collect()
        };
        match self {
            Self::Mouse => [
                MouseButton::Left,
                MouseButton::Right,
                MouseButton::Middle,
                MouseButton::Back,
                MouseButton::Forward,
                MouseButton::WheelUp,
                MouseButton::WheelDown,
            ]
            .map(KeyChange::Mouse)
            .to_vec(),
            Self::Media => [
                MediaKey::Mute,
                MediaKey::VolumeDown,
                MediaKey::VolumeUp,
                MediaKey::PlayPause,
                MediaKey::Previous,
                MediaKey::Next,
                MediaKey::Stop,
            ]
            .map(KeyChange::Media)
            .to_vec(),
            Self::Special => keys(&mut SPECIAL.into_iter()),
            // A to Z, then 0, which comes after 9 in the table, to 9.
            Self::Letters => keys(
                &mut (0x04..=0x1D)
                    .chain([0x27])
                    .chain(0x1E..=0x26)
                    .map(|u| (0, u)),
            ),
            Self::FKeys => keys(&mut (0x3A..=0x45).chain(0x68..=0x73).map(|u| (0, u))),
            Self::Nothing => vec![KeyChange::Off],
        }
    }
}

/// The action a change asks for; `None` for the original, which only its copy knows.
pub(super) fn action_of(change: KeyChange) -> Option<KeyAction> {
    match change {
        KeyChange::Key(key) => Some(KeyAction::Key(key)),
        KeyChange::Mouse(button) => Some(KeyAction::Mouse(button)),
        KeyChange::Media(key) => Some(KeyAction::Media(key)),
        KeyChange::Off => Some(KeyAction::Off),
        KeyChange::Original => None,
    }
}

/// The name of a key on a US keyboard.
///
/// derived-doc: the keyboard page (07) of the USB HID usage tables, as the crate `hut` 0.6.0 generates it from them,
/// <https://crates.io/crates/hut/0.6.0>, 2026-12-23.
fn usage_name(usage: u8) -> String {
    let after = |first: u8, letter: u8| {
        char::from(letter.saturating_add(usage.saturating_sub(first))).to_string()
    };
    let number = |first: u8, from: u8| from.saturating_add(usage.saturating_sub(first));
    let name = match usage {
        0x04..=0x1D => return after(0x04, b'A'),
        0x1E..=0x26 => return after(0x1E, b'1'),
        0x3A..=0x45 => return format!("F{}", number(0x3A, 1)),
        0x68..=0x73 => return format!("F{}", number(0x68, 13)),
        0x59..=0x61 => return format!("Keypad {}", number(0x59, 1)),
        0x27 => "0",
        0x28 => "Enter",
        0x29 => "Escape",
        0x2A => "Backspace",
        0x2B => "Tab",
        0x2C => "Space",
        0x2D => "Minus",
        0x2E => "Equals",
        0x2F => "Left bracket",
        0x30 => "Right bracket",
        0x31 => "Backslash",
        0x32 => "Hash, beside Enter",
        0x33 => "Semicolon",
        0x34 => "Quote",
        0x35 => "Backquote",
        0x36 => "Comma",
        0x37 => "Full stop",
        0x38 => "Slash",
        0x39 => "Caps Lock",
        0x46 => "Print Screen",
        0x47 => "Scroll Lock",
        0x48 => "Pause",
        0x49 => "Insert",
        0x4A => "Home",
        0x4B => "Page Up",
        0x4C => "Delete",
        0x4D => "End",
        0x4E => "Page Down",
        0x4F => "Right",
        0x50 => "Left",
        0x51 => "Down",
        0x52 => "Up",
        0x53 => "Num Lock",
        0x54 => "Keypad slash",
        0x55 => "Keypad star",
        0x56 => "Keypad minus",
        0x57 => "Keypad plus",
        0x58 => "Keypad Enter",
        0x62 => "Keypad 0",
        0x63 => "Keypad point",
        0x64 => "Backslash, beside Left Shift",
        0x65 => "Menu",
        // `KeyStroke` has no other.
        _ => return format!("Key {usage}"),
    };
    name.to_owned()
}

fn stroke_name(key: KeyStroke) -> String {
    let held = MODIFIERS
        .iter()
        .filter(|(bit, _)| key.modifiers() & bit != 0);
    let mut parts: Vec<String> = held.map(|(_, name)| (*name).to_owned()).collect();
    if key.usage() != 0 {
        parts.push(usage_name(key.usage()));
    }
    parts.join(" + ")
}

/// What an action is called in a list.
pub(super) fn action_name(action: KeyAction) -> String {
    let name = match action {
        KeyAction::Key(key) => return stroke_name(key),
        KeyAction::Mouse(button) => match button {
            MouseButton::Left => "Left click",
            MouseButton::Right => "Right click",
            MouseButton::Middle => "Middle click",
            MouseButton::Back => "Back",
            MouseButton::Forward => "Forward",
            MouseButton::WheelUp => "Scroll up",
            MouseButton::WheelDown => "Scroll down",
        },
        KeyAction::Media(key) => match key {
            MediaKey::VolumeUp => "Volume up",
            MediaKey::VolumeDown => "Volume down",
            MediaKey::Mute => "Mute",
            MediaKey::PlayPause => "Play or pause",
            MediaKey::Next => "Next track",
            MediaKey::Previous => "Previous track",
            MediaKey::Stop => "Stop",
        },
        KeyAction::Off => "Does nothing",
        KeyAction::Other(other) => match other {
            OtherAction::Dpi => "Changes the DPI",
            OtherAction::Profile => "Changes the profile",
            OtherAction::WheelMode => "Switches the wheel mode",
            OtherAction::Layer => "Makes other keys do something else while held",
            OtherAction::Repeat => "Repeats while held",
            OtherAction::Macro => "Plays a macro",
            OtherAction::ByPress => "Does more than one thing, by how it is pressed",
            OtherAction::Unknown => "Does something Device Center does not know",
        },
    };
    name.to_owned()
}

/// The same after "Does now:" or "Still": a phrase starts small.
pub(super) fn in_a_sentence(action: KeyAction) -> String {
    match action {
        KeyAction::Off => "nothing".to_owned(),
        KeyAction::Key(_) | KeyAction::Mouse(_) | KeyAction::Media(_) => action_name(action),
        KeyAction::Other(_) => {
            let name = action_name(action);
            let mut letters = name.chars();
            letters.next().map_or_else(String::new, |first| {
                first.to_lowercase().chain(letters).collect()
            })
        }
    }
}

/// The line about what a key did before its first change here.
pub(super) fn original_line(action: KeyAction) -> String {
    let what = in_a_sentence(action);
    match action {
        KeyAction::Key(_) | KeyAction::Mouse(_) | KeyAction::Media(_) => {
            format!("The original is {what}.")
        }
        KeyAction::Off | KeyAction::Other(_) => format!("The original: {what}."),
    }
}

/// An action on a cap of the drawing.
fn short(action: KeyAction) -> String {
    let name = match action {
        KeyAction::Key(key) => match (key.modifiers(), key.usage()) {
            (0, usage) => {
                let name = usage_name(usage);
                let on_cap = CAPS.iter().find(|c| c.full == name);
                return on_cap.map_or(name, |c| c.print.to_owned());
            }
            (LEFT_CTRL | RIGHT_CTRL, 0) => "Ctrl",
            (LEFT_SHIFT | RIGHT_SHIFT, 0) => "Shift",
            (LEFT_ALT | RIGHT_ALT, 0) => "Alt",
            (LEFT_WIN | RIGHT_WIN, 0) => "Win",
            // With modifiers held: the card below the drawing says all of it.
            (_, _) => "\u{2026}",
        },
        KeyAction::Media(key) => match key {
            MediaKey::VolumeUp => "Vol+",
            MediaKey::VolumeDown => "Vol\u{2212}",
            MediaKey::Mute => "Mute",
            MediaKey::PlayPause => "Play",
            MediaKey::Next => "Next",
            MediaKey::Previous => "Prev",
            MediaKey::Stop => "Stop",
        },
        KeyAction::Off => "None",
        KeyAction::Mouse(_) | KeyAction::Other(_) => "\u{2026}",
    };
    name.to_owned()
}

/// A key whose cap says less than its name, or that is wider than a letter.
struct Cap {
    /// As the service names it.
    name: &'static str,
    /// In words.
    full: &'static str,
    /// On the key.
    print: &'static str,
    /// In quarters of a letter's width; 0 for one that takes what its row has left.
    width: u8,
}

const fn cap(name: &'static str, full: &'static str, print: &'static str, width: u8) -> Cap {
    Cap {
        name,
        full,
        print,
        width,
    }
}

const CAPS: [Cap; 34] = [
    cap("Esc", "Escape", "Esc", 4),
    cap("`", "Backquote", "`", 4),
    cap("-", "Minus", "-", 4),
    cap("=", "Equals", "=", 4),
    cap("Backspace", "Backspace", "Backspace", 8),
    cap("Tab", "Tab", "Tab", 6),
    cap("[", "Left bracket", "[", 4),
    cap("]", "Right bracket", "]", 4),
    cap("\\", "Backslash", "\\", 6),
    cap("Caps Lock", "Caps Lock", "Caps", 7),
    cap(";", "Semicolon", ";", 4),
    cap("'", "Quote", "'", 4),
    cap("Enter", "Enter", "Enter", 9),
    cap("Left Shift", "Left Shift", "Shift", 9),
    cap(",", "Comma", ",", 4),
    cap(".", "Full stop", ".", 4),
    cap("/", "Slash", "/", 4),
    cap("Right Shift", "Right Shift", "Shift", 0),
    cap("Left Ctrl", "Left Ctrl", "Ctrl", 5),
    cap("Left Win", "Left Win", "Win", 5),
    cap("Left Alt", "Left Alt", "Alt", 5),
    cap("Space", "Space", "Space", 25),
    cap("Right Alt", "Right Alt", "Alt", 0),
    cap("Fn", "Fn", "Fn", 0),
    cap("Menu", "Menu", "Menu", 0),
    cap("Right Ctrl", "Right Ctrl", "Ctrl", 0),
    cap("Delete", "Delete", "Del", 4),
    cap("Page Up", "Page Up", "PgUp", 4),
    cap("Page Down", "Page Down", "PgDn", 4),
    cap("Up", "Up", "\u{2191}", 4),
    cap("Left", "Left", "\u{2190}", 4),
    cap("Down", "Down", "\u{2193}", 4),
    cap("Right", "Right", "\u{2192}", 4),
    cap("Insert", "Insert", "Ins", 4),
];

fn known(offer: &KeyOffer) -> Option<&'static Cap> {
    CAPS.iter().find(|c| c.name == offer.name)
}

/// The name of a key in words: "Minus", not "-".
pub(super) fn full_name(offer: &KeyOffer) -> String {
    known(offer).map_or_else(|| offer.name.clone(), |c| c.full.to_owned())
}

/// What is printed on it.
pub(super) fn printed(offer: &KeyOffer) -> String {
    known(offer).map_or_else(|| offer.name.clone(), |c| c.print.to_owned())
}

/// What its cap shows: what is printed on it, unless it does something else.
pub(super) fn on_cap(offer: &KeyOffer, action: Option<KeyAction>) -> String {
    match action {
        Some(action) if action_name(action) != full_name(offer) && offer.name != "Fn" => {
            short(action)
        }
        Some(_) | None => printed(offer),
    }
}

/// The keys of a drawing by row, each as its index in the offers and its width in quarters of a letter's.
pub type Board = Vec<Vec<(usize, u8)>>;

/// How many rows the places of a keyboard count: a place is its column times this, and its row.
const ROWS: u8 = 6;
/// The width of a letter, in quarters of it.
const LETTER: u8 = 4;

/// The drawing of a keyboard. `None` when its places are not the grid that every keyboard whose keys are known
/// here has: five keys whose place on every such keyboard is the same say whether they are.
pub(super) fn board(offers: &[KeyOffer]) -> Option<Board> {
    let fits = |(name, place): (&str, u8)| {
        let mut all = offers.iter();
        all.any(|o| o.name == name && o.position == KeyPosition(place))
    };
    let anchors = [
        ("Tab", 2),
        ("Caps Lock", 3),
        ("Left Shift", 4),
        ("Left Ctrl", 5),
        ("Space", 41),
    ];
    if !anchors.into_iter().all(fits) {
        return None;
    }
    let mut rows: Vec<Vec<(usize, u8, u8)>> = vec![Vec::new(); usize::from(ROWS)];
    for (index, offer) in offers.iter().enumerate() {
        let KeyPosition(place) = offer.position;
        let width = known(offer).map_or(LETTER, |c| c.width);
        let row = rows.get_mut(usize::from(place.checked_rem(ROWS)?))?;
        row.push((index, place, width));
    }
    let width = |row: &[(usize, u8, u8)]| row.iter().fold(0_u8, |sum, k| sum.saturating_add(k.2));
    // The row of the digits has no key of an unknown width.
    let whole = rows.get(1).map(|row| width(row))?;
    for row in &mut rows {
        row.sort_by_key(|k| k.1);
        let left = whole.checked_sub(width(row))?;
        let open = u8::try_from(row.iter().filter(|k| k.2 == 0).count()).ok()?;
        if let Some(each) = left.checked_div(open) {
            let open = row.iter_mut().filter(|k| k.2 == 0);
            open.for_each(|k| k.2 = each);
        }
        if row.iter().any(|k| k.2 < LETTER) {
            return None;
        }
    }
    let row = |row: Vec<(usize, u8, u8)>| row.into_iter().map(|(i, _, w)| (i, w)).collect();
    let rows = rows.into_iter().filter(|row| !row.is_empty());
    Some(rows.map(row).collect())
}

/// Where the buttons of a mouse are in its drawing (`Art::Buttons`, 300 wide and 390 high), by index in the offers; empty for a mouse that has none here.
pub(super) fn spots(model: Option<&str>, offers: &[KeyOffer]) -> Vec<(usize, [f32; 2])> {
    // The drawing (design/mock/inputs.js `mouseArt`) is of this mouse only.
    if model != Some("Razer Basilisk V3 Pro") {
        return Vec::new();
    }
    let spot = |offer: &KeyOffer| {
        Some(match offer.name.as_str() {
            "Left button" => [104.0, 82.0],
            "Right button" => [196.0, 82.0],
            "Wheel click" => [150.0, 108.0],
            "Back button" => [66.0, 224.0],
            "Forward button" => [66.0, 178.0],
            "Thumb button" => [48.0, 138.0],
            "Wheel tilt left" => [126.0, 134.0],
            "Wheel tilt right" => [174.0, 134.0],
            "DPI button" => [150.0, 168.0],
            _ => return None,
        })
    };
    let at = |(i, offer): (usize, &KeyOffer)| Some((i, spot(offer)?));
    offers.iter().enumerate().filter_map(at).collect()
}
