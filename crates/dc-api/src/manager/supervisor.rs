//! One Sony v1 device's control channel: open, run the session, reopen on the backoff schedule
//! while the OS reports the device connected, stop on shutdown.
//!
//! Open errors (exhaustive, rule A3):
//! - `ProfileBusy`: another program holds the channel. `link = Connected` (audio is up), every
//!   reading `Error(ControlChannelBusy)`, writes refused with `ControlChannelBusy`; retried on
//!   the backoff.
//! - `NotConnected`, `NotPaired`, `AdapterMissing`, `AdapterOff`: the device cannot be reached
//!   right now. If the OS no longer lists it connected the supervisor ends (the manager starts a
//!   new one when it is connected again); if the OS still lists it connected (the listing and
//!   the open are separate reads and can disagree), it is a failed attempt like `Timeout`.
//! - `Timeout`, `Os(_)`: this attempt failed; retried on the backoff, link unchanged.
//!
//! Every failed attempt waits for the next backoff delay, so no error can make the supervisor
//! (or the manager restarting it) reopen in a tight loop.

use std::sync::Arc;
use std::time::Duration;

use dc_core::{Clock, DeviceId, LinkState, ReadError, Timestamp};
use dc_protocol::galaxy::models::GalaxyModel;
use dc_protocol::model::{ModelEntry, Uuid128};
use dc_transport::{BtAddr, LinkProfile, TransportError};
use tokio::sync::{mpsc, watch};
use tracing::{Instrument as _, Span, debug, info};

use super::{Control, Shared, cancelled, error_kind};
use crate::galaxy_snapshot::{SESSION_NOT_PORTED, Why, apply, galaxy_unreadable};
use crate::session::sony_v1::{self, SessionEnd, run_sony_v1};
use crate::session::{COMMAND_CAPACITY, SessionCommand};
use crate::{ApiError, DeviceSnapshot};

/// Which protocol family drives a device's session, with what that family needs to open and run
/// it. A new family adds one variant and one arm in each method below.
#[derive(Debug, Clone, Copy)]
pub(crate) enum SessionKind {
    /// A Sony protocol v1 model, reached over RFCOMM.
    SonyV1 {
        /// The model's table entry.
        model: &'static ModelEntry,
        /// The RFCOMM service the control channel is on.
        profile: Uuid128,
    },
    /// A Galaxy Buds model whose layout is ported, reached over RFCOMM.
    Galaxy {
        /// The model's table entry.
        model: &'static GalaxyModel,
        /// The RFCOMM service the control channel is on.
        profile: Uuid128,
    },
}

impl SessionKind {
    /// How to open this device's control channel.
    fn profile(&self) -> LinkProfile {
        match self {
            Self::SonyV1 { profile, .. } | Self::Galaxy { profile, .. } => {
                LinkProfile::Rfcomm { service: *profile }
            }
        }
    }

    /// Runs the session over `link` until it ends.
    async fn run(
        &self,
        link: dc_transport::Link,
        clock: Clock,
        state: watch::Sender<DeviceSnapshot>,
        commands: mpsc::Receiver<SessionCommand>,
    ) -> SessionEnd {
        match self {
            Self::SonyV1 { model, .. } => run_sony_v1(link, model, clock, state, commands).await,
            Self::Galaxy { model, .. } => galaxy_stub(link, model, clock, state, commands).await,
        }
    }

    /// Every reading becomes `error`, except features the model lacks (see
    /// [`sony_v1::unreadable`]).
    fn unreadable(&self, s: &mut DeviceSnapshot, error: &ReadError) {
        match self {
            Self::SonyV1 { model, .. } => sony_v1::unreadable(s, model, error),
            Self::Galaxy { model, .. } => galaxy_unreadable(s, model, error),
        }
    }
}

/// The Galaxy Buds session until it is ported: holds the link, shows the readings as
/// `Unsupported` (nothing is read, so nothing is guessed), refuses every write and ends on
/// `Close`.
async fn galaxy_stub(
    link: dc_transport::Link,
    model: &'static GalaxyModel,
    clock: Clock,
    state: watch::Sender<DeviceSnapshot>,
    mut commands: mpsc::Receiver<SessionCommand>,
) -> SessionEnd {
    let since = clock.now();
    state.send_modify(|s| {
        s.link = LinkState::Connected { since };
        apply(s, model, Why::NotPorted(SESSION_NOT_PORTED));
    });
    let closed = loop {
        match commands.recv().await {
            Some(SessionCommand::Set(_, reply)) => {
                let _ = reply.send(Err(ApiError::NotSupported {
                    reason: SESSION_NOT_PORTED,
                }));
            }
            Some(SessionCommand::Refresh) => {}
            Some(SessionCommand::Close) => break true,
            None => break false,
        }
    };
    drop(link);
    let at = clock.now();
    state.send_modify(|s| {
        s.link = if closed {
            LinkState::NotConnected {
                last_seen: Some(at),
            }
        } else {
            LinkState::Lost { at }
        };
    });
    SessionEnd { initialised: false }
}

/// The device a supervisor looks after.
pub(super) struct Target {
    pub(super) id: DeviceId,
    pub(super) addr: BtAddr,
    pub(super) kind: SessionKind,
    /// When the device was last connected before this supervisor started, if known (from
    /// [`connecting`]).
    pub(super) last_seen: Option<Timestamp>,
}

/// Marks the link `Connecting` as a supervisor is about to start, so a front end reading the
/// devices right after a listing never sees a connected device as not connected. Returns when
/// the device was last connected, if known.
pub(super) fn connecting(state: &watch::Sender<DeviceSnapshot>) -> Option<Timestamp> {
    let mut last_seen = None;
    state.send_if_modified(|s| match s.link {
        LinkState::NotConnected { last_seen: seen } => {
            last_seen = seen;
            s.link = LinkState::Connecting;
            true
        }
        LinkState::Lost { at } => {
            last_seen = Some(at);
            s.link = LinkState::Connecting;
            true
        }
        LinkState::Connecting | LinkState::Connected { .. } | LinkState::Reconnecting { .. } => {
            false
        }
    });
    last_seen
}

/// Why the supervisor stops.
#[derive(Debug, Clone, Copy)]
enum Exit {
    /// The manager is shutting down.
    Shutdown,
    /// The OS no longer reports the device connected, or it cannot be reached.
    Gone,
}

/// Runs until shutdown or until the device is gone; returns the device's id.
pub(super) async fn run(
    shared: Arc<Shared>,
    target: Target,
    state: watch::Sender<DeviceSnapshot>,
    os_connected: watch::Receiver<bool>,
    span: Span,
) -> DeviceId {
    let id = target.id;
    let mut supervisor = Supervisor {
        cancel: shared.cancel.subscribe(),
        shared,
        state,
        os_connected,
        attempt: 0,
        busy_since: None,
        last_seen: target.last_seen,
        target,
    };
    async move {
        let exit = supervisor.serve().await;
        supervisor.finish(exit);
        info!(?exit, "supervisor ended");
    }
    .instrument(span)
    .await;
    id
}

struct Supervisor {
    shared: Arc<Shared>,
    target: Target,
    state: watch::Sender<DeviceSnapshot>,
    os_connected: watch::Receiver<bool>,
    cancel: watch::Receiver<bool>,
    /// Index into the backoff schedule of the next delay.
    attempt: usize,
    /// When the control channel was first found busy, while it stays busy.
    busy_since: Option<Timestamp>,
    /// When the device was last connected before this supervisor started, if known.
    last_seen: Option<Timestamp>,
}

impl Supervisor {
    fn now(&self) -> Timestamp {
        self.shared.clock().now()
    }

    async fn serve(&mut self) -> Exit {
        loop {
            if let Err(exit) = self.attempt_once().await {
                return exit;
            }
            if let Err(exit) = self.back_off().await {
                return exit;
            }
        }
    }

    /// One open, and the session if it opened. `Err` ends the supervisor.
    async fn attempt_once(&mut self) -> Result<(), Exit> {
        let profile = self.target.kind.profile();
        let opened = tokio::select! {
            biased;
            () = cancelled(&mut self.cancel) => return Err(Exit::Shutdown),
            opened = self.shared.transport().open(self.target.addr, profile) => opened,
        };
        match opened {
            Ok(link) => {
                self.busy_since = None;
                let end = self.session(link).await?;
                if end.initialised {
                    self.attempt = 0;
                }
                self.lost().await
            }
            Err(TransportError::ProfileBusy) => {
                self.busy();
                Ok(())
            }
            Err(
                error @ (TransportError::NotConnected
                | TransportError::NotPaired
                | TransportError::AdapterMissing
                | TransportError::AdapterOff),
            ) => {
                if self.shared.os_connected(self.target.addr).await {
                    debug!(
                        error = error_kind(&error),
                        "open failed though the device is listed connected; retrying on the backoff"
                    );
                    Ok(())
                } else {
                    debug!(error = error_kind(&error), "device cannot be reached");
                    Err(Exit::Gone)
                }
            }
            Err(error @ (TransportError::Timeout | TransportError::Os(_))) => {
                debug!(
                    error = error_kind(&error),
                    "open failed; retrying on the backoff"
                );
                Ok(())
            }
        }
    }

    /// Runs the session until the link drops (`Ok`) or the manager shuts down (`Err`).
    async fn session(&mut self, link: dc_transport::Link) -> Result<SessionEnd, Exit> {
        let (commands, rx) = mpsc::channel(COMMAND_CAPACITY);
        self.shared
            .set_control(self.target.id, Control::Session(commands.clone()));
        let session =
            self.target
                .kind
                .run(link, self.shared.clock().clone(), self.state.clone(), rx);
        tokio::pin!(session);
        let result = tokio::select! {
            biased;
            () = cancelled(&mut self.cancel) => Err(()),
            end = &mut session => Ok(end),
        };
        self.shared.set_control(self.target.id, Control::Idle);
        if let Ok(end) = result {
            return Ok(end);
        }
        // Shutdown. Close the link: the session marks every value stale and the link not
        // connected, and drops the link so another app can connect (rule D4). The session keeps
        // running while the Close waits for room, so a full command queue drains instead of
        // blocking the shutdown.
        tokio::select! {
            biased;
            _ = &mut session => return Err(Exit::Shutdown),
            _ = commands.send(SessionCommand::Close) => {}
        }
        drop(commands);
        session.await;
        Err(Exit::Shutdown)
    }

    /// The link dropped (the session set `Lost { at }`): reconnect if the OS still reports the
    /// device connected.
    async fn lost(&mut self) -> Result<(), Exit> {
        if !self.shared.os_connected(self.target.addr).await {
            return Err(Exit::Gone);
        }
        let now = self.now();
        self.state.send_modify(|s| {
            let lost_at = match s.link {
                LinkState::Lost { at } => at,
                LinkState::NotConnected { .. }
                | LinkState::Connecting
                | LinkState::Connected { .. }
                | LinkState::Reconnecting { .. } => now,
            };
            s.link = LinkState::Reconnecting { lost_at };
        });
        Ok(())
    }

    /// The channel is busy: the device is connected but cannot be read.
    fn busy(&mut self) {
        let now = self.now();
        let since = *self.busy_since.get_or_insert(now);
        debug!("control channel busy; retrying on the backoff");
        self.shared.set_control(self.target.id, Control::Busy);
        let kind = self.target.kind;
        self.state.send_if_modified(|s| {
            let before = s.clone();
            s.link = LinkState::Connected { since };
            kind.unreadable(s, &ReadError::ControlChannelBusy);
            *s != before
        });
    }

    /// Waits for the next delay of the schedule; ends early on shutdown or when the OS reports
    /// the device gone.
    async fn back_off(&mut self) -> Result<(), Exit> {
        let delay = self.shared.config().backoff_ms(self.attempt);
        self.attempt = self.attempt.saturating_add(1);
        tokio::select! {
            biased;
            () = cancelled(&mut self.cancel) => return Err(Exit::Shutdown),
            () = gone(&mut self.os_connected) => return Err(Exit::Gone),
            () = tokio::time::sleep(Duration::from_millis(delay)) => {}
        }
        if self.shared.os_connected(self.target.addr).await {
            Ok(())
        } else {
            Err(Exit::Gone)
        }
    }

    /// The final snapshot once no session will run.
    fn finish(&mut self, exit: Exit) {
        self.shared.set_control(self.target.id, Control::Idle);
        let now = self.now();
        let kind = self.target.kind;
        let busy = self.busy_since.is_some();
        let last_seen = self.last_seen;
        self.state.send_if_modified(|s| {
            let before = s.clone();
            s.link = match (s.link, exit) {
                // The session already said how it ended.
                (
                    link @ (LinkState::Lost { .. } | LinkState::NotConnected { .. }),
                    Exit::Gone | Exit::Shutdown,
                ) => link,
                (LinkState::Reconnecting { lost_at }, Exit::Gone) => {
                    LinkState::Lost { at: lost_at }
                }
                (LinkState::Reconnecting { lost_at }, Exit::Shutdown) => LinkState::NotConnected {
                    last_seen: Some(lost_at),
                },
                (LinkState::Connected { .. }, Exit::Gone | Exit::Shutdown) => {
                    LinkState::NotConnected {
                        last_seen: Some(now),
                    }
                }
                (LinkState::Connecting, Exit::Gone | Exit::Shutdown) => {
                    LinkState::NotConnected { last_seen }
                }
            };
            if busy {
                kind.unreadable(s, &ReadError::NotConnected);
            }
            *s != before
        });
    }
}

/// Resolves once the OS no longer reports the device connected (or the device was removed).
async fn gone(os_connected: &mut watch::Receiver<bool>) {
    let _ = os_connected.wait_for(|c| !*c).await;
}
