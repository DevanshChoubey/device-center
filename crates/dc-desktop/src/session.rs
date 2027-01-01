//! The person's session: a copy of the app that has to outlive it leaves it, and on Linux whether it is the one in
//! front.

use std::sync::Arc;
use std::time::Duration;

use crate::polled::Polled;

/// How often the system is asked which session is in front.
const EVERY: Duration = Duration::from_secs(2);

/// Whether the session of this program is the one in front, looked at until dropped. Linux alone says it here, through
/// `loginctl`; elsewhere, and where it is not there, it is [`crate::polled::Said::NotHere`].
pub fn in_front(changed: Arc<dyn Fn() + Send + Sync>) -> Polled<bool> {
    let open = || {
        let id = std::env::var("XDG_SESSION_ID")
            .ok()
            .filter(|_| cfg!(target_os = "linux"))?;
        let look = move || {
            let out = std::process::Command::new("loginctl")
                .args(["show-session", &id, "--property=Active", "--value"])
                .stdin(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .output()
                .ok()?;
            match String::from_utf8_lossy(&out.stdout).trim() {
                "yes" => Some(true),
                "no" => Some(false),
                _ => None,
            }
        };
        Some(Box::new(look) as crate::polled::Look<bool>)
    };
    crate::polled::poll("dc-session", EVERY, open, changed)
}

/// Begins a session of its own (`setsid`), so that Ctrl-C or a closed terminal of the program that started this one
/// does not end it. Nothing on systems other than Linux, where the program is started in a group of its own.
pub fn leave() {
    // It fails only when this program leads a group already; then it has its own.
    #[cfg(target_os = "linux")]
    let _ = rustix::process::setsid();
}
