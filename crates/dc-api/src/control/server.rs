//! The app's end: answers `dcx` through the device manager.

use std::collections::BTreeMap;
use std::io;
use std::sync::Arc;
use std::time::Duration;

use dc_core::DeviceId;
use tokio::net::unix::{OwnedReadHalf, OwnedWriteHalf};
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::{OwnedSemaphorePermit, Semaphore, mpsc};
use tokio::task::JoinSet;
use tokio::time::{Instant, timeout};
use tracing::{debug, warn};

use super::place::Listener;
use super::wire::{self, Call, Hello, Reply, Request, Update};
use super::{Action, Prepared};
use crate::manager::cancelled;
use crate::{
    ApiError, Confirmation, DeviceManager, DeviceSnapshot, FORGET_EFFECT, Repaint, Ticket,
};

const CONNECTIONS: usize = 16;
/// Requests of one connection waiting for a device.
const REQUESTS: usize = 8;
/// How long a client may take to say hello, or to read a message.
const CLIENT_LIMIT: Duration = Duration::from_secs(10);
/// How long one request may take. Longer than any write or connect, which end by themselves.
const REQUEST_LIMIT: Duration = Duration::from_secs(60);
const NOT_ASKED: &str = "the confirmation is not valid any more";
/// How long the user has to confirm a sensitive action.
pub(super) const CONFIRM_LIMIT: Duration = Duration::from_secs(60);

impl DeviceManager {
    /// Answers `dcx` on `listener` until the manager shuts down. `show` is called when a second
    /// app was started: bring the window to the front.
    pub fn serve(&self, listener: Listener, show: Repaint) {
        let manager = Arc::new(self.handle());
        let runtime = manager.runtime().clone();
        runtime.spawn(async move {
            if let Err(e) = accept(&listener, &manager, &show).await {
                warn!(error = %e.kind(), "dcx cannot reach this app any more");
            }
        });
    }
}

async fn accept(
    listener: &Listener,
    manager: &Arc<DeviceManager>,
    show: &Repaint,
) -> io::Result<()> {
    let socket = UnixListener::from_std(listener.socket.try_clone()?)?;
    let free = Arc::new(Semaphore::new(CONNECTIONS));
    let mut stop = manager.shutdown_signal();
    // Dropped with this task, which ends every connection.
    let mut connections = JoinSet::new();
    loop {
        let stream = tokio::select! {
            () = cancelled(&mut stop) => return Ok(()),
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
        let Some(permit) = admit(&stream, listener.user, &free) else {
            continue;
        };
        let (manager, show) = (Arc::clone(manager), Arc::clone(show));
        connections.spawn(async move {
            let _permit = permit;
            if let Err(e) = Connection::run(stream, manager, show).await {
                debug!(error = %e.kind(), "a connection ended");
            }
        });
    }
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

/// A sensitive action waiting for the user's answer.
struct Waiting {
    code: [u8; 16],
    asked: Instant,
    /// The device as it was described to the user.
    device: DeviceSnapshot,
    confirmation: Confirmation,
}

struct Connection {
    out: OwnedWriteHalf,
    manager: Arc<DeviceManager>,
    show: Repaint,
    /// What the client was last sent of each device.
    sent: BTreeMap<DeviceId, DeviceSnapshot>,
    waiting: Option<Waiting>,
    running: JoinSet<(u32, Result<Reply, ApiError>)>,
}

impl Connection {
    async fn run(stream: UnixStream, manager: Arc<DeviceManager>, show: Repaint) -> io::Result<()> {
        let (mut from, out) = stream.into_split();
        let mut this = Self {
            out,
            manager,
            show,
            sent: BTreeMap::new(),
            waiting: None,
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
            Call::Prepare(device, action) => {
                let prepared = self.prepare(device, action).map(Reply::Prepared);
                self.send(&Update::Answer(id, prepared)).await?;
            }
            Call::Confirm(code) => {
                let ticket = self.confirm(code);
                self.wait_for(id, ticket, |()| Reply::Done);
            }
            Call::Show => {
                (self.show)();
                self.send(&Update::Answer(id, Ok(Reply::Done))).await?;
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

    fn prepare(&mut self, id: DeviceId, action: Action) -> Result<Prepared, ApiError> {
        let device = self.listed_device(id)?;
        let effect = match action {
            Action::Forget => FORGET_EFFECT,
        };
        let mut code = [0; 16];
        getrandom::fill(&mut code)
            .map_err(|e| ApiError::Startup(format!("no random source: {e}")))?;
        let prepared = Prepared {
            name: device.name.clone(),
            model: device.model.map(str::to_owned),
            effect: effect.to_owned(),
            code,
        };
        // A newer question replaces the one before it.
        self.waiting = Some(Waiting {
            code,
            asked: Instant::now(),
            confirmation: Confirmation::shown(&device, effect),
            device,
        });
        Ok(prepared)
    }

    fn listed_device(&self, id: DeviceId) -> Result<DeviceSnapshot, ApiError> {
        self.manager
            .devices()
            .into_iter()
            .find(|d| d.id == id)
            .ok_or(ApiError::DeviceUnknown)
    }

    /// Any answer, right or wrong, uses the question up.
    fn confirm(&mut self, code: [u8; 16]) -> Ticket<()> {
        let refused = |reason| Ticket::ready(Err(ApiError::Refused { reason }));
        let Some(waiting) = self.waiting.take() else {
            return refused(NOT_ASKED);
        };
        if waiting.code != code || waiting.asked.elapsed() >= CONFIRM_LIMIT {
            return refused(NOT_ASKED);
        }
        let id = waiting.confirmation.device();
        let now = match self.listed_device(id) {
            Ok(now) => now,
            Err(e) => return Ticket::ready(Err(e)),
        };
        if (&now.name, now.model) != (&waiting.device.name, waiting.device.model) {
            return refused("the device has changed since you were asked");
        }
        // The one action there is; `forget` checks the device and the effect again.
        self.manager.forget(&id, waiting.confirmation)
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

#[cfg(test)]
pub(super) mod testing {
    //! A connection without a client, to drive its questions on a paused clock.

    use std::time::Duration;

    use dc_core::{Clock, Timestamp};

    use super::*;
    use crate::ManagerConfig;
    use crate::testing::{self, ForgetProbe, ReplayOptions};

    const INIT: &str = include_str!("../../tests/fixtures/xm4_init_derived.txt");

    pub(in crate::control) struct Asked {
        connection: Connection,
        _client: UnixStream,
    }

    impl Asked {
        pub(in crate::control) async fn new() -> Self {
            let probe = ForgetProbe::default();
            let transport =
                testing::recorded_probed(INIT, ReplayOptions::default(), &probe).unwrap();
            let manager = testing::start_on(
                &tokio::runtime::Handle::current(),
                transport,
                Clock::fixed(Timestamp::from_millis(0)),
                Arc::new(|| {}),
                ManagerConfig::new([0; 32]),
            );
            manager.listed().answer().await.unwrap();
            tokio::time::sleep(Duration::from_millis(1)).await;
            let (client, app) = UnixStream::pair().unwrap();
            let connection = Connection {
                out: app.into_split().1,
                manager: Arc::new(manager),
                show: Arc::new(|| {}),
                sent: BTreeMap::new(),
                waiting: None,
                running: JoinSet::new(),
            };
            Self {
                connection,
                _client: client,
            }
        }

        pub(in crate::control) fn prepare(&mut self) -> [u8; 16] {
            let id = self.connection.manager.devices()[0].id;
            self.connection.prepare(id, Action::Forget).unwrap().code
        }

        pub(in crate::control) async fn confirm(&mut self, code: [u8; 16]) -> Result<(), ApiError> {
            self.connection.confirm(code).answer().await
        }

        /// As if the user had been told another name.
        pub(in crate::control) fn rename(&mut self, name: &str) {
            self.connection.waiting.as_mut().unwrap().device.name = Some(name.to_owned());
        }
    }
}
