//! Where the app listens on Windows: a named pipe only this logon session may open, with remote
//! clients refused (rule D6). Its first instance is the claim to be the one app of this user:
//! a second app cannot make it while the first one's pipe exists.
//!
//! The pipe exists while any instance does, so one instance always listens while the app runs:
//! a new one is made before a connected one is handed over. At the shutdown the listening
//! instance is kept until it is known that no client holds it (see [`Socket::queued`]).

use std::io;

use dc_desktop_windows::pipe::{Identity, Instance};
use tokio::net::windows::named_pipe::{ClientOptions, NamedPipeClient, NamedPipeServer};

use super::opening::{self, Next};
use super::server::Serving;
use super::{Claim, ControlError, server};

/// How long `dcx` waits while every instance is busy: longer than a closing app takes to end
/// its connections, after which its pipe is gone.
const BUSY_LIMIT: std::time::Duration =
    server::CLOSING_LIMIT.saturating_add(std::time::Duration::from_secs(3));

/// A test's pause in the shutdown, given the pipe's name.
#[cfg(test)]
pub(super) type OnStop = std::sync::Mutex<Option<Box<dyn FnOnce(&str) + Send>>>;

/// The one running app's pipe: its first instance, not served yet.
pub struct Listener {
    first: Instance,
    identity: Identity,
    pub(super) name: String,
    /// The user whose programs may connect: ours, or another in a test.
    pub(super) user: String,
    /// This app's process: ours, or another in a test.
    pub(super) process: u32,
    /// Run when the server learns of the shutdown, before it acts on it.
    #[cfg(test)]
    pub(super) on_stop: OnStop,
    /// Run once the server has ended, before the manager may answer its shutdown.
    #[cfg(test)]
    pub(super) on_finish: OnStop,
}

impl std::fmt::Debug for Listener {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Neither the name nor the user: both carry the user's SID.
        f.debug_struct("Listener").finish_non_exhaustive()
    }
}

/// Asks to be the one running app of this user. Do it once, when the app starts.
#[must_use]
pub fn claim() -> Claim {
    claim_scoped("")
}

/// [`claim`] for a pipe kept apart by `scope` (tests).
pub(super) fn claim_scoped(scope: &str) -> Claim {
    let identity = match Identity::current() {
        Ok(identity) => identity,
        Err(e) => return Claim::NoPlace(format!("this user cannot be identified: {e}")),
    };
    let name = match identity.pipe_name(scope) {
        Ok(name) => name,
        Err(e) => return Claim::NoPlace(e.to_string()),
    };
    match Instance::create(&name, &identity, true) {
        Ok(first) => Claim::Only(Listener {
            first,
            user: identity.user().to_owned(),
            process: std::process::id(),
            identity,
            name,
            #[cfg(test)]
            on_stop: std::sync::Mutex::new(None),
            #[cfg(test)]
            on_finish: std::sync::Mutex::new(None),
        }),
        // The pipe exists: another app has it.
        Err(e) if e.kind() == io::ErrorKind::PermissionDenied => Claim::AnotherRuns,
        Err(e) => Claim::NoPlace(e.to_string()),
    }
}

/// The listening end, served on the runtime.
pub(super) struct Socket {
    identity: Identity,
    name: String,
    user: String,
    process: u32,
    /// The instance waiting for the next client. `None` only when one could not be made (the
    /// next accept tries again), or after [`Serving::close`].
    next: Option<NamedPipeServer>,
    /// The listening instance at [`Serving::close`], until it is known whether a client holds it.
    closing: Option<NamedPipeServer>,
    #[cfg(test)]
    on_stop: OnStop,
    #[cfg(test)]
    on_finish: OnStop,
}

impl Socket {
    /// Serves `listener`. Call it on the runtime.
    ///
    /// # Errors
    /// The system's, when the pipe cannot be served.
    pub(super) fn new(listener: Listener) -> io::Result<Self> {
        let Listener {
            first,
            identity,
            name,
            user,
            process,
            #[cfg(test)]
            on_stop,
            #[cfg(test)]
            on_finish,
        } = listener;
        Ok(Self {
            next: Some(first.serve()?),
            closing: None,
            identity,
            name,
            user,
            process,
            #[cfg(test)]
            on_stop,
            #[cfg(test)]
            on_finish,
        })
    }

    fn instance(&self) -> io::Result<NamedPipeServer> {
        Instance::create(&self.name, &self.identity, false)?.serve()
    }

    /// Whether the system says the client of `pipe` runs as this app's user.
    fn ours(&self, pipe: &NamedPipeServer) -> bool {
        dc_desktop_windows::pipe::client_user(pipe).is_ok_and(|u| u == self.user)
    }
}

impl Serving for Socket {
    type Stream = NamedPipeServer;

    /// Dropped whenever a connection ends or the shutdown comes: the listening instance stays
    /// in `next` across the wait, so a client that connected meanwhile is still there.
    async fn accept(&mut self) -> io::Result<(Self::Stream, bool)> {
        if self.next.is_none() {
            self.next = Some(self.instance()?);
        }
        let connected = match self.next.as_ref() {
            Some(next) => next.connect().await,
            None => return Err(io::Error::other("no instance to listen on")),
        };
        // A new instance before this one is handed over, so the pipe is always there. On an
        // error the old one is dropped too: a client that left early, which ends nothing else.
        let fresh = self.instance().ok();
        let this = std::mem::replace(&mut self.next, fresh)
            .ok_or_else(|| io::Error::other("no instance to listen on"))?;
        connected?;
        let ours = self.ours(&this);
        Ok((this, ours))
    }

    /// Whether a client holds the instance that listened at the close. Asked by opening it: if
    /// this app can, nobody holds it, and nothing listens once it is dropped; if it is busy, a
    /// client connected first and is answered.
    async fn queued(&mut self) -> io::Result<Option<(Self::Stream, bool)>> {
        let Some(last) = self.closing.take() else {
            return Ok(None);
        };
        match ClientOptions::new().open(&self.name) {
            // Nobody else held it. Dropping both ends leaves no instance listening.
            Ok(_ourselves) => Ok(None),
            Err(e) if matches!(opening::after_open(e.raw_os_error(), true), Next::Wait) => {
                let connected = tokio::time::timeout(server::CLOSING_LIMIT, last.connect()).await;
                match connected {
                    Ok(Ok(())) => {
                        let ours = self.ours(&last);
                        Ok(Some((last, ours)))
                    }
                    Ok(Err(e)) => Err(e),
                    Err(_) => Ok(None),
                }
            }
            Err(e) => Err(e),
        }
    }

    fn close(&mut self) {
        self.closing = self.next.take();
    }

    /// The runtime closes an instance's handle only once the system has cancelled what was
    /// pending on it, after the instance was dropped (mio's named pipes). So this asks the
    /// system until it says the pipe is gone: until then the next app could not claim it.
    async fn finish(self) {
        let (name, process) = (self.name.clone(), self.process);
        drop(self);
        let started = std::time::Instant::now();
        while started.elapsed() < BUSY_LIMIT {
            match ClientOptions::new().open(&name) {
                Err(e) if matches!(opening::after_open(e.raw_os_error(), true), Next::NoApp) => {
                    return;
                }
                // A new app claimed the pipe once ours was gone: this one's instances are all
                // closed. The open is dropped at once, before any hello.
                Ok(theirs)
                    if dc_desktop_windows::pipe::server_process(&theirs)
                        .is_ok_and(|p| p != process) =>
                {
                    return;
                }
                // One of ours still closing (busy), or still listening, which this open takes
                // so that nobody else can: wait for the runtime to close them.
                Ok(_) | Err(_) => tokio::time::sleep(std::time::Duration::from_millis(10)).await,
            }
        }
        tracing::warn!("the pipe outlived the app's shutdown");
    }

    #[cfg(test)]
    fn stopping(&self) {
        let hook = self
            .on_stop
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take();
        if let Some(hook) = hook {
            hook(&self.name);
        }
    }

    #[cfg(test)]
    fn finishing(&self) {
        let hook = self
            .on_finish
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take();
        if let Some(hook) = hook {
            hook(&self.name);
        }
    }
}

/// Connects to the app on the pipe `name` that `user` must be running, on `runtime`; `None`
/// when no app runs.
///
/// # Errors
/// [`ControlError`], when an app runs and cannot be asked.
pub(super) fn connect(
    runtime: &tokio::runtime::Runtime,
    user: &str,
    name: &str,
) -> Result<Option<NamedPipeClient>, ControlError> {
    let started = std::time::Instant::now();
    let _on_runtime = runtime.enter();
    let pipe = loop {
        match ClientOptions::new().open(name) {
            Ok(pipe) => break pipe,
            Err(e) => match opening::after_open(e.raw_os_error(), started.elapsed() < BUSY_LIMIT) {
                Next::NoApp => return Ok(None),
                Next::Wait => std::thread::sleep(std::time::Duration::from_millis(20)),
                Next::Fail(error) => return Err(error),
            },
        }
    };
    match dc_desktop_windows::pipe::server_user(&pipe) {
        Ok(theirs) if theirs == user => Ok(Some(pipe)),
        Ok(_) => Err(ControlError::Unsafe(
            "it belongs to another user".to_owned(),
        )),
        Err(_) => Err(ControlError::NotAnswering),
    }
}

/// This user's id and the app's pipe name, kept apart by `scope` (tests).
pub(super) fn place(scope: &str) -> Result<(String, String), ControlError> {
    let identity = Identity::current()
        .map_err(|e| ControlError::Unsafe(format!("this user cannot be identified: {e}")))?;
    let name = identity
        .pipe_name(scope)
        .map_err(|e| ControlError::Unsafe(e.to_string()))?;
    Ok((identity.user().to_owned(), name))
}
