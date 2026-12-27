//! The system's snapshot of all processes.

use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};

use crate::running::until_zero;

/// The snapshot; dropping it closes it.
struct Snapshot(HANDLE);

impl Drop for Snapshot {
    fn drop(&mut self) {
        // SAFETY: the handle was opened by `CreateToolhelp32Snapshot` and is closed once.
        let _ignored = unsafe { CloseHandle(self.0) };
    }
}

/// Shows the number and the file name of each process. Whether Windows gave the list.
pub(crate) fn each(show: &mut dyn FnMut(u32, &str)) -> bool {
    // SAFETY: plain values; 0 is every process.
    let Ok(handle) = (unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }) else {
        return false;
    };
    let snapshot = Snapshot(handle);
    let Ok(size) = u32::try_from(size_of::<PROCESSENTRY32W>()) else {
        return false;
    };
    let mut entry = PROCESSENTRY32W {
        dwSize: size,
        ..PROCESSENTRY32W::default()
    };
    // SAFETY: `entry` says its own size and outlives the call.
    let mut more = unsafe { Process32FirstW(snapshot.0, &raw mut entry) }.is_ok();
    if !more {
        return false;
    }
    while more {
        show(entry.th32ProcessID, &until_zero(&entry.szExeFile));
        // SAFETY: the same.
        more = unsafe { Process32NextW(snapshot.0, &raw mut entry) }.is_ok();
    }
    true
}
