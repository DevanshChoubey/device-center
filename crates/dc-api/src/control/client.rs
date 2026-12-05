//! The end `dcx` uses. It answers like a [`DeviceManager`](crate::DeviceManager).

use std::collections::BTreeMap;
use std::io::{self, ErrorKind};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use dc_core::DeviceId;
use tokio::net::UnixStream;
use tokio::net::unix::{OwnedReadHalf, OwnedWriteHalf};
use tokio::sync::mpsc;
use tokio::time::timeout;

use super::wire::{self, Call, Hello, Reply, Request, Update};
use super::{Action, ControlError, Prepared, place};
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
    closed: AtomicBool,
    wake: Repaint,
}

impl State {
    fn devices(&self) -> MutexGuard<'_, BTreeMap<DeviceId, DeviceSnapshot>> {
        self.devices.lock().unwrap_or_else(PoisonError::into_inner)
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
    pub fn find_in(base: &Path, wake: Repaint) -> Result<Option<Self>, ControlError> {
        Self::find_of(place::our_uid(), base, wake)
    }

    /// [`Client::find_in`] for an app that `user` must be running.
    pub(super) fn find_of(
        user: u32,
        base: &Path,
        wake: Repaint,
    ) -> Result<Option<Self>, ControlError> {
        let path = match place::socket_in(base) {
            Ok(path) => path,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(ControlError::Unsafe(e.to_string())),
        };
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|_| ControlError::NotAnswering)?;
        let stream = match runtime.block_on(UnixStream::connect(&path)) {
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
        let (mut from, mut out) = stream.into_split();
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
        Ok(Some(Self {
            state,
            calls,
            listed: Mutex::new(Some(ticket)),
        }))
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

    /// Answers once every device has arrived. It can be taken once.
    pub fn listed(&self) -> Ticket<()> {
        let mut listed = self.listed.lock().unwrap_or_else(PoisonError::into_inner);
        listed.take().unwrap_or_else(|| Ticket::ready(Ok(())))
    }

    /// As [`DeviceManager::set`](crate::DeviceManager::set).
    pub fn set(&self, id: &DeviceId, setting: Setting) -> Ticket<WriteOutcome> {
        self.call(Call::Set(*id, setting), |reply| match reply {
            Reply::Write(outcome) => Some(*outcome),
            Reply::Link(_) | Reply::Prepared(_) | Reply::Done => None,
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

    /// Asks what a sensitive action would do, to show the user. It changes nothing.
    pub fn prepare(&self, id: &DeviceId, action: Action) -> Ticket<Prepared> {
        self.call(Call::Prepare(*id, action), |reply| match reply {
            Reply::Prepared(prepared) => Some(prepared.clone()),
            Reply::Write(_) | Reply::Link(_) | Reply::Done => None,
        })
    }

    /// Does the prepared action. Call it only once the user has seen what
    /// [`Client::prepare`] answered, and agreed.
    pub fn confirm(&self, code: [u8; 16]) -> Ticket<()> {
        self.call(Call::Confirm(code), done)
    }

    /// Brings the app's window to the front.
    pub fn show(&self) -> Ticket<()> {
        self.call(Call::Show, done)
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
        Reply::Write(_) | Reply::Prepared(_) | Reply::Done => None,
    }
}

fn done(reply: &Reply) -> Option<()> {
    matches!(reply, Reply::Done).then_some(())
}

async fn hello(from: &mut OwnedReadHalf, out: &mut OwnedWriteHalf) -> io::Result<Hello> {
    wire::write(out, &Hello::ours()).await?;
    wire::read(from).await
}

/// Runs the connection until either end closes it. Unanswered requests answer `Shutdown`.
async fn follow(
    mut from: OwnedReadHalf,
    mut out: OwnedWriteHalf,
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
