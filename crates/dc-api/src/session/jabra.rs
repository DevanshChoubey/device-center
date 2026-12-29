// What the earbuds answer and when they send events are facts read on 2026-12-21 in
// Kindleshard/unofficial-jabra-elite-8-active (commit cb19218), pLum0/JabraLibre (0abedd6) and
// undone37/EarCtl (8ea6751); `docs/jabra-id-audit.md` names the evidence. The code is ours.

//! The Jabra session. `docs/jabra-id-audit.md` names the evidence.
//!
//! - One request is in flight at a time, each with 5 s for its answer. An answer repeats the
//!   request's sequence number, so one that comes too late, or that nobody asked for, is dropped.
//! - The product id is asked first. Only when it is the model's own is anything else sent: the
//!   event subscription (on models whose settings can be changed), then the questions.
//! - A battery report gives the level of the earbud that holds the link, and a link event says
//!   which one that is. A report can come just before the event of a change, so its levels get
//!   sides only when the link events before and after it agree: every report asks for events
//!   again, which the earbuds answer with a link event. Until then both sides are not reported.
//!   While the earbuds do not reach each other, the other one's level is an old one and is not
//!   shown.
//! - The earbuds announce a changed noise mode with an event that can still carry the old mode, so
//!   the settings are asked for a moment later instead of taken from the event.
//! - There is no silence check (rule H6): nothing shows that an idle device answers a request.

use std::collections::VecDeque;
use std::convert::Infallible;
use std::future::pending;
use std::time::Duration;

use dc_core::{Clock, Freshness, LinkState, Part, Percent, ReadError, Reading};
use dc_protocol::jabra::extra::Extra;
use dc_protocol::jabra::frame::{Decoder, Frame};
use dc_protocol::jabra::messages::{
    Answer, Battery, EarbudLink, Event, Request, Side, Switch, Value, answer, event, is_equalizer,
    is_noise, is_switch,
};
use dc_protocol::jabra::models::{JabraModel, row};
use dc_transport::Link;
use tokio::sync::{mpsc, watch};
use tokio::time::{Instant, sleep_until};
use tracing::{Instrument as _, debug, info, info_span};

mod write;

use self::write::Write;
use super::SessionCommand;
use super::reading::{asked_again, first_read_over};
use super::sony_v1::SessionEnd;
use crate::jabra::{JabraReadings, jabra_unreadable, jabra_unrecognised};
use crate::{ApiError, DeviceSnapshot, REPLY_WAIT};

/// How long after an event the settings are asked for. `JabraLibre` waits 600 ms for the earbuds to
/// report the new mode.
const SETTLE: Duration = Duration::from_millis(600);

/// Drives one Jabra device over `link` until the link closes or [`SessionCommand::Close`] arrives
/// (or every command sender is dropped). On return every value is stale.
pub(crate) async fn run_jabra(
    link: Link,
    clock: Clock,
    model: &'static JabraModel,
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
        identity: Identity::Asked,
        queue: VecDeque::new(),
        asked: None,
        sequence: 0,
        levels: None,
        earbuds: None,
        ask_changed: None,
        voice_level: None,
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

/// What the product id said on this link.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Identity {
    /// It has not been answered.
    Asked,
    /// It is the model's own.
    Confirmed,
    /// It is another one, or not valid: nothing more is sent.
    Other,
}

/// The request in flight.
#[derive(Debug, Clone, Copy)]
struct Asked {
    request: Request,
    sequence: u8,
    due: Instant,
}

/// A battery report.
#[derive(Debug, Clone, Copy)]
struct Levels {
    battery: Battery,
    freshness: Freshness,
    /// The link between the earbuds as last reported before it.
    under: Option<EarbudLink>,
    /// A link event after it said the same, so the levels have sides.
    certain: bool,
}

/// Why a request came to nothing.
#[derive(Debug, Clone, Copy)]
enum Failure {
    /// No answer came in time.
    NoReply,
    /// The device refused, with this code.
    Refused(u8),
}

struct Session {
    rx: mpsc::Receiver<Vec<u8>>,
    tx: mpsc::Sender<Vec<u8>>,
    decoder: Decoder,
    clock: Clock,
    state: watch::Sender<DeviceSnapshot>,
    commands: mpsc::Receiver<SessionCommand>,
    /// The model the name says.
    model: &'static JabraModel,
    identity: Identity,
    /// Requests waiting to be sent.
    queue: VecDeque<Request>,
    /// The request in flight.
    asked: Option<Asked>,
    /// The sequence number of the last request.
    sequence: u8,
    /// The last battery report, unless the link between the earbuds changed since.
    levels: Option<Levels>,
    /// The link between the earbuds, as last reported.
    earbuds: Option<EarbudLink>,
    /// When to ask for the settings an event said have changed.
    ask_changed: Option<Instant>,
    /// The level of the own voice as last reported on this link: turning it off sends the level as it is.
    voice_level: Option<u8>,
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
            if self.asked.is_none() {
                first_read_over(&self.state);
            }
            let due = [
                self.asked.map(|a| a.due),
                self.write.as_ref().map(Write::next),
                self.ask_changed,
            ];
            tokio::select! {
                chunk = self.rx.recv() => self.receive(&chunk.ok_or(Stop::LinkLost)?),
                command = self.commands.recv() => match command {
                    Some(SessionCommand::Set(setting, reply)) => self.set(setting, reply),
                    Some(SessionCommand::Refresh) => self.refresh(),
                    Some(SessionCommand::Allow(tried)) => self.allow(tried),
                    Some(SessionCommand::Close) | None => return Err(Stop::Closed),
                },
                () = wait_for(due.into_iter().flatten().min()) => self.timer(),
            }
        }
    }

    /// Link up: values of an earlier link are stale, and what failed then is not read yet.
    fn start(&mut self) {
        let now = self.clock.now();
        let model = self.model;
        self.state.send_modify(|s| {
            s.link = LinkState::Connected { since: now };
            s.awaiting_first_read = true;
            s.make_stale(now);
            // Nothing on an earlier link, or it answered another product id then.
            if s.jabra.is_none() || s.model != Some(model.name) {
                jabra_unreadable(s, model, &ReadError::NotReadYet);
            }
            for part in &mut s.battery {
                not_read_yet(&mut part.reading);
            }
            not_read_yet(&mut s.firmware);
            if let Some(j) = s.jabra.as_mut() {
                not_read_yet(&mut j.noise_mode);
                not_read_yet(&mut j.hear_through_level);
                not_read_yet(&mut j.equalizer);
                for switch in Switch::ALL {
                    not_read_yet(j.switch_mut(switch));
                }
                j.extras.values_mut().for_each(not_read_yet);
            }
        });
        self.queue.push_back(Request::ProductId);
    }

    /// Sends the next request if none is in flight.
    async fn pump(&mut self) -> Result<(), Stop> {
        while self.asked.is_none() {
            let Some(request) = self.queue.pop_front() else {
                return Ok(());
            };
            // Events carry sequence number 0, so requests never do.
            self.sequence = self.sequence.checked_add(1).unwrap_or(1);
            match request.encode(self.sequence) {
                Ok(bytes) => {
                    let now = Instant::now();
                    self.asked = Some(Asked {
                        request,
                        sequence: self.sequence,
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

    /// Asks for `request` unless it is waiting already. One in flight is asked again: its answer
    /// may be older than what made us ask.
    fn ask(&mut self, request: Request) {
        if !self.queue.contains(&request) {
            self.queue.push_back(request);
        }
    }

    /// Asks for the settings the model has.
    fn ask_settings(&mut self) {
        self.ask(Request::Mode);
        if self.model.has_hear_through_level() {
            self.ask(Request::Level);
        }
        if self.model.reads_equalizer() {
            self.ask(Request::Equalizer);
        }
        for switch in self.model.switches() {
            self.ask(Request::Switch(*switch));
        }
        for extra in self.model.extras() {
            self.ask(Request::Extra(*extra));
        }
    }

    fn refresh(&mut self) {
        match self.identity {
            Identity::Confirmed => {
                self.ask(Request::Battery);
                self.ask(Request::Firmware);
                self.ask_settings();
            }
            Identity::Asked | Identity::Other => self.ask(Request::ProductId),
        }
    }

    /// Uses the other row of the model, if it has one.
    fn allow(&mut self, tried: bool) {
        if let Some(model) = row(self.model.name, tried) {
            self.model = model;
            self.refresh();
        }
    }

    /// Something had its time.
    fn timer(&mut self) {
        let now = Instant::now();
        if let Some(asked) = self.asked.filter(|a| a.due <= now) {
            self.asked = None;
            debug!(request = ?asked.request, "no answer");
            self.failed(asked.request, Failure::NoReply);
        }
        self.write_timer(now);
        if self.ask_changed.is_some_and(|at| at <= now) {
            if self.write.is_some() {
                // The change in flight reads its own value back; ask when it is done.
                self.changed();
            } else {
                self.ask_changed = None;
                self.ask_settings();
            }
        }
    }

    /// An event said a setting changed: ask once the earbuds have settled.
    fn changed(&mut self) {
        self.ask_changed = Instant::now().checked_add(SETTLE);
    }

    /// `request` was not answered, or refused. A value read earlier on this link stays, with its
    /// time.
    fn failed(&mut self, request: Request, failure: Failure) {
        if self.failed_during_write(request, failure) {
            return;
        }
        match request {
            // Asked again after the model was confirmed: it changes nothing.
            Request::ProductId if self.identity == Identity::Confirmed => {}
            Request::ProductId => match failure {
                Failure::NoReply => {
                    let model = self.model;
                    self.state
                        .send_modify(|s| jabra_unreadable(s, model, &ReadError::NoReply));
                }
                Failure::Refused(_) => {
                    self.unrecognised("the device refused to say which product it is");
                }
            },
            Request::Firmware => self.state.send_modify(|s| failure.put(&mut s.firmware)),
            Request::Battery => self.state.send_modify(|s| {
                for part in &mut s.battery {
                    failure.put(&mut part.reading);
                }
            }),
            Request::Mode => self.readings(|j| failure.put(&mut j.noise_mode)),
            Request::Level => self.readings(|j| failure.put(&mut j.hear_through_level)),
            Request::Equalizer => self.readings(|j| failure.put(&mut j.equalizer)),
            Request::Switch(switch) => self.readings(|j| failure.put(j.switch_mut(switch))),
            Request::Extra(extra) => self.readings(|j| {
                if let Some(reading) = j.extras.get_mut(&extra) {
                    failure.put(reading);
                }
            }),
            // Without the subscription no link event comes, and the levels stay without a side.
            Request::Subscribe
            | Request::SetSwitch(..)
            | Request::SetExtra { .. }
            | Request::SetMode(_)
            | Request::SetLevel(_)
            | Request::EqualizerOn
            | Request::SetEqualizer(_)
            | Request::SetCurve(_) => {}
        }
    }

    fn receive(&mut self, bytes: &[u8]) {
        for frame in self.decoder.push(bytes) {
            if let Some(event) = event(&frame) {
                self.event(event);
            } else {
                self.reply(&frame);
            }
        }
    }

    /// A frame that is no event we read: the answer to the request in flight, or dropped.
    fn reply(&mut self, frame: &Frame) {
        let answered = self
            .asked
            .filter(|a| a.sequence == frame.sequence)
            .map(|a| (a.request, answer(a.request, frame)));
        match answered {
            None | Some((_, Answer::Unrelated)) => {
                // Never the payload.
                debug!(command = frame.command, "ignored");
                return;
            }
            Some((request, Answer::Value(value))) => {
                self.asked = None;
                self.value(request, value);
            }
            Some((request, Answer::Acknowledged)) => {
                self.asked = None;
                self.acknowledged(request);
            }
            Some((request, Answer::Refused(code))) => {
                self.asked = None;
                debug!(?request, code, "request refused");
                self.failed(request, Failure::Refused(code));
            }
        }
        self.initialised = true;
    }

    fn event(&mut self, event: Event) {
        // Before the product id is confirmed it may be another product's.
        if self.identity != Identity::Confirmed {
            return;
        }
        match event {
            Event::Battery(levels) => {
                let live = Freshness::Live {
                    received_at: self.clock.now(),
                };
                // The same report again: what is shown stays, with its time.
                if self.levels.is_none_or(|held| held.battery != levels) {
                    self.report(levels, live);
                }
            }
            Event::Link(link) => self.earbud_link(link),
            Event::ModeChanged => self.changed(),
            Event::SettingChanged(setting)
                if is_noise(setting)
                    || is_equalizer(setting)
                    || is_switch(setting)
                    || Extra::of(setting).is_some() =>
            {
                self.changed();
            }
            Event::SettingChanged(_) => {}
        }
    }

    /// A battery report. Its levels have no side until a link event follows, which is asked for.
    fn report(&mut self, battery: Battery, freshness: Freshness) {
        self.levels = Some(Levels {
            battery,
            freshness,
            under: self.earbuds,
            certain: false,
        });
        self.show_battery();
        if self.model.has_settings() && !self.queue.contains(&Request::Subscribe) {
            self.queue.push_front(Request::Subscribe);
        }
    }

    /// The link between the earbuds. When it is not the one before the battery report held, that
    /// report may be from either side of the change: no earbud shows a level, and the batteries
    /// are asked for again.
    fn earbud_link(&mut self, link: EarbudLink) {
        self.earbuds = Some(link);
        let Some(levels) = self.levels.as_mut() else {
            return;
        };
        levels.certain = levels.under == Some(link);
        let certain = levels.certain;
        self.show_battery();
        if !certain {
            self.levels = None;
            self.ask(Request::Battery);
        }
    }

    /// The value the device answered to `request`.
    fn value(&mut self, request: Request, value: Value) {
        let freshness = Freshness::Snapshot {
            read_at: self.clock.now(),
        };
        match value {
            Value::ProductId(id) => self.product(id),
            Value::Firmware(version) => self.state.send_modify(|s| {
                s.firmware = Reading::Value {
                    value: version,
                    freshness,
                };
            }),
            Value::Battery(levels) => {
                self.report(levels, freshness);
            }
            Value::Mode(mode) => self.mode(mode, freshness),
            Value::Level(level) => self.level(level, freshness),
            Value::Equalizer(curve) => self.equalizer(curve, freshness),
            Value::Switch(switch, on) => self.switch(switch, on, freshness),
            Value::Extra { extra, place, last } => self.extra(extra, place, last, freshness),
            Value::Malformed(len) => self.malformed(request, len),
        }
    }

    /// The product id. Only the model's own opens the rest of the session.
    fn product(&mut self, id: u16) {
        if self.model.product != Some(id) {
            info!(id, "another product than the name says");
            self.unrecognised(&format!(
                "the device calls itself {} but answers product id {id}, which is not that \
                 model's, so nothing more is sent to it",
                self.model.name
            ));
            return;
        }
        if self.identity == Identity::Confirmed {
            return;
        }
        self.identity = Identity::Confirmed;
        let model = self.model;
        self.state.send_modify(|s| {
            // An earlier question found another product.
            if s.model != Some(model.name) {
                jabra_unreadable(s, model, &ReadError::NotReadYet);
            }
            // The questions follow, also when an earlier one for the product had no reply.
            s.awaiting_first_read = true;
            for part in &mut s.battery {
                asked_again(&mut part.reading);
            }
            asked_again(&mut s.firmware);
            if let Some(j) = s.jabra.as_mut() {
                asked_again(&mut j.noise_mode);
                asked_again(&mut j.hear_through_level);
                asked_again(&mut j.equalizer);
                for switch in Switch::ALL {
                    asked_again(j.switch_mut(switch));
                }
                j.extras.values_mut().for_each(asked_again);
            }
        });
        if model.has_settings() {
            self.ask(Request::Subscribe);
        }
        self.ask(Request::Battery);
        self.ask(Request::Firmware);
        self.ask_settings();
    }

    /// The device is not the model its name says: nothing more is sent.
    fn unrecognised(&mut self, reason: &str) {
        self.not_confirmed();
        self.identity = Identity::Other;
        self.ask_changed = None;
        self.queue.clear();
        self.state.send_modify(|s| jabra_unrecognised(s, reason));
    }

    /// Whether this model says whose level it reports. The case and a headset always have their own.
    fn tells(&self, part: Part) -> bool {
        matches!(part, Part::Case | Part::Single) || self.model.has_settings()
    }

    /// Puts the levels on the parts they belong to.
    fn show_battery(&self) {
        let Some(Levels {
            battery: levels,
            freshness,
            certain,
            ..
        }) = self.levels
        else {
            return;
        };
        let link = self.earbuds.filter(|_| certain);
        self.state.send_modify(|s| {
            for part in &mut s.battery {
                let level = match part.part {
                    Part::Case => levels.case,
                    Part::Left => earbud(levels, link, Side::Left),
                    Part::Right => earbud(levels, link, Side::Right),
                    Part::Single => Some(levels.holder),
                };
                if self.tells(part.part) {
                    part.reading = battery(level, freshness);
                }
            }
        });
    }

    /// An answer of a length or layout we do not know.
    fn malformed(&mut self, request: Request, len: usize) {
        let invalid = |what| ReadError::InvalidValue {
            what,
            raw: u32::try_from(len).unwrap_or(u32::MAX),
        };
        match request {
            Request::ProductId => {
                self.unrecognised("the device sent a product id that is not valid");
            }
            Request::Firmware => self.state.send_modify(|s| {
                s.firmware = Reading::Error(invalid("firmware version length"));
            }),
            Request::Battery => {
                self.levels = None;
                self.state.send_modify(|s| {
                    for part in &mut s.battery {
                        if self.tells(part.part) {
                            part.reading = Reading::Error(invalid("battery message length"));
                        }
                    }
                });
            }
            Request::Mode => self.unread(request, invalid("noise mode length")),
            Request::Level => self.unread(request, invalid("HearThrough level length")),
            Request::Equalizer => self.unread(request, invalid("equalizer layout length")),
            Request::Switch(_) | Request::Extra(_) => {
                self.unread(request, invalid("on/off setting length"));
            }
            Request::Subscribe
            | Request::SetSwitch(..)
            | Request::SetExtra { .. }
            | Request::SetMode(_)
            | Request::SetLevel(_)
            | Request::EqualizerOn
            | Request::SetEqualizer(_)
            | Request::SetCurve(_) => {}
        }
    }

    /// Changes the readings.
    fn readings(&self, change: impl FnOnce(&mut JabraReadings)) {
        self.state.send_modify(|s| {
            if let Some(j) = s.jabra.as_mut() {
                change(j);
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

impl Failure {
    /// A value read on this link stays, and so does a reason; anything else says what happened.
    fn put<T>(self, reading: &mut Reading<T>) {
        match reading {
            Reading::Value {
                freshness: Freshness::Live { .. } | Freshness::Snapshot { .. },
                ..
            }
            | Reading::Unsupported { .. } => {}
            Reading::Value {
                freshness: Freshness::Stale { .. },
                ..
            }
            | Reading::Error(_) => {
                *reading = match self {
                    Self::NoReply => Reading::Error(ReadError::NoReply),
                    Self::Refused(code) => Reading::Unsupported {
                        reason: format!("the device refuses this question (code {code:#04x})"),
                    },
                };
            }
        }
    }
}

fn not_read_yet<T>(reading: &mut Reading<T>) {
    if matches!(reading, Reading::Error(_)) {
        *reading = Reading::Error(ReadError::NotReadYet);
    }
}

/// The level of one earbud, if it is known to be its own and current.
fn earbud(levels: Battery, link: Option<EarbudLink>, side: Side) -> Option<u8> {
    let link = link?;
    if link.holder == side {
        Some(levels.holder)
    } else if link.together {
        levels.other
    } else {
        None
    }
}

/// A level as sent: 0 is "not reported". Whether a part charges is not read: no source shows the
/// flag set on real earbuds.
fn battery(level: Option<u8>, freshness: Freshness) -> Reading<dc_core::Battery> {
    match level {
        None | Some(0) => Reading::Error(ReadError::NotReported),
        Some(raw) => Percent::new(raw).map_or(
            Reading::Error(ReadError::InvalidValue {
                what: "battery level",
                raw: u32::from(raw),
            }),
            |percent| Reading::Value {
                value: dc_core::Battery {
                    percent,
                    charging: None,
                },
                freshness,
            },
        ),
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
