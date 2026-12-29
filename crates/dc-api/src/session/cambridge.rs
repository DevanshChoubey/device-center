// Ported from BudsLink (https://github.com/maniacx/BudsLink), cambridgeBuds/cambridgeBudsSocket.js
// (`_handleCambridge` :209-243, `setNoiseControl` and `setToggle` :272-287), commit
// c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5. The order of a mono change is derived-doc:
// Sa1-t/a100-anc-widget, read 2026-12-05.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The Melomania A100 session. `docs/cambridge-id-audit.md` names the evidence.
//!
//! - The earbuds send their batteries on their own. If nothing came 5 s after connecting, they are
//!   "not reported" until a message comes.
//! - Mono is read after connecting and on refresh. The answer has 5 s.
//! - There is no silence check (rule H6): nothing shows that idle earbuds answer a request.
//! - Nothing else is sent. Upstream first greets the earbuds and subscribes to their reports; on a
//!   real A100 every request here worked without that.

use std::collections::VecDeque;
use std::convert::Infallible;
use std::future::pending;
use std::time::Duration;

use dc_core::{Battery, Clock, Freshness, LinkState, PartReading, Percent, ReadError, Reading};
use dc_protocol::cambridge::frame::Decoder;
use dc_protocol::cambridge::messages::{Cell, Level, Message, Request, decode};
use dc_transport::Link;
use tokio::sync::{mpsc, watch};
use tokio::time::{Instant, sleep_until};
use tracing::{Instrument as _, debug, info, info_span};

mod write;

use self::write::{Unanswered, Write};
use super::SessionCommand;
use super::reading::{first_read_over, observe};
use super::sony_v1::SessionEnd;
use crate::cambridge::{CambridgeReadings, PARTS, batteries, cambridge_unreadable};
use crate::{ApiError, DeviceSnapshot, REPLY_WAIT};

/// How long an answer may still come after it was asked for.
const FORGET: Duration = Duration::from_secs(30);

/// Drives one pair of earbuds over `link` until the link closes or [`SessionCommand::Close`]
/// arrives (or every command sender is dropped). On return every value is stale.
pub(crate) async fn run_cambridge(
    link: Link,
    clock: Clock,
    state: watch::Sender<DeviceSnapshot>,
    commands: mpsc::Receiver<SessionCommand>,
) -> SessionEnd {
    let model = state.borrow().model;
    if let Some(model) =
        model.filter(|name| dc_protocol::cambridge::models::connect_caps(name).is_some())
    {
        return super::cambridge_connect::run_cambridge_connect(
            link, clock, state, commands, model,
        )
        .await;
    }
    let span = info_span!("session", device = %state.borrow().id.short());
    let session = Session {
        rx: link.rx,
        tx: link.tx,
        decoder: Decoder::new(),
        clock,
        state,
        commands,
        battery_due: None,
        mono_due: None,
        mono_asked: VecDeque::new(),
        unanswered: Vec::new(),
        write: None,
        initialised: false,
    };
    session.run().instrument(span).await
}

/// Why the session ends.
#[derive(Debug, Clone, Copy)]
enum Stop {
    /// The link closed.
    LinkLost,
    /// The owner asked to close, or dropped every command sender.
    Closed,
}

struct Session {
    rx: mpsc::Receiver<Vec<u8>>,
    tx: mpsc::Sender<Vec<u8>>,
    decoder: Decoder,
    clock: Clock,
    state: watch::Sender<DeviceSnapshot>,
    commands: mpsc::Receiver<SessionCommand>,
    /// When the wait for the first battery message ends.
    battery_due: Option<Instant>,
    /// When the wait for mono ends.
    mono_due: Option<Instant>,
    /// When each mono question without an answer was asked. Answers carry no number and come in
    /// order, so each one belongs to the oldest question.
    mono_asked: VecDeque<Instant>,
    /// Noise control changes the earbuds have not acknowledged, oldest first.
    unanswered: Vec<Unanswered>,
    /// The write in flight.
    write: Option<Write>,
    /// The earbuds sent something we read.
    initialised: bool,
}

impl Session {
    async fn run(mut self) -> SessionEnd {
        info!("session started");
        let Err(stop) = self.serve().await;
        self.finish(stop);
        info!(?stop, "session ended");
        SessionEnd {
            initialised: self.initialised,
        }
    }

    async fn serve(&mut self) -> Result<Infallible, Stop> {
        self.start();
        self.ask_mono().await?;
        loop {
            if self.battery_due.is_none() && self.mono_due.is_none() {
                first_read_over(&self.state);
            }
            let due = [
                self.battery_due,
                self.mono_due,
                self.write.as_ref().map(Write::next),
            ];
            tokio::select! {
                chunk = self.rx.recv() => self.receive(&chunk.ok_or(Stop::LinkLost)?),
                command = self.commands.recv() => match command {
                    Some(SessionCommand::Set(setting, reply)) => self.set(setting, reply).await?,
                    Some(SessionCommand::Refresh) => self.refresh().await?,
                    Some(SessionCommand::Allow(_)) => {}
                    Some(SessionCommand::Close) | None => return Err(Stop::Closed),
                },
                () = wait_for(due.into_iter().flatten().min()) => self.timer().await?,
            }
        }
    }

    /// Link up: values of an earlier link are stale, and what failed then is not read yet.
    fn start(&mut self) {
        let now = self.clock.now();
        self.battery_due = Instant::now().checked_add(REPLY_WAIT);
        self.state.send_modify(|s| {
            s.link = LinkState::Connected { since: now };
            s.awaiting_first_read = true;
            s.make_stale(now);
            if s.cambridge.is_none() {
                cambridge_unreadable(s, &ReadError::NotReadYet);
            }
            for part in &mut s.battery {
                not_read_yet(&mut part.reading);
            }
            if let Some(c) = s.cambridge.as_mut() {
                not_read_yet(&mut c.mono);
            }
        });
    }

    async fn refresh(&mut self) -> Result<(), Stop> {
        // A change reads mono itself, and one question at a time is enough.
        if self.write.is_some() || self.mono_due.is_some() {
            return Ok(());
        }
        self.ask_mono().await
    }

    /// Asks whether mono is on.
    async fn ask_mono(&mut self) -> Result<(), Stop> {
        let now = Instant::now();
        self.mono_due = now.checked_add(REPLY_WAIT);
        self.forget_old_questions();
        self.mono_asked.push_back(now);
        self.send(Request::Mono).await
    }

    fn forget_old_questions(&mut self) {
        while self
            .mono_asked
            .front()
            .is_some_and(|t| t.elapsed() >= FORGET)
        {
            self.mono_asked.pop_front();
        }
    }

    async fn send(&self, request: Request) -> Result<(), Stop> {
        match request.encode() {
            Ok(bytes) => self.tx.send(bytes).await.map_err(|_| Stop::LinkLost),
            Err(error) => {
                debug!(%error, "request not sent");
                Ok(())
            }
        }
    }

    /// A wait ran out.
    async fn timer(&mut self) -> Result<(), Stop> {
        let now = Instant::now();
        if self.battery_due.is_some_and(|due| due <= now) {
            self.battery_due = None;
            debug!("no battery message");
            self.state
                .send_modify(|s| s.battery = batteries(&ReadError::NotReported));
        }
        if self.mono_due.is_some_and(|due| due <= now) {
            self.mono_due = None;
            debug!("no answer about mono");
            self.readings(|c| {
                // A value read earlier on this link stays, with the time it was read.
                if !matches!(
                    c.mono,
                    Reading::Value {
                        freshness: Freshness::Live { .. } | Freshness::Snapshot { .. },
                        ..
                    }
                ) {
                    c.mono = Reading::Error(ReadError::NoReply);
                }
            });
        }
        self.write_timer(now).await
    }

    fn receive(&mut self, bytes: &[u8]) {
        for frame in self.decoder.push(bytes) {
            match decode(&frame) {
                Message::Battery(cells) => self.battery(&cells),
                Message::BatteryLength(len) => self.battery_invalid(len),
                Message::Mono(value) => self.mono(value),
                Message::NoiseControlSet(mode) => self.noise_control_set(mode),
                Message::Other => {
                    // Never the payload.
                    debug!(vendor = frame.vendor, command = frame.command, "ignored");
                    continue;
                }
            }
            self.initialised = true;
        }
    }

    fn live(&self) -> Freshness {
        Freshness::Live {
            received_at: self.clock.now(),
        }
    }

    fn battery(&mut self, cells: &[Cell]) {
        self.battery_due = None;
        let freshness = self.live();
        let parts = PARTS.iter().zip(cells);
        let battery = parts.map(|(part, cell)| PartReading {
            part: *part,
            reading: level(*cell, freshness),
        });
        self.state.send_modify(|s| s.battery = battery.collect());
    }

    fn battery_invalid(&mut self, len: usize) {
        self.battery_due = None;
        self.state.send_modify(|s| {
            s.battery = batteries(&ReadError::InvalidValue {
                what: "battery message length",
                raw: u32::try_from(len).unwrap_or(u32::MAX),
            });
        });
    }

    /// What the earbuds say about mono, asked for or not.
    fn mono(&mut self, value: Result<bool, u8>) {
        let asked = self.mono_asked.pop_front().is_some();
        self.mono_due = None;
        let freshness = if asked {
            Freshness::Snapshot {
                read_at: self.clock.now(),
            }
        } else {
            self.live()
        };
        if self.mono_during_write(value, freshness) {
            return;
        }
        self.readings(|c| match value {
            Ok(on) => observe(&mut c.mono, on, freshness),
            Err(raw) => {
                c.mono = Reading::Error(ReadError::InvalidValue {
                    what: "mono setting",
                    raw: u32::from(raw),
                });
            }
        });
    }

    /// Changes the readings.
    fn readings(&self, change: impl FnOnce(&mut CambridgeReadings)) {
        self.state.send_modify(|s| {
            if let Some(c) = s.cambridge.as_mut() {
                change(c);
            }
        });
    }

    /// The session ends: every value turns stale and no write is left waiting.
    fn finish(&mut self, stop: Stop) {
        let now = self.clock.now();
        self.state.send_modify(|s| {
            s.awaiting_first_read = false;
            s.link = match stop {
                Stop::LinkLost => LinkState::Lost { at: now },
                Stop::Closed => LinkState::NotConnected {
                    last_seen: Some(now),
                },
            };
            s.make_stale(now);
        });
        self.not_confirmed();
        self.commands.close();
        while let Ok(command) = self.commands.try_recv() {
            if let SessionCommand::Set(_, reply) = command {
                let _ = reply.send(Err(ApiError::NotConnected));
            }
        }
    }
}

fn not_read_yet<T>(reading: &mut Reading<T>) {
    if matches!(reading, Reading::Error(_)) {
        *reading = Reading::Error(ReadError::NotReadYet);
    }
}

fn level(cell: Cell, freshness: Freshness) -> Reading<Battery> {
    let invalid = |raw: u8| {
        Reading::Error(ReadError::InvalidValue {
            what: "battery level",
            raw: u32::from(raw),
        })
    };
    match cell.level {
        Level::Percent(percent) => {
            Percent::new(percent).map_or(invalid(percent), |percent| Reading::Value {
                value: Battery {
                    percent,
                    charging: cell.charging,
                },
                freshness,
            })
        }
        Level::NotReported => Reading::Error(ReadError::NotReported),
        Level::Invalid(raw) => invalid(raw),
    }
}

/// Resolves at `due`, or never when there is none.
async fn wait_for(due: Option<Instant>) {
    match due {
        Some(due) => sleep_until(due).await,
        None => pending().await,
    }
}

#[cfg(test)]
mod tests;
