//! Linux: which way this desktop has, and the thread that follows it.

use std::io;
use std::os::fd::{BorrowedFd, OwnedFd};
use std::path::Path;
use std::sync::mpsc::{Receiver, sync_channel};
use std::time::Duration;

use rustix::event::{PollFd, PollFlags, poll};
use rustix::pipe::{PipeFlags, pipe_with};

use super::{FrontState, NotPossible, Sink, kwin, wlr, x11};
use crate::sandbox::{FLATPAK_INFO, in_flatpak};

/// What the session says it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Session {
    wayland: bool,
    x11: bool,
    sandbox: bool,
    desktop: Desktop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Desktop {
    Plasma,
    Gnome,
    Other,
}

impl Session {
    fn now() -> Self {
        let set = |name| std::env::var_os(name).is_some_and(|v| !v.is_empty());
        let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
        Self::of(
            (set("WAYLAND_DISPLAY"), set("DISPLAY")),
            &desktop,
            in_flatpak(Path::new(FLATPAK_INFO)),
        )
    }

    /// `desktop` is a list with colons, as in "ubuntu:GNOME".
    fn of((wayland, x11): (bool, bool), desktop: &str, sandbox: bool) -> Self {
        let is = |name: &str| desktop.split(':').any(|d| d.eq_ignore_ascii_case(name));
        Self {
            wayland,
            x11,
            sandbox,
            desktop: if is("KDE") {
                Desktop::Plasma
            } else if is("GNOME") {
                Desktop::Gnome
            } else {
                Desktop::Other
            },
        }
    }

    /// The ways to try, in this order. The first that the desktop has is taken.
    fn ways(self) -> &'static [Way] {
        match (self.wayland, self.x11) {
            // `DISPLAY` is there for the programs of X11 on it, and knows only of those.
            (true, _) if self.desktop == Desktop::Plasma && !self.sandbox => &[Way::Wlr, Way::Kwin],
            (true, _) if self.desktop == Desktop::Gnome => &[],
            (true, _) => &[Way::Wlr],
            (false, true) => &[Way::X11],
            (false, false) => &[],
        }
    }

    fn why_not(self) -> NotPossible {
        match self.desktop {
            Desktop::Gnome if self.wayland => NotPossible::Gnome,
            Desktop::Plasma if self.wayland && self.sandbox => NotPossible::Sandbox,
            Desktop::Gnome | Desktop::Plasma | Desktop::Other => NotPossible::Desktop,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Way {
    Wlr,
    Kwin,
    X11,
}

/// How a way ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum End {
    /// The desktop does not have it; nothing was reported.
    NotOffered,
    /// The watch was dropped.
    Stopped,
    /// The desktop did not answer, or is gone.
    Lost,
}

/// The other end of the pipe that says "stop": it is readable once the [`Watch`] is dropped.
pub(super) struct Stop(OwnedFd);

/// What a wait ended with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Woke {
    /// There is something to read.
    Ready,
    /// The watch is over.
    Stop,
}

impl Stop {
    #[cfg(test)]
    pub(super) fn of(read: OwnedFd) -> Self {
        Self(read)
    }

    /// Waits, without using the processor, until `fd` can be read or the watch is over.
    pub(super) fn wait(&self, fd: BorrowedFd<'_>) -> io::Result<Woke> {
        let mut fds = [
            PollFd::new(&self.0, PollFlags::IN),
            PollFd::from_borrowed_fd(fd, PollFlags::IN),
        ];
        loop {
            match poll(&mut fds, None) {
                Ok(_) => break,
                Err(rustix::io::Errno::INTR) => {}
                Err(error) => return Err(error.into()),
            }
        }
        let [stop, _] = &fds;
        Ok(if stop.revents().is_empty() {
            Woke::Ready
        } else {
            Woke::Stop
        })
    }

    /// Waits until the watch is over.
    #[cfg(test)]
    pub(super) fn wait_for_end(&self) {
        let _ended = self.wait(std::os::fd::AsFd::as_fd(&self.0));
    }
}

/// How long the end of the watch is waited for.
const ENDS_WITHIN: Duration = Duration::from_millis(200);

/// The thread; dropping it ends it.
pub(super) struct Watch {
    /// Closing it ends the wait.
    stop: Option<OwnedFd>,
    /// Its other end is dropped when the thread ends.
    ended: Receiver<()>,
}

impl Drop for Watch {
    fn drop(&mut self) {
        self.stop = None;
        // The window waits for this, so not for long: a desktop that hangs does not hold it up, and the thread ends
        // when the desktop answers. `KWin` is given time to forget the script before the app is gone.
        let _late = self.ended.recv_timeout(ENDS_WITHIN);
    }
}

pub(super) fn not_possible_here() -> Option<NotPossible> {
    let session = Session::now();
    (session.desktop == Desktop::Gnome && session.ways().is_empty()).then(|| session.why_not())
}

pub(super) fn watch(sink: &Sink) -> Option<Watch> {
    let session = Session::now();
    if session.ways().is_empty() {
        sink.state(FrontState::NotPossible(session.why_not()));
        return None;
    }
    let watched = sink.clone();
    let started = pipe_with(PipeFlags::CLOEXEC)
        .map_err(io::Error::from)
        .and_then(|(read, write)| {
            let (running, ended) = sync_channel(0);
            std::thread::Builder::new()
                .name("dc-front".to_owned())
                .spawn(move || {
                    run(session, &watched, &Stop(read));
                    drop(running);
                })?;
            Ok(Watch {
                stop: Some(write),
                ended,
            })
        });
    if started.is_err() {
        sink.state(FrontState::Failed);
    }
    started.ok()
}

fn run(session: Session, sink: &Sink, stop: &Stop) {
    for way in session.ways() {
        let end = match way {
            Way::Wlr => wlr::run(sink, stop),
            Way::Kwin => kwin::run(sink, stop),
            Way::X11 => x11::run(sink, stop),
        };
        match end {
            End::NotOffered => {}
            End::Stopped => return,
            End::Lost => {
                tracing::debug!(?way, "the desktop stopped saying what is in front");
                sink.state(FrontState::Failed);
                return;
            }
        }
    }
    sink.state(FrontState::NotPossible(session.why_not()));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ways(wayland: bool, desktop: &str, sandbox: bool) -> (&'static [Way], NotPossible) {
        let session = Session::of((wayland, true), desktop, sandbox);
        (session.ways(), session.why_not())
    }

    // derived-doc: XDG_CURRENT_DESKTOP, <https://specifications.freedesktop.org/desktop-entry-spec/latest/>
    // ("OnlyShowIn"), and its values at <https://specifications.freedesktop.org/menu-spec/latest/onlyshowin-registry.html>,
    // read 2026-12-24.
    #[test]
    fn each_session_has_its_way_and_gnome_on_wayland_none_that_works() {
        assert_eq!(ways(false, "ubuntu:GNOME", false).0, [Way::X11]);
        assert_eq!(ways(true, "sway", false).0, [Way::Wlr]);
        assert_eq!(ways(true, "KDE", false).0, [Way::Wlr, Way::Kwin]);
        // The script would need a permission the package does not have.
        let sandboxed: (&[Way], _) = (&[Way::Wlr], NotPossible::Sandbox);
        assert_eq!(ways(true, "KDE", true), sandboxed);
        let gnome: (&[Way], _) = (&[], NotPossible::Gnome);
        assert_eq!(ways(true, "ubuntu:GNOME", false), gnome);
        assert_eq!(ways(true, "COSMIC", false).1, NotPossible::Desktop);
        assert_eq!(Session::of((false, false), "", false).ways(), []);
    }

    #[test]
    fn dropping_the_watch_ends_the_wait() {
        let (read, write) = pipe_with(PipeFlags::CLOEXEC).unwrap();
        let waits = std::thread::spawn(move || Stop(read).wait_for_end());
        drop(write);
        waits.join().unwrap();
    }
}
