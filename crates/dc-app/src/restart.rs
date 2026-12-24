//! Starting the app again after an update.

use std::ffi::OsString;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// How long `open` may take to say that it could not start the app.
const LIMIT: Duration = Duration::from_secs(3);
const PAUSE: Duration = Duration::from_millis(50);
/// The hidden argument of [`crate::args::Args::after_update`].
const AFTER_UPDATE: &str = "--after-update";

/// What `/usr/bin/open` is told, when `exe` is in a macOS app bundle.
fn open_arguments(exe: &Path) -> Option<[OsString; 4]> {
    let bundle = dc_api::update::app_bundle(exe)?;
    Some([
        // This copy still runs: a new one, not this one brought to the front.
        "-n".into(),
        bundle.into(),
        "--args".into(),
        AFTER_UPDATE.into(),
    ])
}

/// Starts `exe` again. The new copy waits for this process to end.
pub(crate) fn relaunch(exe: &Path) {
    // The system starts an app, so that its permissions are its own and not asked for in the
    // name of this process, whose files are gone.
    if cfg!(target_os = "macos")
        && let Some(arguments) = open_arguments(exe)
        && opened(Command::new("/usr/bin/open").args(arguments))
    {
        return;
    }
    let child = Command::new(exe)
        .arg(AFTER_UPDATE)
        .stdin(Stdio::piped())
        .spawn();
    match child {
        // Kept, so the pipe closes when this process ends and not before.
        Ok(child) => std::mem::forget(child),
        Err(error) => tracing::warn!(%error, "the new version could not be started"),
    }
}

/// Whether `command` started and did not fail. One that takes longer is left to itself: the new
/// copy may be waiting for this process to end.
fn opened(command: &mut Command) -> bool {
    dc_api::ui_guard::may_block("starting the new version");
    let mut child = match command.stdin(Stdio::null()).spawn() {
        Ok(child) => child,
        Err(error) => {
            tracing::warn!(%error, "the system did not start the new version");
            return false;
        }
    };
    let started = Instant::now();
    while started.elapsed() < LIMIT {
        match child.try_wait() {
            Ok(Some(status)) => return status.success(),
            Ok(None) => std::thread::sleep(PAUSE),
            Err(_) => return true,
        }
    }
    true
}

/// Returns when the copy that started this one directly has ended. One started by the system
/// (macOS) has nothing to read here; [`crate::single::start_after_update`] waits for the lock.
pub(crate) fn wait_for_the_old_copy() {
    // Nothing is ever written: the read ends when the other end of the pipe closes.
    let _ = std::io::copy(&mut std::io::stdin().lock(), &mut std::io::sink());
}

#[cfg(test)]
mod tests {
    use clap::Parser as _;

    use super::*;

    #[test]
    fn an_app_bundle_is_opened_as_a_new_copy_that_knows_why() {
        let exe = Path::new("/Applications/My App.app/Contents/MacOS/device-center");
        let arguments = open_arguments(exe).unwrap();
        assert_eq!(
            arguments,
            ["-n", "/Applications/My App.app", "--args", "--after-update"].map(OsString::from)
        );
        assert_eq!(open_arguments(Path::new("/usr/bin/device-center")), None);
        let args = crate::args::Args::try_parse_from(["device-center", AFTER_UPDATE]).unwrap();
        assert!(args.after_update);
    }

    #[cfg(unix)]
    #[test]
    fn a_refused_start_is_noticed_and_a_slow_one_is_not_waited_for() {
        let sh = |script| opened(Command::new("/bin/sh").args(["-c", script]));
        assert!(sh("exit 0"));
        assert!(!sh("exit 1"));
        assert!(!opened(&mut Command::new("/nonexistent/open")));
        let started = Instant::now();
        assert!(sh("exec sleep 30 >/dev/null 2>&1"));
        assert!(started.elapsed() < Duration::from_secs(20));
    }
}
