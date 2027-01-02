//! The person's session: a copy of the app that has to outlive it leaves it, and on Linux whether it is the one in
//! front.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use crate::polled::Polled;

/// How often the system is asked which session is in front.
const EVERY: Duration = Duration::from_secs(2);

/// Whether the session of this program is the one in front, looked at until dropped. Linux alone says it here, through
/// `loginctl`; elsewhere, and where it is not there, it is [`crate::polled::Said::NotHere`].
pub fn in_front(changed: Arc<dyn Fn() + Send + Sync>) -> Polled<bool> {
    let id = std::env::var("XDG_SESSION_ID")
        .ok()
        .filter(|_| cfg!(target_os = "linux"));
    watch("loginctl".into(), id, EVERY, changed)
}

fn watch(
    loginctl: PathBuf,
    id: Option<String>,
    every: Duration,
    changed: Arc<dyn Fn() + Send + Sync>,
) -> Polled<bool> {
    let open = move || {
        let (id, loginctl) = (id.clone()?, loginctl.clone());
        let look = move || {
            let out = std::process::Command::new(&loginctl)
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
    // A look can fail once, such as while the system is busy: it is asked again later.
    crate::polled::poll_again("dc-session", every, every.saturating_mul(5), open, changed)
}

/// Begins a session of its own (`setsid`), so that Ctrl-C or a closed terminal of the program that started this one
/// does not end it. Nothing on systems other than Linux, where the program is started in a group of its own.
pub fn leave() {
    // It fails only when this program leads a group already; then it has its own.
    #[cfg(target_os = "linux")]
    let _ = rustix::process::setsid();
}

#[cfg(all(test, unix))]
mod tests {
    use std::os::unix::fs::PermissionsExt as _;
    use std::time::Instant;

    use super::*;
    use crate::polled::Said;

    #[test]
    fn one_failed_look_is_asked_again_later() {
        let dir = tempfile::tempdir().unwrap();
        let once = dir.path().join("once");
        let path = dir.path().join("loginctl");
        let body = format!(
            "#!/bin/sh\nif [ -e {once} ]; then echo yes; else : > {once}; exit 1; fi\n",
            once = once.display()
        );
        std::fs::write(&path, body).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        let every = Duration::from_millis(50);
        let front = watch(path, Some("1".to_owned()), every, Arc::new(|| {}));
        let until = Instant::now() + Duration::from_secs(30);
        while front.said() != Said::Is(true) {
            assert!(Instant::now() < until, "{:?}", front.said());
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}
