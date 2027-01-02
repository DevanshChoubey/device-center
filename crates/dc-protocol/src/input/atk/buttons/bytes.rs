//! The bytes of the buttons in both protocols, and what they mean.

use crate::input::clicks::{ordered, takes_the_right_click};

use super::{
    Block, Identity, KeyAction, KeyChange, KeyStroke, LAYER, Layout, MediaKey, Model, MouseButton,
    MouseFunction, OtherAction, PROFILES, RawKey, RestorePlan, SHORTCUT, Series, V2,
    WRITABLE_BUTTONS, add, check, differing, identities, protocol, put, sums,
};

/// The buttons a finger can press for a click.
pub(super) const PRESSED: std::ops::Range<u8> = 0..5;
pub(super) const NAMES: [&str; 6] = [
    "Left button",
    "Right button",
    "Wheel click",
    "Back button",
    "Forward button",
    "DPI button",
];
pub(super) const MAIN: &str = "the left and right buttons stay as they are";
pub(super) const NO_WAY_BACK: &str = "what it does now could not be put back from here";
/// The kinds of the first protocol that are written.
pub(super) const MOUSE: u8 = 1;
pub(super) const DPI: u8 = 2;
pub(super) const TILT: u8 = 3;
pub(super) const KEYS: u8 = 5;
pub(super) const WHEEL: u8 = 0x0B;
/// How the bytes of a button of the first protocol that presses keys go on in a [`Block`]: one key with its modifiers,
/// or one media key. Anything else has [`OTHER_KEYS`] and a number made of its bytes.
pub(super) const OTHER_KEYS: u8 = 0;
pub(super) const ONE_KEY: u8 = 1;
pub(super) const ONE_MEDIA: u8 = 2;
/// The event of a pressed and of a released modifier; one more for a key, two more for a media key.
pub(super) const DOWN: u8 = 0x80;
pub(super) const UP: u8 = 0x40;
pub(super) const KEY_DOWN: u8 = DOWN | 1;
pub(super) const KEY_UP: u8 = UP | 1;
pub(super) const MEDIA_DOWN: u8 = DOWN | 2;
pub(super) const MEDIA_UP: u8 = UP | 2;
/// The kinds of the second protocol.
pub(super) const SECOND_MOUSE: u8 = 1;
pub(super) const SECOND_KEY: u8 = 3;
pub(super) const SECOND_OFF: u8 = 0xFF;

/// Mice of the second protocol that say 0 for a button that does what it did when it was new. Source: `atk-control`
/// `72a98010`, `atk_control/devices.py`, `normalizes_default_buttons`; for 2,8 also `hw-re-docs`, "Reading".
pub(super) const ZERO_IS_DEFAULT: [(u8, u32); 4] = [(2, 8), (2, 9), (2, 22), (2, 34)];

/// What the backups of a mouse with these numbers are called.
pub(super) fn layout(model: &Model, identity: Identity) -> Layout {
    Layout::Atk {
        second: protocol(model) == V2,
        cid: identity.cid,
        mid: identity.mid,
    }
}

/// How many buttons are read: the mouse has five or six.
pub(super) fn count(second: bool, cid: u8, mid: u32) -> u8 {
    if let Some(series) = Series::by_number(cid).filter(|_| !second) {
        return series.buttons().unwrap_or(0);
    }
    let has_bottom = |r: &identities::Row| r.5 & identities::NO_BOTTOM == 0;
    let mut rows = identities::ROWS.iter();
    let row = rows.find(|r| (r.0, r.1, r.2) == (second, cid, mid));
    if row.is_some_and(has_bottom) { 6 } else { 5 }
}

/// Three bytes of a button of the first protocol, with their check byte.
pub(super) fn record(kind: u8, one: u8, two: u8) -> Block {
    let mut block = [kind, one, two, 0, 0, 0, 0];
    block[3] = check(&[kind, one, two]);
    block
}

/// The place of a mouse button in the first protocol's kind for them: one bit each.
pub(super) fn mask(button: MouseButton) -> Option<u8> {
    match button {
        MouseButton::Left => Some(1),
        MouseButton::Right => Some(2),
        MouseButton::Middle => Some(4),
        MouseButton::Back => Some(8),
        MouseButton::Forward => Some(16),
        MouseButton::WheelUp | MouseButton::WheelDown => None,
    }
}

/// The bytes of the events that press `change` and let it go; `None` for something else, and for modifiers alone, which
/// nobody was seen to put on a button.
pub(super) fn events(change: KeyChange) -> Option<(Block, Vec<u8>)> {
    let mut block = record(KEYS, 0, 0);
    let mut events = Vec::new();
    match change {
        KeyChange::Key(key) if key.usage() != 0 => {
            let (held, usage) = (key.modifiers(), key.usage());
            let of_held = |flag: u8| (held != 0).then_some([flag, held, 0]);
            events.extend(of_held(DOWN));
            events.extend([[KEY_DOWN, usage, 0], [KEY_UP, usage, 0]]);
            events.extend(of_held(UP));
            block[4..].copy_from_slice(&[ONE_KEY, held, usage]);
        }
        KeyChange::Media(key) => {
            let [low, high] = key.usage().to_le_bytes();
            events.extend([[MEDIA_DOWN, low, high], [MEDIA_UP, low, high]]);
            block[4..].copy_from_slice(&[ONE_MEDIA, low, high]);
        }
        KeyChange::Key(_)
        | KeyChange::Mouse(_)
        | KeyChange::Function(_)
        | KeyChange::Off
        | KeyChange::Original => return None,
    }
    let mut bytes = vec![u8::try_from(events.len()).ok()?];
    bytes.extend(events.concat());
    bytes.push(check(&bytes));
    Some((block, bytes))
}

/// What the keys in `place`, the bytes of one button, are: the last three bytes of its [`Block`].
pub(super) fn pressed(place: &[u8]) -> [u8; 3] {
    let known = || {
        let count = usize::from(*place.first()?);
        let end = count.checked_mul(3)?.checked_add(1)?;
        let whole = place.get(..=end).filter(|w| sums(w))?;
        let events = whole.get(1..end)?.as_chunks::<3>().0;
        match *events {
            [[KEY_DOWN, a, 0], [KEY_UP, b, 0]] if a == b => Some([ONE_KEY, 0, a]),
            [[MEDIA_DOWN, a, b], [MEDIA_UP, c, d]] if [a, b] == [c, d] => Some([ONE_MEDIA, a, b]),
            // The maker's app lets the modifiers go first.
            [[DOWN, m, 0], [KEY_DOWN, a, 0], [KEY_UP, b, 0], [UP, n, 0]]
            | [[DOWN, m, 0], [KEY_DOWN, a, 0], [UP, n, 0], [KEY_UP, b, 0]]
                if (m, a) == (n, b) =>
            {
                Some([ONE_KEY, m, a])
            }
            _ => None,
        }
    };
    known().unwrap_or_else(|| {
        // Only to see whether they are still the same ones.
        let number = place
            .iter()
            .fold(7_u16, |n, b| n.wrapping_mul(31).wrapping_add((*b).into()));
        let [low, high] = number.to_le_bytes();
        [OTHER_KEYS, low, high]
    })
}

/// What a button of the first protocol does.
pub(in crate::input) fn decode_first(block: Block) -> KeyAction {
    let [kind, one, two, _, how, a, b] = block;
    let mouse = |button| Some(KeyAction::Mouse(button));
    let function = |f| Some(KeyAction::Function(f));
    let known = match (kind, one, two) {
        (0, _, _) => Some(KeyAction::Off),
        (MOUSE, 1, 0) => mouse(MouseButton::Left),
        (MOUSE, 2, 0) => mouse(MouseButton::Right),
        (MOUSE, 4, 0) => mouse(MouseButton::Middle),
        (MOUSE, 8, 0) => mouse(MouseButton::Back),
        (MOUSE, 16, 0) => mouse(MouseButton::Forward),
        (WHEEL, 1, 0) => mouse(MouseButton::WheelUp),
        (WHEEL, 2, 0) => mouse(MouseButton::WheelDown),
        (DPI, 1, 0) => function(MouseFunction::DpiNext),
        (DPI, 2, 0) => function(MouseFunction::DpiUp),
        (DPI, 3, 0) => function(MouseFunction::DpiDown),
        (TILT, 1, 0) => function(MouseFunction::ScrollLeft),
        (TILT, 2, 0) => function(MouseFunction::ScrollRight),
        (KEYS, 0, 0) if how == ONE_KEY => KeyStroke::new(a, b).map(KeyAction::Key),
        (KEYS, 0, 0) if how == ONE_MEDIA => {
            MediaKey::from_usage(u16::from_le_bytes([a, b])).map(KeyAction::Media)
        }
        (4, _, _) => Some(KeyAction::Other(OtherAction::Repeat)),
        (6, _, _) => Some(KeyAction::Other(OtherAction::Macro)),
        (9, _, _) => Some(KeyAction::Other(OtherAction::Profile)),
        (DPI | 0x0A, _, _) => Some(KeyAction::Other(OtherAction::Dpi)),
        _ => None,
    };
    known.unwrap_or(KeyAction::Other(OtherAction::Unknown))
}

/// What a button of the second protocol does.
pub(in crate::input) fn decode_second(block: Block) -> KeyAction {
    let [kind, held, button, key, high, _, _] = block;
    let mouse = |button| Some(KeyAction::Mouse(button));
    let function = |f| Some(KeyAction::Function(f));
    let known = match kind {
        SECOND_MOUSE => match button {
            0 => mouse(MouseButton::Left),
            1 => mouse(MouseButton::Right),
            2 => mouse(MouseButton::Middle),
            3 => mouse(MouseButton::Back),
            4 => mouse(MouseButton::Forward),
            _ => None,
        },
        SECOND_KEY if high == 0 => KeyStroke::new(held, key).map(KeyAction::Key),
        4 => Some(KeyAction::Other(OtherAction::Macro)),
        5 => Some(KeyAction::Other(OtherAction::Repeat)),
        10 => function(MouseFunction::DpiNext),
        11 => function(MouseFunction::DpiUp),
        12 => function(MouseFunction::DpiDown),
        13 => mouse(MouseButton::WheelUp),
        14 => mouse(MouseButton::WheelDown),
        15 => function(MouseFunction::ScrollLeft),
        16 => function(MouseFunction::ScrollRight),
        17..=21 => Some(KeyAction::Other(OtherAction::Profile)),
        SECOND_OFF => Some(KeyAction::Off),
        _ => None,
    };
    known.unwrap_or(KeyAction::Other(OtherAction::Unknown))
}

/// The bytes that make a button of the second protocol do `change`, as the mouse keeps them.
pub(super) fn encode_second(change: KeyChange) -> Option<Block> {
    let simple = |kind: u8| Some([kind, 0, 0, 0, 0, 0, 0]);
    match change {
        KeyChange::Off => simple(SECOND_OFF),
        KeyChange::Mouse(button) => match button {
            MouseButton::Left => Some([SECOND_MOUSE, 0, 0, 0, 0, 0, 0]),
            MouseButton::Right => Some([SECOND_MOUSE, 0, 1, 0, 0, 0, 0]),
            MouseButton::Middle => Some([SECOND_MOUSE, 0, 2, 0, 0, 0, 0]),
            MouseButton::Back => Some([SECOND_MOUSE, 0, 3, 0, 0, 0, 0]),
            MouseButton::Forward => Some([SECOND_MOUSE, 0, 4, 0, 0, 0, 0]),
            MouseButton::WheelUp => simple(13),
            MouseButton::WheelDown => simple(14),
        },
        KeyChange::Key(key) if key.usage() != 0 => {
            Some([SECOND_KEY, key.modifiers(), 0, key.usage(), 0, 0, 0])
        }
        KeyChange::Function(function) => match function {
            MouseFunction::DpiNext => simple(10),
            MouseFunction::DpiUp => simple(11),
            MouseFunction::DpiDown => simple(12),
            MouseFunction::ScrollLeft => simple(15),
            MouseFunction::ScrollRight => simple(16),
            MouseFunction::DpiShift
            | MouseFunction::DpiHeld(_)
            | MouseFunction::ProfileNext
            | MouseFunction::ProfilePrevious
            | MouseFunction::Computer(_)
            | MouseFunction::Layers(_)
            | MouseFunction::LayerHeld => None,
        },
        // Which numbers mean media keys only one source says.
        KeyChange::Media(_) | KeyChange::Key(_) | KeyChange::Original => None,
    }
}

/// The same for the first protocol, with the bytes for the keys it presses.
pub(super) fn encode_first(change: KeyChange) -> Option<(Block, Option<Vec<u8>>)> {
    let block = match change {
        KeyChange::Off => record(0, 0, 0),
        KeyChange::Mouse(MouseButton::WheelUp) => record(WHEEL, 1, 0),
        KeyChange::Mouse(MouseButton::WheelDown) => record(WHEEL, 2, 0),
        KeyChange::Mouse(button) => record(MOUSE, mask(button)?, 0),
        KeyChange::Function(function) => match function {
            MouseFunction::DpiNext => record(DPI, 1, 0),
            MouseFunction::DpiUp => record(DPI, 2, 0),
            MouseFunction::DpiDown => record(DPI, 3, 0),
            MouseFunction::ScrollLeft => record(TILT, 1, 0),
            MouseFunction::ScrollRight => record(TILT, 2, 0),
            MouseFunction::DpiShift
            | MouseFunction::DpiHeld(_)
            | MouseFunction::ProfileNext
            | MouseFunction::ProfilePrevious
            | MouseFunction::Computer(_)
            | MouseFunction::Layers(_)
            | MouseFunction::LayerHeld => return None,
        },
        KeyChange::Key(_) | KeyChange::Media(_) => {
            return events(change).map(|(block, bytes)| (block, Some(bytes)));
        }
        KeyChange::Original => return None,
    };
    Some((block, None))
}

/// The four bytes after the button's number that make the second protocol keep `block`; `None` when nobody saw how.
pub(super) fn written(block: Block) -> Option<[u8; 4]> {
    let [kind, held, button, a, b, _, _] = block;
    match kind {
        SECOND_MOUSE => Some([kind, 0, button, 0]),
        2 | 4 => Some([kind, 0, a, b]),
        SECOND_KEY => Some([kind, held, a, b]),
        5 => Some([kind, button, a, b]),
        10..=21 | SECOND_OFF => Some([kind, 0, 0, 0]),
        _ => None,
    }
}

/// Whether the bytes of a button can be written back.
pub(super) fn can_go_back(second: bool, block: Block) -> bool {
    if second {
        written(block).is_some()
    } else {
        block.first_chunk::<4>().is_some_and(|r| sums(r)) && block[0] <= 0x0C
    }
}

pub(super) fn is_left(second: bool, block: Block) -> bool {
    let decode = if second { decode_second } else { decode_first };
    decode(block) == KeyAction::Mouse(MouseButton::Left)
}

/// Whether some button that can be pressed does the left click.
pub(super) fn has_left(second: bool, keys: &[RawKey]) -> bool {
    let mut keys = keys.iter();
    keys.any(|k| PRESSED.contains(&k.position) && is_left(second, k.block))
}

/// Whether the buttons `after` have lost the right click that `before` had on one of them.
pub(super) fn loses_right(second: bool, before: &[RawKey], after: &[RawKey]) -> bool {
    let decode = if second { decode_second } else { decode_first };
    let pressed = |keys: &[RawKey]| -> Vec<RawKey> {
        let keys = keys.iter().filter(|k| PRESSED.contains(&k.position));
        keys.copied().collect()
    };
    takes_the_right_click(&pressed(before), &pressed(after), |k| decode(k.block))
}

/// Whether these are all the buttons of such a mouse, with a left click, and `bytes` the keys that they press.
pub(in crate::input) fn is_whole(
    layout: Layout,
    profile: u8,
    keys: &[RawKey],
    bytes: &[u8],
) -> bool {
    let Layout::Atk { second, cid, mid } = layout else {
        return false;
    };
    let places = 0..count(second, cid, mid);
    let length = if second {
        0
    } else {
        places
            .len()
            .saturating_sub(2)
            .saturating_mul(SHORTCUT.into())
    };
    profile < PROFILES
        && keys
            .iter()
            .map(|k| (k.layer, k.position))
            .eq(places.map(|p| (LAYER, p)))
        && (second || keys.iter().all(|k| can_go_back(second, k.block)))
        && has_left(second, keys)
        && bytes.len() == length
}

/// Why the button at `position`, which does `block`, is not changed.
pub(super) fn read_only(second: bool, position: u8, block: Block) -> Option<&'static str> {
    if !WRITABLE_BUTTONS.contains(&position) {
        Some(MAIN)
    } else if can_go_back(second, block) {
        None
    } else {
        Some(NO_WAY_BACK)
    }
}

/// How to get from `current` to `backup`.
pub(in crate::input) fn plan(layout: Layout, backup: &[RawKey], current: &[RawKey]) -> RestorePlan {
    let second = matches!(layout, Layout::Atk { second: true, .. });
    let mut plan = RestorePlan {
        writes: Vec::new(),
        depths: Vec::new(),
        rapid: Vec::new(),
        steps: Vec::new(),
        ends: Vec::new(),
        tops: Vec::new(),
        left_out: Vec::new(),
    };
    let mut after = current.to_vec();
    for key in differing(backup, current) {
        if read_only(second, key.position, key.block).is_none() {
            put(&mut after, key);
            plan.writes.push(key);
        } else {
            add(&mut plan.left_out, key.position);
        }
    }
    if !has_left(second, &after) {
        for key in plan.writes.drain(..) {
            add(&mut plan.left_out, key.position);
        }
    }
    let decode = if second { decode_second } else { decode_first };
    // Halfway through there is still a click of each kind.
    plan.writes = ordered(current, plan.writes, |k| {
        if PRESSED.contains(&k.position) {
            decode(k.block)
        } else {
            KeyAction::Off
        }
    });
    plan
}
