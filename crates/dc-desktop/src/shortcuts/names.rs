//! What the desktop calls the keys of actions. Its keyboard layout names them, and a shortcut is asked for by that name:
//! GNOME sets none for a name the layout does not have.

use std::os::fd::OwnedFd;

use wayland_client::protocol::{wl_keyboard, wl_registry, wl_seat};
use wayland_client::{Connection, Dispatch, QueueHandle, WEnum};

use super::{ActionKey, Held};
use crate::typing::{Layout, MAX_LAYOUT, code_of};

/// The names in the usual layouts, when the one in use cannot be read.
///
/// observed: xkeyboard-config 2.48 through libxkbcommon, layouts us, de, in and jp (Ubuntu 26.10), 2026-12-25.
fn usual(number: u8) -> String {
    match number {
        14..=18 => format!("XF86Launch{}", number.saturating_sub(9)),
        _ => format!("F{number}"),
    }
}

/// `key` as the shortcuts specification writes it, with the name `layout` gives it.
pub(super) fn trigger(key: ActionKey, layout: Option<&Layout>) -> String {
    let code = key.stroke().and_then(|s| code_of(s.usage()));
    let name = layout.zip(code).and_then(|(l, code)| l.name(code));
    let name = name.unwrap_or_else(|| usual(key.number()));
    match key.held() {
        Held::Nothing => name,
        Held::Shift => format!("SHIFT+{name}"),
        Held::Ctrl => format!("CTRL+{name}"),
    }
}

/// Whether `words`, with which the desktop describes a shortcut, still mean `key`. The person can give it any other on the
/// desktop's page, and the button would send the old one. Words that cannot be read are never called a change.
///
/// observed: GNOME 51 (Ubuntu 26.10), 2026-12-25: "Press Launch7", "Press <Shift>Launch8", "Press F19", "Press <Control>g".
/// Plasma writes as Qt does: "Shift+Launch (7)", with a comma between two. Qt numbers those keys its own way, so any does.
pub(super) fn still_means(key: ActionKey, words: &str) -> bool {
    let name = usual(key.number());
    let names = [
        name.trim_start_matches("XF86").to_owned(),
        format!("F{}", key.number()),
        name,
    ];
    let held = match key.held() {
        Held::Nothing => "",
        Held::Shift => "<Shift>",
        Held::Ctrl => "<Control>",
    };
    let is_key = |word: &str| {
        let name = word.strip_prefix(held);
        name.is_some_and(|name| name.starts_with("Launch(") || names.iter().any(|n| n == name))
    };
    // Some desktops write "Shift+Launch8".
    let words = words
        .replace("Shift+", "<Shift>")
        .replace("Ctrl+", "<Control>")
        .replace("Launch (", "Launch(");
    let mut parts = words.split(|c: char| c.is_whitespace() || c == ',');
    parts.any(is_key) || !(words.starts_with("Press ") || words.contains('<'))
}

/// The layout of a Wayland desktop: it hands it to every program that asks for the keyboard. No key is heard by that.
pub(super) fn layout() -> Option<Layout> {
    let connection = Connection::connect_to_env().ok()?;
    let mut queue = connection.new_event_queue::<Seen>();
    let handle = queue.handle();
    connection.display().get_registry(&handle, ());
    let mut seen = Seen::default();
    // The list of what there is, the seat with its keyboard, then the layout.
    for _ in 0..3 {
        queue.roundtrip(&mut seen).ok()?;
        if let Some((fd, size)) = seen.layout.take() {
            return Layout::read(&read(&fd, size)?);
        }
    }
    None
}

fn read(fd: &OwnedFd, size: u32) -> Option<Vec<u8>> {
    let size = usize::try_from(size).ok().filter(|s| *s <= MAX_LAYOUT)?;
    let mut text = vec![0_u8; size];
    let mut at = 0_usize;
    // Another reader of the same file may have moved its place, so each part says where it is.
    while let Some(rest) = text.get_mut(at..).filter(|r| !r.is_empty()) {
        match rustix::io::pread(fd, rest, u64::try_from(at).ok()?).ok()? {
            0 => break,
            n => at = at.saturating_add(n),
        }
    }
    text.truncate(at);
    Some(text)
}

#[derive(Default)]
struct Seen {
    layout: Option<(OwnedFd, u32)>,
}

impl Dispatch<wl_registry::WlRegistry, ()> for Seen {
    fn event(
        _: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        (): &(),
        _: &Connection,
        handle: &QueueHandle<Self>,
    ) {
        if let wl_registry::Event::Global {
            name, interface, ..
        } = event
            && interface == "wl_seat"
        {
            registry.bind::<wl_seat::WlSeat, _, _>(name, 1, handle, ());
        }
    }
}

impl Dispatch<wl_seat::WlSeat, ()> for Seen {
    fn event(
        _: &mut Self,
        seat: &wl_seat::WlSeat,
        event: wl_seat::Event,
        (): &(),
        _: &Connection,
        handle: &QueueHandle<Self>,
    ) {
        if let wl_seat::Event::Capabilities {
            capabilities: WEnum::Value(has),
        } = event
            && has.contains(wl_seat::Capability::Keyboard)
        {
            seat.get_keyboard(handle, ());
        }
    }
}

impl Dispatch<wl_keyboard::WlKeyboard, ()> for Seen {
    fn event(
        seen: &mut Self,
        _: &wl_keyboard::WlKeyboard,
        event: wl_keyboard::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_keyboard::Event::Keymap {
            format: WEnum::Value(wl_keyboard::KeymapFormat::XkbV1),
            fd,
            size,
        } = event
        {
            seen.layout = Some((fd, size));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::typing::TWO_LAYOUTS;

    fn key(text: &str) -> ActionKey {
        ActionKey::from_text(text).unwrap()
    }

    // observed: GNOME 51 (Ubuntu 26.10), 2026-12-25: "XF86Launch5" is set for F14, and "F15" is not set at all.
    // observed: the words of GNOME 51 (Ubuntu 26.10), 2026-12-25, for these keys, and after another was chosen on its page.
    // The last two are not GNOME's: nothing is said about words nobody here can read.
    #[test]
    fn a_key_that_was_changed_on_the_desktops_page_is_not_ours_any_more() {
        let means = |key: &str, words: &str| {
            let key = ActionKey::from_text(key).unwrap();
            still_means(key, words)
        };
        assert!(means("f16", "Press Launch7"));
        assert!(means("shift+f17", "Press <Shift>Launch8"));
        assert!(means("f19", "Press F19"));
        for changed in [
            "Press <Control>g",
            "Press F18",
            "Press <Shift>F19",
            "Press g",
        ] {
            assert!(!means("f19", changed), "{changed}");
        }
        assert!(!means("shift+f17", "Press Launch8"));
        assert!(means("f16", "Launch (7)") && means("f16", ""));
    }

    // derived-doc: Qt writes the names of its keys, "Launch (7)", with "Shift+" before; the review of 2026-12-25. Its numbers
    // are not always those of the keyboard layout, so any of them counts.
    #[test]
    fn the_words_of_plasma_mean_the_key_too() {
        let means = |key: &str, words: &str| {
            let key = ActionKey::from_text(key).unwrap();
            still_means(key, words)
        };
        assert!(means("shift+f16", "Shift+Launch (7)"));
        assert!(means("ctrl+f17", "Ctrl+Launch (A)"));
        assert!(means("shift+f19", "Shift+F19") && means("f19", "F19, Meta+K"));
        // Another was chosen.
        assert!(!means("shift+f16", "Ctrl+Launch (7)"));
        assert!(!means("f16", "Shift+Launch (7)"));
        assert!(!means("shift+f16", "Shift+K"));
    }

    #[test]
    fn a_key_is_asked_for_by_the_name_the_layout_gives_it() {
        assert_eq!(trigger(key("f14"), None), "XF86Launch5");
        assert_eq!(trigger(key("f18"), None), "XF86Launch9");
        assert_eq!(trigger(key("shift+f19"), None), "SHIFT+F19");
        assert_eq!(trigger(key("ctrl+f16"), None), "CTRL+XF86Launch7");
        // The layout in use says it, whatever is usual.
        let own = TWO_LAYOUTS.replace("XF86Launch5", "F14");
        let layout = Layout::read(own.as_bytes()).unwrap();
        assert_eq!(trigger(key("f14"), Some(&layout)), "F14");
        // It does not have F16.
        assert_eq!(trigger(key("f16"), Some(&layout)), "XF86Launch7");
    }
}
