//! Opening a page in the person's own browser: the one place the app does it. Tests give another [`Opener`].
//!
//! The app asks the system to open an address and makes no request of its own (rule D6). It cannot see whether
//! a window came up, only whether the system says that it could not do it, so nothing here says "opened".

use std::io;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, sync_channel};
use std::time::{Duration, Instant};

use dc_api::Repaint;

/// Asks the system to open an address. It may take a few seconds, and runs on a thread of its own.
pub type Opener = Arc<dyn Fn(&str) -> io::Result<()> + Send + Sync>;

/// How long the system's command may take to say that it failed. One that still runs then has a browser: some
/// commands stay until it is closed.
const LIMIT: Duration = Duration::from_secs(5);
/// How often it is looked at.
const LOOK: Duration = Duration::from_millis(50);

/// The system's own way.
#[must_use]
pub fn system() -> Opener {
    Arc::new(|address| {
        let mut command = command(address);
        command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        wait(command.spawn()?)
    })
}

/// No shell is between: an address has signs that mean something to one.
fn command(address: &str) -> Command {
    if cfg!(windows) {
        let mut command = Command::new(windows_program("rundll32.exe"));
        command.args(["url.dll,FileProtocolHandler", address]);
        command
    } else {
        let mut command = Command::new(if cfg!(target_os = "macos") {
            "/usr/bin/open"
        } else {
            "xdg-open"
        });
        command.arg(address);
        command
    }
}

/// A program of Windows' own by its full path, so none of that name beside the app or on the path is started.
pub(crate) fn windows_program(name: &str) -> std::path::PathBuf {
    let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
    std::path::Path::new(&root).join("System32").join(name)
}

/// Waits until the command is over, at most [`LIMIT`]. One that goes on is left alone, and reaped later.
fn wait(mut child: Child) -> io::Result<()> {
    dc_api::ui_guard::may_block("waiting for the browser");
    let began = Instant::now();
    while began.elapsed() < LIMIT {
        match child.try_wait()? {
            Some(status) if status.success() => return Ok(()),
            Some(status) => return Err(io::Error::other(status.to_string())),
            None => std::thread::sleep(LOOK),
        }
    }
    let reaper = std::thread::Builder::new().name("dc-browser-end".to_owned());
    // Without a thread it is reaped when the app ends.
    let _ = reaper.spawn(move || child.wait());
    Ok(())
}

/// An address that is being opened.
pub(crate) struct Opening(Receiver<bool>);

impl Opening {
    /// Has `opener` open `address` on a thread of its own; `None` when there is no thread for it.
    pub(crate) fn start(opener: &Opener, address: String, repaint: Repaint) -> Option<Self> {
        let (tx, answer) = sync_channel(1);
        let opener = Arc::clone(opener);
        std::thread::Builder::new()
            .name("dc-browser".to_owned())
            .spawn(move || {
                let asked = opener(&address);
                if let Err(error) = &asked {
                    // The kind only: the address holds the report.
                    tracing::warn!(kind = ?error.kind(), "no browser was opened");
                }
                let _ = tx.send(asked.is_ok());
                repaint();
            })
            .ok()?;
        Some(Self(answer))
    }

    /// Whether the system took it, once it has said so.
    pub(crate) fn poll(&self) -> Option<bool> {
        match self.0.try_recv() {
            Ok(opened) => Some(opened),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(false),
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn a_command_that_fails_is_told_from_one_that_does_not() {
        let run = |program: &str| wait(Command::new(program).spawn().unwrap());
        assert!(run("true").is_ok());
        assert!(run("false").is_err());
    }

    #[test]
    fn the_address_is_one_argument_as_it_is() {
        let address = "https://example.org/new?a=%26&b=%23;$(x)";
        let command = command(address);
        assert_eq!(command.get_args().collect::<Vec<_>>(), [address]);
    }
}
