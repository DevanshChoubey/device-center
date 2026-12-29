//! Whether Caps Lock is on. Only that one state is read, and never a key:
//!
//! - Linux: the lamp of the keyboard, `/sys/class/leds/*::capslock/brightness`, which every program may read. No input device is opened.
//! - macOS: the flags of the keyboards (`CGEventSourceFlagsState`), which need no leave.
//! - Windows: not here. `GetKeyState` tells a program only what it has heard of keys itself, and listening to keys is what this app never does.
//!
//! derived-doc: <https://www.kernel.org/doc/html/latest/leds/leds-class.html> (`devicename:color:function`),
//! <https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-getkeystate>, read 2026-12-29.

use std::sync::Arc;
use std::time::Duration;

use crate::polled::{Polled, poll};

/// Nobody notices this delay, and a small file is all that is read.
const EVERY: Duration = Duration::from_millis(150);

/// Whether this system says it without listening to keys, as far as is known before it is asked.
pub const SAID: bool = cfg!(any(target_os = "linux", target_os = "macos"));

/// Looks whether it is on until the answer is dropped. `changed` is called after each change.
#[must_use]
pub fn watch(changed: Arc<dyn Fn() + Send + Sync>) -> Polled<bool> {
    poll("dc-caps-lock", EVERY, look, changed)
}

#[cfg(target_os = "linux")]
fn look() -> Option<crate::polled::Look<bool>> {
    lamps::look(std::path::PathBuf::from("/sys/class/leds"))
}

#[cfg(target_os = "macos")]
#[expect(clippy::unnecessary_wraps, reason = "other systems do not say it")]
fn look() -> Option<crate::polled::Look<bool>> {
    Some(Box::new(|| Some(dc_desktop_macos::typing::caps_lock())))
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn look() -> Option<crate::polled::Look<bool>> {
    None
}

#[cfg(target_os = "linux")]
mod lamps {
    use std::path::{Path, PathBuf};

    use crate::polled::Look;

    /// How many looks later the keyboards are listed again: one can be plugged in or out.
    const LIST_AGAIN: u8 = 20;

    fn list(dir: &Path) -> Vec<PathBuf> {
        let entries = std::fs::read_dir(dir).into_iter().flatten().flatten();
        let ours = entries.filter(|e| {
            let name = e.file_name();
            name.to_str().is_some_and(|n| n.ends_with("::capslock"))
        });
        ours.map(|e| e.path().join("brightness")).collect()
    }

    /// Whether the lamp is lit; `None` when it is gone.
    fn is_lit(lamp: &Path) -> Option<bool> {
        let text = std::fs::read_to_string(lamp).ok()?;
        let number: u32 = text.trim().parse().ok()?;
        Some(number > 0)
    }

    /// `None` when no keyboard here has such a lamp.
    pub(super) fn look(dir: PathBuf) -> Option<Look<bool>> {
        let mut lamps = list(&dir);
        if lamps.is_empty() {
            return None;
        }
        let mut looks = 0_u8;
        Some(Box::new(move || {
            looks = looks.saturating_add(1);
            if looks >= LIST_AGAIN {
                looks = 0;
                lamps = list(&dir);
            }
            // The desktop lights that of every keyboard. With none left, nothing is locked.
            Some(lamps.iter().filter_map(|l| is_lit(l)).any(|lit| lit))
        }))
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        fn lamp(dir: &Path, name: &str, says: &str) {
            let lamp = dir.join(name);
            std::fs::create_dir_all(&lamp).unwrap();
            std::fs::write(lamp.join("brightness"), says).unwrap();
        }

        #[test]
        fn only_the_lamps_of_caps_lock_are_read() {
            let dir = tempfile::tempdir().unwrap();
            let at = dir.path();
            lamp(at, "input3::numlock", "1\n");
            assert!(look(at.to_path_buf()).is_none());
            lamp(at, "input3::capslock", "0\n");
            lamp(at, "input9::capslock", "0\n");
            let mut look = look(at.to_path_buf()).unwrap();
            assert_eq!(look(), Some(false));
            lamp(at, "input9::capslock", "1\n");
            assert_eq!(look(), Some(true));
            // Unplugged while it was on.
            std::fs::remove_dir_all(at.join("input9::capslock")).unwrap();
            assert_eq!(look(), Some(false));
            // One that comes later is found.
            lamp(at, "input12::capslock", "255\n");
            let found = (0..LIST_AGAIN).any(|_| look() == Some(true));
            assert!(found);
        }
    }
}
