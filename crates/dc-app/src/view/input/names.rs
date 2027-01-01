//! Keys and buttons in words, and the drawing of a keyboard.

use dc_api::input_devices::{
    ComputerKey, KeyAction, KeyChange, KeyOffer, KeyPosition, KeyStroke, LayerKey, MediaKey,
    MouseButton, MouseFunction, OtherAction,
};

/// A kind of action to choose from (design/mock/inputs.js `LIST`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    /// Clicks and steps of the wheel.
    Mouse,
    /// What the mouse does to itself (design/mock/popular-mice.js).
    Own,
    /// What the app does itself (design/mock/actions.js).
    Actions,
    /// What the mouse stores and plays by itself (design/mock/macros.js).
    Macros,
    /// Sound and playback.
    Media,
    /// Several keys at once (design/mock/layer-keys.js, `several`).
    Several,
    /// Another layer (design/mock/layer-keys.js).
    Layers,
    /// Something else while the key is held.
    TapHold,
    /// What the computer does: its screen, its programs, its sleep.
    Computer,
    /// The profile of a keyboard.
    Profile,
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
    Kind::Actions,
    Kind::Media,
    Kind::Special,
    Kind::Letters,
    Kind::FKeys,
    Kind::Nothing,
];
/// The same on a mouse whose buttons can do something to the mouse itself.
pub(super) const OF_ITS_OWN_BUTTON: &[Kind] = &[
    Kind::Mouse,
    Kind::Own,
    Kind::Actions,
    Kind::Media,
    Kind::Computer,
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
    Kind::Computer,
    Kind::Layers,
    Kind::TapHold,
    Kind::Mouse,
    Kind::Several,
    Kind::Profile,
    Kind::Actions,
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
            Self::Macros => "Macros",
            Self::Own => "DPI and more",
            Self::Actions => "Actions",
            Self::Media => "Media",
            Self::Several => "Several keys",
            Self::Layers => "Layers",
            Self::TapHold => "Tap and hold",
            Self::Computer => "Computer",
            Self::Profile => "Profile",
            Self::Special => "Special keys",
            Self::Letters => "Letters, digits",
            Self::FKeys => "F keys",
            Self::Nothing => "Nothing",
        }
    }

    /// What can be chosen of it, on a mouse with these `functions`.
    pub(super) fn changes(self, functions: &[MouseFunction]) -> Vec<KeyChange> {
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
            // They are the person's, and the page of the button has them. A macro is given in its own way: it is read back first.
            // Several keys are put together first. What a key can do with the layers depends on which one it is.
            Self::Actions | Self::Macros | Self::Several | Self::Layers | Self::TapHold => {
                Vec::new()
            }
            Self::Own | Self::Computer | Self::Profile => {
                let of_it = functions.iter().copied().filter(|f| is_of(*f, self));
                of_it.map(KeyChange::Function).collect()
            }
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

/// Whether the device can do such a thing with one of its `functions`.
fn is_of(function: MouseFunction, kind: Kind) -> bool {
    let computer = matches!(function, MouseFunction::Computer(_));
    let profile = matches!(
        function,
        MouseFunction::ProfileNext | MouseFunction::ProfilePrevious
    );
    match kind {
        Kind::Computer => computer,
        Kind::Profile => profile,
        Kind::Own => !computer,
        Kind::Mouse
        | Kind::Actions
        | Kind::Several
        | Kind::Layers
        | Kind::TapHold
        | Kind::Macros
        | Kind::Media
        | Kind::Special
        | Kind::Letters
        | Kind::FKeys
        | Kind::Nothing => false,
    }
}

/// The action a change asks for; `None` for the original, which only its copy knows.
pub(super) fn action_of(change: KeyChange) -> Option<KeyAction> {
    match change {
        KeyChange::Key(key) => Some(KeyAction::Key(key)),
        KeyChange::Mouse(button) => Some(KeyAction::Mouse(button)),
        KeyChange::Media(key) => Some(KeyAction::Media(key)),
        KeyChange::Function(function) => Some(KeyAction::Function(function)),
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

/// A key with what is held, in words: "Left Shift + F16".
#[must_use]
pub fn stroke_name(key: KeyStroke) -> String {
    let held = MODIFIERS
        .iter()
        .filter(|(bit, _)| key.modifiers() & bit != 0);
    let mut parts: Vec<String> = held.map(|(_, name)| (*name).to_owned()).collect();
    if key.usage() != 0 {
        parts.push(usage_name(key.usage()));
    }
    parts.join(" + ")
}

/// The keys that are held together, one chip each. The keys of the left side are what a person means by "Ctrl".
pub(super) fn chips(key: KeyStroke) -> Vec<String> {
    let held = MODIFIERS
        .iter()
        .filter(|(bit, _)| key.modifiers() & bit != 0);
    let short = |(_, name): &(u8, &str)| name.trim_start_matches("Left ").to_owned();
    let mut chips: Vec<String> = held.map(short).collect();
    if key.usage() != 0 {
        chips.push(usage_name(key.usage()));
    }
    chips
}

/// What the function that leads to the second layer is called.
pub(super) const LAYER_HELD: &str = "Layer 2 while held";

/// What a key of an upper layer that has nothing of its own is called.
pub(super) const BELOW: &str = "Same as the layer below";

/// What a key does with the layers, or while it is held. The page counts them from 1.
fn layer_name(key: LayerKey) -> String {
    let one = |layer: u8| u16::from(layer).saturating_add(1);
    let typed =
        |modifiers, usage| KeyStroke::new(modifiers, usage).map_or_else(String::new, stroke_name);
    match key {
        LayerKey::Below => BELOW.to_owned(),
        LayerKey::Held(layer) => format!("Layer {} while held", one(layer)),
        LayerKey::OnOff(layer) => format!("Layer {} on and off", one(layer)),
        LayerKey::ForNext(layer) => format!("Layer {} for the next key", one(layer)),
        LayerKey::HeldForNext(held) => format!("{} for the next key", typed(held, 0)),
        LayerKey::TapOrHold { tap, held } => {
            format!("{}, {} when held", typed(0, tap), typed(held, 0))
        }
        LayerKey::TapOrLayer { tap, layer } => {
            format!("{}, Layer {} when held", typed(0, tap), one(layer))
        }
    }
}

/// The same on a cap.
fn layer_cap(key: LayerKey) -> String {
    let one = |layer: u8| u16::from(layer).saturating_add(1);
    let typed = |modifiers, usage| {
        let key = KeyStroke::new(modifiers, usage).map(KeyAction::Key);
        key.map_or_else(String::new, short)
    };
    match key {
        LayerKey::Below => "\u{25bd}".to_owned(),
        LayerKey::Held(layer) => format!("L{}", one(layer)),
        LayerKey::OnOff(layer) => format!("L{} on", one(layer)),
        LayerKey::ForNext(layer) => format!("L{} next", one(layer)),
        LayerKey::HeldForNext(held) => format!("{} next", typed(held, 0)),
        LayerKey::TapOrHold { tap, held } => format!("{} {}", typed(0, tap), typed(held, 0)),
        LayerKey::TapOrLayer { tap, layer } => format!("{} L{}", typed(0, tap), one(layer)),
    }
}

fn function_name(function: MouseFunction) -> String {
    let name = match function {
        MouseFunction::DpiUp => "DPI up",
        MouseFunction::DpiDown => "DPI down",
        MouseFunction::DpiNext => "Next DPI stage",
        MouseFunction::DpiShift => "Shift DPI while held",
        MouseFunction::DpiHeld(dpi) => return format!("{dpi} DPI while held"),
        MouseFunction::ProfileNext => "Next profile",
        MouseFunction::ProfilePrevious => "Previous profile",
        MouseFunction::Computer(key) => match key {
            ComputerKey::ScreenBrighter => "Screen brighter",
            ComputerKey::ScreenDarker => "Screen darker",
            ComputerKey::Browser => "Browser",
            ComputerKey::Mail => "Mail",
            ComputerKey::Calculator => "Calculator",
            ComputerKey::Sleep => "Computer sleeps",
            ComputerKey::Wake => "Computer wakes up",
        },
        MouseFunction::ScrollLeft => "Scroll left",
        MouseFunction::ScrollRight => "Scroll right",
        MouseFunction::LayerHeld => LAYER_HELD,
        MouseFunction::Layers(key) => return layer_name(key),
    };
    name.to_owned()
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
        KeyAction::Function(function) => return function_name(function),
        KeyAction::Off => "Does nothing",
        KeyAction::Other(other) => match other {
            OtherAction::Dpi => "Changes the DPI",
            OtherAction::Profile => "Changes the profile",
            OtherAction::WheelMode => "Switches the wheel mode",
            OtherAction::Tilt => "Scrolls sideways",
            OtherAction::Layer => "Makes other keys do something else",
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
        KeyAction::Function(MouseFunction::Layers(LayerKey::Below)) => {
            "the same as the layer below".to_owned()
        }
        KeyAction::Key(_) | KeyAction::Mouse(_) | KeyAction::Media(_) | KeyAction::Function(_) => {
            action_name(action)
        }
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
        KeyAction::Function(MouseFunction::Layers(LayerKey::Below)) => {
            format!("The original: {what}.")
        }
        KeyAction::Key(_) | KeyAction::Mouse(_) | KeyAction::Media(_) | KeyAction::Function(_) => {
            format!("The original is {what}.")
        }
        KeyAction::Off | KeyAction::Other(_) => format!("The original: {what}."),
    }
}

/// An action on a cap of the drawing.
fn short(action: KeyAction) -> String {
    let name = match action {
        KeyAction::Key(key) => match (key.modifiers(), key.usage()) {
            // What is printed on these two is not the same in every country.
            (0, 0x32) => "#",
            (0, 0x64) => "\\",
            (0, usage) => {
                let name = usage_name(usage);
                let on_cap = CAPS.iter().find(|c| c.full == name);
                return on_cap.map_or(name, |c| c.print.to_owned());
            }
            (LEFT_CTRL | RIGHT_CTRL, 0) => "Ctrl",
            (LEFT_SHIFT | RIGHT_SHIFT, 0) => "Shift",
            (LEFT_ALT | RIGHT_ALT, 0) => "Alt",
            (LEFT_WIN | RIGHT_WIN, 0) => "Win",
            (_, 0) => "\u{2026}",
            // With modifiers held: the card below the drawing says all of it.
            (_, usage) => {
                let last = KeyStroke::new(0, usage).map(KeyAction::Key).map(short);
                return last.map_or_else(|| "\u{2026}".to_owned(), |last| format!("+{last}"));
            }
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
        KeyAction::Mouse(button) => match button {
            MouseButton::Left => "Left",
            MouseButton::Right => "Right",
            MouseButton::Middle => "Middle",
            MouseButton::Back => "Back",
            MouseButton::Forward => "Forward",
            MouseButton::WheelUp => "Scroll\u{2191}",
            MouseButton::WheelDown => "Scroll\u{2193}",
        },
        KeyAction::Function(MouseFunction::Layers(key)) => return layer_cap(key),
        KeyAction::Function(_) | KeyAction::Other(_) => "\u{2026}",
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

/// The two keys that only a keyboard with a tall Enter has.
const BESIDE_ENTER: &str = "Key left of Enter";
const BESIDE_Z: &str = "Key left of Z";

const CAPS: [Cap; 45] = [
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
    cap("Print Screen", "Print Screen", "PrtSc", 4),
    cap("Scroll Lock", "Scroll Lock", "ScrLk", 4),
    cap("Num Lock", "Num Lock", "NumLk", 4),
    cap("Right Win", "Right Win", "Win", 0),
    cap("Num /", "Keypad slash", "Num /", 4),
    cap("Num *", "Keypad star", "Num *", 4),
    cap("Num -", "Keypad minus", "Num \u{2212}", 4),
    cap("Num +", "Keypad plus", "Num +", 4),
    cap("Num .", "Keypad point", "Num .", 4),
    cap("Num Enter", "Keypad Enter", "Num \u{21b5}", 4),
    cap("Num 0", "Keypad 0", "Num 0", 4),
];

/// The layer in the name of a key, counted from 1, and the rest of the name: "Layer 2, row 1, column 3: Q".
fn layered(name: &str) -> Option<(u16, &str)> {
    let (layer, rest) = name.strip_prefix("Layer ")?.split_once(", ")?;
    Some((layer.parse().ok()?, rest))
}

/// The layer a key belongs to, on a device that has several.
pub(super) fn layer(offer: &KeyOffer) -> Option<u16> {
    layered(&offer.name).map(|(layer, _)| layer)
}

/// What is printed on a key, as the service names it; `None` when that is not known.
fn print(offer: &KeyOffer) -> Option<&str> {
    match layered(&offer.name) {
        Some((_, rest)) => match rest.split_once(": ") {
            Some((_, label)) => Some(label),
            None if rest.starts_with("row ") => None,
            // A device whose first layer has the names alone.
            None => Some(rest),
        },
        None if offer.name == BESIDE_ENTER || offer.name == BESIDE_Z => None,
        None => Some(&offer.name),
    }
}

fn known(name: &str) -> Option<&'static Cap> {
    CAPS.iter().find(|c| c.name == name)
}

/// What is printed on a key in words: "Minus", not "-".
fn in_words(print: &str) -> String {
    match (known(print), print.strip_prefix("Num ")) {
        (Some(cap), _) => cap.full.to_owned(),
        (None, Some(digit)) => format!("Keypad {digit}"),
        (None, None) => print.to_owned(),
    }
}

/// The name of a key in words. Without its layer: the page shows one at a time.
pub(super) fn full_name(offer: &KeyOffer) -> String {
    match layered(&offer.name) {
        Some((_, rest)) if known(rest).is_some() => in_words(rest),
        Some((_, rest)) => {
            let mut letters = rest.chars();
            letters.next().map_or_else(String::new, |first| {
                first.to_uppercase().chain(letters).collect()
            })
        }
        None => in_words(&offer.name),
    }
}

/// The name of a key where only its place on the keyboard counts, and not a layer: what it types, or its row and column.
pub(super) fn plain_name(offer: &KeyOffer) -> String {
    match (layer(offer), print(offer)) {
        (Some(_), Some(print)) => in_words(print),
        (Some(_) | None, _) => full_name(offer),
    }
}

/// Whether the key is the one that types `letter`.
pub(super) fn is_letter(offer: &KeyOffer, letter: &str) -> bool {
    print(offer) == Some(letter)
}

/// Whether the key does what is printed on it.
pub(super) fn as_printed(offer: &KeyOffer, action: KeyAction) -> bool {
    print(offer).is_some_and(|p| p == "Fn" || in_words(p) == action_name(action))
}

/// What its cap shows: what is printed on it, unless it does something else or that is not known.
pub(super) fn on_cap(offer: &KeyOffer, action: Option<KeyAction>) -> String {
    let printed = print(offer).map(|p| known(p).map_or(p, |c| c.print).to_owned());
    match (action, printed) {
        (Some(action), Some(printed)) if as_printed(offer, action) => printed,
        (Some(action), _) => short(action),
        (None, printed) => printed.unwrap_or_default(),
    }
}

/// What its cap shows on the page of the depths: what is printed on it, as far as that is known.
pub(super) fn cap_of(offer: &KeyOffer, action: Option<KeyAction>) -> String {
    match print(offer) {
        Some(p) => known(p).map_or(p, |c| c.print).to_owned(),
        None => action.map_or_else(String::new, short),
    }
}

/// A key in a drawing. Widths are in quarters of a letter's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placed {
    /// Its index in the offers.
    pub index: usize,
    /// Where it starts.
    pub x: u8,
    /// Its row, from 0.
    pub row: u8,
    /// How wide it is.
    pub width: u8,
    /// It reaches up into the row above: the Enter of most European keyboards.
    pub tall: bool,
}

/// The drawing of a keyboard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Board {
    /// The keys.
    pub keys: Vec<Placed>,
    /// How wide it is, in quarters of a letter's width.
    pub width: u8,
    /// How many rows it has.
    pub rows: u8,
    /// The keys are where they are on the keyboard; otherwise in the order of the list.
    pub as_built: bool,
}

/// How many rows the places of a keyboard count: a place is its column times this, and its row.
const ROWS: u16 = 6;
/// The width of a letter, of the left Shift with a key between it and Z, and of a tall Enter in its own row and in
/// the one above.
const LETTER: u8 = 4;
const SHORT_SHIFT: u8 = 5;
const TALL_ENTER: (u8, u8) = (5, 6);
/// How many keys a row has when their places are not known.
const IN_A_ROW: u8 = 14;

/// The drawing of a keyboard. When its places are not the grid that the keyboards of the first makers have, the keys
/// stand one after the other.
pub(super) fn board(offers: &[&KeyOffer]) -> Board {
    grid(offers).unwrap_or_else(|| in_order(offers))
}

fn in_order(offers: &[&KeyOffer]) -> Board {
    let rows = offers.chunks(usize::from(IN_A_ROW));
    let count = u8::try_from(rows.len()).unwrap_or(u8::MAX);
    let place = |index: usize| {
        let at = u8::try_from(index).ok()?;
        Some(Placed {
            index,
            x: at.checked_rem(IN_A_ROW)?.checked_mul(LETTER)?,
            row: at.checked_div(IN_A_ROW)?,
            width: LETTER,
            tall: false,
        })
    };
    Board {
        keys: (0..offers.len()).filter_map(place).collect(),
        width: IN_A_ROW.saturating_mul(LETTER),
        rows: count,
        as_built: false,
    }
}

/// A key while its row is laid out: its index, name, place and width.
type Loose<'a> = (usize, &'a str, u16, u8);

fn width(row: &[Loose<'_>]) -> u8 {
    row.iter().fold(0, |sum, k| sum.saturating_add(k.3))
}

/// The keys by row, by the places their keyboard gives them. `None` when those are not the grid.
fn by_row<'a>(offers: &[&'a KeyOffer]) -> Option<Vec<Vec<Loose<'a>>>> {
    let has = |name: &str| offers.iter().any(|o| o.name == name);
    let at = |name: &str| {
        let key = offers.iter().find(|o| o.name == name)?;
        Some(key.position.0)
    };
    // These are in the same place on every keyboard with the grid, and Space is in its last row.
    let fits = at("Tab") == Some(2)
        && at("Caps Lock") == Some(3)
        && at("Left Shift") == Some(4)
        && at("Space").and_then(|p| p.checked_rem(ROWS)) == Some(5);
    // On some the keys of the right column have places below.
    let column = ["Delete", "Insert", "Home", "End", "Page Up", "Page Down"];
    let low = |name: &str| at(name).and_then(|p| p.checked_rem(ROWS)) == Some(5);
    if !fits || column.into_iter().any(low) {
        return None;
    }
    let tall = has(BESIDE_ENTER);
    let mut rows: Vec<Vec<Loose<'a>>> = vec![Vec::new(); usize::from(ROWS)];
    for (index, offer) in offers.iter().enumerate() {
        let (name, KeyPosition(mut place)) = (offer.name.as_str(), offer.position);
        if name == BESIDE_ENTER {
            // Its own place is above Enter on some keyboards; it is always right before it.
            place = at("Enter")?.checked_sub(1)?;
        }
        let width = match name {
            "Left Shift" if has(BESIDE_Z) => SHORT_SHIFT,
            "Enter" if tall => TALL_ENTER.0,
            _ => known(name).map_or(LETTER, |c| c.width),
        };
        let row = if name == BESIDE_ENTER {
            3
        } else {
            place.checked_rem(ROWS)?
        };
        rows.get_mut(usize::from(row))?
            .push((index, name, place, width));
    }
    for row in &mut rows {
        row.sort_by_key(|k| k.2);
    }
    if tall {
        // The upper part of Enter: room before what stands right of it.
        let row = rows.get_mut(2)?;
        let after = row.iter().position(|k| k.1 == "]")?.saturating_add(1);
        row.insert(after, (usize::MAX, "", 0, TALL_ENTER.1));
    }
    Some(rows)
}

fn grid(offers: &[&KeyOffer]) -> Option<Board> {
    let mut rows = by_row(offers)?;
    let whole = rows.iter().map(|row| width(row)).max()?;
    // Keys whose width is not the same everywhere share what their row has left: those right of Space.
    let last = rows.last_mut()?;
    let left = whole.checked_sub(width(last))?;
    let open = u8::try_from(last.iter().filter(|k| k.3 == 0).count()).ok()?;
    if let Some(each) = left.checked_div(open) {
        let open = last.iter_mut().filter(|k| k.3 == 0);
        open.for_each(|k| k.3 = each);
    }
    // And the right Shift, up to the arrow that stands over the one down.
    let start = |row: &[Loose<'_>], name: &str| {
        let at = row.iter().position(|k| k.1 == name)?;
        Some(width(row.get(..at)?))
    };
    let down = start(rows.get(5)?, "Down");
    let row = rows.get_mut(4)?;
    let from = start(row, "Right Shift")?;
    let to = match (down, row.iter().any(|k| k.1 == "Up")) {
        (Some(down), true) => down,
        (_, _) => whole.checked_sub(width(row))?.checked_add(from)?,
    };
    let shift = row.iter_mut().find(|k| k.1 == "Right Shift")?;
    shift.3 = to.checked_sub(from)?;
    if rows.iter().flatten().any(|k| k.3 < LETTER) || rows.iter().any(|r| width(r) > whole) {
        return None;
    }
    // A small keyboard has no keys above the digits.
    rows.retain(|row| !row.is_empty());
    let mut keys = Vec::new();
    for (row, all) in (0_u8..).zip(&rows) {
        let mut x = 0_u8;
        for (index, name, _, width) in all {
            if *index != usize::MAX {
                let tall = *name == "Enter" && *width == TALL_ENTER.0;
                keys.push(Placed {
                    index: *index,
                    x,
                    row,
                    width: *width,
                    tall,
                });
            }
            x = x.saturating_add(*width);
        }
    }
    Some(Board {
        keys,
        width: whole,
        rows: u8::try_from(rows.len()).ok()?,
        as_built: true,
    })
}

/// Where the buttons of a mouse are in its drawing (`Art::Buttons`, 300 wide and 390 high), by index in the offers; empty for a mouse that has none here.
pub(super) fn spots(model: Option<&str>, offers: &[&KeyOffer]) -> Vec<(usize, [f32; 2])> {
    // The drawing (design/mock/inputs.js `mouseArt`) is of this mouse only.
    if model != Some("Razer Basilisk V3 Pro") {
        return Vec::new();
    }
    let spot = |offer: &KeyOffer| {
        Some(match full_name(offer).as_str() {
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
    let at = |(i, offer): (usize, &&KeyOffer)| Some((i, spot(offer)?));
    offers.iter().enumerate().filter_map(at).collect()
}
