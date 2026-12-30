//! The app's end: answers `dcx` through the device manager. The listening end of each system
//! is behind [`Serving`]; everything else here is the same on every system.

use std::collections::BTreeMap;
use std::io;
use std::sync::Arc;
use std::time::Duration;

use dc_core::DeviceId;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::sync::{OwnedSemaphorePermit, Semaphore, mpsc, oneshot};
use tokio::task::JoinSet;
use tokio::time::timeout;
use tracing::{debug, warn};

#[cfg(windows)]
use super::pipe::{Listener, Socket};
#[cfg(unix)]
use super::place::{Listener, Socket};
use super::wire::{self, Call, Hello, Reply, Request, Update};
use super::{Kept, Show};
use crate::manager::cancelled;
use crate::{ApiError, DeviceManager, DeviceSnapshot, Ticket};

const CONNECTIONS: usize = 16;
/// Requests of one connection waiting for a device.
const REQUESTS: usize = 8;
/// How long a client may take to say hello, or to read a message.
const CLIENT_LIMIT: Duration = Duration::from_secs(10);
/// How long one request may take. Longer than any write or connect, which end by themselves.
const REQUEST_LIMIT: Duration = Duration::from_secs(60);
/// How long the window may take to come to the front.
const SHOW_LIMIT: Duration = Duration::from_secs(2);
/// How long the clients connected when the app closes have to be told so. They are told at
/// once (the device manager has shut down); this bounds one that does not say hello.
pub(super) const CLOSING_LIMIT: Duration = Duration::from_secs(2);

/// A connection's two directions, whatever the system's kind of connection.
type Reader = Box<dyn AsyncRead + Send + Unpin>;
type Writer = Box<dyn AsyncWrite + Send + Unpin>;

/// What one system's listening end does for the server.
pub(super) trait Serving: Send {
    /// A connection to one client.
    type Stream: AsyncRead + AsyncWrite + Send + Unpin + 'static;

    /// The next client, and whether the system says it runs as this app's user. An error is
    /// for this client only.
    fn accept(&mut self) -> impl Future<Output = io::Result<(Self::Stream, bool)>> + Send;

    /// A client that connected before [`Serving::close`] and still waits to be accepted, or
    /// `None` once there is none.
    ///
    /// # Errors
    /// The system's, when the waiting clients cannot be reached any more.
    fn queued(&mut self) -> impl Future<Output = io::Result<Option<(Self::Stream, bool)>>> + Send;

    /// Stops being found: a client that comes after it finds no app. Clients already connected
    /// stay connected.
    fn close(&mut self);

    /// Ends serving: closes the listening end, and answers once the system no longer has any of
    /// it, so a client finds no app and the next app can claim the place. Call it last.
    fn finish(self) -> impl Future<Output = ()> + Send
    where
        Self: Sized;

    /// A test's pause where the server learns of the shutdown.
    #[cfg(test)]
    fn stopping(&self) {}

    /// A test's pause once the server has ended, before the manager may answer its shutdown.
    #[cfg(test)]
    fn finishing(&self) {}
}

impl DeviceManager {
    /// Answers `dcx` on `listener` until the manager shuts down. `show` is called when a second
    /// app was started. Keeps no headphones from before this run (see [`DeviceManager::serve_with`]).
    pub fn serve(&self, listener: Listener, show: Show) {
        self.serve_with(listener, show, Arc::new(|| None));
    }

    /// As [`DeviceManager::serve`], with `kept`: the headphones the app kept from before this run,
    /// for the answer to `dcx shortcut connect`.
    pub fn serve_with(&self, listener: Listener, show: Show, kept: Kept) {
        let hooks = Hooks { show, kept };
        let manager = Arc::new(self.handle());
        let runtime = manager.runtime().clone();
        let server = runtime.spawn(async move {
            // Made here: the system's end needs the runtime.
            let mut socket = match Socket::new(listener) {
                Ok(socket) => socket,
                Err(e) => {
                    // The listener was dropped with the error, which removed the socket.
                    warn!(error = %e.kind(), "dcx cannot reach this app");
                    return;
                }
            };
            if let Err(e) = accept(&mut socket, &manager, &hooks).await {
                warn!(error = %e.kind(), "dcx cannot reach this app any more");
            }
            // An error: no client is answered any more, so none may find the app.
            socket.close();
            #[cfg(test)]
            socket.finishing();
            // The manager answers its shutdown only after this.
            socket.finish().await;
        });
        // The manager ends only after this, so the runtime outlives every answer.
        self.add_server(server);
    }
}

/// Serves until the shutdown. Then a client finds either a live app or none: the app stops
/// being found first, every client already connected or waiting is answered (the app says
/// hello, then closes the connection), and only then does the listening end close.
async fn accept<S: Serving>(
    serving: &mut S,
    manager: &Arc<DeviceManager>,
    hooks: &Hooks,
) -> io::Result<()> {
    let free = Arc::new(Semaphore::new(CONNECTIONS));
    let mut stop = manager.shutdown_signal();
    let mut connections = JoinSet::new();
    loop {
        let (stream, ours) = tokio::select! {
            () = cancelled(&mut stop) => break,
            Some(_) = connections.join_next() => continue,
            accepted = serving.accept() => match accepted {
                Ok(accepted) => accepted,
                Err(e) => {
                    // For example too many open files: not worth ending for, nor a busy loop.
                    debug!(error = %e.kind(), "a connection was not accepted");
                    tokio::time::sleep(Duration::from_millis(100)).await;
                    continue;
                }
            },
        };
        start(stream, ours, &free, manager, hooks, &mut connections);
    }
    close(serving, &free, manager, hooks, connections).await
}

/// The shutdown's end of [`accept`]: stops being found, answers every client already connected
/// or waiting, then returns.
async fn close<S: Serving>(
    serving: &mut S,
    free: &Arc<Semaphore>,
    manager: &Arc<DeviceManager>,
    hooks: &Hooks,
    mut connections: JoinSet<()>,
) -> io::Result<()> {
    #[cfg(test)]
    serving.stopping();
    serving.close();
    // Those that connected before, still waiting to be accepted.
    loop {
        match serving.queued().await {
            Ok(Some((stream, ours))) => start(stream, ours, free, manager, hooks, &mut connections),
            Ok(None) => break,
            Err(e) => {
                debug!(error = %e.kind(), "a connection was not accepted");
                break;
            }
        }
    }
    let ended = async { while connections.join_next().await.is_some() {} };
    if timeout(CLOSING_LIMIT, ended).await.is_err() {
        debug!("a client was still connected when the app closed");
    }
    Ok(())
}

/// Answers a client of this user while there is room.
fn start<T: AsyncRead + AsyncWrite + Send + Unpin + 'static>(
    stream: T,
    ours: bool,
    free: &Arc<Semaphore>,
    manager: &Arc<DeviceManager>,
    hooks: &Hooks,
    connections: &mut JoinSet<()>,
) {
    let Some(permit) = admit(ours, free) else {
        return;
    };
    let (from, out) = tokio::io::split(stream);
    let (manager, hooks) = (Arc::clone(manager), hooks.clone());
    connections.spawn(async move {
        let _permit = permit;
        if let Err(e) = Connection::run(Box::new(from), Box::new(out), manager, hooks).await {
            debug!(error = %e.kind(), "a connection ended");
        }
    });
}

/// Lets in a client of this user (`ours`, as the system says) while there is room.
fn admit(ours: bool, free: &Arc<Semaphore>) -> Option<OwnedSemaphorePermit> {
    if !ours {
        warn!("refused a connection from another user");
        return None;
    }
    let permit = Arc::clone(free).try_acquire_owned().ok();
    if permit.is_none() {
        warn!("refused a connection: too many are open");
    }
    permit
}

/// What the app gives the server besides the manager.
#[derive(Clone)]
struct Hooks {
    show: Show,
    kept: Kept,
}

struct Connection {
    out: Writer,
    manager: Arc<DeviceManager>,
    hooks: Hooks,
    /// What the client was last sent of each device.
    sent: BTreeMap<DeviceId, DeviceSnapshot>,
    running: JoinSet<(u32, Result<Reply, ApiError>)>,
}

impl Connection {
    async fn run(
        mut from: Reader,
        out: Writer,
        manager: Arc<DeviceManager>,
        hooks: Hooks,
    ) -> io::Result<()> {
        let mut this = Self {
            out,
            manager,
            hooks,
            sent: BTreeMap::new(),
            running: JoinSet::new(),
        };
        let theirs: Hello = timeout(CLIENT_LIMIT, wire::read(&mut from)).await??;
        let ours = Hello::ours();
        this.send(&ours).await?;
        if theirs.version != ours.version {
            return Ok(());
        }
        this.answer(from).await
    }

    /// A client that does not read is dropped; nothing else waits for it.
    async fn send<T: serde::Serialize>(&mut self, message: &T) -> io::Result<()> {
        timeout(CLIENT_LIMIT, wire::write(&mut self.out, message)).await?
    }

    async fn answer(&mut self, from: Reader) -> io::Result<()> {
        let mut changes = self.manager.subscribe();
        let mut reader = JoinSet::new();
        let (tx, mut requests) = mpsc::channel(1);
        reader.spawn(read_requests(from, tx));
        // Before the first answer, so no change after it is missed.
        let mut listings = self.manager.listings();
        let listed = self.manager.listed().answer();
        tokio::pin!(listed);
        let mut is_listed = false;
        loop {
            tokio::select! {
                result = &mut listed, if !is_listed => {
                    is_listed = true;
                    self.send_changes().await?;
                    self.send(&Update::Listed(result)).await?;
                }
                change = changes.recv(), if is_listed => {
                    // `None`: the manager shut down.
                    if change.is_none() {
                        return Ok(());
                    }
                    while changes.try_recv().is_ok() {}
                    self.send_changes().await?;
                }
                // Bluetooth went on or off.
                Ok(()) = listings.changed(), if is_listed => {
                    let now = listings.borrow_and_update().clone();
                    if let Some(result) = now {
                        self.send_changes().await?;
                        self.send(&Update::Listed(result)).await?;
                    }
                }
                request = requests.recv() => match request {
                    Some(request) => self.begin(request?).await?,
                    None => return Ok(()),
                },
                Some(Ok((id, result))) = self.running.join_next() => {
                    // The client sees the device as the answer left it.
                    self.send_changes().await?;
                    self.send(&Update::Answer(id, result)).await?;
                }
            }
        }
    }

    async fn send_changes(&mut self) -> io::Result<()> {
        let now = self.manager.devices();
        let gone: Vec<DeviceId> = self
            .sent
            .keys()
            .filter(|id| !now.iter().any(|d| d.id == **id))
            .copied()
            .collect();
        for id in gone {
            self.sent.remove(&id);
            self.send(&Update::Gone(id)).await?;
        }
        for device in now {
            if self.sent.get(&device.id) != Some(&device) {
                self.sent.insert(device.id, device.clone());
                self.send(&Update::Device(Box::new(device))).await?;
            }
        }
        Ok(())
    }

    async fn begin(&mut self, Request { id, call }: Request) -> io::Result<()> {
        if self.running.len() >= REQUESTS {
            let refused = Err(ApiError::TooManyRequests);
            return self.send(&Update::Answer(id, refused)).await;
        }
        match call {
            Call::Set(device, setting) => {
                self.wait_for(id, self.manager.set(&device, setting), Reply::Write);
            }
            Call::Connect(device) => {
                self.wait_for(id, self.manager.connect(&device), Reply::Link);
            }
            Call::Disconnect(device) => {
                self.wait_for(id, self.manager.disconnect(&device), Reply::Link);
            }
            Call::AppleLink(device, on) => {
                let done = self
                    .manager
                    .set_apple_link(&device, on)
                    .map(|()| Reply::Done);
                self.send(&Update::Answer(id, done)).await?;
            }
            Call::Check(device) => {
                self.wait_for(id, self.manager.check(&device), |report| {
                    Reply::Report(Box::new(report))
                });
            }
            Call::Show => {
                let (shown, answer) = oneshot::channel();
                (self.hooks.show)(shown);
                self.running.spawn(async move {
                    let in_front = matches!(timeout(SHOW_LIMIT, answer).await, Ok(Ok(())));
                    let no = || ApiError::Transport("the window is not in front".to_owned());
                    (id, in_front.then_some(Reply::Done).ok_or_else(no))
                });
            }
            Call::LastConnected => {
                let last = crate::last_headphones(
                    self.manager.last_connected(),
                    (self.hooks.kept)(),
                    &self.manager.devices(),
                );
                self.running
                    .spawn(async move { (id, Ok(Reply::Last(last))) });
            }
        }
        Ok(())
    }

    fn wait_for<T: Send + 'static>(
        &mut self,
        id: u32,
        ticket: Ticket<T>,
        reply: impl FnOnce(T) -> Reply + Send + 'static,
    ) {
        self.running.spawn(async move {
            let result = timeout(REQUEST_LIMIT, ticket.answer())
                .await
                .unwrap_or_else(|_| Err(ApiError::Transport("no answer in time".to_owned())));
            (id, result.map(reply))
        });
    }
}

async fn read_requests(mut from: Reader, requests: mpsc::Sender<io::Result<Request>>) {
    loop {
        let request = wire::read_request(&mut from).await;
        let last = request.is_err();
        if requests.send(request).await.is_err() || last {
            return;
        }
    }
}
