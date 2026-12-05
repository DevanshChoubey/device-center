//! The app's end: answers `dcx` through the device manager.

use std::collections::BTreeMap;
use std::io;
use std::sync::Arc;
use std::time::Duration;

use dc_core::DeviceId;
use tokio::net::unix::{OwnedReadHalf, OwnedWriteHalf};
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::{OwnedSemaphorePermit, Semaphore, mpsc, oneshot};
use tokio::task::JoinSet;
use tokio::time::timeout;
use tracing::{debug, warn};

use super::Show;
use super::place::Listener;
use super::wire::{self, Call, Hello, Reply, Request, Update};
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
const CLOSING_LIMIT: Duration = Duration::from_secs(2);

impl DeviceManager {
    /// Answers `dcx` on `listener` until the manager shuts down. `show` is called when a second
    /// app was started.
    pub fn serve(&self, listener: Listener, show: Show) {
        let manager = Arc::new(self.handle());
        let runtime = manager.runtime().clone();
        let server = runtime.spawn(async move {
            let mut listener = listener;
            if let Err(e) = accept(&mut listener, &manager, &show).await {
                warn!(error = %e.kind(), "dcx cannot reach this app any more");
            }
            // An error: no client is answered any more, so none may find the socket.
            listener.close();
        });
        // The manager ends only after this, so the runtime outlives every answer.
        self.add_server(server);
    }
}

/// Serves until the shutdown. Then a client finds either a live app or no socket: the socket
/// is removed first, every client already connected or queued is answered (the app says hello,
/// then closes the connection), and only then does the listening socket close.
async fn accept(
    listener: &mut Listener,
    manager: &Arc<DeviceManager>,
    show: &Show,
) -> io::Result<()> {
    let socket = UnixListener::from_std(listener.socket.try_clone()?)?;
    let free = Arc::new(Semaphore::new(CONNECTIONS));
    let mut stop = manager.shutdown_signal();
    let mut connections = JoinSet::new();
    loop {
        let stream = tokio::select! {
            () = cancelled(&mut stop) => break,
            Some(_) = connections.join_next() => continue,
            accepted = socket.accept() => match accepted {
                Ok((stream, _)) => stream,
                Err(e) => {
                    // For example too many open files: not worth ending for, nor a busy loop.
                    debug!(error = %e.kind(), "a connection was not accepted");
                    tokio::time::sleep(Duration::from_millis(100)).await;
                    continue;
                }
            },
        };
        start(
            stream,
            listener.user,
            &free,
            manager,
            show,
            &mut connections,
        );
    }
    close(listener, &free, manager, show, connections).await
}

/// The shutdown's end of [`accept`]: removes the socket, answers every client already
/// connected or queued, then returns, which closes the listening socket.
async fn close(
    listener: &mut Listener,
    free: &Arc<Semaphore>,
    manager: &Arc<DeviceManager>,
    show: &Show,
    mut connections: JoinSet<()>,
) -> io::Result<()> {
    #[cfg(test)]
    listener.stopping();
    listener.close();
    // Those that connected before the socket was removed, still waiting to be accepted.
    loop {
        match listener.socket.accept() {
            Ok((stream, _)) => {
                stream.set_nonblocking(true)?;
                let stream = UnixStream::from_std(stream)?;
                start(stream, listener.user, free, manager, show, &mut connections);
            }
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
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
fn start(
    stream: UnixStream,
    user: u32,
    free: &Arc<Semaphore>,
    manager: &Arc<DeviceManager>,
    show: &Show,
    connections: &mut JoinSet<()>,
) {
    let Some(permit) = admit(&stream, user, free) else {
        return;
    };
    let (manager, show) = (Arc::clone(manager), Arc::clone(show));
    connections.spawn(async move {
        let _permit = permit;
        if let Err(e) = Connection::run(stream, manager, show).await {
            debug!(error = %e.kind(), "a connection ended");
        }
    });
}

/// Lets in a client of this user while there is room.
fn admit(stream: &UnixStream, user: u32, free: &Arc<Semaphore>) -> Option<OwnedSemaphorePermit> {
    if !stream.peer_cred().is_ok_and(|c| c.uid() == user) {
        warn!("refused a connection from another user");
        return None;
    }
    let permit = Arc::clone(free).try_acquire_owned().ok();
    if permit.is_none() {
        warn!("refused a connection: too many are open");
    }
    permit
}

struct Connection {
    out: OwnedWriteHalf,
    manager: Arc<DeviceManager>,
    show: Show,
    /// What the client was last sent of each device.
    sent: BTreeMap<DeviceId, DeviceSnapshot>,
    running: JoinSet<(u32, Result<Reply, ApiError>)>,
}

impl Connection {
    async fn run(stream: UnixStream, manager: Arc<DeviceManager>, show: Show) -> io::Result<()> {
        let (mut from, out) = stream.into_split();
        let mut this = Self {
            out,
            manager,
            show,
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

    async fn answer(&mut self, from: OwnedReadHalf) -> io::Result<()> {
        let mut changes = self.manager.subscribe();
        let mut reader = JoinSet::new();
        let (tx, mut requests) = mpsc::channel(1);
        reader.spawn(read_requests(from, tx));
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
            Call::Show => {
                let (shown, answer) = oneshot::channel();
                (self.show)(shown);
                self.running.spawn(async move {
                    let in_front = matches!(timeout(SHOW_LIMIT, answer).await, Ok(Ok(())));
                    let no = || ApiError::Transport("the window is not in front".to_owned());
                    (id, in_front.then_some(Reply::Done).ok_or_else(no))
                });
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

async fn read_requests(mut from: OwnedReadHalf, requests: mpsc::Sender<io::Result<Request>>) {
    loop {
        let request = wire::read_request(&mut from).await;
        let last = request.is_err();
        if requests.send(request).await.is_err() || last {
            return;
        }
    }
}
