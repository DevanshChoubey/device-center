//! The main screen shrunk to one dot.

use windows::Win32::Graphics::Gdi::{
    CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC, GetPixel,
    HALFTONE, ReleaseDC, SRCCOPY, SelectObject, SetStretchBltMode, StretchBlt,
};
use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};

/// What `GetPixel` says when it failed.
const NO_COLOUR: u32 = 0xFFFF_FFFF;

/// Red, green and blue of the main screen's average; `None` when Windows did not say.
#[must_use]
pub fn screen_colour() -> Option<[u8; 3]> {
    // SAFETY: a plain question with no pointers.
    let width = unsafe { GetSystemMetrics(SM_CXSCREEN) };
    // SAFETY: as above.
    let height = unsafe { GetSystemMetrics(SM_CYSCREEN) };
    if width <= 0 || height <= 0 {
        return None;
    }
    // SAFETY: the screen's context; released below on every path.
    let screen = unsafe { GetDC(None) };
    if screen.is_invalid() {
        return None;
    }
    let colour = shrunk(screen, width, height);
    // SAFETY: the context got above, not used afterwards.
    unsafe { ReleaseDC(None, screen) };
    colour
}

fn shrunk(
    screen: windows::Win32::Graphics::Gdi::HDC,
    width: i32,
    height: i32,
) -> Option<[u8; 3]> {
    // SAFETY: a context compatible with the screen's, deleted below.
    let memory = unsafe { CreateCompatibleDC(Some(screen)) };
    if memory.is_invalid() {
        return None;
    }
    // SAFETY: a bitmap of one dot for the screen's context, deleted below.
    let bitmap = unsafe { CreateCompatibleBitmap(screen, 1, 1) };
    let colour = if bitmap.is_invalid() {
        None
    } else {
        // SAFETY: both handles are valid; the old object is selected again before the bitmap goes.
        let before = unsafe { SelectObject(memory, bitmap.into()) };
        // SAFETY: only sets how the shrinking averages.
        unsafe { SetStretchBltMode(memory, HALFTONE) };
        // SAFETY: both contexts are valid, and the sizes are those of the screen.
        let copied = unsafe {
            StretchBlt(
                memory,
                0,
                0,
                1,
                1,
                Some(screen),
                0,
                0,
                width,
                height,
                SRCCOPY,
            )
        };
        let colour = copied.as_bool().then(|| {
            // SAFETY: the one dot of the bitmap selected into this context.
            unsafe { GetPixel(memory, 0, 0) }.0
        });
        // SAFETY: puts back what was selected before.
        unsafe { SelectObject(memory, before) };
        // SAFETY: the bitmap made above, no longer selected.
        let _ = unsafe { DeleteObject(bitmap.into()) };
        colour
    };
    // SAFETY: the context made above.
    let _ = unsafe { DeleteDC(memory) };
    // `0x00BBGGRR`.
    colour.filter(|c| *c != NO_COLOUR).map(|c| {
        let [red, green, blue, _] = c.to_le_bytes();
        [red, green, blue]
    })
}
