//! A copy of the app that has to outlive it leaves its session.

/// Begins a session of its own (`setsid`), so that Ctrl-C or a closed terminal of the program that started this one
/// does not end it. Nothing on systems other than Linux, where the program is started in a group of its own.
pub fn leave() {
    // It fails only when this program leads a group already; then it has its own.
    #[cfg(target_os = "linux")]
    let _ = rustix::process::setsid();
}
