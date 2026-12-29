//! `SendInput`, `GetAsyncKeyState` and `GetSystemMetrics`, for [`crate::typing`].

use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBD_EVENT_FLAGS, KEYBDINPUT,
    KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, KEYEVENTF_SCANCODE, KEYEVENTF_UNICODE,
    MOUSE_EVENT_FLAGS, MOUSEEVENTF_HWHEEL, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP,
    MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_MOVE, MOUSEEVENTF_RIGHTDOWN,
    MOUSEEVENTF_RIGHTUP, MOUSEEVENTF_WHEEL, MOUSEINPUT, SendInput, VK_CONTROL, VK_LWIN, VK_MENU,
    VK_RWIN, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_SWAPBUTTON};

use crate::typing::{Button, Input};

/// `button` as the person has set the mouse.
#[must_use]
pub fn as_set(button: Button) -> Button {
    // SAFETY: a plain number; it reads one setting.
    let swapped = unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0;
    button.when_swapped(swapped)
}

fn mouse(flags: MOUSE_EVENT_FLAGS, (dx, dy): (i32, i32), wheel: i32) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx,
                dy,
                // Signed, in a field without a sign.
                mouseData: wheel.cast_unsigned(),
                dwFlags: flags,
                ..MOUSEINPUT::default()
            },
        },
    }
}

fn native(input: Input, up: bool) -> INPUT {
    let (scan, mut flags) = match input {
        Input::Button(button) => {
            let [down, let_go] = match button {
                Button::Left => [MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP],
                Button::Middle => [MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP],
                Button::Right => [MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP],
            };
            return mouse(if up { let_go } else { down }, (0, 0), 0);
        }
        Input::Wheel(by) => return mouse(MOUSEEVENTF_WHEEL, (0, 0), by),
        Input::SideWheel(by) => return mouse(MOUSEEVENTF_HWHEEL, (0, 0), by),
        Input::Move(right, down) => return mouse(MOUSEEVENTF_MOVE, (right, down), 0),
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
    // SAFETY: a slice of whole INPUTs, each of the kind it says, with the size of one.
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
