// The order of the requests is a fact from BudsLink (https://github.com/maniacx/BudsLink),
// senhBuds/senhBudsSocket.js (the model id first, then reports and values, :501-575; one request at
// a time, :60-111), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5. The code
// is ours; see `docs/sennheiser-id-audit.md` for the evidence.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The Sennheiser session. `docs/sennheiser-id-audit.md` names the evidence.
//!
//! - One request is in flight at a time; each has 5 s for its answer. Answers carry the number of
//!   the question, so an answer belongs to the request in flight, unless an earlier question with
//!   the same number went unanswered: then it may be that one's, and it is taken as late.
//! - After connecting, the model id is asked for. A model of the table is asked to report its
//!   batteries (and, on the Momentum 4, noise control), then its values are read. A model id of no
//!   model we know ends the requests: the batteries of an unknown model cannot be read safely.
//! - There is no silence check (rule H6): nothing shows that an idle device answers a request.

use std::collections::VecDeque;
use std::convert::Infallible;
use std::future::pending;
use std::time::Duration;

use dc_core::{Battery, Clock, Freshness, LinkState, PartReading, Percent, ReadError, Reading};
use dc_protocol::sennheiser::frame::Decoder;
use dc_protocol::sennheiser::messages::{
    Level, Message, Modes, Origin, Raw, Reports, Request, decode,
};
use dc_protocol::sennheiser::models::{Body, ModelId, SennheiserModel};
use dc_transport::Link;
use tokio::sync::{mpsc, watch};
use tokio::time::{Instant, sleep_until};
use tracing::{Instrument as _, debug, info, info_span};

mod write;

use self::write::Write;
use super::SessionCommand;
use super::reading::observe;
use super::sony_v1::SessionEnd;
use crate::sennheiser::{
    FAMILY_LABEL, SennheiserReadings, batteries, class, fill_sony_fields, parts,
    sennheiser_unreadable, settings_support,
};
use crate::{ApiError, DeviceSnapshot, REPLY_WAIT};

/// What an invalid noise cancelling value is called.
const NOISE: &str = "noise cancelling setting";
/// What an invalid adaptive value is called.
const ADAPTIVE: &str = "adaptive noise cancelling setting";
/// How long an answer may still come after its question went unanswered.
const FORGET: Duration = Duration::from_secs(30);

/// Drives one Sennheiser device over `link` until the link closes or [`SessionCommand::Close`]
/// arrives (or every command sender is dropped). On return every value is stale.
pub(crate) async fn run_sennheiser(
    link: Link,
    clock: Clock,
    state: watch::Sender<DeviceSnapshot>,
    commands: mpsc::Receiver<SessionCommand>,
) -> SessionEnd {
    let span = info_span!("session", device = %state.borrow().id.short());
    let session = Session {
        rx: link.rx,
        tx: link.tx,
        decoder: Decoder::new(),
        clock,
        state,
        commands,
        model: None,
        queue: VecDeque::new(),
        asked: None,
        owed: Vec::new(),
        charging: [None; 2],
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

/// The request in flight.
#[derive(Debug, Clone, Copy)]
struct Asked {
    request: Request,
    due: Instant,
}

/// How an answer relates to the request in flight.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fit {
    /// It answers the request in flight.
    Current,
    /// It may answer an earlier question that went unanswered.
    Late,
    /// Nobody asked; the device sent it on its own.
    Report,
}

struct Session {
    rx: mpsc::Receiver<Vec<u8>>,
    tx: mpsc::Sender<Vec<u8>>,
    decoder: Decoder,
    clock: Clock,
    state: watch::Sender<DeviceSnapshot>,
    commands: mpsc::Receiver<SessionCommand>,
    /// The model, once the device has said.
    model: Option<&'static SennheiserModel>,
    /// Requests waiting to be sent.
    queue: VecDeque<Request>,
    /// The request in flight.
    asked: Option<Asked>,
    /// The command and time of each question that went unanswered.
    owed: Vec<(u16, Instant)>,
    /// Whether the left and right earbud charge, as last reported.
    charging: [Option<bool>; 2],
    /// The write in flight.
    write: Option<Write>,
    /// The device sent something we read.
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
        loop {
            self.pump().await?;
            let due = [
                self.asked.map(|a| a.due),
                self.write.as_ref().map(Write::next),
            ];
            tokio::select! {
                chunk = self.rx.recv() => self.receive(&chunk.ok_or(Stop::LinkLost)?),
                command = self.commands.recv() => match command {
                    Some(SessionCommand::Set(setting, reply)) => self.set(setting, reply),
                    Some(SessionCommand::Refresh) => self.refresh(),
                    Some(SessionCommand::Close) | None => return Err(Stop::Closed),
                },
                () = wait_for(due.into_iter().flatten().min()) => self.timer(),
            }
        }
    }

    /// Link up: values of an earlier link are stale, and what failed then is not read yet.
    fn start(&mut self) {
        let now = self.clock.now();
        self.state.send_modify(|s| {
            s.link = LinkState::Connected { since: now };
            s.make_stale(now);
            if s.sennheiser.is_none() {
                sennheiser_unreadable(s, &ReadError::NotReadYet);
            }
            for part in &mut s.battery {
                not_read_yet(&mut part.reading);
            }
            if let Some(h) = s.sennheiser.as_mut() {
                not_read_yet(&mut h.noise_cancelling);
                not_read_yet(&mut h.adaptive);
                not_read_yet(&mut h.anti_wind);
            }
        });
        self.queue.push_back(Request::ModelId);
    }

    /// Sends the next request if none is in flight.
    async fn pump(&mut self) -> Result<(), Stop> {
        if self.asked.is_some() {
            return Ok(());
        }
        let Some(request) = self.queue.pop_front() else {
            return Ok(());
        };
        let now = Instant::now();
        self.asked = Some(Asked {
            request,
            due: now.checked_add(REPLY_WAIT).unwrap_or(now),
        });
        self.sent(request);
        match request.encode() {
            Ok(bytes) => self.tx.send(bytes).await.map_err(|_| Stop::LinkLost),
            Err(error) => {
                debug!(%error, "request not sent");
                self.asked = None;
                Ok(())
            }
        }
    }

    /// Asks for `request` unless it is waiting or in flight already.
    fn ask(&mut self, request: Request) {
        let in_flight = self.asked.is_some_and(|a| a.request == request);
        if !in_flight && !self.queue.contains(&request) {
            self.queue.push_back(request);
        }
    }

    /// The values a model of the table has.
    fn reads(model: &SennheiserModel) -> Vec<Request> {
        let mut out = vec![Request::Battery];
        if model.body == Body::Earbuds {
            out.push(Request::Charging);
        }
        if model.noise_control {
            out.extend([Request::NoiseCancelling, Request::Modes]);
        }
        out
    }

    fn refresh(&mut self) {
        match self.model {
            Some(model) => {
                for request in Self::reads(model) {
                    self.ask(request);
                }
            }
            None => self.ask(Request::ModelId),
        }
    }

    /// The request in flight had its time.
    fn timer(&mut self) {
        let now = Instant::now();
        if let Some(asked) = self.asked.filter(|a| a.due <= now) {
            self.asked = None;
            self.owed.push((asked.request.command(), now));
            debug!(command = asked.request.command(), "no answer");
            self.unanswered(asked.request);
        }
        self.write_timer(now);
    }

    /// No answer came to `request`. A value read earlier on this link stays, with its time.
    fn unanswered(&mut self, request: Request) {
        if self.request_during_write(request) {
            return;
        }
        match request {
            // A question asked again after the model is known changes nothing it found.
            Request::ModelId if self.model.is_some() => {}
            Request::ModelId => self.state.send_modify(|s| {
                s.battery = batteries(s.parts, &ReadError::NoReply);
                s.sennheiser = Some(SennheiserReadings::for_model(None, &ReadError::NoReply));
            }),
            Request::Battery => self.state.send_modify(|s| {
                for part in &mut s.battery {
                    no_reply(&mut part.reading);
                }
            }),
            Request::NoiseCancelling => self.readings(|h| no_reply(&mut h.noise_cancelling)),
            Request::Modes => self.readings(|h| {
                no_reply(&mut h.adaptive);
                no_reply(&mut h.anti_wind);
            }),
            // Charging is left unknown; a subscription is not a value.
            Request::Charging
            | Request::Subscribe(_)
            | Request::SetNoiseCancelling(_)
            | Request::SetAdaptive(_) => {}
        }
    }

    /// How an answer to `command` relates to what was asked.
    fn fit(&mut self, command: u16) -> Fit {
        self.owed.retain(|(_, at)| at.elapsed() < FORGET);
        if let Some(i) = self.owed.iter().position(|(c, _)| *c == command) {
            self.owed.remove(i);
            return Fit::Late;
        }
        if self.asked.is_some_and(|a| a.request.command() == command) {
            self.asked = None;
            return Fit::Current;
        }
        // An answer nobody is waiting for is taken like a late one.
        Fit::Late
    }

    fn receive(&mut self, bytes: &[u8]) {
        for frame in self.decoder.push(bytes) {
            let message = decode(&frame);
            let question = frame.command & !0x0180;
            let fit = match &message {
                Message::Other => {
                    // Never the payload.
                    debug!(vendor = frame.vendor, command = frame.command, "ignored");
                    continue;
                }
                Message::Failed(command) | Message::Acknowledged(command) => self.fit(*command),
                Message::Battery(Origin::Report, _)
                | Message::Charging(Origin::Report, _)
                | Message::NoiseCancelling(Origin::Report, _)
                | Message::Modes(Origin::Report, _) => Fit::Report,
                Message::ModelId(_)
                | Message::Subscribed
                | Message::Battery(Origin::Answer, _)
                | Message::Charging(Origin::Answer, _)
                | Message::NoiseCancelling(Origin::Answer, _)
                | Message::Modes(Origin::Answer, _) => self.fit(question),
            };
            self.initialised = true;
            self.handle(message, fit);
        }
    }

    fn handle(&mut self, message: Message, fit: Fit) {
        let freshness = match fit {
            Fit::Report => self.live(),
            Fit::Current | Fit::Late => Freshness::Snapshot {
                read_at: self.clock.now(),
            },
        };
        match message {
            Message::ModelId(id) => self.model_id(id),
            Message::Battery(_, levels) => self.battery(&levels, freshness),
            Message::Charging(_, states) => self.charging(&states),
            Message::NoiseCancelling(_, on) => {
                if !self.noise_during_write(on, fit, freshness) {
                    self.readings(|h| set_flag(&mut h.noise_cancelling, on, freshness, NOISE));
                }
            }
            Message::Modes(_, modes) => self.modes(modes, fit, freshness),
            Message::Acknowledged(command) => self.acknowledged(command, fit),
            Message::Failed(command) => self.failed(command, fit),
            Message::Subscribed | Message::Other => {}
        }
    }

    /// What the model id says. Only the first answer counts on a link.
    fn model_id(&mut self, id: ModelId) {
        if self.model.is_some() {
            return;
        }
        match id {
            ModelId::Known(model) => self.identify(model),
            ModelId::Unknown(word) => {
                info!(model_id = %word, "model not in the table");
                self.unrecognised(&format!(
                    "device-center does not know the model id {word}, so nothing is read"
                ));
            }
            ModelId::Invalid => self.unrecognised("the device sent a model id that is not valid"),
        }
    }

    /// The device is `model`: the snapshot takes its name, class and parts, and its values are read.
    fn identify(&mut self, model: &'static SennheiserModel) {
        self.model = Some(model);
        self.state.send_modify(|s| {
            s.settings = settings_support(Some(model));
            if crate::sennheiser::model_of(s).is_some_and(|m| std::ptr::eq(m, model)) {
                return;
            }
            s.model = Some(model.name);
            s.class = class(Some(model));
            fill_sony_fields(s);
            s.parts = parts(Some(model));
            s.battery = batteries(s.parts, &ReadError::NotReadYet);
            s.sennheiser = Some(SennheiserReadings::for_model(
                Some(model),
                &ReadError::NotReadYet,
            ));
        });
        self.queue.push_back(Request::Subscribe(Reports::Battery));
        if model.noise_control {
            self.queue
                .push_back(Request::Subscribe(Reports::NoiseControl));
        }
        self.queue.extend(Self::reads(model));
    }

    /// The device is of no model we know: nothing more is read.
    fn unrecognised(&mut self, reason: &str) {
        self.state.send_modify(|s| {
            s.model = Some(FAMILY_LABEL);
            s.settings = settings_support(None);
            s.parts = parts(None);
            s.battery = s
                .parts
                .iter()
                .map(|part| PartReading {
                    part: *part,
                    reading: Reading::Unsupported {
                        reason: reason.to_owned(),
                    },
                })
                .collect();
            s.sennheiser = Some(SennheiserReadings::unsupported(reason));
        });
    }

    fn live(&self) -> Freshness {
        Freshness::Live {
            received_at: self.clock.now(),
        }
    }

    /// Battery levels, in the order of the model's parts.
    fn battery(&self, levels: &[Level], freshness: Freshness) {
        let Some(model) = self.model else {
            return;
        };
        let fits = match model.body {
            Body::Headband => levels.len() == 1,
            // The case level is missing from some messages.
            Body::Earbuds => matches!(levels.len(), 2 | 3),
        };
        let charging = self.charging;
        self.state.send_modify(|s| {
            if !fits {
                s.battery = batteries(
                    s.parts,
                    &ReadError::InvalidValue {
                        what: "battery message length",
                        raw: u32::try_from(levels.len()).unwrap_or(u32::MAX),
                    },
                );
                return;
            }
            let battery = s.parts.iter().enumerate().map(|(i, part)| PartReading {
                part: *part,
                reading: match levels.get(i) {
                    Some(level) => reading(*level, charging.get(i).copied().flatten(), freshness),
                    None => Reading::Error(ReadError::NotReported),
                },
            });
            s.battery = battery.collect();
        });
    }

    /// Which earbuds charge. Only earbuds are asked; the case is not in the message.
    fn charging(&mut self, states: &[Option<bool>]) {
        if self.model.is_none_or(|m| m.body != Body::Earbuds) {
            return;
        }
        self.charging = [
            states.first().copied().flatten(),
            states.get(1).copied().flatten(),
        ];
        let charging = self.charging;
        self.state.send_modify(|s| {
            for (i, part) in s.battery.iter_mut().enumerate() {
                if let Reading::Value { value, .. } = &mut part.reading {
                    value.charging = charging.get(i).copied().flatten();
                }
            }
        });
    }

    /// The noise control modes: anti-wind is a reading, adaptive may confirm a write.
    fn modes(&mut self, modes: Result<Modes, usize>, fit: Fit, freshness: Freshness) {
        let modes = match modes {
            Ok(modes) => modes,
            Err(len) => {
                let why = ReadError::InvalidValue {
                    what: "noise control modes length",
                    raw: u32::try_from(len).unwrap_or(u32::MAX),
                };
                self.readings(|h| {
                    h.adaptive = Reading::Error(why.clone());
                    h.anti_wind = Reading::Error(why);
                });
                return;
            }
        };
        // A report may carry only what changed; an answer that leaves a pair out did not report it.
        let answer = fit != Fit::Report;
        match modes.anti_wind {
            Some(wind) => self.readings(|h| {
                h.anti_wind = match wind {
                    Ok(value) => Reading::Value { value, freshness },
                    Err(raw) => Reading::Error(ReadError::InvalidValue {
                        what: "anti-wind setting",
                        raw: u32::from(raw),
                    }),
                };
            }),
            None if answer => self.readings(|h| {
                h.anti_wind = Reading::Error(ReadError::NotReported);
            }),
            None => {}
        }
        match modes.adaptive {
            Some(on) => {
                if !self.adaptive_during_write(on, fit, freshness) {
                    self.readings(|h| set_flag(&mut h.adaptive, on, freshness, ADAPTIVE));
                }
            }
            None if answer => self.adaptive_left_out(fit),
            None => {}
        }
    }

    /// Changes the readings.
    fn readings(&self, change: impl FnOnce(&mut SennheiserReadings)) {
        self.state.send_modify(|s| {
            if let Some(h) = s.sennheiser.as_mut() {
                change(h);
            }
        });
    }

    /// The session ends: every value turns stale and no write is left waiting.
    fn finish(&mut self, stop: Stop) {
        let now = self.clock.now();
        self.state.send_modify(|s| {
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

/// No answer: a value read on this link stays, anything else is `NoReply`.
fn no_reply<T>(reading: &mut Reading<T>) {
    if !matches!(
        reading,
        Reading::Value {
            freshness: Freshness::Live { .. } | Freshness::Snapshot { .. },
            ..
        }
    ) {
        *reading = Reading::Error(ReadError::NoReply);
    }
}

/// An on or off value the device reported.
fn set_flag(
    reading: &mut Reading<dc_core::WriteState<bool>>,
    on: Raw<bool>,
    freshness: Freshness,
    what: &'static str,
) {
    match on {
        Ok(on) => observe(reading, on, freshness),
        Err(raw) => {
            *reading = Reading::Error(ReadError::InvalidValue {
                what,
                raw: u32::from(raw),
            });
        }
    }
}

fn reading(level: Level, charging: Option<bool>, freshness: Freshness) -> Reading<Battery> {
    let invalid = |raw: u8| {
        Reading::Error(ReadError::InvalidValue {
            what: "battery level",
            raw: u32::from(raw),
        })
    };
    match level {
        Level::Percent(percent) => {
            Percent::new(percent).map_or(invalid(percent), |percent| Reading::Value {
                value: Battery { percent, charging },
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
