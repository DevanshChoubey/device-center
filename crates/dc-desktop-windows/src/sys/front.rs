//! The foreground window's program. Every call is made on the thread of [`crate::front::Watch`].

use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM, WPARAM};
use windows::Win32::System::Threading::{
    GetCurrentThreadId, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    QueryFullProcessImageNameW,
};
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::WindowsAndMessaging::{
    EVENT_SYSTEM_FOREGROUND, GetForegroundWindow, GetWindowThreadProcessId, PostThreadMessageW,
    WINEVENT_OUTOFCONTEXT, WM_APP,
};
use windows::core::PWSTR;

/// The hook; dropping it takes it away.
pub(crate) struct Hook(HWINEVENTHOOK);

impl Hook {
    /// Asks for the foreground events of every process, delivered to the calling thread's message loop.
    pub(crate) fn new() -> Option<Self> {
        // SAFETY: `changed` has the signature that is asked for and is there as long as the program; out of context
        // no module is needed, and it runs on this thread.
        let hook = unsafe {
            SetWinEventHook(
                EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_FOREGROUND,
                None,
                Some(changed),
                0,
                0,
                WINEVENT_OUTOFCONTEXT,
            )
        };
        (!hook.is_invalid()).then_some(Self(hook))
    }
}

impl Drop for Hook {
    fn drop(&mut self) {
        // SAFETY: the hook was made by this thread and is taken away once.
        let _ignored = unsafe { UnhookWinEvent(self.0) };
    }
}

/// Another window came to the front. It only wakes the loop, which looks for itself.
unsafe extern "system" fn changed(
    _: HWINEVENTHOOK,
    _: u32,
    _: HWND,
    _: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    // SAFETY: no arguments; it reads the calling thread's id.
    let thread = unsafe { GetCurrentThreadId() };
    // SAFETY: plain values; it posts to the calling thread, which has a queue.
    let _ignored = unsafe { PostThreadMessageW(thread, WM_APP, WPARAM(0), LPARAM(0)) };
}

/// The full path of the program whose window is in front; `None` when no window is, or its program does not let
/// itself be asked.
pub(crate) fn program_in_front() -> Option<String> {
    // SAFETY: no arguments.
    let window = unsafe { GetForegroundWindow() };
    if window.is_invalid() {
        return None;
    }
    let mut process = 0;
    // SAFETY: `process` is a writable number that outlives the call; a window that has gone leaves it 0.
    let _thread = unsafe { GetWindowThreadProcessId(window, Some(&raw mut process)) };
    if process == 0 {
        return None;
    }
    path_of_process(process)
}

/// The full path of a program; `None` when it does not let itself be asked.
pub(crate) fn path_of_process(process: u32) -> Option<String> {
    // SAFETY: plain values. The right asked for is the least that gives the name.
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process) }.ok()?;
    let path = path_of(handle);
    // SAFETY: the handle was opened above and is closed once.
    let _ignored = unsafe { CloseHandle(handle) };
    path
}

fn path_of(process: HANDLE) -> Option<String> {
    let mut path = [0_u16; 1024];
    let mut length = u32::try_from(path.len()).ok()?;
    // SAFETY: `path` has `length` places and both outlive the call, which writes at most that many.
    unsafe {
        QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            PWSTR(path.as_mut_ptr()),
            &raw mut length,
        )
    }
    .ok()?;
    let path = path.get(..usize::try_from(length).ok()?)?;
    Some(String::from_utf16_lossy(path))
}
