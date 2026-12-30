//! The end `dcx` uses. It answers like a [`DeviceManager`](crate::DeviceManager).

use std::collections::BTreeMap;
use std::io;
#[cfg(unix)]
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use dc_core::DeviceId;
use tokio::io::{AsyncRead, AsyncWrite, ReadHalf, WriteHalf};
use tokio::sync::mpsc;
use tokio::time::timeout;

use super::ControlError;
#[cfg(windows)]
use super::pipe;
#[cfg(unix)]
use super::place;
use super::wire::{self, Call, Hello, Reply, Request, Update};
use crate::check::Report;
use crate::ticket::Completer;
use crate::{
    ApiError, DeviceSnapshot, LinkChange, Repaint, SYSTEM_START_TIMEOUT, Setting, Ticket,
    WriteOutcome,
};

/// How long the app may take to say hello. It listens before it has reached the Bluetooth service.
const HELLO_LIMIT: Duration = SYSTEM_START_TIMEOUT.saturating_add(Duration::from_secs(5));
/// Requests not sent yet.
const QUEUE: usize = 8;

type Answer = Box<dyn FnOnce(Result<Reply, ApiError>) + Send>;

struct State {
    devices: Mutex<BTreeMap<DeviceId, DeviceSnapshot>>,
    /// Why the app cannot list its devices now.
    problem: Mutex<Option<ApiError>>,
    closed: AtomicBool,
    wake: Repaint,
}

impl State {
    fn devices(&self) -> MutexGuard<'_, BTreeMap<DeviceId, DeviceSnapshot>> {
        self.devices.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn problem(&self) -> MutexGuard<'_, Option<ApiError>> {
        self.problem.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// A connection to the running app. Dropping it ends the connection.
pub struct Client {
    state: Arc<State>,
    calls: mpsc::Sender<(Call, Answer)>,
    listed: Mutex<Option<Ticket<()>>>,
}

impl std::fmt::Debug for Client {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Client").finish_non_exhaustive()
    }
}

impl Client {
    /// Connects to the running app, or answers `None` when none runs. Blocks until the app has
    /// answered, so never call it on a UI thread. `wake` is called on every change.
    ///
    /// # Errors
    /// [`ControlError`], when an app runs and cannot be asked.
    #[cfg(unix)]
    pub fn find(wake: Repaint) -> Result<Option<Self>, ControlError> {
        match place::base() {
            Some(base) => Self::find_in(&base, wake),
            None => Ok(None),
        }
    }

    /// [`Client::find`] in a given runtime directory.
    ///
    /// # Errors
    /// As [`Client::find`].
    #[cfg(unix)]
    pub fn find_in(base: &Path, wake: Repaint) -> Result<Option<Self>, ControlError> {
        Self::find_of(place::our_uid(), base, wake)
    }

    /// [`Client::find_in`] for an app that `user` must be running.
    #[cfg(unix)]
    pub(super) fn find_of(
        user: u32,
        base: &Path,
        wake: Repaint,
    ) -> Result<Option<Self>, ControlError> {
        crate::ui_guard::may_block("Client::find");
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|_| ControlError::NotAnswering)?;
        match place::connect(&runtime, user, base)? {
            Some(stream) => Self::over(runtime, stream, wake).map(Some),
            None => Ok(None),
        }
    }

    /// Connects to the running app, or answers `None` when none runs. Blocks until the app has
    /// answered, so never call it on a UI thread. `wake` is called on every change.
    ///
    /// # Errors
    /// [`ControlError`], when an app runs and cannot be asked.
    #[cfg(windows)]
    pub fn find(wake: Repaint) -> Result<Option<Self>, ControlError> {
        Self::find_scoped("", wake)
    }

    /// [`Client::find`] for a pipe kept apart by `scope` (tests).
    #[cfg(windows)]
    pub(super) fn find_scoped(scope: &str, wake: Repaint) -> Result<Option<Self>, ControlError> {
        let (user, name) = pipe::place(scope)?;
        Self::find_as(&user, &name, wake)
    }

    /// [`Client::find`] on the pipe `name`, for an app that `user` must be running.
    #[cfg(windows)]
    pub(super) fn find_as(
        user: &str,
        name: &str,
        wake: Repaint,
    ) -> Result<Option<Self>, ControlError> {
        crate::ui_guard::may_block("Client::find");
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|_| ControlError::NotAnswering)?;
        match pipe::connect(&runtime, user, name)? {
            Some(stream) => Self::over(runtime, stream, wake).map(Some),
            None => Ok(None),
        }
    }

    /// A client on `stream`, a connection to the app that the system has checked, driven by
    /// `runtime`. Blocks until the app has said hello.
    fn over<S: AsyncRead + AsyncWrite + Send + 'static>(
        runtime: tokio::runtime::Runtime,
        stream: S,
        wake: Repaint,
    ) -> Result<Self, ControlError> {
        let (mut from, mut out) = tokio::io::split(stream);
        let hello =
            runtime.block_on(async { timeout(HELLO_LIMIT, hello(&mut from, &mut out)).await });
        let app = match hello {
            Ok(Ok(hello)) => hello.version,
            Ok(Err(_)) | Err(_) => return Err(ControlError::NotAnswering),
        };
        if app != Hello::ours().version {
            return Err(ControlError::OtherVersion { app });
        }
        let state = Arc::new(State {
            devices: Mutex::new(BTreeMap::new()),
            problem: Mutex::new(None),
            closed: AtomicBool::new(false),
            wake: Arc::clone(&wake),
        });
        let (calls, queue) = mpsc::channel(QUEUE);
        let (ticket, listed) = Ticket::pending(wake);
        let shared = Arc::clone(&state);
        std::thread::Builder::new()
            .name("dc-control".to_owned())
            .spawn(move || {
                runtime.block_on(follow(from, out, queue, listed, &shared));
                // Nothing here is current any more (rule A2).
                shared.closed.store(true, Ordering::SeqCst);
                shared.devices().clear();
                (shared.wake)();
            })
            .map_err(|_| ControlError::NotAnswering)?;
        Ok(Self {
            state,
            calls,
            listed: Mutex::new(Some(ticket)),
        })
    }

    /// Whether the connection has ended, usually because the app was closed. There are no devices
    /// then.
    #[must_use]
    pub fn closed(&self) -> bool {
        self.state.closed.load(Ordering::SeqCst)
    }

    /// As [`DeviceManager::devices`](crate::DeviceManager::devices).
    #[must_use]
    pub fn devices(&self) -> Vec<DeviceSnapshot> {
        let mut list: Vec<DeviceSnapshot> = self.state.devices().values().cloned().collect();
        crate::manager::sort(&mut list);
        list
    }

    /// Why the app cannot list the devices, if it cannot now (Bluetooth is off).
    pub fn problem(&self) -> Option<ApiError> {
        self.state.problem().clone()
    }

    /// Answers once every device has arrived. It can be taken once.
    pub fn listed(&self) -> Ticket<()> {
        let mut listed = self.listed.lock().unwrap_or_else(PoisonError::into_inner);
        listed.take().unwrap_or_else(|| Ticket::ready(Ok(())))
    }

    /// As [`DeviceManager::set`](crate::DeviceManager::set).
    pub fn set(&self, id: &DeviceId, setting: Setting) -> Ticket<WriteOutcome> {
        self.call(Call::Set(*id, setting), |reply| match reply {
            Reply::Write(outcome) => Some(*outcome),
            Reply::Link(_) | Reply::Report(_) | Reply::Done | Reply::Last(_) => None,
        })
    }

    /// As [`DeviceManager::connect`](crate::DeviceManager::connect).
    pub fn connect(&self, id: &DeviceId) -> Ticket<LinkChange> {
        self.call(Call::Connect(*id), link)
    }

    /// As [`DeviceManager::disconnect`](crate::DeviceManager::disconnect).
    pub fn disconnect(&self, id: &DeviceId) -> Ticket<LinkChange> {
        self.call(Call::Disconnect(*id), link)
    }

    /// As [`DeviceManager::set_apple_link`](crate::DeviceManager::set_apple_link), on the app.
    pub fn set_apple_link(&self, id: &DeviceId, on: bool) -> Ticket<()> {
        self.call(Call::AppleLink(*id, on), done)
    }

    /// As [`DeviceManager::check`](crate::DeviceManager::check), on the app's own link.
    pub fn check(&self, id: &DeviceId) -> Ticket<Report> {
        self.call(Call::Check(*id), |reply| match reply {
            Reply::Report(report) => Some((**report).clone()),
            Reply::Write(_) | Reply::Link(_) | Reply::Done | Reply::Last(_) => None,
        })
    }

    /// Brings the app's window to the front, and fails if it is not there after about 2 s.
    pub fn show(&self) -> Ticket<()> {
        self.call(Call::Show, done)
    }

    /// The headphones the app's Connect shortcut uses now: the ones last connected through the
    /// app, this run or kept from before (see [`Kept`](super::Kept)); `None` when it has none.
    pub fn last_connected(&self) -> Ticket<Option<DeviceId>> {
        self.call(Call::LastConnected, |reply| match reply {
            Reply::Last(last) => Some(*last),
            Reply::Write(_) | Reply::Link(_) | Reply::Report(_) | Reply::Done => None,
        })
    }

    fn call<T: Send + 'static>(
        &self,
        call: Call,
        pick: impl FnOnce(&Reply) -> Option<T> + Send + 'static,
    ) -> Ticket<T> {
        let (ticket, completer) = Ticket::pending(Arc::clone(&self.state.wake));
        let answer: Answer = Box::new(move |result| {
            completer.complete(result.and_then(|reply| pick(&reply).ok_or(ApiError::Shutdown)));
        });
        match self.calls.try_send((call, answer)) {
            // A closed connection drops the answer, which answers `Shutdown`.
            Ok(()) | Err(mpsc::error::TrySendError::Closed(_)) => {}
            Err(mpsc::error::TrySendError::Full((_, answer))) => {
                answer(Err(ApiError::TooManyRequests));
            }
        }
        ticket
    }
}

fn link(reply: &Reply) -> Option<LinkChange> {
    match reply {
        Reply::Link(change) => Some(*change),
        Reply::Write(_) | Reply::Report(_) | Reply::Done | Reply::Last(_) => None,
    }
}

fn done(reply: &Reply) -> Option<()> {
    matches!(reply, Reply::Done).then_some(())
}

async fn hello<S: AsyncRead + AsyncWrite>(
    from: &mut ReadHalf<S>,
    out: &mut WriteHalf<S>,
) -> io::Result<Hello> {
    wire::write(out, &Hello::ours()).await?;
    wire::read(from).await
}

/// Runs the connection until either end closes it. Unanswered requests answer `Shutdown`.
async fn follow<S: AsyncRead + AsyncWrite>(
    mut from: ReadHalf<S>,
    mut out: WriteHalf<S>,
    mut calls: mpsc::Receiver<(Call, Answer)>,
    listed: Completer<()>,
    state: &State,
) {
    let answers: Mutex<BTreeMap<u32, Answer>> = Mutex::default();
    let waiting = || answers.lock().unwrap_or_else(PoisonError::into_inner);
    let send = async {
        let mut id = 0_u32;
        while let Some((call, answer)) = calls.recv().await {
            id = id.wrapping_add(1);
            waiting().insert(id, answer);
            if wire::write(&mut out, &Request { id, call }).await.is_err() {
                return;
            }
        }
    };
    let receive = async {
        let mut listed = Some(listed);
        while let Ok(update) = wire::read::<Update>(&mut from).await {
            match update {
                Update::Device(device) => {
                    state.devices().insert(device.id, *device);
                }
                Update::Gone(id) => {
                    state.devices().remove(&id);
                }
                Update::Listed(result) => {
                    *state.problem() = result.clone().err();
                    if let Some(listed) = listed.take() {
                        listed.complete(result);
                    }
                }
                Update::Answer(id, result) => {
                    let answer = waiting().remove(&id);
                    if let Some(answer) = answer {
                        answer(result);
                    }
                }
            }
            (state.wake)();
        }
    };
    tokio::select! {
        () = send => {}
        () = receive => {}
    }
}
