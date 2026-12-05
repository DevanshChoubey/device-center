//! The hot key calls: `RegisterHotKey` with no window, so `WM_HOTKEY` is posted to the calling
//! thread's queue, and that thread's message loop. Every call is made on the hot-key thread of
//! [`crate::hotkey::HotKeys`].

use windows::Win32::Foundation::{ERROR_HOTKEY_ALREADY_REGISTERED, LPARAM, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN, RegisterHotKey,
    UnregisterHotKey,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetMessageW, MSG, PM_NOREMOVE, PeekMessageW, PostThreadMessageW, WM_APP, WM_HOTKEY, WM_QUIT,
};
use windows::core::HRESULT;

use crate::hotkey::{HotKeyError, HotKeyMods};

/// What the thread's queue handed over.
pub(crate) enum Message {
    /// A hot key was pressed: its number.
    HotKey(u32),
    /// Another thread asked for something.
    Wake,
    /// The loop must end.
    Quit,
    /// Anything else.
    Other,
}

/// The calling thread's id.
pub(crate) fn thread_id() -> u32 {
    // SAFETY: no arguments; it reads the calling thread's id.
    unsafe { GetCurrentThreadId() }
}

/// Makes the calling thread's message queue, so messages posted to it from now on are kept.
pub(crate) fn make_queue() {
    let mut message = MSG::default();
    // SAFETY: `message` is a writable MSG that outlives the call; no window, no range, and
    // nothing is removed.
    let _peeked = unsafe { PeekMessageW(&raw mut message, None, 0, 0, PM_NOREMOVE) };
}

/// Waits for the next message of the calling thread.
pub(crate) fn next_message() -> Message {
    let mut message = MSG::default();
    // SAFETY: `message` is a writable MSG that outlives the call; no window and no range: every
    // message of this thread.
    let got = unsafe { GetMessageW(&raw mut message, None, 0, 0) };
    // 0 is WM_QUIT; -1 is an error, after which the loop cannot go on.
    if got.0 <= 0 || message.message == WM_QUIT {
        return Message::Quit;
    }
    match message.message {
        WM_HOTKEY => u32::try_from(message.wParam.0).map_or(Message::Other, Message::HotKey),
        WM_APP => Message::Wake,
        _ => Message::Other,
    }
}

fn post(thread: u32, message: u32) -> bool {
    // SAFETY: plain values; a thread that has gone makes the call fail, which is reported.
    unsafe { PostThreadMessageW(thread, message, WPARAM(0), LPARAM(0)) }.is_ok()
}

/// Wakes the hot-key thread to look at its calls.
pub(crate) fn post_wake(thread: u32) -> bool {
    post(thread, WM_APP)
}

/// Ends the hot-key thread's loop.
pub(crate) fn post_quit(thread: u32) -> bool {
    post(thread, WM_QUIT)
}

/// Registers `vk` with `mods` under `number`, for the calling thread. Repeats while held are
/// not reported (`MOD_NOREPEAT`).
pub(crate) fn register(number: u32, mods: HotKeyMods, vk: u32) -> Result<(), HotKeyError> {
    let mut flags = MOD_NOREPEAT;
    for (on, flag) in [
        (mods.ctrl, MOD_CONTROL),
        (mods.alt, MOD_ALT),
        (mods.shift, MOD_SHIFT),
        (mods.win, MOD_WIN),
    ] {
        if on {
            flags = HOT_KEY_MODIFIERS(flags.0 | flag.0);
        }
    }
    let id = i32::try_from(number).map_err(|_| HotKeyError::Refused(0))?;
    // SAFETY: no window (the calling thread's queue gets the message), and plain values.
    unsafe { RegisterHotKey(None, id, flags, vk) }.map_err(|e| {
        if e.code() == HRESULT::from_win32(ERROR_HOTKEY_ALREADY_REGISTERED.0) {
            HotKeyError::InUse
        } else {
            HotKeyError::Refused(e.code().0.cast_unsigned())
        }
    })
}

/// Takes away the hot key registered under `number` by the calling thread.
pub(crate) fn unregister(number: u32) {
    if let Ok(id) = i32::try_from(number) {
        // SAFETY: no window, and a plain id; one that is not registered makes the call fail,
        // which changes nothing.
        let _ignored = unsafe { UnregisterHotKey(None, id) };
    }
}
