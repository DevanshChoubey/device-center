//! Printing to the console that started a GUI-subsystem program (Windows).

/// Attaches the process to its parent's console so `--help` and `--version` can print there.
///
/// `device-center.exe` is built for the Windows GUI subsystem and has no console of its own. On
/// Windows this attaches to the parent's console and points stdout and stderr at it unless they
/// are already redirected. Returns `false` when there is no parent console (started from Explorer)
/// and on every other platform, where nothing is needed.
#[must_use]
pub fn attach_parent_console() -> bool {
    #[cfg(target_os = "windows")]
    {
        dc_transport::winrt::attach_parent_console()
    }
    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}
