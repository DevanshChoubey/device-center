//! Linux: waits until the app's socket comes or goes (`inotify`), or until woken. No timer runs.

use std::io::{self, Read as _, Write as _};
use std::mem::MaybeUninit;
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::fs::inotify::{self, CreateFlags, Reader, WatchFlags};

use crate::control::{DIR, SOCKET};

/// Ends a wait. Any number of calls before the next wait count as one.
#[derive(Clone)]
pub(super) struct Wake(Arc<UnixStream>);

impl Wake {
    pub(super) fn wake(&self) {
        // Full: it is woken already.
        let _ = (&*self.0).write(&[0]);
    }
}

pub(super) struct Watch {
    woken: UnixStream,
    /// The user's runtime directory and what tells of changes in it; `None` without one, or when the
    /// system has no more watches to give.
    dirs: Option<(PathBuf, OwnedFd)>,
}

impl Watch {
    pub(super) fn new(base: Option<PathBuf>) -> io::Result<(Wake, Self)> {
        let (wake, woken) = UnixStream::pair()?;
        wake.set_nonblocking(true)?;
        woken.set_nonblocking(true)?;
        let dirs = base.and_then(|b| {
            let fd = inotify::init(CreateFlags::CLOEXEC | CreateFlags::NONBLOCK).ok()?;
            Some((b, fd))
        });
        Ok((Wake(Arc::new(wake)), Self { woken, dirs }))
    }

    /// Watches the app's directory, and the one it is made in until then. Asking again is harmless.
    pub(super) fn arm(&self) {
        let Some((base, fd)) = &self.dirs else {
            return;
        };
        let made = WatchFlags::CREATE | WatchFlags::MOVED_TO | WatchFlags::ONLYDIR;
        let _ = inotify::add_watch(fd, base, made);
        // The app sets the socket's mode once it listens (ATTRIB): only then does it answer.
        let socket = made | WatchFlags::ATTRIB | WatchFlags::DELETE | WatchFlags::DONT_FOLLOW;
        let _ = inotify::add_watch(fd, base.join(DIR), socket);
    }

    /// Waits until the app's socket or its directory changed, [`Wake::wake`], or `limit`.
    pub(super) fn wait(&mut self, limit: Option<Duration>) {
        let limit = limit.and_then(|l| Timespec::try_from(l).ok());
        loop {
            let mut fds = vec![PollFd::new(&self.woken, PollFlags::IN)];
            if let Some((_, fd)) = &self.dirs {
                fds.push(PollFd::new(fd, PollFlags::IN));
            }
            match poll(&mut fds, limit.as_ref()) {
                Err(rustix::io::Errno::INTR) => continue,
                // The time is up, or nothing can be waited for.
                Ok(0) | Err(_) => return,
                Ok(_) => {}
            }
            let woken = matches!(self.woken.read(&mut [0; 64]), Ok(n) if n > 0);
            if self.app_changed() || woken {
                return;
            }
        }
    }

    /// Takes what is told, and says whether any of it is about the app.
    fn app_changed(&self) -> bool {
        let Some((_, fd)) = &self.dirs else {
            return false;
        };
        let mut buffer = [MaybeUninit::uninit(); 4096];
        let mut events = Reader::new(fd, &mut buffer);
        let mut ours = false;
        while let Ok(event) = events.next() {
            ours |= event.file_name().is_none_or(|name| {
                let name = name.to_bytes();
                name == DIR.as_bytes() || name == SOCKET.as_bytes()
            });
        }
        ours
    }
}
