//! Attaching a GUI-subsystem process to its parent's console.
//!
//! `device-center.exe` is built for the Windows GUI subsystem, so a console that started it shows
//! nothing of what it prints. For `--help` and `--version` the binary asks to attach to the
//! parent's console and to point stdout and stderr at it. Not reached by tests (rule E5); the
//! hardware checklist covers it (W-8).

use std::fs::OpenOptions;
use std::os::windows::io::IntoRawHandle as _;

use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::Console::{
    ATTACH_PARENT_PROCESS, AttachConsole, GetStdHandle, STD_ERROR_HANDLE, STD_HANDLE,
    STD_OUTPUT_HANDLE, SetStdHandle,
};

/// Attaches to the parent process's console, if it has one, and gives stdout and stderr the
/// console's output when they have no handle of their own (a GUI-subsystem process starts with
/// none). A handle that is already set (redirected to a file or a pipe) is left alone. Returns
/// `false` when there is no parent console (started from Explorer): nothing is changed then.
pub fn attach_parent_console() -> bool {
    // SAFETY: `AttachConsole` takes a process id by value and no pointers; any failure is an `Err`.
    if unsafe { AttachConsole(ATTACH_PARENT_PROCESS) }.is_err() {
        return false;
    }
    point_at_console(STD_OUTPUT_HANDLE);
    point_at_console(STD_ERROR_HANDLE);
    true
}

/// Sets the standard handle `which` to the console's output when it has none.
fn point_at_console(which: STD_HANDLE) {
    // SAFETY: `GetStdHandle` takes a constant selector and no pointers; it only reads a handle.
    let current = unsafe { GetStdHandle(which) };
    if current.is_ok_and(|h| !h.is_invalid() && !h.0.is_null()) {
        return;
    }
    let Ok(console) = OpenOptions::new().read(true).write(true).open("CONOUT$") else {
        return;
    };
    // The handle stays open for the life of the process: it is the standard handle now.
    let raw = console.into_raw_handle();
    // SAFETY: `raw` is an open console handle this process owns and never closes; the call stores
    // it as the standard handle. A failure leaves the handle unset, as before.
    let _ = unsafe { SetStdHandle(which, HANDLE(raw)) };
}
