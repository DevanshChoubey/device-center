//! The session of the earbuds in [`crate::earbuds`]. `docs/earbuds-id-audit.md` names the evidence.
//!
//! - One question is in flight at a time and has [`WAIT`] for its answer: a SOUNDPEATS model says nothing at all to a
//!   question it does not know. An answer has the number of its question, and so has what the earbuds send on their own;
//!   the value is taken whenever it comes, because a real pair answers late after a touch.
//! - The firmware and the batteries come first. Where the maker has model codes, no setting is asked for or changed before
//!   the earbuds told a code of the model that their name says; with another code only the batteries are read.
//! - Of an answer that comes too late nobody knows which question it is to: most of these makers' frames have no number for it, and no
//!   source says that Beats give the question's back. So when a question from before a change got no answer, the next answer to the same
//!   one confirms nothing, and the question goes out once more.
//! - There is no silence check (rule H6): earbuds that were touched say nothing for up to 15 seconds.

use std::collections::VecDeque;
use std::convert::Infallible;
use std::future::pending;
use std::time::Duration;

use dc_core::{
    Battery, Clock, Freshness, LinkState, Part, Percent, ReadError, Reading, WriteState,
};
use dc_protocol::earbuds::frame::{Decoder, Frame};
use dc_protocol::earbuds::models::{Model, at_first, in_form};
use dc_protocol::earbuds::readable;
use dc_protocol::earbuds::{
    Ask, Cell, Heard, Protocol, Side, What, asks_the_other_earbud, batteries, guard, heard,
    opening, question, replaces, tells_firmware,
};
use dc_transport::Link;
use tokio::sync::{mpsc, watch};
use tokio::time::{Instant, sleep_until};
use tracing::{Instrument as _, debug, info, info_span};

mod curve;
mod write;

use self::curve::Sending;
use self::write::Write;
use super::SessionCommand;
use super::reading::{asked_again, first_read_over, observe};
use super::sony_v1::SessionEnd;
use crate::earbuds::{Choice, Curve, EarbudsReadings, earbuds_unreadable, settings_unsupported};
use crate::saved_curves::Curves;
use crate::{ApiError, DeviceSnapshot};

/// How long a question waits for its answer before the next one goes out.
const WAIT: Duration = Duration::from_secs(2);

/// After so long without an answer none is expected any more.
const FORGET: Duration = Duration::from_secs(30);

/// Why the earbud that does not lead has no battery, on a model where it is never asked for.
const NOT_THE_OTHER: &str =
    "not reported by this model: only the earbud that the computer talks to tells its battery";
/// Why no setting is read from earbuds that report another model than their name says.
const OTHER_MODEL: &str = "the earbuds report another model than their name says, so device-center reads only their batteries; if \
     you renamed them, give them their model name back";

/// Why no setting is read from a device with another chip than its model is known to have, or with one whose commands nobody knows.
const OTHER_CHIP: &str = "the device has a chip device-center does not know for this model, so it asks for nothing more and changes nothing";

/// Drives one device over `link` until the link closes or [`SessionCommand::Close`] arrives (or every command sender is
/// dropped). On return every value is stale.
pub(crate) async fn run_earbuds(
    link: Link,
    model: &'static Model,
    clock: Clock,
    state: watch::Sender<DeviceSnapshot>,
    commands: mpsc::Receiver<SessionCommand>,
    curves: Curves,
) -> SessionEnd {
    let span = info_span!("session", device = %state.borrow().id.short());
    let model = at_first(model);
    let session = Session {
        rx: link.rx,
        tx: link.tx,
        decoder: Decoder::new(model.protocol),
        clock,
        state,
        commands,
        model,
        stage: Stage::Opening,
        queue: VecDeque::new(),
        asked: None,
        last: Vec::new(),
        owed: Vec::new(),
        doubtful: false,
        write: None,
        sending: None,
        curves,
        code: None,
        leader: None,
        roles: [None; 2],
        sequence: 0,
        opening_left: true,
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
    /// The earbuds have not told who they are.
    Opening,
    /// They are the model: the settings are read and changed.
    Ready,
    /// They are another model: only the batteries are read.
    OtherModel,
}

/// What an earbud told of its battery; `None` inside is its own "not known".
#[derive(Debug, Clone, Copy)]
struct RoleLevel(Option<u8>);

struct Session {
    rx: mpsc::Receiver<Vec<u8>>,
    tx: mpsc::Sender<Vec<u8>>,
    decoder: Decoder,
    clock: Clock,
    state: watch::Sender<DeviceSnapshot>,
    commands: mpsc::Receiver<SessionCommand>,
    model: &'static Model,
    stage: Stage,
    /// Questions waiting to be sent.
    queue: VecDeque<Ask>,
    /// The question in flight, and when it is given up.
    asked: Option<(Ask, Instant)>,
    /// The last answer to each question on this link: some changes carry the rest of it back.
    last: Vec<Frame>,
    /// The command of each question that got no answer in time, and when it was given up.
    owed: Vec<(u16, Instant)>,
    /// The answer being read may be such a late one.
    doubtful: bool,
    /// The change in flight.
    write: Option<Write>,
    /// Where a curve is kept before it is changed.
    curves: Curves,
    /// The equalizer curve that is going out.
    sending: Option<Sending>,
    /// The firmware code the earbuds told, for the makers that have one.
    code: Option<String>,
    /// Which earbud leads, and the levels of the leading one and the other.
    leader: Option<Side>,
    roles: [Option<RoleLevel>; 2],
    /// How many frames were sent on this link.
    sequence: u16,
    /// Some of the first questions are still open.
    opening_left: bool,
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
            self.opening_over();
            self.band().await?;
            if self.sending.is_none() {
                self.pump().await?;
            }
            if self.asked.is_none() {
                first_read_over(&self.state);
            }
            let due = [
                self.asked.as_ref().map(|(_, due)| *due),
                self.write.as_ref().map(Write::next),
                self.sending.as_ref().map(Sending::next),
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

    /// Link up: values of an earlier link are stale, and everything else is not read yet, also what an earlier link
    /// refused for another model code.
    fn start(&mut self) {
        let now = self.clock.now();
        let model = self.model;
        self.state.send_modify(|s| {
            s.link = LinkState::Connected { since: now };
            s.awaiting_first_read = true;
            s.make_stale(now);
            let (battery, firmware) = (s.battery.clone(), s.firmware.clone());
            let old = s.earbuds.take();
            earbuds_unreadable(s, model, &ReadError::NotReadYet);
            for part in &mut s.battery {
                if let Some(old) = battery.iter().find(|p| p.part == part.part) {
                    keep(&mut part.reading, old.reading.clone());
                }
            }
            keep(&mut s.firmware, firmware);
            if let (Some(new), Some(old)) = (s.earbuds.as_mut(), old) {
                for setting in old.settings {
                    if let Some(reading) = new.get_mut(setting.what) {
                        keep(reading, setting.reading);
                    }
                }
            }
        });
        self.queue.extend(opening(model));
    }

    /// Sends the next question if none is in flight.
    async fn pump(&mut self) -> Result<(), Stop> {
        while self.asked.is_none() {
            if let Some(bytes) = self.change_to_send() {
                self.tx.send(bytes).await.map_err(|_| Stop::LinkLost)?;
            }
            let Some(ask) = self.queue.pop_front() else {
                return Ok(());
            };
            let bytes = if self.question_of(What::Curve).as_ref() == Some(&ask) {
                self.curve_asked();
                guard::curve_question(self.model, self.sequence)
            } else {
                guard::ask(self.model, &ask, self.sequence)
            };
            match bytes {
                Ok(bytes) => {
                    let now = Instant::now();
                    self.sequence = self.sequence.wrapping_add(1);
                    self.asked = Some((ask, now.checked_add(WAIT).unwrap_or(now)));
                    self.tx.send(bytes).await.map_err(|_| Stop::LinkLost)?;
                }
                Err(error) => debug!(%error, "question not sent"),
            }
        }
        Ok(())
    }

    /// The question for `what`.
    fn question_of(&self, what: What) -> Option<Ask> {
        if what == What::Curve {
            return readable::form(self.model).map(readable::Form::question);
        }
        question(self.model.protocol, what)
    }

    /// Asks `ask` unless it is waiting or in flight already.
    fn ask(&mut self, ask: Ask) {
        let in_flight = self.asked.as_ref().is_some_and(|(a, _)| *a == ask);
        if !in_flight && !self.queue.contains(&ask) {
            self.queue.push_back(ask);
        }
    }

    fn ask_settings(&mut self) {
        for offer in self.model.offers() {
            if let Some(ask) = self.question_of(offer.what) {
                self.ask(ask);
            }
        }
        if let Some(ask) = self.question_of(What::Curve) {
            self.ask(ask);
        }
    }

    fn refresh(&mut self) {
        self.opening_left = true;
        for ask in opening(self.model) {
            self.ask(ask);
        }
        if self.stage == Stage::Ready {
            for ask in batteries(self.model) {
                self.ask(ask);
            }
            self.ask_settings();
        }
    }

    /// The question in flight had its time.
    fn timer(&mut self) {
        let now = Instant::now();
        if let Some((ask, _)) = self.asked.take_if(|(_, due)| *due <= now) {
            debug!(command = ask.command, "no answer");
            self.owed.push((ask.command, now));
            self.unanswered(&ask);
            let curve = self.question_of(What::Curve).as_ref() == Some(&ask);
            if curve && self.waits_for_curve() {
                // Nothing is written over a curve that was not read.
                self.refuse(ApiError::StateUnknown {
                    feature: "equalizer of your own",
                });
            }
        }
        self.write_timer(now);
    }

    /// No answer came to `ask` in time. A value read earlier on this link stays, with its time.
    fn unanswered(&self, ask: &Ask) {
        let protocol = self.model.protocol;
        let curve = self.question_of(What::Curve).as_ref() == Some(ask);
        self.readings(|e| {
            for setting in &mut e.settings {
                if question(protocol, setting.what).as_ref() == Some(ask) {
                    no_reply(&mut setting.reading);
                }
            }
            if curve && let Some(reading) = e.get_mut(What::Curve) {
                no_reply(reading);
            }
        });
    }

    /// The first questions are over, once each time they are asked.
    fn opening_over(&mut self) {
        let mut first = opening(self.model);
        first.extend(batteries(self.model));
        let left = self.queue.iter().chain(self.asked.as_ref().map(|(a, _)| a));
        if !self.opening_left || left.into_iter().any(|a| first.contains(a)) {
            return;
        }
        self.opening_left = false;
        self.state.send_modify(|s| {
            for part in &mut s.battery {
                no_reply(&mut part.reading);
            }
            if tells_firmware(self.model.protocol) {
                no_reply(&mut s.firmware);
            } else {
                s.firmware = Reading::Error(ReadError::NotReported);
            }
        });
        if self.stage != Stage::Opening {
            return;
        }
        if self.model.codes.is_empty() && self.initialised {
            self.ready();
            return;
        }
        self.readings(|e| {
            for setting in &mut e.settings {
                no_reply(&mut setting.reading);
            }
        });
    }

    fn ready(&mut self) {
        if self.stage != Stage::Opening {
            return;
        }
        self.stage = Stage::Ready;
        let own = crate::earbuds::own_curve(self.model, self.code.as_deref());
        self.readings(|e| e.curve = own);
        let left = batteries(self.model);
        self.opening_left |= !left.is_empty();
        for ask in left {
            self.ask(ask);
        }
        self.state.send_modify(|s| {
            // An answer that came late is still followed by the questions.
            s.awaiting_first_read = true;
            if let Some(e) = s.earbuds.as_mut() {
                for setting in &mut e.settings {
                    asked_again(&mut setting.reading);
                }
            }
        });
        self.ask_settings();
    }

    /// The earbuds told a firmware code that is not one of their model.
    fn other_model(&mut self) {
        info!("the firmware code is another model's");
        self.stage = Stage::OtherModel;
        self.not_confirmed();
        let (protocol, model) = (self.model.protocol, self.model);
        let settings: Vec<_> = model
            .offers()
            .filter_map(|o| question(protocol, o.what))
            .collect();
        self.queue.retain(|a| !settings.contains(a));
        self.state
            .send_modify(|s| settings_unsupported(s, model, OTHER_MODEL));
    }

    fn receive(&mut self, bytes: &[u8]) {
        for frame in self.decoder.push(bytes) {
            let told = heard(self.model, &frame);
            let answers = self
                .asked
                .take_if(|(a, _)| a.command == frame.command)
                .is_some();
            if told.is_empty() && !answers {
                // Never the payload.
                debug!(command = frame.command, "ignored");
                continue;
            }
            self.initialised |= !told.is_empty();
            let now = self.clock.now();
            let freshness = if answers {
                Freshness::Snapshot { read_at: now }
            } else {
                Freshness::Live { received_at: now }
            };
            self.doubtful = self.was_owed(frame.command);
            self.handle(&told, &frame, freshness);
            if std::mem::take(&mut self.doubtful) {
                self.ask_once_more(frame.command);
            }
        }
    }

    /// Whether an answer to `command` is still to come from before the change in flight. The oldest one is taken to come first.
    fn was_owed(&mut self, command: u16) -> bool {
        self.owed.retain(|(_, at)| at.elapsed() < FORGET);
        let at = self.owed.iter().position(|(owed, _)| *owed == command);
        let given_up = at.map(|at| self.owed.remove(at).1);
        given_up.is_some_and(|at| self.write.as_ref().is_some_and(|w| w.is_later_than(at)))
    }

    fn handle(&mut self, told: &[Heard], frame: &Frame, freshness: Freshness) {
        for one in told {
            match one {
                Heard::Firmware { code, version } => {
                    self.state.send_modify(|s| {
                        s.firmware = Reading::Value {
                            value: version.clone(),
                            freshness,
                        };
                    });
                    self.known(code.as_deref());
                }
                Heard::Version(version) => self.state.send_modify(|s| {
                    s.firmware = Reading::Value {
                        value: version.clone(),
                        freshness,
                    };
                }),
                Heard::Model(code) => self.known(Some(code)),
                Heard::Form(protocol) => self.in_form(*protocol),
                Heard::Leader(side) => {
                    self.leader = Some(*side);
                    self.by_role(freshness);
                }
                Heard::Role { leads, level } => {
                    let [first, other] = &mut self.roles;
                    *if *leads { first } else { other } = Some(RoleLevel(*level));
                    self.by_role(freshness);
                }
                Heard::Battery(cell) => self.battery(*cell, freshness),
                // A setting that comes before the model is known may be another model's.
                Heard::Setting(what, byte) if self.stage == Stage::Ready => {
                    self.value(*what, *byte, freshness);
                }
                Heard::Curve(curve, frequencies) if self.stage == Stage::Ready => {
                    self.curve_told(*curve, frequencies, &frame.payload, freshness);
                }
                Heard::Setting(..) | Heard::Curve(..) | Heard::Refused => {}
            }
        }
        if self.stage == Stage::Ready {
            self.left_out(told, frame.command);
            let protocol = self.model.protocol;
            self.last.retain(|old| !replaces(protocol, frame, old));
            self.last.push(frame.clone());
        }
    }

    /// The chip is known, which decides how the model is talked to. Nothing but the question for it was sent before. The model and the chip
    /// decide together: with another chip than the model's nothing else is asked for.
    fn in_form(&mut self, protocol: Option<Protocol>) {
        if self.stage != Stage::Opening || protocol == Some(self.model.protocol) {
            return;
        }
        if let Some(model) = protocol.and_then(|p| in_form(self.model, p)) {
            self.model = model;
            for ask in opening(model) {
                self.ask(ask);
            }
            return;
        }
        info!("no known chip of the model");
        self.stage = Stage::OtherModel;
        let model = self.model;
        self.state
            .send_modify(|s| settings_unsupported(s, model, OTHER_CHIP));
    }

    /// The earbuds told the code of a model.
    fn known(&mut self, code: Option<&str>) {
        if self.model.is_code(code) {
            self.code = code.map(str::to_owned);
            self.ready();
        } else if self.stage != Stage::OtherModel {
            self.other_model();
        }
    }

    /// The levels are told by which earbud leads; without that, nobody knows whose they are.
    fn by_role(&self, freshness: Freshness) {
        let Some(leader) = self.leader else {
            return;
        };
        let parts = match leader {
            Side::Left => [Part::Left, Part::Right],
            Side::Right => [Part::Right, Part::Left],
        };
        if !asks_the_other_earbud(self.model.protocol) {
            let [_, other] = parts;
            self.state.send_modify(|s| {
                if let Some(part) = s.battery.iter_mut().find(|p| p.part == other) {
                    part.reading = Reading::Unsupported {
                        reason: NOT_THE_OTHER.to_owned(),
                    };
                }
            });
        }
        for (part, level) in parts.into_iter().zip(self.roles) {
            if let Some(RoleLevel(level)) = level {
                let charging = None;
                self.battery(
                    Cell {
                        part,
                        level,
                        charging,
                    },
                    freshness,
                );
            }
        }
    }

    /// Settings that `command` asks for and the answer does not have are not reported.
    fn left_out(&self, told: &[Heard], command: u16) {
        let protocol = self.model.protocol;
        self.readings(|e| {
            for setting in &mut e.settings {
                let asked = question(protocol, setting.what).is_some_and(|a| a.command == command);
                let has = told
                    .iter()
                    .any(|h| matches!(h, Heard::Setting(what, _) if *what == setting.what));
                if asked && !has && super::reading::waiting_since(&setting.reading).is_none() {
                    setting.reading = Reading::Error(ReadError::NotReported);
                }
            }
        });
    }

    fn battery(&self, cell: Cell, freshness: Freshness) {
        let reading = cell.level.and_then(Percent::new).map_or(
            Reading::Error(ReadError::NotReported),
            |percent| Reading::Value {
                value: Battery {
                    percent,
                    charging: cell.charging,
                },
                freshness,
            },
        );
        self.state.send_modify(|s| {
            if let Some(part) = s.battery.iter_mut().find(|p| p.part == cell.part) {
                part.reading = reading;
            }
        });
    }

    /// Changes the readings.
    fn readings(&self, change: impl FnOnce(&mut EarbudsReadings)) {
        self.state.send_modify(|s| {
            if let Some(e) = s.earbuds.as_mut() {
                change(e);
            }
        });
    }

    /// The earbuds said that `what` is `byte`.
    fn value(&mut self, what: What, byte: u8, freshness: Freshness) {
        let Some(offer) = self.model.offer(what) else {
            return;
        };
        self.told(what, offer.choice(byte), freshness);
    }

    /// The earbuds said how their equalizer of the person's own is.
    fn curve_told(
        &mut self,
        curve: Curve,
        frequencies: &[u32],
        payload: &[u8],
        freshness: Freshness,
    ) {
        // A put back counts only when the earbuds have the very bytes again, not just the same tenths.
        if self.not_put_back(curve, payload) {
            self.doubtful = true;
        }
        let before = self.old_copy(payload).and_then(|old| self.curve_of(&old));
        self.readings(|e| {
            if let Some(own) = e.curve.as_mut() {
                frequencies.clone_into(&mut own.frequencies);
                own.before = before;
            }
        });
        let sent = self.write.is_some() && !self.waits_for_curve();
        self.told(What::Curve, Choice::Curve(curve), freshness);
        if sent && self.write.is_none() {
            self.keep_as_left(payload);
        }
        self.read_before_write(curve, payload);
    }

    /// The earbuds said that `what` is `choice`.
    fn told(&mut self, what: What, choice: Choice, freshness: Freshness) {
        if self.confirms(what, choice) {
            self.readings(|e| {
                if let Some(reading) = e.get_mut(what) {
                    observe(reading, choice, freshness);
                }
            });
            self.conclude(crate::WriteOutcome::Confirmed);
            return;
        }
        self.readings(|e| match e.get_mut(what) {
            // Another value than the one asked for: the change goes on waiting.
            Some(Reading::Value {
                value: WriteState::Pending { last_confirmed, .. },
                freshness: at,
            }) => {
                *last_confirmed = choice;
                *at = freshness;
            }
            Some(reading) => observe(reading, choice, freshness),
            None => {}
        });
    }

    /// The session ends: every value turns stale and no change is left waiting.
    fn finish(&mut self, stop: Stop) {
        let now = self.clock.now();
        if self.waits_for_curve() {
            self.refuse(ApiError::NotConnected);
        }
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
        self.cut_short();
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

/// No answer: a value read on this link stays, and so does "not reported"; anything else is `NoReply`.
fn no_reply<T>(reading: &mut Reading<T>) {
    match reading {
        Reading::Unsupported { .. }
        | Reading::Error(ReadError::NotReported)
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

/// Resolves at `due`, or never when there is none.
async fn wait_for(due: Option<Instant>) {
    match due {
        Some(due) => sleep_until(due).await,
        None => pending().await,
    }
}

#[cfg(test)]
mod tests;
