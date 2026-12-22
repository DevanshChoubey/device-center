//! Where the app listens on Unix, the lock that keeps it to one app per user, and the system's
//! two ends of a connection.

use std::fs::{self, DirBuilder, File, OpenOptions, Permissions, TryLockError};
use std::io::{self, ErrorKind};
use std::os::unix::fs::{
    DirBuilderExt as _, MetadataExt as _, OpenOptionsExt as _, PermissionsExt as _,
};
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};

use super::server::Serving;
use super::{Claim, ControlError};

pub(crate) const DIR: &str = "device-center";
pub(crate) const SOCKET: &str = "control.sock";
const LOCK: &str = "control.lock";

/// The one running app's socket. Closing or dropping it removes the socket, then releases the
/// lock.
#[derive(Debug)]
pub struct Listener {
    pub(super) socket: UnixListener,
    /// The user whose programs may connect: ours, or another in a test.
    pub(super) user: u32,
    path: PathBuf,
    /// Held while the socket is ours; `None` once closed.
    lock: Option<File>,
    /// Run when the server learns of the shutdown, before it acts on it.
    #[cfg(test)]
    pub(super) on_stop: std::sync::Mutex<Option<OnStop>>,
}

/// A test's pause in the shutdown, given the socket's path.
#[cfg(test)]
pub(super) struct OnStop(pub(super) Box<dyn FnOnce(&Path) + Send>);

#[cfg(test)]
impl std::fmt::Debug for OnStop {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("OnStop")
    }
}

#[cfg(test)]
impl Listener {
    /// Runs the test's pause, if one was set.
    pub(super) fn stopping(&self) {
        let hook = self
            .on_stop
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take();
        if let Some(OnStop(hook)) = hook {
            hook(&self.path);
        }
    }
}

impl Listener {
    /// Removes the socket, so no client finds it any more, then releases the lock, so a new app
    /// may start. Clients already connected stay connected. Only the first call removes: after
    /// it, the path may be a new app's socket.
    pub(super) fn close(&mut self) {
        if self.lock.is_some() {
            let _ = fs::remove_file(&self.path);
        }
        self.lock = None;
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        self.close();
    }
}

/// The user id this process acts as.
pub(super) fn our_uid() -> u32 {
    rustix::process::geteuid().as_raw()
}

/// The user's own directory for sockets.
pub(crate) fn base() -> Option<PathBuf> {
    let base = if cfg!(target_os = "macos") {
        // Per user on macOS.
        Some(std::env::temp_dir())
    } else {
        std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from)
    };
    base.filter(|b| b.is_absolute())
}

/// The socket in `base`, or why its directory is not safe. An error of the kind `NotFound` means
/// no app ever made it.
pub(super) fn socket_in(base: &Path) -> io::Result<PathBuf> {
    let dir = base.join(DIR);
    // Not followed: a link could lead into a directory somebody else controls.
    let found = fs::symlink_metadata(&dir)?;
    let problem = if !found.is_dir() {
        "is not a directory"
    } else if found.uid() != our_uid() {
        "belongs to another user"
    } else if found.mode() & 0o077 != 0 {
        "is open to other users"
    } else {
        return Ok(dir.join(SOCKET));
    };
    Err(io::Error::new(
        ErrorKind::PermissionDenied,
        format!("{} {problem}", dir.display()),
    ))
}

/// Asks to be the one running app of this user. Do it once, when the app starts.
#[must_use]
pub fn claim() -> Claim {
    match base() {
        Some(base) => claim_in(&base),
        None => Claim::NoPlace("XDG_RUNTIME_DIR is not set".to_owned()),
    }
}

/// [`claim`] in a given runtime directory.
#[must_use]
pub fn claim_in(base: &Path) -> Claim {
    match listen(base) {
        Ok(Some(listener)) => Claim::Only(listener),
        Ok(None) => Claim::AnotherRuns,
        Err(e) => Claim::NoPlace(e.to_string()),
    }
}

/// `None` when another app holds the lock.
fn listen(base: &Path) -> io::Result<Option<Listener>> {
    match DirBuilder::new().mode(0o700).create(base.join(DIR)) {
        Err(e) if e.kind() != ErrorKind::AlreadyExists => return Err(e),
        Ok(()) | Err(_) => {}
    }
    let path = socket_in(base)?;
    let lock = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .mode(0o600)
        .open(path.with_file_name(LOCK))?;
    match lock.try_lock() {
        Ok(()) => {}
        Err(TryLockError::WouldBlock) => return Ok(None),
        Err(TryLockError::Error(e)) => return Err(e),
    }
    // Left by an app that crashed: only the holder of the lock removes it.
    match fs::remove_file(&path) {
        Err(e) if e.kind() != ErrorKind::NotFound => return Err(e),
        Ok(()) | Err(_) => {}
    }
    let socket = UnixListener::bind(&path)?;
    let listener = Listener {
        socket,
        user: our_uid(),
        path,
        lock: Some(lock),
        #[cfg(test)]
        on_stop: std::sync::Mutex::new(None),
    };
    fs::set_permissions(&listener.path, Permissions::from_mode(0o600))?;
    listener.socket.set_nonblocking(true)?;
    Ok(Some(listener))
}

/// The listening end, served on the runtime.
pub(super) struct Socket {
    listener: Listener,
    socket: tokio::net::UnixListener,
}

impl Socket {
    /// Serves `listener`. Call it on the runtime.
    ///
    /// # Errors
    /// The system's, when the socket cannot be served.
    pub(super) fn new(listener: Listener) -> io::Result<Self> {
        let socket = tokio::net::UnixListener::from_std(listener.socket.try_clone()?)?;
        Ok(Self { listener, socket })
    }

    /// A client still waiting to be accepted, without waiting for one.
    fn waiting(&mut self) -> io::Result<Option<(tokio::net::UnixStream, bool)>> {
        match self.listener.socket.accept() {
            Ok((stream, _)) => {
                stream.set_nonblocking(true)?;
                let stream = tokio::net::UnixStream::from_std(stream)?;
                let ours = Self::of(&stream, self.listener.user);
                Ok(Some((stream, ours)))
            }
            Err(e) if e.kind() == ErrorKind::WouldBlock => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// Whether the system says the client at the other end runs as `user`.
    fn of(stream: &tokio::net::UnixStream, user: u32) -> bool {
        stream.peer_cred().is_ok_and(|c| c.uid() == user)
    }
}

impl Serving for Socket {
    type Stream = tokio::net::UnixStream;

    async fn accept(&mut self) -> io::Result<(Self::Stream, bool)> {
        let (stream, _) = self.socket.accept().await?;
        let ours = Self::of(&stream, self.listener.user);
        Ok((stream, ours))
    }

    fn queued(&mut self) -> impl Future<Output = io::Result<Option<(Self::Stream, bool)>>> + Send {
        std::future::ready(self.waiting())
    }

    fn close(&mut self) {
        self.listener.close();
    }

    /// The socket and the lock are released as this drops: at once.
    fn finish(self) -> impl Future<Output = ()> + Send {
        drop(self);
        std::future::ready(())
    }

    #[cfg(test)]
    fn stopping(&self) {
        self.listener.stopping();
    }
}

/// Connects to the app in `base` that `user` must be running, on `runtime`; `None` when no app
/// runs there.
///
/// # Errors
/// [`ControlError`], when an app runs and cannot be asked.
pub(super) fn connect(
    runtime: &tokio::runtime::Runtime,
    user: u32,
    base: &Path,
) -> Result<Option<tokio::net::UnixStream>, ControlError> {
    let path = match socket_in(base) {
        Ok(path) => path,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(ControlError::Unsafe(e.to_string())),
    };
    let stream = match runtime.block_on(tokio::net::UnixStream::connect(&path)) {
        Ok(stream) => stream,
        // Nobody listens: no app, or one that crashed.
        Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::ConnectionRefused) => {
            return Ok(None);
        }
        Err(_) => return Err(ControlError::NotAnswering),
    };
    // macOS cannot tell once the app has hung up.
    let peer = stream.peer_cred().map_err(|_| ControlError::NotAnswering)?;
    if peer.uid() != user {
        return Err(ControlError::Unsafe(
            "it belongs to another user".to_owned(),
        ));
    }
    Ok(Some(stream))
}
