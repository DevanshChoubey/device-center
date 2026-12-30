// The order of the requests, and that an answer to the model question may be missing, are facts from
// the projects named in `docs/vivo-id-audit.md`. The code is ours.

//! The vivo session. `docs/vivo-id-audit.md` names the evidence.
//!
//! - One request is in flight at a time; each has 5 s for its answer. An answer has the number of
//!   the question, and so has a report the earbuds send on their own; a value is taken from both, and
//!   only an answer to the request in flight can confirm a change.
//! - After connecting, the earbuds are greeted; without an answer nothing more is sent. A model that no
//!   project here was built for is spoken to in the message version its answer names, and in none when
//!   the answer names one this app does not speak. Then come the
//!   batteries, the model code, the values the model was seen to have, and last the requests for
//!   reports, where a project saw the model take them.
//! - The model comes from the name. A model code of another model ends the requests; no answer to the
//!   question does not, because it was not seen answered on every model.
//! - The firmware is only ever told, in the earbuds' own usage report, so it is "not reported" until
//!   then.
//! - There is no silence check (rule H6): nothing shows that idle earbuds answer a request.

use std::collections::VecDeque;
use std::convert::Infallible;
use std::future::pending;
use std::time::Duration;

use dc_core::{Battery, Clock, Freshness, LinkState, Percent, ReadError, Reading, WriteState};
use dc_protocol::vivo::frame::Decoder;
use dc_protocol::vivo::guard::Named;
use dc_protocol::vivo::messages::{
    Cell, Level, Levels, Message, Noise, REGISTRATIONS, Raw, Request, decode,
};
use dc_protocol::vivo::models::{Body, Profile, VivoModel};
use dc_transport::Link;
use tokio::sync::{mpsc, watch};
use tokio::time::{Instant, sleep_until};
use tracing::{Instrument as _, debug, info, info_span};

mod write;

use self::write::Write;
use super::SessionCommand;
use super::reading::{asked_again, first_read_over};
use super::sony_v1::SessionEnd;
use crate::vivo::{VivoReadings, vivo_unreadable, vivo_unsupported};
use crate::{ApiError, DeviceSnapshot, REPLY_WAIT};

/// How long an answer may still come after its question went unanswered.
const FORGET: Duration = Duration::from_secs(30);

/// Why nothing is read from earbuds that report another model than their name says.
const OTHER_MODEL: &str = "the earbuds report another model than their name says, so device-center sends nothing to them; if you \
     renamed them, give them their model name back";

/// Why nothing more is sent to earbuds whose greeting names no version this app speaks.
const NO_VERSION: &str = "the earbuds name no message version that device-center speaks, so it sends nothing more to them";

/// Drives one pair of vivo earbuds over `link` until the link closes or [`SessionCommand::Close`]
/// arrives (or every command sender is dropped). On return every value is stale.
pub(crate) async fn run_vivo(
    link: Link,
    model: &'static VivoModel,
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
        model,
        profile: model.profile,
        named: None,
        stage: Stage::Greeting,
        queue: VecDeque::new(),
        asked: None,
        owed: Vec::new(),
        noise: None,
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

/// How far the start of the link got.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    /// The greeting is not answered.
    Greeting,
    /// Greeted; the model code is asked for.
    Checking,
    /// The model code agrees or never came: values are read and changed.
    Ready,
    /// The earbuds are another model, or name no version: nothing is sent.
    Stopped,
}

/// The request in flight.
#[derive(Debug, Clone, Copy)]
struct Asked {
    request: Request,
    due: Instant,
}

/// How a message relates to the request in flight.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fit {
    /// It answers the request in flight.
    Current,
    /// It may answer an earlier question that went unanswered.
    Late,
    /// Nobody asked; the earbuds sent it on their own.
    Report,
}

struct Session {
    rx: mpsc::Receiver<Vec<u8>>,
    tx: mpsc::Sender<Vec<u8>>,
    decoder: Decoder,
    clock: Clock,
    state: watch::Sender<DeviceSnapshot>,
    commands: mpsc::Receiver<SessionCommand>,
    model: &'static VivoModel,
    profile: Profile,
    /// The message version the greeting named.
    named: Option<Named>,
    stage: Stage,
    /// Requests waiting to be sent.
    queue: VecDeque<Request>,
    /// The request in flight.
    asked: Option<Asked>,
    /// The command and time of each question that went unanswered.
    owed: Vec<(u16, Instant)>,
    /// The noise control state last reported on this link; a change is built on it.
    noise: Option<Noise>,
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
        loop {
            self.pump().await?;
            if self.asked.is_none() {
                first_read_over(&self.state);
            }
            let due = [
                self.asked.map(|a| a.due),
                self.write.as_ref().map(Write::next),
            ];
            tokio::select! {
                chunk = self.rx.recv() => self.receive(&chunk.ok_or(Stop::LinkLost)?),
                command = self.commands.recv() => match command {
                    Some(SessionCommand::Set(setting, reply)) => self.set(setting, reply),
                    Some(SessionCommand::Refresh) => self.refresh(),
                    Some(SessionCommand::Allow(_)) => {}
                    Some(SessionCommand::Close) | None => return Err(Stop::Closed),
                },
                () = wait_for(due.into_iter().flatten().min()) => self.timer(),
            }
        }
    }

    /// Link up: values of an earlier link are stale, and everything else the model has is not read
    /// yet, also what an earlier link refused for another model code.
    fn start(&mut self) {
        let now = self.clock.now();
        let model = self.model;
        self.state.send_modify(|s| {
            s.link = LinkState::Connected { since: now };
            s.awaiting_first_read = true;
            s.make_stale(now);
            let (battery, firmware) = (s.battery.clone(), s.firmware.clone());
            let old = s.vivo.take();
            vivo_unreadable(s, model, &ReadError::NotReadYet);
            for part in &mut s.battery {
                if let Some(old) = battery.iter().find(|p| p.part == part.part) {
                    keep(&mut part.reading, old.reading.clone());
                }
            }
            keep(&mut s.firmware, firmware);
            if let (Some(v), Some(old)) = (s.vivo.as_mut(), old) {
                keep(&mut v.noise_control, old.noise_control);
                keep(&mut v.noise_level, old.noise_level);
                keep(&mut v.transparency, old.transparency);
                keep(&mut v.equalizer, old.equalizer);
                keep(&mut v.game_mode, old.game_mode);
                keep(&mut v.wear_detection, old.wear_detection);
                keep(&mut v.places, old.places);
            }
        });
        self.queue.push_back(Request::Greeting);
    }

    /// Sends the next request if none is in flight.
    async fn pump(&mut self) -> Result<(), Stop> {
        while self.asked.is_none() {
            let Some(request) = self.queue.pop_front() else {
                return Ok(());
            };
            match request.encode_named(self.model, self.named) {
                Ok(bytes) => {
                    let now = Instant::now();
                    self.asked = Some(Asked {
                        request,
                        due: now.checked_add(REPLY_WAIT).unwrap_or(now),
                    });
                    self.sent(request);
                    self.tx.send(bytes).await.map_err(|_| Stop::LinkLost)?;
                }
                Err(error) => debug!(%error, "request not sent"),
            }
        }
        Ok(())
    }

    /// Asks for `request` unless it is waiting or in flight already.
    fn ask(&mut self, request: Request) {
        let in_flight = self.asked.is_some_and(|a| a.request == request);
        if !in_flight && !self.queue.contains(&request) {
            self.queue.push_back(request);
        }
    }

    /// The values the model was seen to have, besides the batteries.
    fn reads(&self) -> Vec<Request> {
        let mut out = Vec::new();
        if self.profile.noise {
            out.push(Request::Noise);
        }
        if !self.profile.presets.is_empty() {
            out.push(Request::Equalizer);
        }
        if self.profile.game_mode {
            out.push(Request::GameMode);
        }
        if self.profile.wear {
            out.push(Request::WearDetection);
            if self.model.body == Body::Earbuds {
                out.push(Request::Wear);
            }
        }
        out
    }

    fn refresh(&mut self) {
        match self.stage {
            Stage::Greeting => self.ask(Request::Greeting),
            // The values are read once the model is checked.
            Stage::Checking => self.ask_battery(),
            Stage::Ready => {
                self.ask_battery();
                for request in self.reads() {
                    self.ask(request);
                }
            }
            Stage::Stopped => {}
        }
    }

    /// Headphones are not asked: which of the values would be theirs is not known.
    fn ask_battery(&mut self) {
        if self.model.body == Body::Earbuds {
            self.ask(Request::Battery);
        }
    }

    /// The earbuds answered the greeting. The firmware is never asked for.
    fn greeted(&mut self, named: Option<Named>) {
        if self.stage != Stage::Greeting {
            return;
        }
        if named.is_none() && self.profile.generation.control_version().is_none() {
            info!("no message version that is spoken");
            self.stop(NO_VERSION);
            return;
        }
        self.named = named;
        self.stage = Stage::Checking;
        self.state.send_modify(|s| {
            // A greeting that came late is still followed by the requests.
            s.awaiting_first_read = true;
            for part in &mut s.battery {
                asked_again(&mut part.reading);
            }
            if let Some(v) = s.vivo.as_mut() {
                asked_again(&mut v.noise_control);
                asked_again(&mut v.noise_level);
                asked_again(&mut v.transparency);
                asked_again(&mut v.equalizer);
                asked_again(&mut v.game_mode);
                asked_again(&mut v.wear_detection);
                asked_again(&mut v.places);
            }
            if matches!(s.firmware, Reading::Error(_)) {
                s.firmware = Reading::Error(ReadError::NotReported);
            }
        });
        self.ask_battery();
        self.queue.push_back(Request::Model);
    }

    /// Sends nothing more, and shows nothing of the earbuds.
    fn stop(&mut self, why: &str) {
        self.stage = Stage::Stopped;
        self.queue.clear();
        let model = self.model;
        self.state
            .send_modify(|s| vivo_unsupported(s, Some(model), why));
    }

    /// What the model code says: a code of another model ends the requests.
    fn checked(&mut self, code: Option<&str>) {
        if self.stage != Stage::Checking {
            return;
        }
        if code.is_some_and(|code| !code.starts_with(self.profile.code)) {
            info!("the model code is another model's");
            self.stop(OTHER_MODEL);
            return;
        }
        self.stage = Stage::Ready;
        self.queue.extend(self.reads());
        if self.profile.registers {
            self.queue.extend(REGISTRATIONS.map(Request::Register));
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

    /// No answer came to `request`, or an error. A value read earlier on this link stays, with its
    /// time.
    fn unanswered(&mut self, request: Request) {
        if self.request_during_write(request) {
            return;
        }
        match request {
            Request::Greeting => {
                let model = self.model;
                self.state
                    .send_modify(|s| vivo_unreadable(s, model, &ReadError::NoReply));
            }
            Request::Model => self.checked(None),
            Request::Battery => self.state.send_modify(|s| {
                for part in &mut s.battery {
                    no_reply(&mut part.reading);
                }
            }),
            Request::Noise => self.readings(|v| {
                no_reply(&mut v.noise_control);
                no_reply(&mut v.noise_level);
                no_reply(&mut v.transparency);
            }),
            Request::Equalizer => self.readings(|v| no_reply(&mut v.equalizer)),
            Request::GameMode => self.readings(|v| no_reply(&mut v.game_mode)),
            Request::WearDetection => self.readings(|v| no_reply(&mut v.wear_detection)),
            Request::Wear => self.readings(|v| no_reply(&mut v.places)),
            // A registration is not a value, and a change ends with its write.
            Request::Register(_)
            | Request::SetNoise(..)
            | Request::SetEqualizer(_)
            | Request::SetGameMode(_)
            | Request::SetWearDetection(_) => {}
        }
    }

    /// How a message with the number of `command` relates to what was asked, and the request it
    /// answers.
    fn fit(&mut self, command: u16) -> (Fit, Option<Request>) {
        self.owed.retain(|(_, at)| at.elapsed() < FORGET);
        if let Some(i) = self.owed.iter().position(|(c, _)| *c == command) {
            self.owed.remove(i);
            return (Fit::Late, None);
        }
        match self.asked.filter(|a| a.request.command() == command) {
            Some(asked) => {
                self.asked = None;
                (Fit::Current, Some(asked.request))
            }
            None => (Fit::Report, None),
        }
    }

    fn receive(&mut self, bytes: &[u8]) {
        for frame in self.decoder.push(bytes) {
            let message = decode(&frame);
            if self.stage == Stage::Stopped || message == Message::Other {
                // Never the payload.
                debug!(vendor = frame.vendor, command = frame.command, "ignored");
                continue;
            }
            self.initialised = true;
            let (fit, request) = self.fit(frame.command & !0x8000);
            self.handle(message, fit, request);
        }
    }

    fn handle(&mut self, message: Message, fit: Fit, request: Option<Request>) {
        let now = self.clock.now();
        let freshness = match fit {
            Fit::Report => Freshness::Live { received_at: now },
            Fit::Current | Fit::Late => Freshness::Snapshot { read_at: now },
        };
        // A value sent before the greeting is answered or the model is checked is not taken: it
        // may be another model's.
        let early = self.stage != Stage::Ready;
        match message {
            Message::Greeting(named) => self.greeted(named),
            Message::Model(code) => {
                if code.is_none() {
                    debug!("the model code is not one");
                }
                self.checked(code.as_deref());
            }
            Message::Battery(cells) => self.battery(cells, freshness),
            Message::Firmware(version) => self.state.send_modify(|s| {
                s.firmware = Reading::Value {
                    value: version,
                    freshness,
                };
            }),
            Message::Failed(command) => self.failed(command, fit, request),
            Message::Acknowledged(command) => self.acknowledged(command, fit),
            Message::Noise(_)
            | Message::Equalizer(_)
            | Message::GameMode(_)
            | Message::WearDetection(_)
            | Message::Wear(_)
                if early => {}
            Message::Noise(noise) if self.profile.noise => self.noise(noise, fit, freshness),
            Message::Equalizer(preset) if !self.profile.presets.is_empty() => {
                self.value(
                    |v| &mut v.equalizer,
                    Ok(preset),
                    "equalizer",
                    fit,
                    freshness,
                );
            }
            Message::GameMode(on) if self.profile.game_mode => {
                self.value(|v| &mut v.game_mode, on, "game mode", fit, freshness);
            }
            Message::WearDetection(on) if self.profile.wear => {
                self.value(
                    |v| &mut v.wear_detection,
                    on,
                    "wear detection setting",
                    fit,
                    freshness,
                );
            }
            Message::Wear(places) if self.profile.wear => self.readings(|v| {
                v.places = Reading::Value {
                    value: places,
                    freshness,
                };
            }),
            // Values the model was not tried with, and what says nothing.
            Message::Equalizer(_)
            | Message::GameMode(_)
            | Message::Noise(_)
            | Message::WearDetection(_)
            | Message::Wear(_)
            | Message::Registered(_)
            | Message::Other => {}
        }
    }

    /// An error answer to the request in flight.
    fn failed(&mut self, command: u16, fit: Fit, request: Option<Request>) {
        debug!(command, "request refused");
        if self.change_refused(command, fit) {
            return;
        }
        if let Some(request) = request {
            self.unanswered(request);
        }
    }

    fn battery(&self, cells: Result<[Cell; 3], usize>, freshness: Freshness) {
        self.state.send_modify(|s| {
            for (i, part) in s.battery.iter_mut().enumerate() {
                part.reading = match &cells {
                    Ok(cells) => cells
                        .get(i)
                        .map_or(Reading::Error(ReadError::NotReported), |cell| {
                            battery_reading(*cell, freshness)
                        }),
                    Err(len) => Reading::Error(ReadError::InvalidValue {
                        what: "battery message length",
                        raw: u32::try_from(*len).unwrap_or(u32::MAX),
                    }),
                };
            }
        });
    }

    fn noise(&mut self, noise: Noise, fit: Fit, freshness: Freshness) {
        // The levels go first, so that a change of the mode is built on what came with it.
        self.noise = Some(noise);
        if self.profile.levels {
            match noise.levels {
                Some(Levels {
                    level,
                    transparency,
                }) => {
                    self.value(
                        |v| &mut v.noise_level,
                        Ok(level),
                        "noise cancelling level",
                        fit,
                        freshness,
                    );
                    self.value(
                        |v| &mut v.transparency,
                        Ok(transparency),
                        "kind of transparency",
                        fit,
                        freshness,
                    );
                }
                None => self.levels_left_out(),
            }
        }
        self.value(
            |v| &mut v.noise_control,
            noise.mode,
            "noise control mode",
            fit,
            freshness,
        );
    }

    /// Changes the readings.
    fn readings(&self, change: impl FnOnce(&mut VivoReadings)) {
        self.state.send_modify(|s| {
            if let Some(v) = s.vivo.as_mut() {
                change(v);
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

/// Takes a value of an earlier link over; anything else of it is dropped.
fn keep<T>(reading: &mut Reading<T>, old: Reading<T>) {
    if matches!(old, Reading::Value { .. }) {
        *reading = old;
    }
}

/// No answer: a value read on this link stays, anything else is `NoReply`.
fn no_reply<T>(reading: &mut Reading<T>) {
    match reading {
        Reading::Unsupported { .. }
        | Reading::Value {
            freshness: Freshness::Live { .. } | Freshness::Snapshot { .. },
            ..
        } => {}
        Reading::Value {
            freshness: Freshness::Stale { .. },
            ..
        }
        | Reading::Error(_) => *reading = Reading::Error(ReadError::NoReply),
    }
}

/// A value the earbuds reported while no write waits for it.
fn observed<T: PartialEq>(
    reading: &mut Reading<WriteState<T>>,
    value: Raw<T>,
    what: &'static str,
    freshness: Freshness,
) {
    match value {
        Ok(value) => super::reading::observe(reading, value, freshness),
        Err(raw) => {
            *reading = Reading::Error(ReadError::InvalidValue {
                what,
                raw: u32::from(raw),
            });
        }
    }
}

fn battery_reading(cell: Cell, freshness: Freshness) -> Reading<Battery> {
    let invalid = |raw: u8| {
        Reading::Error(ReadError::InvalidValue {
            what: "battery level",
            raw: u32::from(raw),
        })
    };
    match cell.level {
        Level::Percent(raw) => Percent::new(raw).map_or(invalid(raw), |percent| Reading::Value {
            value: Battery {
                percent,
                charging: Some(cell.charging),
            },
            freshness,
        }),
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
