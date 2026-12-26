//! `SendInput` and `GetAsyncKeyState`, for [`crate::typing`].

use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT,
    KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, KEYEVENTF_SCANCODE, KEYEVENTF_UNICODE, SendInput,
    VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
};

use crate::typing::Input;

fn native(input: Input, up: bool) -> INPUT {
    let (scan, mut flags) = match input {
        Input::Key { scan, extended } => {
            let more = if extended {
                KEYEVENTF_EXTENDEDKEY
            } else {
                KEYBD_EVENT_FLAGS::default()
            };
            (scan, KEYEVENTF_SCANCODE | more)
        }
        Input::Unit(unit) => (unit, KEYEVENTF_UNICODE),
    };
    if up {
        flags |= KEYEVENTF_KEYUP;
    }
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wScan: scan,
                dwFlags: flags,
                ..KEYBDINPUT::default()
            },
        },
    }
}

/// Hands these to Windows, down or up. Whether it took all of them; a program that runs as administrator and does not get
/// them is not told.
#[must_use]
pub fn send(inputs: &[Input], up: bool) -> bool {
    let inputs: Vec<INPUT> = inputs.iter().map(|i| native(*i, up)).collect();
    let Ok(size) = i32::try_from(size_of::<INPUT>()) else {
        return false;
    };
    // SAFETY: a slice of whole INPUTs of the keyboard kind, with the size of one.
    let taken = unsafe { SendInput(&inputs, size) };
    usize::try_from(taken) == Ok(inputs.len())
}

/// Whether Shift, Ctrl, Alt or a Windows key is down now. No other key is looked at.
#[must_use]
pub fn modifier_held() -> bool {
    [VK_SHIFT, VK_CONTROL, VK_MENU, VK_LWIN, VK_RWIN]
        .into_iter()
        .any(|key| {
            // SAFETY: a plain number; it reads the state of one key.
            let state = unsafe { GetAsyncKeyState(key.0.into()) };
            // The highest bit says that it is down.
            state < 0
        })
}
