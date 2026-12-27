//! Windows and macOS: the system's own list of programs. The calls are in `dc-desktop-windows` and `dc-desktop-macos`; no test
//! reaches them (rule E5).

use super::Seen;

#[cfg(target_os = "macos")]
use dc_desktop_macos::running::programs;
#[cfg(windows)]
use dc_desktop_windows::running::programs;

/// Shows every program to `each`, with its path when `by_path`. Whether the system lets itself be asked.
pub(super) fn look(by_path: bool, each: &mut dyn FnMut(&Seen<'_>)) -> bool {
    programs(by_path, &mut |name, path| {
        each(&Seen {
            name,
            steam: None,
            path,
        });
    })
}
